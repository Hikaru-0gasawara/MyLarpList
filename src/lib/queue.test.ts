import { expect, test } from "vitest";
import { backOf, isOver, makeQueue, nextOf, renewsOn, SIZE } from "./queue";
import type { Candidate } from "./types";

const one = (code: string): Candidate => ({ source: "tmdb", code, media_type: "movie", title: code, year: null, creator: "", thumb: null, adult: false, anime_like: false, topics: [], on: null, because: [] });
const all = (n: number) => Array.from({ length: n }, (_, i) => one(`${i}`));
const codes = (items: Candidate[]) => items.map((f) => f.code);

test("a queue has the best suggestions, and what was passed over lately comes back only when there is too little else", () => {
  const first = makeQueue(all(20), null, "2026-12-23");
  expect([first.items.length, first.at, codes(first.items)[0]]).toEqual([SIZE, 0, "0"]);
  const skipped = { "tmdb/0": "2026-12-22", "tmdb/1": "2026-12-20", "tmdb/2": "2026-11-20" };
  const next = makeQueue(all(20), { ...first, skipped }, "2026-12-23");
  expect(codes(next.items)).toEqual(["2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13"]); // the third one rested enough
  expect(next.skipped).toEqual({ "tmdb/0": "2026-12-22", "tmdb/1": "2026-12-20" });
  expect(codes(makeQueue(all(4), { ...first, skipped }, "2026-12-23").items)).toEqual(["2", "3", "1", "0"]); // the oldest first
});

test("one that is not finished lasts a week, and one that is, a day", () => {
  const q = makeQueue(all(3), null, "2026-12-28");
  expect([isOver(q), renewsOn(q)]).toEqual([false, "2027-01-04"]);
  expect([isOver({ ...q, at: 3 }), renewsOn({ ...q, at: 3 })]).toEqual([true, "2026-12-29"]);
});

test("a place that cannot be shown is passed by, both ways", () => {
  const q = makeQueue(all(4), null, "2026-12-23");
  const shows = (f: Candidate) => f.code !== "1" && f.code !== "3";
  expect([nextOf(q, 0, shows), nextOf(q, 1, shows), nextOf(q, 3, shows)]).toEqual([0, 2, 4]);
  expect([backOf(q, 4, shows), backOf(q, 2, shows), backOf(q, 0, shows)]).toEqual([2, 0, null]);
});
