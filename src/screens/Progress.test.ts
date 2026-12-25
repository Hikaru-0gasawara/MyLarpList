import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card, work } from "../lib/test-works";
import type { Settings } from "../lib/types";
import Progress from "./Progress.svelte";

vi.mock("../lib/api");

const WORKS = [
  card("Berserk", { media_type: "manga", status: "in_progress", done: 45, total: 120 }),
  card("Vagabond", { media_type: "manga", status: "in_progress", done: 7, total: null }),
  card("Dune", { media_type: "book", status: "in_progress", done: 200, total: 400 }),
  card("Akira", { media_type: "comic", status: "in_progress", done: 1, total: 6 }),
  card("Vinland", { media_type: "manga", status: "in_progress", done: 12, total: null, latest: "1131" }),
  card("One Piece", { media_type: "manga", status: "in_progress", done: 1131, total: null, latest: "1131" }),
];

async function open(settings: Settings = LIBRARY) {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(settings);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  await start();
  return render(Progress);
}

beforeEach(() => void (app.works = []));

const line = (title: string) => screen.getByText(title).closest("button")!;
const titles = () => [...document.querySelectorAll("li b")].map((b) => b.textContent);
const plus = (title: string) => line(title).parentElement!.querySelector<HTMLElement>("[data-plus]");

test("a line shows the numbers, the percent and what is left, or that there is no total yet", async () => {
  await open();
  const berserk = line("Berserk");
  expect(berserk.textContent).toContain("45 / 120");
  expect(berserk.textContent).toContain("37%");
  expect(berserk.textContent).toContain("75 chapters left, about 6–9h");
  const vagabond = line("Vagabond");
  expect(vagabond.textContent).toContain(t.progress.noTotal);
  expect(vagabond.textContent).not.toContain("%");
});

test("the latest chapter stands in for a total, and caught up with it nothing is left", async () => {
  await open();
  const vinland = line("Vinland");
  expect(vinland.textContent).toContain("12 of 1,131 so far");
  expect(vinland.textContent).toContain("1%");
  const caughtUp = line("One Piece").textContent;
  expect(caughtUp).toContain("1,131 of 1,131 so far");
  expect(caughtUp).not.toContain("%");
  expect(caughtUp).not.toContain("left");
  expect(caughtUp).toContain(t.progress.caughtUp);
});

test("a type that is off never shows, and the filter lists only the types that are on", async () => {
  await open();
  expect(screen.queryByText("Akira")).toBeNull(); // comic is off in the defaults
  const options = [...screen.getByLabelText(t.progress.type).querySelectorAll("option")].map((o) => o.value);
  expect(options).not.toContain("comic");
  await fireEvent.change(screen.getByLabelText(t.progress.type), { target: { value: "book" } });
  expect(screen.queryByText("Berserk")).toBeNull();
  expect(line("Dune")).toBeTruthy();
});

test("with nothing in progress it leads to the works of the type, or to Discover when there are none", async () => {
  await open();
  app.works = [card("Dune", { media_type: "book", status: "planned" })];
  await fireEvent.click(await screen.findByRole("button", { name: t.progress.fromList }));
  expect([app.route.screen, app.filters.type]).toEqual(["library", "all"]);
  await fireEvent.change(screen.getByLabelText(t.progress.type), { target: { value: "book" } });
  await fireEvent.click(screen.getByRole("button", { name: t.progress.fromList }));
  expect([app.route.screen, app.filters.type]).toEqual(["library", "book"]);
  await fireEvent.change(screen.getByLabelText(t.progress.type), { target: { value: "manga" } });
  await fireEvent.click(screen.getByRole("button", { name: t.library.addFirst }));
  expect(app.route).toEqual({ screen: "discover", type: "manga" });
});

test("a line opens its work", async () => {
  await open();
  await fireEvent.click(line("Berserk"));
  expect(app.route).toEqual({ screen: "work", id: WORKS[0].id });
});

test("plus one counts the next chapter, and the line stays where it is until the order is chosen again", async () => {
  await open();
  await fireEvent.change(screen.getByLabelText(t.progress.order), { target: { value: "left" } });
  const before = titles();
  vi.mocked(api.setProgress).mockResolvedValue(work());
  for (let i = 0; i < 3; i++) await fireEvent.click(plus("Berserk")!);
  expect(vi.mocked(api.setProgress).mock.calls).toEqual([46, 47, 48].map((n) => [WORKS[0].id, n]));
  expect(line("Berserk").textContent).toContain("48 / 120");
  expect(titles()).toEqual(before);
  expect(api.listWorks).toHaveBeenCalledTimes(1); // Rust would send it first now
});

test("Most recent, chosen after a plus one, has the work just marked first", async () => {
  await open();
  vi.mocked(api.setProgress).mockResolvedValue(work());
  await fireEvent.click(plus("Vagabond")!);
  const marked = WORKS.find((w) => w.title === "Vagabond")!;
  vi.mocked(api.listWorks).mockResolvedValue([{ ...marked, done: marked.done + 1 }, ...WORKS.filter((w) => w !== marked)]);
  await fireEvent.change(screen.getByLabelText(t.progress.order), { target: { value: "recent" } });
  await vi.waitFor(() => expect(titles()[0]).toBe("Vagabond"));
});

test("a line goes to its new place when another order is chosen", async () => {
  await open();
  app.works = WORKS.map((w) => (w.title === "Vinland" ? { ...w, done: 1100 } : w));
  await fireEvent.change(screen.getByLabelText(t.progress.order), { target: { value: "left" } });
  expect(titles()[0]).toBe("Vinland");
});

test("only what goes one by one has a plus one: a book is read by the page", async () => {
  await open();
  expect(plus("Dune")).toBeNull();
  expect(plus("Vagabond")!.title).toBe("Mark chapter 8 as read");
  expect(plus("Vagabond")!.getAttribute("aria-label")).toBe("Vagabond: mark chapter 8 as read");
});
