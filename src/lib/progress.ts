import { KINDS, type Unit } from "./library";
import type { MediaType, WorkCard } from "./types";

export type Line = { work: WorkCard; unit: Unit | null; done: number; total: number | null; percent: number | null; left: number | null };
export type Order = "left" | "closest" | "recent";

/** Whole percent, never past 100. */
export const percentOf = (done: number, total: number) => Math.min(100, Math.floor((done * 100) / total));

const NONE = Infinity; // a line without a total goes last in the orders that need one

/** The works in progress with their numbers. "recent" keeps the order Rust sends. */
export function progressLines(works: WorkCard[], type: MediaType | "all", order: Order): Line[] {
  const lines = works
    .filter((w) => w.status === "in_progress" && (type === "all" || w.media_type === type))
    .map((work): Line => {
      const { done, total } = work;
      return { work, unit: KINDS[work.media_type].unit, done, total, percent: total ? percentOf(done, total) : null, left: total ? Math.max(total - done, 0) : null };
    });
  if (order === "left") lines.sort((a, b) => (a.left ?? NONE) - (b.left ?? NONE));
  if (order === "closest") lines.sort((a, b) => (b.percent ?? -NONE) - (a.percent ?? -NONE) || (a.left ?? NONE) - (b.left ?? NONE));
  return lines;
}
