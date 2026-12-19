import { expect, test } from "vitest";
import { DEFAULTS } from "./test-settings";
import { glows, inkOn, tierOf, tierRange } from "./tier";
import type { Settings } from "./types";

const keys = (vs: number[], s: Settings = DEFAULTS) => vs.map((v) => tierOf(v, s)!.key);
const moved = (key: string, patch: object): Settings => ({
  ...DEFAULTS,
  tiers: DEFAULTS.tiers.map((x) => (x.key === key ? { ...x, ...patch } : x)),
});

test("tierOf follows the ladder and keeps 67 for the joke tier", () => {
  expect(keys([0, 39, 40, 66, 67, 68, 96, 97, 99, 100])).toEqual(
    ["juice", "garbage", "bad", "average", "six_seven", "average", "awesome", "peak", "peak", "cinema"]);
  expect(keys([67], { ...DEFAULTS, joke_tier: false })).toEqual(["average"]);
  expect(tierOf(null, DEFAULTS)).toBeNull();
});

test("tierRange runs from lowest to highest in the chosen format", () => {
  expect(tierRange("peak", DEFAULTS)).toBe("9.7 to 9.9");
  expect(tierRange("cinema", DEFAULTS)).toBe("10");
  expect(tierRange("juice", DEFAULTS)).toBe("0");
  expect(tierRange("six_seven", DEFAULTS)).toBe("6.7");
  expect(tierRange("cinema", moved("cinema", { min: 98 }))).toBe("9.8 to 10");
  expect(tierRange("great", { ...DEFAULTS, score_format: "letters" })).toBe("B- to B+");
  expect(tierRange("awesome", { ...DEFAULTS, score_format: "stars" })).toBe("4.5★ to 4.75★");
  expect(tierRange("garbage", { ...DEFAULTS, score_format: "hundred" })).toBe("1 to 39");
});

test("inkOn picks the readable ink", () => {
  expect(["#a9efff", "#e3bf3f", "#1d7a45", "#48450f"].map(inkOn)).toEqual(["#15171c", "#15171c", "#ffffff", "#ffffff"]);
});

test("the glow belongs to the cinema tier while its color is the original", () => {
  const cinema = (s: Settings) => tierOf(100, s);
  expect(glows(cinema(DEFAULTS))).toBe(true);
  expect(glows(tierOf(98, moved("cinema", { min: 98 })))).toBe(true);
  expect(glows(cinema(moved("cinema", { color: "#ff0000" })))).toBe(false);
  expect(glows(tierOf(90, DEFAULTS))).toBe(false);
  expect(glows(null)).toBe(false);
});
