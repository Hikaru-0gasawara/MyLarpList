import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { formatDay } from "../lib/dates";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import type { JournalDay, JournalEntry } from "../lib/types";
import Journal from "./Journal.svelte";

vi.mock("../lib/api");

const entry = (title: string, over: Partial<JournalEntry>): JournalEntry => ({
  work_id: 1, title, media_type: "movie", cover: null, kinds: ["finished"], ticket: true, score: null, done: null, total: null, at: null, review: null, ...over,
});
const DAYS: JournalDay[] = [
  {
    day: "2026-12-05",
    entries: [
      entry("Heat", { work_id: 1, kinds: ["finished", "scored"], score: 80, at: "21:07" }),
      entry("Berserk", { work_id: 2, media_type: "manga", kinds: ["progress"], ticket: false, done: 45, at: "09:30" }),
    ],
  },
];

beforeEach(async () => {
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.journalPage).mockResolvedValue(structuredClone(DAYS));
  vi.mocked(api.hideJournalEntry).mockResolvedValue(undefined);
  await start();
});

test("a day has its title, a ticket with the score on its stub, and a progress line", async () => {
  render(Journal, { day: null });
  expect(await screen.findByRole("heading", { name: formatDay("2026-12-05", app.settings) })).toBeTruthy();
  const heat = (await screen.findByText("Heat")).closest("li")!;
  expect(heat.textContent).toContain("Finished · Scored");
  expect(heat.textContent).toContain("21:07");
  expect(heat.querySelector(".stub")?.textContent).toContain("8");
  const berserk = screen.getByText("Berserk").closest("li")!;
  expect(berserk.textContent).toContain("Read up to chapter 45");
  expect(berserk.querySelector(".stub")).toBeNull();
  expect(api.journalPage).toHaveBeenCalledWith(["movie", "series", "anime", "manga", "book"], null, 30);
});

test("Remove from journal asks first, then hides that day of that work", async () => {
  render(Journal, { day: null });
  await fireEvent.click(await screen.findByRole("button", { name: t.journal.removeFor("Heat") }));
  expect(api.hideJournalEntry).not.toHaveBeenCalled();
  await fireEvent.click(screen.getByRole("button", { name: t.journal.removeYes}));
  expect(api.hideJournalEntry).toHaveBeenCalledWith(1, "2026-12-05");
  await vi.waitFor(() => expect(screen.queryByText("Heat")).toBeNull());
  expect(screen.getByText("Berserk")).toBeTruthy();
});

test("a short page ends the asking, and a long one asks for the days before the oldest", async () => {
  render(Journal, { day: null });
  await screen.findByText("Heat");
  app.more?.();
  expect(api.journalPage).toHaveBeenCalledTimes(1); // 1 day came for 30 asked: nothing more to ask
  cleanup();
  vi.mocked(api.journalPage).mockReset();
  const full = Array.from({ length: 30 }, (_, i) => ({ day: `2026-11-${String(30 - i).padStart(2, "0")}`, entries: [entry(`W${i}`, { work_id: 10 + i })] }));
  vi.mocked(api.journalPage).mockResolvedValueOnce(full).mockResolvedValue([]);
  render(Journal, { day: null });
  await screen.findByText("W0");
  app.more?.();
  await vi.waitFor(() => expect(api.journalPage).toHaveBeenLastCalledWith(expect.anything(), "2026-10-31", 30));
});

test("an empty Journal says what goes there, with a way to start while the list is empty too; an empty day is one line", async () => {
  vi.mocked(api.journalPage).mockResolvedValue([]);
  render(Journal, { day: null });
  expect(await screen.findByText(t.journal.empty)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.library.addFirst }));
  expect(app.route).toEqual({ screen: "discover", type: "all" });
  cleanup();
  render(Journal, { day: "2026-12-05" });
  expect(await screen.findByText(t.journal.emptyDay)).toBeTruthy();
  expect(screen.queryByRole("button", { name: t.library.addFirst })).toBeNull();
});

test("an answer that arrives after the types changed is ignored", async () => {
  let late!: (d: JournalDay[]) => void;
  vi.mocked(api.journalPage).mockReset();
  vi.mocked(api.journalPage).mockImplementationOnce(() => new Promise((end) => (late = end))).mockResolvedValue([{ day: "2026-12-01", entries: [entry("Fresh", { work_id: 7 })] }]);
  render(Journal, { day: null });
  app.settings = { ...app.settings, menu_types: app.settings.menu_types.map((x) => (x.key === "movie" ? { ...x, shown: false } : x)) };
  // Reads go in order: the new one is sent when the old one is answered, and that answer is dropped.
  await vi.waitFor(() => expect(late).toBeTypeOf("function"));
  late(structuredClone(DAYS));
  expect(await screen.findByText("Fresh")).toBeTruthy();
  expect(screen.queryByText("Heat")).toBeNull();
});

test("after a refusal nothing more is asked", async () => {
  const full = Array.from({ length: 30 }, (_, i) => ({ day: `2026-11-${String(30 - i).padStart(2, "0")}`, entries: [entry(`W${i}`, { work_id: 10 + i })] }));
  vi.mocked(api.journalPage).mockReset();
  vi.mocked(api.journalPage).mockResolvedValueOnce(full).mockRejectedValue("No.");
  render(Journal, { day: null });
  await screen.findByText("W0");
  app.more?.();
  await vi.waitFor(() => expect(api.journalPage).toHaveBeenCalledTimes(2));
  await new Promise((r) => setTimeout(r));
  app.more?.();
  expect(api.journalPage).toHaveBeenCalledTimes(2);
});
