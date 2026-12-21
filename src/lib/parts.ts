import { KINDS } from "./library";
import type { MediaType, Part, PartUnit, Settings, Work } from "./types";

/** What a type is scored by, piece by piece; null when it has no pieces. Books and manga follow the settings. */
export function partUnit(type: MediaType, s: Settings): PartUnit | null {
  const chapters = s.read_by === "chapters";
  return ({ series: "episode", anime: "episode", podcast: "episode", manga: chapters ? "chapter" : "volume", book: chapters ? "chapter" : "act", comic: "issue", music: "track", audiobook: "chapter" } as Partial<Record<MediaType, PartUnit>>)[type] ?? null;
}

/** Whether the total of the work counts these same pieces. That of a series does, but across seasons, so it cannot tell them. */
export const totalCounts = (w: Pick<Work, "media_type" | "total">, unit: PartUnit) => w.total !== null && w.media_type !== "series" && KINDS[w.media_type].unit === unit;

const MOST = 5000; // more than this no page could draw

/** The parts to show, in order. Without a Source that lists them, the total of the work says how many there are. */
export function partsOf(w: Work, unit: PartUnit): Part[] {
  const own = w.parts.filter((p) => p.unit === unit);
  if (!totalCounts(w, unit) || own.some((p) => p.source)) return own;
  const known = new Set(own.filter((p) => p.season === 1).map((p) => p.number));
  const rest = Array.from({ length: Math.min(w.total!, MOST) }, (_, i) => i + 1).filter((n) => !known.has(n));
  return [...own, ...rest.map((number): Part => ({ unit, season: 1, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "" }))].sort((a, b) => a.season - b.season || a.number - b.number);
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
