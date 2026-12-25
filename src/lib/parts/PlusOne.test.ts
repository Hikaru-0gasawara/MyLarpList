import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import Home from "../../screens/Home.svelte";
import * as api from "../api";
import { app, go, refreshWorks, start } from "../state.svelte";
import { t } from "../strings";
import { DEFAULTS } from "../test-settings";
import { card, work } from "../test-works";
import type { WorkCard } from "../types";

vi.mock("../api");

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, home_rows: [{ key: "continue", shown: true }] }); // the other rows have a +1 too
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.setProgress).mockResolvedValue(work());
});

const series = (title: string, over: Partial<WorkCard> = {}) => card(title, { media_type: "series", status: "in_progress", done: 9, total: 62, ...over });

async function open(...works: WorkCard[]) {
  vi.mocked(api.listWorks).mockResolvedValue(works);
  await start();
  return render(Home);
}
const plus = () => document.querySelector<HTMLElement>("[data-plus]")!;
const said = (text: string) => vi.waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text }));

test("the card says how far it is after a plus one, and Undo gives the number before that press", async () => {
  const bb = series("Breaking Bad");
  await open(bb);
  expect(plus().title).toBe("Mark episode 10 as watched");
  await fireEvent.click(plus());
  await fireEvent.click(plus());
  await said("Breaking Bad: 11 of 62 episodes.");
  expect(screen.getByText("11 of 62 episodes")).toBeTruthy();
  await app.toast!.undo!();
  expect(api.setProgress).toHaveBeenLastCalledWith(bb.id, 10);
  expect(screen.getByText("10 of 62 episodes")).toBeTruthy();
  expect(document.activeElement).toBe(plus());
});

test("the last episode out takes the button away and leaves the focus on the card", async () => {
  await open(series("Severance", { done: 9, total: 10, release: "running" }));
  plus().focus();
  await fireEvent.click(plus());
  await vi.waitFor(() => expect(plus()).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: /^Severance/ })));
});

test("Enter held down is one press", async () => {
  await open(series("Breaking Bad"));
  expect(await fireEvent.keyDown(plus(), { key: "Enter" })).toBe(true);
  expect(await fireEvent.keyDown(plus(), { key: "Enter", repeat: true })).toBe(false); // prevented
  expect(await fireEvent.keyDown(plus(), { key: "Tab", repeat: true })).toBe(true);
});

test("a list that comes in the middle of the marking waits for it and moves no card, until the screen changes", async () => {
  const [a, b] = [series("Andor"), series("Breaking Bad")];
  await open(a, b);
  let answer!: () => void;
  vi.mocked(api.setProgress).mockReturnValueOnce(new Promise((done) => (answer = () => done(work()))));
  await fireEvent.click(document.querySelector(`[data-plus="${b.id}"]`)!);
  vi.mocked(api.listWorks).mockClear().mockImplementation(async () => [{ ...b, done: 10 }, a]);
  const read = refreshWorks(); // the check at open does it
  await Promise.resolve();
  expect(api.listWorks).not.toHaveBeenCalled();
  answer();
  await read;
  expect(app.works.map((w) => [w.title, w.done])).toEqual([["Andor", 9], ["Breaking Bad", 10]]);
  go({ screen: "progress" });
  await vi.waitFor(() => expect(app.works.map((w) => w.title)).toEqual(["Breaking Bad", "Andor"]));
});

test("a refused plus one says why and shows the list as it is", async () => {
  await open(series("Breaking Bad"));
  vi.mocked(api.setProgress).mockRejectedValue("The list could not be saved.");
  await fireEvent.click(plus());
  await vi.waitFor(() => expect(app.toast).toMatchObject({ kind: "error", text: "The list could not be saved." }));
  await vi.waitFor(() => expect(screen.getByText("9 of 62 episodes")).toBeTruthy());
});

test("with nothing left the button finishes, never on the second click of a double-click, and Undo gives the dates back", async () => {
  const pass = { id: 5, started_on: "2026-11-20", finished_on: null, done: 62, minutes: null };
  const bb = series("Breaking Bad", { done: 61 });
  await open(bb);
  await fireEvent.click(plus(), { detail: 1 });
  await fireEvent.click(plus(), { detail: 2 });
  expect(api.setStatus).not.toHaveBeenCalled();
  expect(plus().getAttribute("aria-label")).toBe("Finish Breaking Bad");
  vi.mocked(api.getWork).mockResolvedValue(work({ passes: [pass] }));
  vi.mocked(api.setStatus).mockResolvedValue(work({ passes: [{ ...pass, finished_on: "2026-12-22" }] }));
  await fireEvent.click(plus(), { detail: 1 });
  await said("Breaking Bad is finished.");
  expect(api.setStatus).toHaveBeenLastCalledWith(bb.id, "finished");
  expect(plus()).toBeNull();
  expect(app.works[0]).toMatchObject({ status: "finished", finished_on: "2026-12-22" });
  await app.toast!.undo!();
  expect(api.setStatus).toHaveBeenLastCalledWith(bb.id, "in_progress");
  expect(api.setPassDates).toHaveBeenLastCalledWith(bb.id, 5, "2026-11-20", null);
  expect(app.works[0]).toMatchObject({ status: "in_progress", finished_on: null });
  expect(app.toast!.text).toBe(t.progress.reopened("Breaking Bad"));
});

test("all seen of a series still airing has no button: nothing to mark, and it is not the end", async () => {
  await open(series("Airing", { done: 62, release: "running" }));
  expect(plus()).toBeNull();
});

test("the next screen reads the list again, after the change was saved", async () => {
  await open(series("Breaking Bad"));
  let saved!: () => void;
  vi.mocked(api.setProgress).mockImplementation(() => new Promise((r) => (saved = () => r(work()))));
  await fireEvent.click(plus());
  go({ screen: "library" });
  await new Promise((r) => setTimeout(r));
  expect(api.listWorks).toHaveBeenCalledTimes(1);
  saved();
  await vi.waitFor(() => expect(api.listWorks).toHaveBeenCalledTimes(2));
});

test("a press shows a check for a moment, and Finish is never behind one", async () => {
  await open(series("Breaking Bad", { done: 59 }));
  vi.useFakeTimers();
  try {
    await fireEvent.click(plus());
    expect(plus().classList.contains("hit")).toBe(true);
    await vi.advanceTimersByTimeAsync(600);
    await fireEvent.click(plus()); // starts it again
    await vi.advanceTimersByTimeAsync(600);
    expect(plus().classList.contains("hit")).toBe(true);
    await vi.advanceTimersByTimeAsync(400);
    expect(plus().classList.contains("hit")).toBe(false);
    await fireEvent.click(plus());
    expect([plus().textContent!.trim(), plus().classList.contains("hit")]).toEqual(["Finish", false]);
  } finally {
    vi.useRealTimers();
  }
});
