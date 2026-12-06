import { fireEvent, render, screen } from "@testing-library/svelte";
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
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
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
