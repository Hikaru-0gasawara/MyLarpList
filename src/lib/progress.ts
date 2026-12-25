import { AT_ONCE, KINDS, type Unit } from "./library";
import { t } from "./strings";
import type { MediaType, Settings, Spent, WorkCard } from "./types";

/** `soFar`: the total is the latest chapter or episode, not one the Source gave. `caught`: all that is out of a work that goes on was seen. */
export type Line = { work: WorkCard; unit: Unit | null; done: number; total: number | null; soFar: boolean; caught: boolean; percent: number | null; left: number | null };
export type Order = "time" | "left" | "closest" | "recent";

/** Whole percent, never past 100. */
export const percentOf = (done: number, total: number) => Math.min(100, Math.floor((done * 100) / total));

/** The whole part of a latest written as a number ("12.5" is 12); anything else ("S02E05") is no number. */
function wholeLatest(latest: string | null) {
  const n = latest !== null && /^\d+(\.\d+)?$/.test(latest.trim()) ? Math.floor(Number(latest)) : 0;
  return n > 0 ? n : null;
}

const NONE = Infinity; // a line without a total goes last in the orders that need one

/** The numbers of the progress of a work: those of its line in Progress. No unit and no numbers for what has none, nor for a movie or a game the person wrote none of. */
export function numbersOf(w: Pick<WorkCard, "media_type" | "done" | "total" | "latest" | "release">): Omit<Line, "work"> {
  const { done, media_type } = w;
  if (!KINDS[media_type].unit || (!done && (AT_ONCE.includes(media_type) || media_type === "game"))) return { unit: null, done, total: null, soFar: false, caught: false, percent: null, left: null };
  const latest = w.total ? null : wholeLatest(w.latest);
  const total = w.total || latest;
  // Caught up with a work still coming out is never "0 left": no percent and nothing left, so it sorts as a line with no total.
  const caught = total !== null && done >= total && (w.total ? w.release === "running" : w.release !== "ended");
  const of = caught ? null : total;
  return { unit: KINDS[media_type].unit, done, total, soFar: !w.total && latest !== null, caught, percent: of ? percentOf(done, of) : null, left: of ? Math.max(of - done, 0) : null };
}

/** "45 of 120 chapters", "12 of 1,131 so far", or only "12 chapters" without a total. For a type with a unit. */
export function amountOf({ unit, done, total, soFar }: Omit<Line, "work">) {
  const of = unit ? t.units[unit] : String;
  return total === null ? of(done) : soFar ? t.progress.ofSoFar(done, total) : t.work.progressOf(done, of(total));
}

/** The minutes of one of what a type counts, and whether they are a guess. Nothing for games, which end at no number of hours. */
function each(w: Pick<WorkCard, "media_type" | "runtime">, s: Settings): [number, boolean] | null {
  switch (KINDS[w.media_type].unit) {
    // shortcut: the usual length of an episode stands for each one, sum the parts when a length of each is kept.
    case "episode": return w.runtime ? [w.runtime, false] : w.media_type === "podcast" ? null : [w.media_type === "anime" ? 23 : 30, true];
    case "minute": return [1, false];
    case "page": return [s.words_per_page / s.words_per_minute, true];
    case "chapter": return [s.chapter_minutes, true];
    case "issue": return [s.issue_minutes, true];
    default: return null;
  }
}

/** How long what is left takes. */
export function timeLeft({ work, left }: Pick<Line, "work" | "left">, s: Settings): Spent | null {
  const one = each(work, s);
  if (!one || !left) return null;
  const minutes = Math.max(1, Math.round(left * one[0]));
  return one[1] ? { minutes: 0, estimated: minutes } : { minutes, estimated: 0 };
}

/** The works in progress with their numbers. "recent" keeps the order Rust sends. */
export function progressLines(works: WorkCard[], type: MediaType | "all", order: Order, s: Settings): Line[] {
  const lines = works.filter((w) => w.status === "in_progress" && (type === "all" || w.media_type === type)).map((work): Line => ({ work, ...numbersOf(work) }));
  const time = new Map(order === "time" ? lines.map((l) => [l, timeLeft(l, s)]) : []);
  const minutes = (l: Line) => { const x = time.get(l); return x ? x.minutes + x.estimated : l.left === 0 ? 0 : NONE; };
  if (order === "time") lines.sort((a, b) => minutes(a) - minutes(b) || 0); // Infinity less itself is no number
  if (order === "left") lines.sort((a, b) => (a.left ?? NONE) - (b.left ?? NONE));
  if (order === "closest") lines.sort((a, b) => (b.percent ?? -NONE) - (a.percent ?? -NONE) || (a.left ?? NONE) - (b.left ?? NONE));
  return lines;
}
