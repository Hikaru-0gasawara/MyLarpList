import { contrast } from "./color";
import { formatScore } from "./score";
import { t } from "./strings";
import type { Settings, Tier } from "./types";

const JOKE = "six_seven";
const CINEMA_COLOR = "#a9efff";

/** The tiers that share the scores, from the highest down. The joke is outside it. */
export const ladder = (tiers: Tier[]) => tiers.filter((x) => x.key !== JOKE);

/** As the settings keep them after a change: from the highest start down, the lowest from 0, and the joke below the tier that holds its score. */
export function arrange(tiers: Tier[]): Tier[] {
  const rest = ladder(tiers).sort((a, b) => b.min - a.min);
  rest.push({ ...rest.pop()!, min: 0 });
  const joke = tiers.find((x) => x.key === JOKE)!;
  rest.splice(rest.findIndex((x) => x.min <= joke.min) + 1, 0, joke);
  return rest;
}

/** The lowest and the highest start that keep a tier between the two next to it. */
export function room(key: string, tiers: Tier[]): [number, number] {
  const rest = ladder(tiers);
  const i = rest.findIndex((x) => x.key === key);
  return [(rest[i + 1]?.min ?? -1) + 1, (rest[i - 1]?.min ?? 101) - 1];
}

/** The tiers with a removed one back at its start. `was`: every start before it was removed, from the highest down.
 * What was changed meanwhile stays, except a start that went past the one of this tier. When even so two would start together or change places,
 * every tier that was there takes its old start, and one added meanwhile moves to the nearest free one. */
export function putBack(tiers: Tier[], tier: Tier, was: Map<string, number>): Tier[] {
  const old = (x: Tier) => ({ ...x, min: was.get(x.key) ?? x.min });
  const side = (x: Tier) => Math.sign(x.min - tier.min);
  const next = [...tiers.map((x) => (side(x) === side(old(x)) ? x : old(x))), tier];
  const rest = ladder(next).sort((a, b) => b.min - a.min);
  const there = rest.filter((x) => was.has(x.key)).map(old);
  if (rest.every((x, i) => !i || x.min < rest[i - 1].min) && there.every((x, i) => !i || x.min < there[i - 1].min)) return next;
  const taken = new Set(there.map((x) => x.min));
  return [...tiers, tier].map((x) => {
    if (was.has(x.key) || x.key === JOKE) return old(x);
    let by = 0; // 1, -1, 2, -2…
    while (taken.has(x.min + by) || x.min + by < 0 || x.min + by > 100) {
      by = by > 0 ? -by : 1 - by;
      if (by > 100) break; // no start is free: Rust refuses it, and says so
    }
    taken.add(x.min + by);
    return { ...x, min: x.min + by };
  });
}

export function tierOf(v: number | null, s: Settings): Tier | null {
  if (v === null) return null;
  if (s.joke_tier && v === 67) return s.tiers.find((x) => x.key === JOKE) ?? null;
  return s.tiers.find((x) => x.key !== JOKE && v >= x.min) ?? null;
}

/** How a score is read out loud: "9.2, Awesome". */
export function scoreText(v: number | null, s: Settings): string {
  const tier = tierOf(v, s);
  return tier ? `${formatScore(v, s.score_format)}, ${tier.name}` : t.score.none;
}

/** Lowest to highest in the chosen format, or one value when both ends read the same. */
export function tierRange(key: string, s: Settings): string {
  const i = s.tiers.findIndex((x) => x.key === key);
  if (i < 0) return "";
  const f = s.score_format;
  const low = s.tiers[i].min;
  if (key === JOKE) return formatScore(low, f);
  const above = s.tiers.slice(0, i).filter((x) => x.key !== JOKE).pop();
  return t.score.range(formatScore(low, f), formatScore(above ? above.min - 1 : 100, f));
}

const DARK_INK = "#15171c";
const LIGHT_INK = "#ffffff";

export function inkOn(hex: string): typeof DARK_INK | typeof LIGHT_INK {
  return contrast(hex, DARK_INK) >= contrast(hex, LIGHT_INK) ? DARK_INK : LIGHT_INK;
}

/** The glow is for the cinema tier only while its color is still the original one. */
export const glows = (tier: Tier | null) => tier?.key === "cinema" && tier.color.toLowerCase() === CINEMA_COLOR;
