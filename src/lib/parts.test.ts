import { expect, test } from "vitest";
import { columnsOf, firstUnit, gridMove, mean, partsOf, partUnits, placesOf, seasonsOf } from "./parts";
import { DEFAULTS } from "./test-settings";
import { work } from "./test-works";
import type { Part, Work } from "./types";

const part = (season: number, number: number, over: Partial<Part> = {}): Part => ({ unit: "episode", season, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: false, ...over });

test("manga and books go by volumes and acts, or by chapters when the settings say so", () => {
  expect([partUnits("manga", DEFAULTS), partUnits("book", DEFAULTS), partUnits("movie", DEFAULTS), partUnits("series", DEFAULTS)]).toEqual([["volume", "chapter"], ["act", "chapter"], [], ["episode"]]);
  const chapters = { ...DEFAULTS, read_by: "chapters" as const };
  expect([partUnits("manga", chapters), partUnits("book", chapters), partUnits("comic", chapters)]).toEqual([["chapter", "volume"], ["chapter", "act"], ["issue"]]);
});

test("a manga opens with what the person scored, then with what there is a list of, then as the settings say", () => {
  const manga = (over: Partial<Work>) => firstUnit(work({ media_type: "manga", ...over }), DEFAULTS);
  expect(manga({ volumes: 14, total: 143, parts: [part(1, 3, { unit: "chapter", score: 90 })] })).toBe("chapter");
  expect(manga({ volumes: 14, total: 143, parts: [part(1, 3, { unit: "volume", owned: true })] })).toBe("volume");
  expect(manga({ total: 143 })).toBe("chapter");
  expect(manga({})).toBe("volume");
  expect(firstUnit(work({ media_type: "movie" }), DEFAULTS)).toBeUndefined();
});

test("a manga lists every volume and every chapter it says it has, also while it still comes out", () => {
  const manga = work({ media_type: "manga", volumes: 14, latest: "112.5", parts: [part(1, 15, { unit: "volume", owned: true })] });
  expect(partsOf(manga, "volume").map((p) => p.number)).toEqual(Array.from({ length: 15 }, (_, i) => i + 1)); // and one more that the person has
  expect(partsOf(manga, "chapter")).toHaveLength(112);
});

test("the total fills the list only when it counts the same pieces and no Source lists them", () => {
  const scored = part(1, 2, { score: 80 });
  expect(partsOf(work({ media_type: "anime", total: 3, parts: [scored] }), "episode").map((p) => [p.number, p.score])).toEqual([[1, null], [2, 80], [3, null]]);
  expect(partsOf(work({ media_type: "anime", total: 9, parts: [part(1, 1, { source: "tvmaze" })] }), "episode")).toHaveLength(1);
  expect(partsOf(work({ media_type: "series", total: 9 }), "episode")).toEqual([]); // across seasons, so it says nothing
  expect(partsOf(work({ media_type: "series", parts: [part(0, 1), part(1, 1)] }), "episode").map((p) => p.season)).toEqual([1, 0]); // the specials last
  expect(partsOf(work({ media_type: "book", total: 300 }), "chapter")).toEqual([]); // those are pages
  expect(partsOf(work({ media_type: "podcast", total: 4, parts: [part(0, 1), part(1, 1), part(2, 1)] }), "episode").map((p) => p.season)).toEqual([1, 2, 0]); // across seasons too
  expect(partsOf(work({ media_type: "podcast", total: 2, parts: [part(0, 1), part(1, 1)] }), "episode").map((p) => `${p.season}-${p.number}`)).toEqual(["1-1", "1-2", "0-1"]);
  expect(partsOf(work({ media_type: "manga", total: 40, parts: [scored] }), "volume")).toEqual([]); // and those, chapters
});

test("the place of a part goes on through the seasons without the specials, and is only there when the progress counts it", () => {
  const series = [part(0, 1), part(1, 1), part(1, 2), part(2, 1)];
  expect([...placesOf(work({ media_type: "series" }), series)]).toEqual([["1-1", 1], ["1-2", 2], ["2-1", 3]]);
  // One season: its own number, even with a piece missing before it.
  expect([...placesOf(work({ media_type: "anime" }), [part(1, 1), part(1, 3)])]).toEqual([["1-1", 1], ["1-3", 3]]);
  expect(placesOf(work({ media_type: "manga" }), [part(1, 1, { unit: "volume" })]).size).toBe(0);
  expect(placesOf(work({ media_type: "manga" }), []).size).toBe(0);
  // Typed by hand without the seasons before it: nobody knows how many came first. A Source may number its seasons by year.
  expect(placesOf(work({ media_type: "series" }), [part(3, 1), part(3, 2)]).size).toBe(0);
  expect(placesOf(work({ media_type: "series" }), [part(2024, 1, { source: "tvmaze" })]).get("2024-1")).toBe(1);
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
