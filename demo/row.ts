// A work as the demo keeps it, and what the program works out from it. The rules are those of src-tauri/src/spent.rs and works.rs.
import type { JournalKind, Pass, Settings, Spent, Work, WorkCard } from "../src/lib/types";

export type Event = { kind: JournalKind; on: string; at: string | null; done?: number; score?: number };
export interface Row {
  work: Omit<Work, "passes"> & { passes: (Pass & { time?: string | null })[] };
  /** `YYYY-MM-DDTHH:MM:SS`. */
  changed: string;
  events: Event[];
}

const factOf = (w: Work, key: string) => w.facts?.data.find((f) => f.key === key)?.value;
/** "117 min" is 117, and "60–90 min" is 75. */
function minutesOf(w: Work, key: string) {
  const [low, high = low] = factOf(w, key)?.match(/^(\d+)(?:–(\d+))? min$/)?.slice(1).filter(Boolean).map(Number) ?? [];
  return low === undefined ? null : Math.floor((low + high) / 2);
}

/** So many of what the type counts, of a time that is not over. */
export function part({ work: w }: Row, done: number, typed: number | null, s: Settings): Spent {
  if (typed !== null) return { minutes: typed, estimated: 0 };
  const known = (each: number) => ({ minutes: done * each, estimated: 0 });
  const guess = (each: number) => ({ minutes: 0, estimated: Math.floor(done * each) });
  switch (w.media_type) {
    case "series": case "anime": case "podcast": return known(minutesOf(w, "runtime") ?? 0);
    case "game": return known(60);
    case "book": return guess(s.words_per_page / s.words_per_minute);
    case "manga": return guess(s.chapter_minutes);
    case "comic": return guess(s.issue_minutes);
    case "board_game": return known(0);
    default: return known(1);
  }
}
/** One that came with no number went through all of it. */
export const whole = ({ work }: Row, done: number) => done || (work.total ?? 0);
/** A time that is over. */
export function over(row: Row, done: number, typed: number | null, s: Settings): Spent {
  const { work: w } = row;
  const runtime = minutesOf(w, "runtime");
  if (typed === null && ["movie", "video", "music"].includes(w.media_type) && runtime !== null) return { minutes: runtime, estimated: 0 };
  if (typed === null && w.media_type === "board_game") return { minutes: 0, estimated: minutesOf(w, "playtime") ?? 0 };
  if (typed === null && w.media_type === "game" && !done) return { minutes: 0, estimated: Number(factOf(w, "time_to_beat")?.match(/\d+/)?.[0] ?? 0) * 60 };
  return part(row, whole(row, done), typed, s);
}
export const sum = (all: Spent[]) => all.reduce((a, b) => ({ minutes: a.minutes + b.minutes, estimated: a.estimated + b.estimated }), { minutes: 0, estimated: 0 });

export const isOver = (w: Work, i: number) => w.passes[i].finished_on !== null || i < w.passes.length - 1 || w.status === "finished";
export const spentOn = (row: Row, s: Settings) => sum(row.work.passes.map((p, i) => (isOver(row.work, i) ? over : part)(row, p.done, p.minutes, s)));

const last = (days: (string | null)[]) => days.filter((d) => d !== null).sort().at(-1) ?? null;
export function cardOf({ work: w, changed }: Row, folders: number[]): WorkCard {
  const { id, media_type, anime_film, title, year, creator, original_title, cover, status, score, topics, tags, total, release, latest } = w;
  return {
    id, media_type, anime_film, title, year, creator, original_title, cover, status, score, topics, tags, total, release, latest, folders,
    changed_at: changed, finished_on: last(w.passes.map((p) => p.finished_on)), done: w.passes.at(-1)!.done, runtime: minutesOf(w, "runtime"),
    rated: w.ratings.filter((r) => r.votes === null || r.votes >= 50).map((r) => [r.origin, Math.round((r.value * 100) / r.out_of)]),
  };
}
