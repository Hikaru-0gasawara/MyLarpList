import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import Library from "../../screens/Library.svelte";
import * as api from "../api";
import { app, start } from "../state.svelte";
import { t } from "../strings";
import { LIBRARY } from "../test-settings";
import { card } from "../test-works";
import type { Work, WorkCard } from "../types";
import StateByHand from "./StateByHand.svelte";

vi.mock("../api");

let works: WorkCard[];
let under: Element | null; // what the mouse is over
beforeEach(async () => {
  vi.resetAllMocks();
  works = [card("Haikyu!!", { id: 1, media_type: "anime", status: "planned" }), card("Heat", { id: 2, status: "finished" })];
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockImplementation(async () => works);
  vi.mocked(api.setStatus).mockImplementation(async (id, status) => {
    works = works.map((w) => (w.id === id ? { ...w, status } : w));
    return {} as Work;
  });
  document.elementFromPoint = () => under;
  await start();
  app.route = { screen: "library" };
  render(Library);
  render(StateByHand);
});
afterEach(() => expect(document.querySelectorAll("[data-carrying],[data-lifted],[data-over]")).toHaveLength(0));

const cover = (id: number) => document.querySelector<HTMLElement>(`[data-work="${id}"]`)!;
const ribbon = (id: number) => cover(id).querySelector(".ribbon")!;
const spot = (key: string) => document.querySelector(`.tray [data-drop="${key}"]`)!;
const menu = () => within(screen.getByRole("menu"));
async function hold(id: number) {
  await fireEvent.pointerDown(cover(id), { clientX: 10, clientY: 10, buttons: 1 });
  await fireEvent.pointerMove(document, { clientX: 60, clientY: 90, buttons: 1 });
}
async function over(to: Element | null) {
  under = to;
  await fireEvent.pointerMove(document, { clientX: 70, clientY: 99, buttons: 1 });
}

test("a cover let go over a status of the tray gets it, and the click that ends the hold opens nothing", async () => {
  await hold(1);
  expect([...document.querySelectorAll(".tray .spot")].map((x) => x.textContent!.trim())).toEqual(["Planned", "Watching", "Watched", "Dropped"]);
  await over(spot("finished").querySelector("i"));
  expect(spot("finished").hasAttribute("data-over")).toBe(true);
  await fireEvent.pointerUp(document);
  await fireEvent.click(cover(1), { detail: 1 });
  expect(api.setStatus).toHaveBeenCalledExactlyOnceWith(1, "finished");
  expect(app.route).toEqual({ screen: "library" });
  await waitFor(() => expect(document.querySelector(".tray")).toBeNull());
  await waitFor(() => expect(app.works[0].status).toBe("finished"));
  expect(document.activeElement).toBe(cover(1));
});

test("the statuses over the list take it too, also from a row of the table", async () => {
  await act(() => (app.filters.view = "table"));
  await hold(2);
  await over(screen.getByRole("button", { name: /^Dropped/ }));
  await fireEvent.pointerUp(document);
  expect(api.setStatus).toHaveBeenCalledExactlyOnceWith(2, "dropped");
});

test("let go over nothing, over its own status or after Esc, it goes back; and a shaky click is a click", async () => {
  for (const to of [null, spot, "Escape"] as const) {
    await hold(1);
    if (to === "Escape") await over(spot("dropped"));
    else await over(to && to("planned"));
    if (to === "Escape") await fireEvent.keyDown(document, { key: "Escape" });
    await fireEvent.pointerUp(document);
  }
  expect(api.setStatus).not.toHaveBeenCalled();
  await fireEvent.pointerDown(cover(1), { clientX: 10, clientY: 10, buttons: 1 });
  await fireEvent.pointerMove(document, { clientX: 13, clientY: 12, buttons: 1 });
  await fireEvent.pointerUp(document);
  await fireEvent.click(cover(1), { detail: 1 });
  expect(app.route).toEqual({ screen: "work", id: 1 });
});

test("the ribbon opens the ribbons of the other statuses, in the words of the type, and one of them changes it", async () => {
  cover(1).focus();
  await fireEvent.click(ribbon(1), { detail: 1 });
  expect(app.route).toEqual({ screen: "library" });
  expect(menu().getAllByRole("menuitem").map((x) => x.textContent!.trim())).toEqual(["Watching", "Watched", "Dropped"]);
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowRight" });
  expect(document.activeElement!.textContent).toContain("Watched");
  await fireEvent.click(document.activeElement!);
  expect(api.setStatus).toHaveBeenCalledExactlyOnceWith(1, "finished");
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
  await waitFor(() => expect(app.toast?.text).toBe(t.found.changed("Haikyu!!", "Watched")));
});

test("the ribbon pressed again closes it, the one of another cover opens its own, and Esc gives the focus back", async () => {
  await fireEvent.click(ribbon(1), { detail: 1 });
  await fireEvent.click(ribbon(1), { detail: 1 });
  expect(screen.queryByRole("menu")).toBeNull();
  await fireEvent.click(ribbon(1), { detail: 1 });
  await fireEvent.click(ribbon(2), { detail: 1 });
  expect(screen.getByRole("menu", { name: t.found.statusOf("Heat") })).toBeTruthy();
  await fireEvent.contextMenu(cover(1)); // the Menu key, or the right button
  expect(screen.getByRole("menu", { name: t.found.statusOf("Haikyu!!") })).toBeTruthy();
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(cover(1));
});
