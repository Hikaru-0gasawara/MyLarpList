import { AT_ONCE, KINDS, type Unit } from "./library";
import { t } from "./strings";
import type { MediaType, WorkCard } from "./types";

/** `soFar`: the total is the latest chapter or episode, not one the Source gave. */
export type Line = { work: WorkCard; unit: Unit | null; done: number; total: number | null; soFar: boolean; percent: number | null; left: number | null };
export type Order = "left" | "closest" | "recent";

/** Whole percent, never past 100. */
export const percentOf = (done: number, total: number) => Math.min(100, Math.floor((done * 100) / total));

/** The whole part of a latest written as a number ("12.5" is 12); anything else ("S02E05") is no number. */
function wholeLatest(latest: string | null) {
  const n = latest !== null && /^\d+(\.\d+)?$/.test(latest.trim()) ? Math.floor(Number(latest)) : 0;
  return n > 0 ? n : null;
}

const NONE = Infinity; // a line without a total goes last in the orders that need one

/** The numbers of the progress of a work: those of its line in Progress. No unit and no numbers for what has none, nor for a movie or a game the person wrote none of. */
export function numbersOf(w: Pick<WorkCard, "media_type" | "done" | "total" | "latest">): Omit<Line, "work"> {
  const { done, media_type } = w;
  if (!KINDS[media_type].unit || (!done && (AT_ONCE.includes(media_type) || media_type === "game"))) return { unit: null, done, total: null, soFar: false, percent: null, left: null };
  const latest = w.total ? null : wholeLatest(w.latest);
  const total = w.total || latest;
  // Caught up with a work still coming out is never "0 left": no percent and nothing left, so it sorts as a line with no total.
  const of = latest !== null && done >= latest ? null : total;
  return { unit: KINDS[media_type].unit, done, total, soFar: !w.total && latest !== null, percent: of ? percentOf(done, of) : null, left: of ? Math.max(of - done, 0) : null };
}

/** "45 of 120 chapters", "12 of 1,131 so far", or only "12 chapters" without a total. For a type with a unit. */
export function amountOf({ unit, done, total, soFar }: Omit<Line, "work">) {
  const of = unit ? t.units[unit] : String;
  return total === null ? of(done) : soFar ? t.progress.ofSoFar(done, total) : t.work.progressOf(done, of(total));
}

/** The works in progress with their numbers. "recent" keeps the order Rust sends. */
export function progressLines(works: WorkCard[], type: MediaType | "all", order: Order): Line[] {
  const lines = works.filter((w) => w.status === "in_progress" && (type === "all" || w.media_type === type)).map((work): Line => ({ work, ...numbersOf(work) }));
  if (order === "left") lines.sort((a, b) => (a.left ?? NONE) - (b.left ?? NONE));
  if (order === "closest") lines.sort((a, b) => (b.percent ?? -NONE) - (a.percent ?? -NONE) || (a.left ?? NONE) - (b.left ?? NONE));
  return lines;
}
