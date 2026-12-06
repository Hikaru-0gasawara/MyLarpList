import { contrast } from "./color";
import { formatScore } from "./score";
import { t } from "./strings";
import type { Settings, Tier } from "./types";

const JOKE = "six_seven";
const CINEMA_COLOR = "#a9efff";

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
  const a = formatScore(low, f);
  const b = formatScore(above ? above.min - 1 : 100, f);
  return a === b ? a : t.score.range(a, b);
}

const DARK_INK = "#15171c";
const LIGHT_INK = "#ffffff";

export function inkOn(hex: string): typeof DARK_INK | typeof LIGHT_INK {
  return contrast(hex, DARK_INK) >= contrast(hex, LIGHT_INK) ? DARK_INK : LIGHT_INK;
}

/** The glow is for the cinema tier only while its color is still the original one. */
export const glows = (tier: Tier | null) => tier?.key === "cinema" && tier.color.toLowerCase() === CINEMA_COLOR;
