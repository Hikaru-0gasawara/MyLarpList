import { expect, test } from "vitest";
import { featuredOf, leadersOf, scoreBy, scoreSteps, storyOf, streakDays, timeBy, trendOf, type Entry } from "./stats";
import { card } from "./test-works";
import type { Talent, WorkCard } from "./types";

const film = (id: number, over: Partial<WorkCard> = {}) => card(`F${id}`, { id, score: null, topics: [], ...over });
const entry = (work: WorkCard, over: Partial<Entry> = {}): Entry => ({ id: work.id, times: 1, days: 1, minutes: null, estimated: 0, done: 0, work, ...over });

test("a month is told by what stood out in it", () => {
  const works = [film(1, { score: 90, topics: ["Horror"] }), film(2, { topics: ["Horror"] }), film(3, { topics: ["Horror"] }), film(4), film(5, { media_type: "book" }), film(6, { score: 40 })];
  const month = (start: string, ...ids: number[]) => ({ start, works: ids.map((id): [number, string, number | null] => [id, `F${id}`, null]), last_year: 0 });
  const told = (...months: ReturnType<typeof month>[]) => storyOf(months, works).map((c) => [c.start.slice(0, 7), c.kind, c.name, c.n]);
  expect(told(month("2026-01-01", 5), month("2026-02-01"), month("2026-03-01", 1, 2, 3), month("2026-04-01", 5, 6), month("2026-05-01", 1, 2, 3, 4))).toEqual([
    ["2026-05", "busiest", "", 4],
    ["2026-04", "back", "book", 2], // January was three months before
    ["2026-03", "topic", "Horror", 3],
    ["2026-01", "title", "F5", 1],
  ]);
  expect(told(month("2026-01-01", 6), month("2026-02-01", 5))).toEqual([["2026-02", "title", "F5", 1], ["2026-01", "title", "F6", 1]]); // nobody is the busiest
});

test("who leads by score has two scores before someone with one", () => {
  const list = [entry(film(1, { score: 100 })), entry(film(2, { score: 80 })), entry(film(3, { score: 70 }))];
  const person = (name: string, ...works: number[]): Talent => ({ job: "director", name, source: null, photo: null, works });
  const people = [person("Avery", 2, 3), person("Casey", 1), person("Nobody", 9)];
  expect(leadersOf(people, list, "director", "score").map((p) => p.name)).toEqual(["Avery", "Casey"]);
  expect(leadersOf(people, list, "writer", "works")).toEqual([]);
  expect(featuredOf(people, list)!.name).toBe("Avery");
  expect(featuredOf([people[1], { ...person("Robin", 1), job: "cast" }], list)!.name).toBe("Casey"); // nobody repeats: who made the best scored
  expect(featuredOf([], list)).toBeNull();
});

test("the trend by month tells the months between with nothing, across a year", () => {
  const when = Array.from({ length: 7 }, () => Array(24).fill(0));
  const days: [string, number][] = [["2025-11-30", 2], ["2026-01-01", 1], ["2026-01-31", 4]];
  expect(trendOf({ days, when }, "months")).toEqual([["2025-11", 2], ["2025-12", 0], ["2026-01", 5]]);
  expect(trendOf({ days, when }, "weekdays").filter(([, n]) => n)).toEqual([["0", 2], ["4", 1], ["6", 4]]);
});

test("the time of a group has the works that took it, the longest first, and the average of one leaves out what has too few scores", () => {
  const works = [film(1, { score: 90, topics: ["Horror", "Grief"], creator: "Avery" }), film(2, { score: 60, topics: ["Horror"], creator: "Avery" }), film(3, { score: 75, topics: ["Horror"], creator: "Casey" }), film(4, { media_type: "book", score: 80, year: 1995 })];
  const list = [entry(works[0], { minutes: 10 }), entry(works[1], { minutes: 30, estimated: 5 }), entry(works[3])];
  expect(timeBy(list, "topics").map((r) => [r.name, r.minutes, r.estimated, r.works.map((w) => w.id)])).toEqual([["Horror", 40, 5, [2, 1]], ["Grief", 10, 0, [1]]]);
  expect(scoreBy(works, "topics").map((r) => [r.name, r.mean, r.works.map((w) => w.id)])).toEqual([["Horror", 75, [1, 3, 2]]]);
  expect(scoreBy(works, "makers").map((r) => r.name)).toEqual(["Avery"]);
  expect(scoreBy(works, "types").map((r) => r.name)).toEqual(["book", "movie"]);
  expect(scoreBy(works, "decades").map((r) => r.name)).toEqual(["1990"]);
});

test("each score is in one column, whatever the format", () => {
  const scores = Array.from({ length: 101 }, () => 1);
  for (const f of ["ten", "hundred", "percent", "letters", "stars"] as const) expect(scoreSteps(scores, f).reduce((sum, c) => sum + c.n, 0), f).toBe(101);
  expect(scoreSteps(scores, "ten").slice(-2)).toEqual([{ from: 90, label: "9", name: "9.0–9.9", n: 10 }, { from: 100, label: "10", name: "10", n: 1 }]);
  expect(scoreSteps(scores, "letters").at(-2)).toEqual({ from: 97, label: "A+", name: "A+", n: 3 });
  expect(scoreSteps(scores, "stars").filter((c) => c.label).map((c) => c.label)).toEqual(["0★", "1★", "2★", "3★", "4★", "5★"]);
});

test("a streak counts its first and its last day, also across a change of the clocks", () => {
  expect([streakDays(null), streakDays(["2026-12-05", "2026-12-05"]), streakDays(["2026-03-28", "2026-03-30"])]).toEqual([0, 1, 3]);
});
