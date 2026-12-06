import { t } from "./strings";
import type { MediaType, Settings, Status, WorkCard } from "./types";

export const TYPES: MediaType[] = ["movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game", "video"];

export type Verb = "watch" | "read" | "listen" | "play";
export type Unit = "episode" | "chapter" | "page" | "issue" | "hour" | "minute";

/** How each type is consumed, and what its progress is counted in. */
export const KINDS: Record<MediaType, { verb: Verb; unit: Unit | null }> = {
  movie: { verb: "watch", unit: null },
  series: { verb: "watch", unit: "episode" },
  anime: { verb: "watch", unit: "episode" },
  manga: { verb: "read", unit: "chapter" },
  book: { verb: "read", unit: "page" },
  comic: { verb: "read", unit: "issue" },
  music: { verb: "listen", unit: null },
  game: { verb: "play", unit: "hour" },
  podcast: { verb: "listen", unit: "episode" },
  audiobook: { verb: "listen", unit: "minute" },
  board_game: { verb: "play", unit: null },
  video: { verb: "watch", unit: null },
};

/** The types that are on, in the saved order. */
export const onTypes = (s: Settings): MediaType[] => s.menu_types.filter((x) => x.shown && x.key !== "all").map((x) => x.key as MediaType);
export const STATUSES: Status[] = ["planned", "in_progress", "finished", "dropped"];

export type Filters = {
  type: MediaType | "all";
  status: Status | "all";
  topics: string[];
  sort: "recent" | "score" | "title" | "year";
  view: "covers" | "wall" | "table";
};

/** A new object each time: whoever gets one may change it. */
export const noFilters = (): Filters => ({ type: "all", status: "all", topics: [], sort: "recent", view: "covers" });

// Only the accents of Latin, Greek and Cyrillic: in Japanese the same mark tells two letters apart.
export const fold = (s: string) => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");

/** The same words, whatever the case, the accents and the spaces around them. */
export const sameText = (a: string, b: string) => fold(a.trim()) === fold(b.trim());

// A work from Rust is never changed, only replaced, so what was folded for it stays true.
const folded = new WeakMap<WorkCard, { title: string; all: string }>();
function foldedOf(w: WorkCard) {
  let f = folded.get(w);
  if (!f) {
    // The line break keeps a search from matching across two fields.
    f = { title: fold(w.title), all: fold([w.title, w.creator, ...w.topics].join("\n")) };
    folded.set(w, f);
  }
  return f;
}

const collator = new Intl.Collator("en", { sensitivity: "base", numeric: true });

// Most recent is missing on purpose: it is the order that Rust sends.
const ORDER = {
  score: (a: WorkCard, b: WorkCard) => (b.score ?? -1) - (a.score ?? -1),
  title: (a: WorkCard, b: WorkCard) => collator.compare(a.title, b.title),
  year: (a: WorkCard, b: WorkCard) => (b.year ?? 0) - (a.year ?? 0),
};

const ofType = (works: WorkCard[], type: Filters["type"]) => (type === "all" ? works : works.filter((w) => w.media_type === type));
const withTopics = (works: WorkCard[], topics: string[]) => (topics.length ? works.filter((w) => topics.every((x) => w.topics.includes(x))) : works);
const withStatus = (works: WorkCard[], status: Filters["status"]) => (status === "all" ? works : works.filter((w) => w.status === status));

export function filterWorks(works: WorkCard[], f: Filters): WorkCard[] {
  const found = withTopics(withStatus(ofType(works, f.type), f.status), f.topics);
  return f.sort === "recent" ? found : [...found].sort(ORDER[f.sort]);
}

export function searchWorks(works: WorkCard[], text: string, type: MediaType | "all"): WorkCard[] {
  const wanted = fold(text.trim());
  if (!wanted) return [];
  const found = ofType(works, type).filter((w) => foldedOf(w).all.includes(wanted));
  const starts = (w: WorkCard) => foldedOf(w).title.startsWith(wanted);
  return [...found.filter(starts), ...found.filter((w) => !starts(w))];
}

export function topTopics(works: WorkCard[], limit: number): string[] {
  const count = new Map<string, number>();
  for (const w of works) for (const x of w.topics) count.set(x, (count.get(x) ?? 0) + 1);
  return [...count].sort(([a, n], [b, m]) => m - n || collator.compare(a, b)).slice(0, limit).map(([x]) => x);
}

/** The topics to offer as filters: the 14 most common for this type and status. A chosen one never disappears. */
export function topicChoices(works: WorkCard[], f: Filters): string[] {
  const common = topTopics(withStatus(ofType(works, f.type), f.status), 14);
  return [...f.topics.filter((x) => !common.includes(x)), ...common];
}

/** How many works each status would show with this type and these topics. */
export function statusCounts(works: WorkCard[], f: Filters): Record<Status | "all", number> {
  const found = withTopics(ofType(works, f.type), f.topics);
  const count = { all: found.length, planned: 0, in_progress: 0, finished: 0, dropped: 0 };
  for (const w of found) count[w.status]++;
  return count;
}

export function statusName(s: Status, type: MediaType | "all"): string {
  if (type === "all" || (s !== "in_progress" && s !== "finished")) return t.status[s];
  return t.verbs[KINDS[type].verb][s === "finished" ? "done" : "doing"];
}

/** "Movie, 2018", or only "Movie" without a year. */
export const workMeta = (w: Pick<WorkCard, "media_type" | "year">) => [t.types[w.media_type].one, w.year].filter(Boolean).join(", ");

/** A card shows 3 topics at most. */
export const workTopics = (w: WorkCard) => w.topics.slice(0, 3).join(", ");
