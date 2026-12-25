import { keyOf } from "./state.svelte";
import type { Candidate, Queue } from "./types";

// The queue at the top of Discover: a few suggestions, seen one at a time. One that is passed over is not hidden, only left out of the next queues for a while.

export const SIZE = 12;
/** A queue that is not finished gives way to another after so many days, and one that is, on the next day. */
const WEEK = 7;
/** Days that a work passed over stays out, when there are others to show. */
const REST = 30;

const plus = (day: string, days: number) => new Date(Date.parse(day) + days * 86_400_000).toISOString().slice(0, 10);

export const isOver = (q: Queue) => q.at >= q.items.length;
/** The day another one takes its place. */
export const renewsOn = (q: Queue) => plus(q.made_on, isOver(q) ? 1 : WEEK);

/** A new queue. `from`: what there is to suggest, the best first. When too few were not passed over lately, those that were come back, the oldest first. */
export function makeQueue(from: Candidate[], before: Queue | null, today: string): Queue {
  const skipped = Object.fromEntries(Object.entries(before?.skipped ?? {}).filter(([, day]) => plus(day, REST) > today));
  const day = (f: Candidate) => skipped[keyOf(f)] ?? "";
  // The sort keeps the order of those of the same day, and so of those that were never passed over.
  return { made_on: today, items: [...from].sort((a, b) => day(a).localeCompare(day(b))).slice(0, SIZE), at: 0, skipped };
}

/** The next place, from here on, that can be shown; the end of the queue when there is none. */
export const nextOf = (q: Queue, from: number, shows: (f: Candidate) => boolean) => {
  const i = q.items.findIndex((f, i) => i >= from && shows(f));
  return i < 0 ? q.items.length : i;
};
/** The one before this place, or null. */
export function backOf(q: Queue, from: number, shows: (f: Candidate) => boolean): number | null {
  for (let i = from - 1; i >= 0; i--) if (shows(q.items[i])) return i;
  return null;
}
