import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { formatDay } from "../lib/dates";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Stats } from "../lib/types";
import Statistics from "./Statistics.svelte";

vi.mock("../lib/api");

const NOTHING: Stats = {
  years: [],
  finished_by_type: [],
  numbers: { finished: 0, finished_before: null, average: null, average_before: null, active_days: 0, streak: 0, best_streak: 0, busiest_weekday: null },
  highlights: { first: null, last: null, highest: null, lowest: null, year_ago: null, most_times: null },
  days: [],
  months: [],
  by_year: false,
  when: Array.from({ length: 7 }, () => Array(24).fill(0)),
  scores: Array(101).fill(0),
  groups: { topics: [], creators: [], types: [], decades: [] },
  pile: { planned: 0, in_progress: 0, finished: 0, dropped: 0, months_to_clear: null, drop_rate: null },
};
const scores = Array(101).fill(0);
scores[92] = 2;
scores[50] = 1;
const STATS: Stats = {
  ...NOTHING,
  years: [2026, 2025],
  finished_by_type: [["movie", 12], ["anime", 5], ["book", 3]],
  numbers: { ...NOTHING.numbers, finished: 20, average: 78, active_days: 2, streak: 1, best_streak: 2, busiest_weekday: 5 },
  days: [["2026-12-04", 1], ["2026-12-05", 3]],
  months: [{ start: "2026-12-01", works: [[1, "Heat", 92]], last_year: 0 }],
  scores,
  pile: { planned: 4, in_progress: 1, finished: 20, dropped: 2, months_to_clear: 2.4, drop_rate: 0.09 },
};

beforeEach(async () => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY); // the Journal is hidden in the menu
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([card("Heat", { score: 92 })]);
  vi.mocked(api.getStats).mockResolvedValue(structuredClone(STATS));
  await start();
});

test("it asks for the types that are on, this year, and opens with a sentence", async () => {
  render(Statistics);
  const year = new Date().getFullYear();
  expect(await screen.findByText(`You finished 12 movies, 5 anime and 3 books in ${year}.`)).toBeTruthy();
  expect(api.getStats).toHaveBeenCalledWith(["movie", "series", "anime", "manga", "book"], "this_year");
  expect(screen.getByRole("heading", { name: t.stats.days.title })).toBeTruthy();
  expect(screen.getByRole("heading", { name: t.stats.pile.title })).toBeTruthy();
});

test("more than three types end with a count of the rest", () => {
  expect(t.stats.opening([["movie", 5], ["anime", 4], ["book", 3], ["game", 2], ["manga", 1]], "so far", t.types)).toBe("You finished 5 movies, 4 anime, 3 books and 3 more so far.");
});

test("a period with nothing says so, and shows no chart", async () => {
  vi.mocked(api.getStats).mockResolvedValue(structuredClone(NOTHING));
  render(Statistics);
  expect(await screen.findByText(t.stats.nothing)).toBeTruthy();
  expect(screen.queryByRole("heading", { name: t.stats.days.title })).toBeNull();
});

test("choosing another period or type asks again", async () => {
  render(Statistics);
  await screen.findByRole("heading", { name: t.stats.days.title });
  await fireEvent.change(screen.getByLabelText(t.stats.period), { target: { value: "y:2025" } });
  await vi.waitFor(() => expect(api.getStats).toHaveBeenLastCalledWith(expect.anything(), { year: 2025 }));
  await fireEvent.change(screen.getByLabelText(t.stats.type), { target: { value: "book" } });
  await vi.waitFor(() => expect(api.getStats).toHaveBeenLastCalledWith(["book"], { year: 2025 }));
});

test("a focused day square says the date and the number", async () => {
  render(Statistics);
  const text = t.stats.days.tip(formatDay("2026-12-05", app.settings), 3);
  const square = await screen.findByRole("button", { name: text });
  await fireEvent.focus(square);
  expect(screen.getByText(text)).toBeTruthy();
  await fireEvent.blur(square);
  expect(screen.queryByText(text)).toBeNull();
});

test("a day opens in the Journal even when the Journal is hidden in the menu", async () => {
  render(Statistics);
  expect(app.settings.menu_top.find((x) => x.key === "journal")?.shown).toBe(false);
  await fireEvent.click(await screen.findByRole("button", { name: t.stats.days.tip(formatDay("2026-12-04", app.settings), 1) }));
  expect(app.route).toEqual({ screen: "journal", day: "2026-12-04" });
});

test("a tier opens the library with only that tier", async () => {
  render(Statistics);
  await fireEvent.click(await screen.findByRole("button", { name: t.stats.tiers.tip("Awesome", 2) }));
  expect(app.route.screen).toBe("library");
  expect(app.filters.tier).toBe("awesome");
  expect(app.filters.type).toBe("all");
});

test("a chart names its marks in words for a screen reader", async () => {
  render(Statistics);
  await screen.findByRole("heading", { name: t.stats.tiers.title });
  expect(screen.getByText(t.stats.tiers.summary(3, "Awesome"))).toBeTruthy();
  expect(screen.getByText(t.stats.months.summary("Dec 26", 1))).toBeTruthy();
  cleanup();
});
