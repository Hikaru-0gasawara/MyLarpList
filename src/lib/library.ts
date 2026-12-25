import { t } from "./strings";
import { tierOf } from "./tier";
import type { MediaType, Settings, Status, WorkCard } from "./types";

export const TYPES: MediaType[] = ["movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game", "video"];

export type Verb = "watch" | "read" | "listen" | "play";
export type Unit = "episode" | "chapter" | "page" | "issue" | "hour" | "minute";

/** How each type is consumed, and what its progress is counted in. */
export const KINDS: Record<MediaType, { verb: Verb; unit: Unit | null }> = {
  movie: { verb: "watch", unit: "minute" },
  series: { verb: "watch", unit: "episode" },
  anime: { verb: "watch", unit: "episode" },
  manga: { verb: "read", unit: "chapter" },
  book: { verb: "read", unit: "page" },
  comic: { verb: "read", unit: "issue" },
  music: { verb: "listen", unit: "minute" },
  game: { verb: "play", unit: "hour" },
  podcast: { verb: "listen", unit: "episode" },
  audiobook: { verb: "listen", unit: "minute" },
  board_game: { verb: "play", unit: null },
  video: { verb: "watch", unit: "minute" },
};
/** What is usually taken in one go: only one left midway has a minute to say. */
export const AT_ONCE: MediaType[] = ["movie", "music", "video"];

/** The types that are on, in the saved order. */
export const onTypes = (s: Settings): MediaType[] => s.menu_types.filter((x) => x.shown && x.key !== "all").map((x) => x.key as MediaType);
export const STATUSES: Status[] = ["planned", "in_progress", "finished", "dropped"];

export type Filters = {
  type: MediaType | "all";
  status: Status | "all";
  topics: string[];
  tags: string[];
  /** The key of a tier: only the works whose score falls in it. */
  tier: string | null;
  sort: "recent" | "score" | "title" | "year";
  view: "covers" | "wall" | "table";
};

/** A new object each time: whoever gets one may change it. */
export const noFilters = (): Filters => ({ type: "all", status: "all", topics: [], tags: [], tier: null, sort: "recent", view: "covers" });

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
    f = { title: fold(w.title), all: fold([w.title, w.original_title ?? "", w.creator, ...w.topics].join("\n")) };
    folded.set(w, f);
  }
  return f;
}

/** The order of titles: neither case nor accents count, and "2" comes before "10". */
export const collator = new Intl.Collator("en", { sensitivity: "base", numeric: true });

// Most recent is missing on purpose: it is the order that Rust sends.
const ORDER = {
  score: (a: WorkCard, b: WorkCard) => (b.score ?? -1) - (a.score ?? -1),
  title: (a: WorkCard, b: WorkCard) => collator.compare(a.title, b.title),
  year: (a: WorkCard, b: WorkCard) => (b.year ?? 0) - (a.year ?? 0),
};

/** Puts one in the list, or takes it out. */
export const flip = <T>(all: T[], one: T) => (all.includes(one) ? all.filter((x) => x !== one) : [...all, one]);

/** Whether a work is shown among those of any of these types. An anime film is among the anime and among the movies, and is still one work. */
export const isOf = (w: Pick<WorkCard, "media_type" | "anime_film">, ...types: MediaType[]) => types.includes(w.media_type) || (w.anime_film && (types.includes("movie") || types.includes("anime")));
export const ofType = (works: WorkCard[], type: Filters["type"]) => (type === "all" ? works : works.filter((w) => isOf(w, type)));
const withTopics = (works: WorkCard[], topics: string[]) => (topics.length ? works.filter((w) => topics.every((x) => w.topics.includes(x))) : works);
const withTags = (works: WorkCard[], tags: string[]) => (tags.length ? works.filter((w) => tags.every((x) => w.tags.includes(x))) : works);
const withStatus = (works: WorkCard[], status: Filters["status"]) => (status === "all" ? works : works.filter((w) => w.status === status));

const inTier = (works: WorkCard[], tier: string | null, s: Settings) => (tier ? works.filter((w) => tierOf(w.score, s)?.key === tier) : works);

export function filterWorks(works: WorkCard[], f: Filters, s: Settings): WorkCard[] {
  const found = inTier(withTags(withTopics(withStatus(ofType(works, f.type), f.status), f.topics), f.tags), f.tier, s);
  return f.sort === "recent" ? found : [...found].sort(ORDER[f.sort]);
}

export function searchWorks(works: WorkCard[], text: string, type: MediaType | "all"): WorkCard[] {
  const wanted = fold(text.trim());
  if (!wanted) return [];
  const found = ofType(works, type).filter((w) => foldedOf(w).all.includes(wanted));
  const starts = (w: WorkCard) => foldedOf(w).title.startsWith(wanted);
  return [...found.filter(starts), ...found.filter((w) => !starts(w))];
}

const top = (works: WorkCard[], names: (w: WorkCard) => string[], limit: number) => {
  const count = new Map<string, number>();
  for (const w of works) for (const x of names(w)) count.set(x, (count.get(x) ?? 0) + 1);
  return [...count].sort(([a, n], [b, m]) => m - n || collator.compare(a, b)).slice(0, limit).map(([x]) => x);
};

export const topTopics = (works: WorkCard[], limit: number) => top(works, (w) => w.topics, limit);

/** The topics to offer as filters: the 14 most common for this type and status. A chosen one never disappears. */
export function topicChoices(works: WorkCard[], f: Filters): string[] {
  const common = topTopics(withStatus(ofType(works, f.type), f.status), 14);
  return [...f.topics.filter((x) => !common.includes(x)), ...common];
}

/** The tags to offer as filters, by the rule of the topics. */
export function tagChoices(works: WorkCard[], f: Filters): string[] {
  const common = top(withStatus(ofType(works, f.type), f.status), (w) => w.tags, 14);
  return [...f.tags.filter((x) => !common.includes(x)), ...common];
}

/** How many works each status would show with this type and these topics. */
export function statusCounts(works: WorkCard[], f: Filters, s: Settings): Record<Status | "all", number> {
  const found = inTier(withTags(withTopics(ofType(works, f.type), f.topics), f.tags), f.tier, s);
  const count = { all: found.length, planned: 0, in_progress: 0, finished: 0, dropped: 0 };
  for (const w of found) count[w.status]++;
  return count;
}

export function statusName(s: Status, type: MediaType | "all"): string {
  if (type === "all" || (s !== "in_progress" && s !== "finished")) return t.status[s];
  return t.verbs[KINDS[type].verb][s === "finished" ? "done" : "doing"];
}

/** What a work is, in a word or two. */
export const typeName = (w: Pick<WorkCard, "media_type"> & Partial<Pick<WorkCard, "anime_film">>) => (w.anime_film ? t.animeFilm : t.types[w.media_type].one);
/** "Movie, 2018", or only "Movie" without a year. */
export const workMeta = (w: Parameters<typeof typeName>[0] & Pick<WorkCard, "year">) => [typeName(w), w.year].filter(Boolean).join(", ");

/** A work among suggestions: "Dune (Book, 1965)". */
export const optionOf = (w: Pick<WorkCard, "title"> & Parameters<typeof workMeta>[0]) => t.calendar.form.option(w.title, workMeta(w));
/** The work that a text says: the one chosen from the suggestions, or a title that only one of them has. `was`: of two that read the same, the one it already was. */
export function workNamed(text: string, works: WorkCard[], was?: number | null): WorkCard | null {
  const typed = text.trim().toLowerCase();
  const same = works.filter((w) => w.title.toLowerCase() === typed);
  const named = works.filter((w) => optionOf(w).toLowerCase() === typed);
  return named.find((w) => w.id === was) ?? named[0] ?? (same.length === 1 ? same[0] : null);
}

/** A color from Rust, safe to put in a style only when it is `#rrggbb`. */
export const colorOf = (c: string | null | undefined) => (c && /^#[0-9a-f]{6}$/.test(c) ? c : undefined);

/** The first topics of a work, as many as the settings ask for (a card takes 3 at most); the table of the library shows 3. */
export const workTopics = (w: WorkCard, limit = 3) => w.topics.slice(0, limit).join(", ");
