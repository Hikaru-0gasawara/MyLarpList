import { expect, test } from "vitest";
import { columnsOf, gridMove, mean, partsOf, partUnit, seasonsOf } from "./parts";
import { DEFAULTS } from "./test-settings";
import { work } from "./test-works";
import type { Part } from "./types";

const part = (season: number, number: number, over: Partial<Part> = {}): Part => ({ unit: "episode", season, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", ...over });

test("manga and books go by volumes and acts, or by chapters when the settings say so", () => {
  expect([partUnit("manga", DEFAULTS), partUnit("book", DEFAULTS), partUnit("movie", DEFAULTS), partUnit("series", DEFAULTS)]).toEqual(["volume", "act", null, "episode"]);
  const chapters = { ...DEFAULTS, read_by: "chapters" as const };
  expect([partUnit("manga", chapters), partUnit("book", chapters), partUnit("comic", chapters)]).toEqual(["chapter", "chapter", "issue"]);
});

test("the total fills the list only when it counts the same pieces and no Source lists them", () => {
  const scored = part(1, 2, { score: 80 });
  expect(partsOf(work({ media_type: "anime", total: 3, parts: [scored] }), "episode").map((p) => [p.number, p.score])).toEqual([[1, null], [2, 80], [3, null]]);
  expect(partsOf(work({ media_type: "anime", total: 9, parts: [part(1, 1, { source: "tvmaze" })] }), "episode")).toHaveLength(1);
  expect(partsOf(work({ media_type: "series", total: 9 }), "episode")).toEqual([]); // across seasons, so it says nothing
  expect(partsOf(work({ media_type: "book", total: 300 }), "chapter")).toEqual([]); // those are pages
  expect(partsOf(work({ media_type: "manga", total: 40, parts: [scored] }), "volume")).toEqual([]); // and those, chapters
});

test("the specials go last, and one long season is cut in columns", () => {
  expect(seasonsOf([part(0, 1), part(1, 1), part(2, 1)]).map((s) => s.season)).toEqual([1, 2, 0]);
  const long = (n: number) => columnsOf(seasonsOf(Array.from({ length: n }, (_, i) => part(1, i + 1))));
  expect(long(24).map((c) => [c.first, c.parts.length])).toEqual([[1, 10], [11, 10], [21, 4]]);
  expect(long(1100)[1].first).toBe(51);
});

test("the arrows stay in the row across seasons, even with a piece missing", () => {
  const move = gridMove(seasonsOf([part(1, 1), part(1, 2), part(1, 3), part(2, 1), part(2, 3)]));
  expect([move("ArrowRight", 2), move("ArrowLeft", 4), move("ArrowDown", 2), move("ArrowDown", 0), move("ArrowRight", 4), move("End", 0)]).toEqual([4, 2, null, 1, null, 4]);
});

test("the average leaves out what has no score", () => {
  expect(mean([80, null, 90])).toBe(85);
  expect(mean([null])).toBeNull();
});
