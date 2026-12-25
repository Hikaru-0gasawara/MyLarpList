import { KINDS } from "./library";
import { numbersOf } from "./progress";
import type { MediaType, Part, PartUnit, Settings, Work } from "./types";

/** What a type can be scored by, piece by piece; empty when it has no pieces. A book and a manga have two, and the one of the settings is the first. */
export function partUnits(type: MediaType, s: Settings): PartUnit[] {
  const reads = (large: PartUnit): PartUnit[] => (s.read_by === "chapters" ? ["chapter", large] : [large, "chapter"]);
  return ({ series: ["episode"], anime: ["episode"], podcast: ["episode"], manga: reads("volume"), book: reads("act"), comic: ["issue"], music: ["track"], audiobook: ["chapter"] } as Partial<Record<MediaType, PartUnit[]>>)[type] ?? [];
}

/** The one of them to open a work with: what the person already wrote on, or what there is a list of. */
export function firstUnit(w: Work, s: Settings): PartUnit | undefined {
  const units = partUnits(w.media_type, s);
  return units.find((u) => w.parts.some((p) => p.unit === u && (p.score !== null || p.review.trim()))) ?? units.find((u) => partsOf(w, u).length) ?? units[0];
}

/** How many of these pieces the work has, or has so far, when it says. That of a series, or of a podcast with seasons, counts across them, so it cannot tell them. */
export function countOf(w: Work, unit: PartUnit): number | null {
  if (unit === "volume") return w.volumes;
  const seasons = w.media_type === "series" || (w.media_type === "podcast" && w.parts.some((p) => p.season > 1));
  return !seasons && KINDS[w.media_type].unit === unit ? numbersOf({ ...w, done: 0 }).total : null;
}

const MOST = 5000; // more than this no page could draw

/** The parts to show, in order, with the specials at the end. Without a Source that lists them, the work says how many there are. */
export function partsOf(w: Work, unit: PartUnit): Part[] {
  const own = seasonsOf(w.parts.filter((p) => p.unit === unit)).flatMap((s) => s.parts);
  const count = countOf(w, unit);
  if (count === null || own.some((p) => p.source)) return own;
  const known = new Set(own.filter((p) => p.season === 1).map((p) => p.number));
  const rest = Array.from({ length: Math.min(count, MOST) }, (_, i) => i + 1).filter((n) => !known.has(n));
  const all = [...own, ...rest.map((number): Part => ({ unit, season: 1, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: false }))].sort((a, b) => a.number - b.number);
  return seasonsOf(all).flatMap((s) => s.parts);
}

/** How many are done once each part is, as the progress of the work counts them: through the seasons, without the specials. Empty when the progress counts something else, like the chapters of a manga scored by volume, or when the person typed a season without the ones before it. */
export function placesOf(w: Pick<Work, "media_type">, parts: Part[]): Map<string, number> {
  const counted = parts.filter((p) => p.season && p.unit === KINDS[w.media_type].unit);
  const seasons = [...new Set(counted.map((p) => p.season))];
  if (seasons.some((s, i) => s !== i + 1) && !counted[0].source) return new Map();
  const many = seasons.length > 1;
  return new Map(counted.map((p, i) => [keyOfPart(p), many ? i + 1 : p.number]));
}

export const keyOfPart = (p: Pick<Part, "season" | "number">) => `${p.season}-${p.number}`;

/** `first` is the number of its first row: the pieces of a season stay in their row even when one before them is missing. */
export type Column = { season: number; first: number; parts: Part[] };

/** The seasons, with the specials at the end. */
export function seasonsOf(parts: Part[]): Column[] {
  const by = new Map<number, Part[]>();
  for (const p of parts) by.set(p.season, [...(by.get(p.season) ?? []), p]);
  return [...by].sort(([a], [b]) => (a || Infinity) - (b || Infinity)).map(([season, list]) => ({ season, first: 1, parts: list }));
}

/** The columns of the grid: the seasons, or stretches of the only one there is, so that it is not one endless column. */
export function columnsOf(seasons: Column[]): Column[] {
  if (seasons.length !== 1) return seasons;
  const { season, parts } = seasons[0];
  const last = parts[parts.length - 1].number;
  const tall = last <= 200 ? 10 : last <= 1000 ? 25 : 50;
  const columns: Column[] = [];
  for (const p of parts) {
    const first = Math.floor((p.number - 1) / tall) * tall + 1;
    if (columns.at(-1)?.first !== first) columns.push({ season, first, parts: [] });
    columns.at(-1)!.parts.push(p);
  }
  return columns;
}

/** The arrows in the grid, whose cells are in the page column by column: up and down in a column, left and right to the same row of the next one, or to its last cell. */
export function gridMove(columns: Column[]) {
  const at = columns.flatMap((c, col) => c.parts.map((p) => ({ col, row: p.number - c.first })));
  return (key: string, from: number): number | null => {
    const { col, row } = at[from];
    if (key === "ArrowUp" || key === "ArrowDown") {
      const to = from + (key === "ArrowUp" ? -1 : 1);
      return at[to]?.col === col ? to : null;
    }
    if (key === "ArrowLeft" || key === "ArrowRight") {
      const near = at.flatMap((c, i) => (c.col === col + (key === "ArrowLeft" ? -1 : 1) ? [{ i, gap: Math.abs(c.row - row) }] : []));
      return near.length ? near.reduce((a, b) => (b.gap < a.gap ? b : a)).i : null;
    }
    return key === "Home" ? 0 : key === "End" ? at.length - 1 : null;
  };
}

/** The average of what has a value, or null. */
export function mean(values: (number | null)[]): number | null {
  const has = values.filter((v) => v !== null);
  return has.length ? has.reduce((a, b) => a + b, 0) / has.length : null;
}

/** What the public gave, on the scale of the scores. */
export const publicScore = (p: Part) => (p.rating === null ? null : Math.round(p.rating * 10));
