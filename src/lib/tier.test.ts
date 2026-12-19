import { expect, test } from "vitest";
import { DEFAULTS } from "./test-settings";
import { arrange, glows, inkOn, ladder, room, tierOf, tierRange } from "./tier";
import type { Settings, Tier } from "./types";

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

const without = (...gone: string[]) => arrange(DEFAULTS.tiers.filter((x) => !gone.includes(x.key)));
const starts = (tiers: Tier[]) => tiers.map((x) => [x.key, x.min]);

test("arrange puts every tier in its place, and the lowest always starts at 0", () => {
  expect(arrange(DEFAULTS.tiers)).toEqual(DEFAULTS.tiers);
  expect(starts(without("juice")).at(-1)).toEqual(["garbage", 0]);
  expect(starts(without("cinema", "peak", "awesome", "great", "good", "average", "bad", "garbage"))).toEqual([["juice", 0], ["six_seven", 67]]);
  const mine = { key: "mine", name: "Mine", min: 85, color: "#8a8f98" };
  expect(starts(arrange([...DEFAULTS.tiers, mine])).slice(2, 5)).toEqual([["awesome", 90], ["mine", 85], ["great", 80]]);
  // The joke goes below the tier that holds 67, whichever it is.
  expect(starts(without("average")).slice(4, 7)).toEqual([["good", 70], ["bad", 40], ["six_seven", 67]]);
  expect(DEFAULTS.tiers.at(-1)!.min).toBe(0); // what it was given stays as it was
});

test("room is what keeps a tier between the two next to it", () => {
  expect(room("awesome", DEFAULTS.tiers)).toEqual([81, 96]);
  expect(room("cinema", DEFAULTS.tiers)).toEqual([98, 100]);
  expect(room("average", DEFAULTS.tiers)).toEqual([41, 69]); // the joke takes no room
});

test("whatever is added, moved or removed, each score is in exactly one tier", () => {
  let tiers = DEFAULTS.tiers;
  let seed = 7;
  const pick = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (let i = 0; i < 3000; i++) {
    const rest = ladder(tiers);
    const one = rest[pick(rest.length)];
    const what = pick(3);
    if (what === 0 && rest.length > 1) tiers = arrange(tiers.filter((x) => x !== one));
    else if (what === 1) {
      const min = pick(101);
      if (!rest.some((x) => x.min === min)) tiers = arrange([...tiers, { key: `t${i}`, name: "New tier", min, color: "#8a8f98" }]);
    } else if (one !== rest.at(-1)) {
      const [low, high] = room(one.key, tiers);
      tiers = arrange(tiers.map((x) => (x === one ? { ...x, min: low + pick(high - low + 1) } : x)));
    }
    const mins = ladder(tiers).map((x) => x.min);
    expect(mins.at(-1)).toBe(0);
    expect(mins.every((m, n) => m <= 100 && (n === 0 || m < mins[n - 1]))).toBe(true);
    expect(tiers.filter((x) => x.key === "six_seven")).toHaveLength(1);
  }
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
