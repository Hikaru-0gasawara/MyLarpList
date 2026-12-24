import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { formatDay } from "../lib/dates";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { modals } from "../lib/test-dialog";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Stats } from "../lib/types";
import Statistics from "./Statistics.svelte";
import { tip } from "./stats/tip.svelte";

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
  timeline: [],
  groups: { topics: [], creators: [], types: [], decades: [] },
  pile: { planned: 0, in_progress: 0, finished: 0, dropped: 0, months_to_clear: null, drop_rate: null },
  seen: [],
  people: [],
  seasons: [],
  links: [],
};
const scores = Array(101).fill(0);
scores[92] = 2;
scores[50] = 1;
const STATS: Stats = {
  ...NOTHING,
  years: [2026, 2025],
  finished_by_type: [["movie", 12], ["anime", 5], ["book", 3]],
  numbers: { ...NOTHING.numbers, finished: 20, finished_before: 17, average: 78, average_before: 70, active_days: 2, streak: 1, best_streak: 2, busiest_weekday: 5 },
  days: [["2026-12-04", 1], ["2026-12-05", 3]],
  months: [{ start: "2026-12-01", works: [[1, "Heat", 92]], last_year: 0 }],
  when: NOTHING.when.map((row, day) => row.map((n, hour) => (day === 5 && hour === 21 ? 2 : n))),
  scores,
  timeline: [{ id: 1, title: "Heat", score: 92, on: "2026-11-02" }, { id: 2, title: "Cats", score: 50, on: "2026-12-04" }],
  groups: { ...NOTHING.groups, topics: [{ name: "Horror", scores: [90, 92, 95] }, { name: "Grief", scores: [70, 80, 85] }] },
  pile: { planned: 4, in_progress: 1, finished: 20, dropped: 2, months_to_clear: 2.4, drop_rate: 0.09 },
};

// The fixture days are in December 2026: the squares are drawn only inside "this year" on the clock.
beforeEach(async () => {
  modals();
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 5, 12, 0));
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY); // the Journal is hidden in the menu
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([card("Heat", { score: 92 })]);
  vi.mocked(api.getStats).mockResolvedValue(structuredClone(STATS));
  await start();
});
afterEach(() => vi.useRealTimers());

const funnel = () => screen.getByRole("button", { name: new RegExp(`^${t.filter.title}`) });
const filters = () => within(screen.getByRole("dialog", { name: t.filter.title }));
/** Checks these in the window of filters. */
async function check(...names: string[]) {
  funnel().focus(); // as a real click does
  await fireEvent.click(funnel());
  for (const name of names) await fireEvent.click(filters().getByLabelText(name));
}
const showIt = () => fireEvent.click(filters().getByRole("button", { name: t.filter.apply }));

test("it asks for the types that are on, this year, and without any hours opens with what was finished", async () => {
  render(Statistics);
  const opening = await screen.findByText((_, e) => e?.classList.contains("big") === true);
  expect(opening.textContent).toBe("You finished 12 movies, 5 anime and 3 books.");
  expect(opening.nextElementSibling?.textContent?.trim()).toBe(t.stats.periods.this_year);
  expect(api.getStats).toHaveBeenCalledWith(["movie", "series", "anime", "manga", "book"], "this_year");
  expect(screen.getByRole("heading", { name: t.stats.days.title })).toBeTruthy();
  expect(screen.getByRole("heading", { name: t.stats.pile.title })).toBeTruthy();
});

test("more than three types end with a count of the rest", () => {
  expect(t.stats.finished([["movie", 5], ["anime", 4], ["book", 3], ["game", 2], ["manga", 1]], t.types)).toBe("You finished 5 movies, 4 anime, 3 books and 3 more.");
  expect(t.stats.finished([["music", 2]], t.types)).toBe("You finished 2 albums.");
  expect(t.stats.finished([["music", 2]], t.types, t.stats.whenLast12)).toBe("You finished 2 albums in the last 12 months.");
});

test("a time range with nothing says so, and shows no chart", async () => {
  vi.mocked(api.getStats).mockResolvedValue(structuredClone(NOTHING));
  render(Statistics);
  expect(await screen.findByText("Nothing finished or scored in 2026.")).toBeTruthy();
  expect(screen.queryByRole("heading", { name: t.stats.days.title })).toBeNull();
});

test("one button opens the time range and the type, and both are asked together only when they are used", async () => {
  render(Statistics);
  await screen.findByRole("heading", { name: t.stats.days.title });
  expect(funnel().getAttribute("aria-label")).toBe(t.filter.title);
  vi.mocked(api.getStats).mockResolvedValue({ ...structuredClone(STATS), years: [2026], finished_by_type: [["book", 3]] });
  await check("2025", "Books");
  expect(api.getStats).toHaveBeenCalledTimes(1);
  await fireEvent.click(filters().getByRole("button", { name: t.form.cancel }));
  expect(api.getStats).toHaveBeenCalledTimes(1);
  await check();
  expect(filters().getByLabelText<HTMLInputElement>(t.stats.periods.this_year).checked, "Cancel leaves it as it was").toBe(true);
  for (const name of ["2025", "Books"]) await fireEvent.click(filters().getByLabelText(name));
  await showIt();
  await vi.waitFor(() => expect(api.getStats).toHaveBeenLastCalledWith(["book"], { year: 2025 }));
  expect(api.getStats).toHaveBeenCalledTimes(2);
  expect(funnel().getAttribute("aria-label")).toBe(t.filter.on(2));
  expect(document.activeElement).toBe(funnel());
  await vi.waitFor(() => expect(document.querySelector(".big")?.textContent).toBe("You finished 3 books."));
  expect(screen.getByText("2025"), "the line under it says the time range").toBeTruthy();
  // Books have nothing in 2025, but other types do: the year is still there. Clear goes back to the first choices.
  await fireEvent.click(funnel());
  expect(filters().getByLabelText<HTMLInputElement>("2025").checked).toBe(true);
  await fireEvent.click(filters().getByRole("button", { name: t.filter.clear }));
  await showIt();
  await vi.waitFor(() => expect(api.getStats).toHaveBeenLastCalledWith(["movie", "series", "anime", "manga", "book"], "this_year"));
  expect(funnel().getAttribute("aria-label")).toBe(t.filter.title);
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

test("Scores over time has a dot for each scored work, which opens it, and a line through the averages", async () => {
  render(Statistics);
  const group = await screen.findByRole("group", { name: t.stats.timeline.title });
  const dots = [...group.querySelectorAll<HTMLElement>("[data-i]")];
  expect(dots.map((d) => d.style.left)).toEqual(["0%", "100%"]);
  expect(dots[0].getAttribute("aria-label")).toBe(t.stats.timeline.tip("Heat", "9.2, Awesome", formatDay("2026-11-02", app.settings)));
  expect(group.querySelectorAll("polyline")).toHaveLength(1);
  await fireEvent.click(dots[1]);
  expect(app.route).toEqual({ screen: "work", id: 2 });
});

test("four numbers in cards of one shape, the days under them, and the pile has its own two", async () => {
  const { unmount } = render(Statistics);
  const cards = (await screen.findByRole("region", { name: t.stats.numbers.title })).querySelectorAll(".panel");
  expect([...cards].map((c) => c.querySelector("dt")!.textContent)).toEqual([t.stats.numbers.finished, t.stats.numbers.average, t.stats.numbers.activeDays, t.stats.numbers.streak]);
  const heads = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(heads.slice(0, 2)).toEqual([t.stats.numbers.title, t.stats.days.title]);
  expect(screen.getByText(t.stats.numbers.clear)).toBeTruthy();
  unmount();
  vi.mocked(api.getStats).mockResolvedValue({ ...structuredClone(NOTHING), pile: STATS.pile });
  render(Statistics);
  await screen.findByText("Nothing finished or scored in 2026.");
  expect(screen.queryByRole("region", { name: t.stats.numbers.title })).toBeNull();
  for (const name of [t.stats.numbers.clear, t.stats.numbers.drop]) expect(within(screen.getByRole("region", { name: t.stats.pile.title })).getByText(name, { selector: "dt" })).toBeTruthy();
});

test("the numbers say how much they changed from the year before", async () => {
  render(Statistics);
  await screen.findByRole("heading", { name: t.stats.numbers.title });
  expect(screen.getByText("+3 from 2025")).toBeTruthy();
  expect(screen.getByText("+0.8 from 2025")).toBeTruthy();
});

test("a failed load says so instead of staying on Reading", async () => {
  vi.mocked(api.getStats).mockRejectedValue(new Error("The list could not be read."));
  render(Statistics);
  expect(await screen.findByText(t.stats.failed)).toBeTruthy();
  expect(screen.queryByText(t.stats.loading)).toBeNull();
});

test("the Every day summary says what it counts, for the days shown", async () => {
  render(Statistics);
  expect(await screen.findByText(t.stats.days.summary(2, 339))).toBeTruthy(); // 1 Jan to 5 Dec
});

test("the Every day chart is one tab stop, and the arrows move between its days", async () => {
  render(Statistics);
  const group = await screen.findByRole("group", { name: t.stats.days.title });
  expect(group.querySelectorAll("[tabindex='0']")).toHaveLength(1);
  const name = (day: string, n: number) => (n ? t.stats.days.tip(formatDay(day, app.settings), n) : t.stats.days.none(formatDay(day, app.settings)));
  const first = group.querySelector("[tabindex='0']") as HTMLElement;
  expect(first.getAttribute("aria-label")).toBe(name("2026-01-01", 0));
  first.focus();
  await fireEvent.keyDown(first, { key: "End" });
  const last = document.activeElement as HTMLElement;
  expect(last.getAttribute("aria-label")).toBe(name("2026-12-05", 3));
  expect(screen.getAllByText(name("2026-12-05", 3)).length).toBeGreaterThan(0);
  await fireEvent.keyDown(last, { key: "ArrowUp" }); // the day before, in the same week column
  expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toBe(name("2026-12-04", 1));
  await fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowLeft" }); // a week before
  expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toBe(name("2026-11-27", 0));
  expect(group.querySelectorAll("[tabindex='0']")).toHaveLength(1);
  await fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Home" });
  expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toBe(name("2026-01-01", 0));
  await fireEvent.keyDown(document.activeElement as HTMLElement, { key: "End" });
  await fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowUp" });
  await fireEvent.click(document.activeElement as HTMLElement);
  expect(app.route).toEqual({ screen: "journal", day: "2026-12-04" });
});

test("every other chart is one tab stop too, and its empty marks can be reached", async () => {
  render(Statistics);
  for (const title of [t.stats.timeline.title, t.stats.when.title, t.stats.months.title, t.stats.scores.title]) {
    const group = await screen.findByRole("group", { name: title });
    expect(group.querySelectorAll("[tabindex='0']")).toHaveLength(1);
  }
  const when = screen.getByRole("group", { name: t.stats.when.title });
  const first = when.querySelector("[tabindex='0']") as HTMLElement;
  first.focus();
  await fireEvent.keyDown(first, { key: "ArrowRight" });
  expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toBe(t.stats.when.tip("Sunday", 1, 0));
});

test("the tooltip is gone when the page is", async () => {
  const view = render(Statistics);
  const square = await screen.findByRole("button", { name: t.stats.days.tip(formatDay("2026-12-05", app.settings), 3) });
  await fireEvent.focus(square);
  expect(tip.text).not.toBe("");
  view.unmount();
  expect(tip.text).toBe("");
});

test("in Months, Up from a column reaches its works by name and score, and Enter opens one", async () => {
  render(Statistics);
  const group = await screen.findByRole("group", { name: t.stats.months.title });
  const column = group.querySelector("[tabindex='0']") as HTMLElement;
  column.focus();
  await fireEvent.keyDown(column, { key: "ArrowDown" }); // the works sit above the name: Down goes nowhere
  expect(document.activeElement).toBe(column);
  await fireEvent.keyDown(column, { key: "ArrowUp" });
  const block = document.activeElement as HTMLElement;
  expect(block.getAttribute("aria-label")).toBe("Heat, 9.2, Awesome");
  expect(block.getAttribute("aria-hidden")).toBeNull();
  expect(group.querySelectorAll("[tabindex='0']")).toHaveLength(1);
  await fireEvent.keyDown(block, { key: "ArrowDown" }); // the lowest work returns to its column
  expect(document.activeElement).toBe(column);
  await fireEvent.keyDown(column, { key: "ArrowUp" });
  await fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowRight" }); // no next column here: stays
  await fireEvent.click(document.activeElement as HTMLElement); // what Enter does on a button
  expect(app.route).toEqual({ screen: "work", id: 1 });
});

/** Five works of two months, by two people. */
function full() {
  const horror = { topics: ["Horror"], creator: "Avery Sample" };
  app.works = [
    card("Hereditary", { id: 1, score: 95, year: 2018, ...horror }),
    card("It", { id: 2, score: 70, year: 2017, ...horror }),
    card("Smile", { id: 3, score: 60, year: 2022, ...horror, creator: "Casey Mock" }),
    card("Dracula", { id: 4, media_type: "book", score: 90, year: 1897, topics: ["Vampires"], creator: "Bram Stoker" }),
    card("Emma", { id: 5, media_type: "book", score: null, year: 1815, topics: [], creator: "Jane Austen" }),
  ];
  const seen = (id: number, days: number, minutes: number | null, estimated = 0, done = 0) => ({ id, times: 1, days, minutes, estimated, done });
  vi.mocked(api.getStats).mockResolvedValue({
    ...structuredClone(STATS),
    finished_by_type: [["movie", 3], ["book", 2]],
    months: [
      { start: "2026-11-01", works: [[4, "Dracula", 90], [5, "Emma", null]], last_year: 0 },
      { start: "2026-12-01", works: [[1, "Hereditary", 95], [2, "It", 70], [3, "Smile", 60]], last_year: 0 },
    ],
    seen: [seen(4, 9, null), seen(1, 1, 127), seen(2, 1, 135), seen(3, 1, 115), seen(5, 1, null)],
    people: [
      { job: "director", name: "Avery Sample", source: null, photo: null, works: [1, 2] },
      { job: "director", name: "Casey Mock", source: null, photo: null, works: [3] },
      { job: "writer", name: "Bram Stoker", source: null, photo: null, works: [4] },
    ],
  });
}
const region = (name: string) => screen.findByRole("region", { name });
const lines = (box: HTMLElement) => [...box.querySelectorAll("ol > li > button")].map((b) => b.querySelector("b")!.textContent);

test("the top content is by score, time or days, and a line opens its work", async () => {
  full();
  render(Statistics);
  // The time first, and what was finished after it. A work without a length is not one of those the time was spent with.
  const opening = await screen.findByText((_, e) => e?.classList.contains("big") === true);
  expect(opening.textContent).toBe("You spent 6 hours with 3 different titles.");
  expect([...opening.querySelectorAll("em")].map((e) => e.textContent)).toEqual(["6", "3"]);
  expect(opening.nextElementSibling?.textContent).toMatch(/^\s*You finished .* in 2026\.$/);
  await check("Movies");
  await showIt();
  expect(screen.getByText((_, e) => e?.classList.contains("big") === true).textContent).toBe("You spent 6 hours with 3 different movies.");
  expect(t.stats.spent(4000, 357, "all", t.types)).toBe("You spent 4,000 hours with 357 different titles");
  expect(t.stats.spent(1, 1, "music", t.types)).toBe("You spent 1 hour with 1 album");
  const box = await region(t.stats.content.title);
  expect(lines(box)).toEqual(["Hereditary", "Dracula", "It", "Smile"]);
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.content.by.time }));
  expect(lines(box)).toEqual(["It", "Hereditary", "Smile"]);
  expect(within(box).getByText("2h 15m")).toBeTruthy();
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.content.by.days }));
  expect(lines(box)[0]).toBe("Dracula");
  await fireEvent.click(box.querySelector("ol button")!);
  expect(app.route).toEqual({ screen: "work", id: 4 });
});

test("an interest opens to show the works it has, the best scored first", async () => {
  full();
  render(Statistics);
  const box = await region(t.stats.interests.title);
  expect(lines(box)).toEqual(["Horror", "Vampires"]);
  const line = box.querySelector("ol button")!;
  expect([line.getAttribute("aria-expanded"), line.textContent?.includes("60%")]).toEqual(["false", true]);
  await fireEvent.click(line);
  expect([...box.querySelectorAll("ol ul button")].map((b) => b.getAttribute("aria-label"))).toEqual(["Hereditary: 9.5, Awesome", "It: 7.0, Fine", "Smile: 6.0, Meh"].map((x) => expect.stringContaining(x.split(",")[0])));
});

test("the story tells the newest month, and another one when it is chosen", async () => {
  full();
  render(Statistics);
  const box = await region(t.stats.story.title);
  expect(within(box).getByRole("heading", { level: 3 }).textContent).toBe("Your busiest month");
  expect(box.textContent).toContain("You finished 3 movies. The one you liked most was Hereditary, with 9.5");
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.story.pick("Nov 2026", "Dracula", 2) }));
  expect(within(box).getByRole("heading", { level: 3 }).textContent).toBe("Dracula");
  // One tab stop, wherever the arrows went.
  const months = box.querySelectorAll<HTMLElement>("[data-i]");
  months[0].focus();
  await fireEvent.keyDown(months[0], { key: "ArrowRight" });
  expect([...months].map((m) => m.tabIndex)).toEqual([-1, 0]);
});

test("a role with no score at all says so and stays on screen", async () => {
  full();
  app.works = app.works.map((w) => (w.id === 4 ? { ...w, score: null } : w));
  render(Statistics);
  const box = await region(t.stats.people.title);
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.people.jobs.writer }));
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.people.by.score }));
  expect(within(box).getByText(t.stats.people.none)).toBeTruthy();
  expect(within(box).getByRole("heading", { level: 3, name: "Bram Stoker" })).toBeTruthy();
});

test("works finished long ago keep their chart, and with no score, time or day there is no top content", async () => {
  full();
  const old = await api.getStats([], { kind: "all" } as never);
  vi.mocked(api.getStats).mockResolvedValue({ ...old, days: [], when: old.when.map((d) => d.map(() => 0)), seen: old.seen.map((s) => ({ ...s, days: 0, minutes: null })) });
  app.works = app.works.map((w) => ({ ...w, score: null }));
  render(Statistics);
  expect(await region(t.stats.activity)).toBeTruthy();
  expect(screen.getByText(t.stats.months.title)).toBeTruthy();
  expect(screen.queryByText(t.stats.content.title)).toBeNull();
});

test("the leaders of a role, and the one chosen with their works", async () => {
  full();
  render(Statistics);
  const box = await region(t.stats.people.title);
  expect(within(box).getByRole("heading", { level: 3, name: "Avery Sample" })).toBeTruthy();
  expect([...screen.getByRole("list", { name: t.stats.people.works("Avery Sample") }).querySelectorAll("[data-work]")].map((e) => e.getAttribute("data-work"))).toEqual(["1", "2"]);
  await fireEvent.click(within(box).getByRole("button", { name: /Casey Mock/ }));
  expect(within(box).getByRole("heading", { level: 3, name: "Casey Mock" })).toBeTruthy();
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.people.jobs.writer }));
  expect(within(box).getByRole("heading", { level: 3, name: "Bram Stoker" })).toBeTruthy();
});

test("the highlights have the top topic, which opens the library with it", async () => {
  full();
  render(Statistics);
  const box = await region(t.stats.highlights.title);
  expect([...box.querySelectorAll(".pill")].map((e) => e.textContent)).toEqual([t.stats.highlights.topic, "Top director", t.stats.highlights.type]);
  await fireEvent.click(within(box).getByRole("button", { name: /Horror/ }));
  expect([app.route.screen, app.filters.topics]).toEqual(["library", ["Horror"]]);
});

test("the overview stacks the types of each month and names them with their counts", async () => {
  full();
  render(Statistics);
  const box = await region(t.stats.overview.title);
  expect(within(box).getByRole("img", { name: "Dec 2026: 3 movies" })).toBeTruthy();
  expect([...box.querySelectorAll("li")].map((e) => e.textContent?.trim())).toEqual(["Movies 3", "Books 2"]);
});

test("the time spent keeps what is known apart from what is an estimate, by type and by topic", async () => {
  full();
  const old = await api.getStats([], "this_year");
  // Dracula has 320 pages: 352 minutes by the usual reading speed.
  vi.mocked(api.getStats).mockResolvedValue({ ...old, seen: old.seen.map((s) => (s.id === 4 ? { ...s, estimated: 352, done: 320 } : s)) });
  render(Statistics);
  const box = await region(t.stats.time.title);
  const text = () => box.textContent!.replace(/\s+/g, " ");
  expect(text()).toContain("about 11–13h"); // 377 minutes known, and 80% to 120% of 352
  expect(text()).toContain("6h 17m known");
  expect(text()).toContain("about 5–7h estimated");
  expect(within(box).getByRole("img", { name: "Books: about 5–7h" }).querySelectorAll("i.guess")).toHaveLength(1);
  expect(within(box).getByRole("img", { name: "Movies: 6h 17m" }).querySelectorAll("i.guess")).toHaveLength(0);
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.time.by.topics }));
  expect(within(box).getByRole("img", { name: "Horror: 6h 17m" })).toBeTruthy();
  expect(within(box).getByText(t.stats.time.topics)).toBeTruthy();
  expect((await region(t.stats.byType.title)).textContent).toContain("320 pages read.");
  // The sentence at the top still tells only the time that is known.
  expect(document.querySelector(".big")!.textContent).toBe("You spent 6 hours with 3 different titles.");
});

test("without any time there is no block of time", async () => {
  render(Statistics);
  await region(t.stats.pile.title);
  expect(screen.queryByRole("region", { name: t.stats.time.title })).toBeNull();
});

test("a score more than 5 points away from the public one is on a side of its own", async () => {
  full();
  const theirs: Record<number, number> = { 1: 70, 2: 75, 3: 80 };
  app.works = app.works.map((w) => ({ ...w, rated: theirs[w.id] ? [["imdb", theirs[w.id]]] : [] }));
  render(Statistics);
  const box = await region(t.stats.beside.title);
  for (const name of [t.stats.beside.more, t.stats.beside.same, t.stats.beside.less]) expect(within(box).getByRole("img", { name: t.stats.beside.tip(name, 1) })).toBeTruthy();
  await fireEvent.click(within(box).getByRole("button", { name: t.stats.beside.work("Hereditary", "9.5", "7.0") }));
  expect(app.route).toEqual({ screen: "work", id: 1 });
  expect(within(box).queryByRole("button", { name: /^It:/ }), "5 points away is about the same").toBeNull();
});

test("a series tells how each season was, and linked works stand side by side", async () => {
  full();
  app.works = [...app.works, card("Dracula, the movie", { id: 6, score: 60 }), card("The Office", { id: 7, media_type: "series" }), card("Lost", { id: 8, media_type: "series" })];
  const old = await api.getStats([], "this_year");
  vi.mocked(api.getStats).mockResolvedValue({ ...old, seasons: [{ id: 8, scores: [[0, 10], [1, 80], [2, 78], [3, 77]] }, { id: 7, scores: [[1, 60], [2, 85], [3, 90]] }], links: [[4, 6], [1, 2], [4, 5]] });
  render(Statistics);
  const seasons = await region(t.stats.seasons.title);
  expect([...seasons.querySelectorAll("li")].map((li) => li.textContent!.replace(/\s+/g, " ").trim())).toEqual([
    expect.stringMatching(/^The Office.*Went up$/), // changed the most
    expect.stringMatching(/^Lost.*Held on$/), // the specials do not count
  ]);
  expect(within(seasons).getByRole("img", { name: t.stats.seasons.season(0, "1.0") })).toBeTruthy();
  // Two movies, and a book with no score beside it, are no pair.
  const pairs = await region(t.stats.pairs.title);
  expect(pairs.querySelectorAll("li")).toHaveLength(1);
  expect(pairs.textContent).toContain(t.stats.pairs.won("book", "movie"));
  cleanup();
  // They are of the whole list: a time range with no score has them too.
  vi.mocked(api.getStats).mockResolvedValue({ ...(await api.getStats([], "this_year")), scores: Array(101).fill(0) });
  render(Statistics);
  expect(await region(t.stats.pairs.title)).toBeTruthy();
  expect(await region(t.stats.seasons.title)).toBeTruthy();
  expect(screen.queryByRole("heading", { name: t.stats.yourScores })).toBeNull();
});

test("a time range that cannot be read does not show the numbers of the one before", async () => {
  full();
  render(Statistics);
  await region(t.stats.content.title);
  vi.mocked(api.getStats).mockRejectedValue(new Error("The list could not be read."));
  await check("2025");
  await showIt();
  expect(await screen.findByText(t.stats.failed)).toBeTruthy();
  expect(screen.queryByRole("region", { name: t.stats.content.title })).toBeNull();
});
