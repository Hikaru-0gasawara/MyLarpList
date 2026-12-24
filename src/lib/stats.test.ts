import { expect, test } from "vitest";
import { featuredOf, leadersOf, storyOf, trendOf, type Entry } from "./stats";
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
