// Mirrors the structs that cross the bridge. Field names and spellings are the Rust ones (snake_case).
// Dates are local days written "YYYY-MM-DD". Option<T> is T | null.

export type MediaType = "movie" | "series" | "anime" | "manga" | "book" | "comic" | "music" | "game" | "podcast" | "audiobook" | "board_game" | "video";
/** Where a work is in its release. */
export type Release = "upcoming" | "running" | "ended";
export type Status = "planned" | "in_progress" | "finished" | "dropped";
export type ScoreFormat = "ten" | "hundred" | "percent" | "letters" | "stars";
export type Base = "dark" | "light";
export type Font = "segoe" | "bahn" | "sitka" | "mono";
export type Density = "comfortable" | "compact";
export type Side = "left" | "right";
export type Brand = "name" | "logo" | "both" | "off";
export type DateFormat = "long" | "long_month_first" | "iso" | "day_first" | "month_first";
export type Clock = "h24" | "h12";

export interface NewWork {
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  synopsis: string;
  topics: string[];
  status: Status;
  finished_on: string | null;
  /** "Today": Rust takes the day and the time from its own clock, and does not read `finished_on`. */
  finished_now: boolean;
}

export interface WorkEdit {
  title: string;
  year: number | null;
  creator: string;
  synopsis: string;
  topics: string[];
}

export interface Pass {
  id: number;
  started_on: string | null;
  finished_on: string | null;
  /** Progress of this pass, in the unit of the type. */
  done: number;
}

export interface Work {
  id: number;
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  synopsis: string;
  cover: string | null;
  /** The wide picture at the top of its page, chosen by the person. */
  banner: string | null;
  status: Status;
  score: number | null;
  review: string;
  topics: string[];
  /** In alphabetical order. */
  tags: string[];
  passes: Pass[];
  added_on: string;
  /** How many there are, when known. */
  total: number | null;
  /** The Source it came from; null when made by hand. */
  source: string | null;
  original_title: string | null;
  release: Release | null;
  /** The latest aired episode or available chapter, as the Source wrote it. */
  latest: string | null;
  /** In the order they were saved. */
  ratings: ExternalRating[];
  /** The day of the last fetch from its Sources. */
  fetched_on: string | null;
  cast: Shown<Person[]> | null;
  crew: Shown<Person[]> | null;
  watch: Shown<Watch> | null;
  trailer: Shown<Trailer> | null;
  facts: Shown<Fact[]> | null;
  popularity: Shown<Popularity> | null;
  parts: Part[];
}

export type PartUnit = "episode" | "volume" | "act" | "chapter" | "issue" | "track";

/** A piece of a work, with a score of its own. A work with no seasons has everything in season 1; season 0 is the specials. */
export interface Part {
  unit: PartUnit;
  season: number;
  number: number;
  title: string;
  aired_on: string | null;
  /** What the public gave it, out of 10. */
  rating: number | null;
  /** Who told of it; null when the person did. */
  source: string | null;
  score: number | null;
  review: string;
}

/** A section from a Source, with the Source that gave it and the day. */
export interface Shown<T> {
  source: string;
  fetched_on: string;
  data: T;
}

/** One of the cast or of the crew: `role` is the character, or the jobs. `photo` is an address only Rust downloads (see `searchThumb`). */
export interface Person {
  name: string;
  role: string;
  photo: string | null;
}

export type OfferKind = "stream" | "free" | "rent" | "buy";

export interface Offer {
  kind: OfferKind;
  name: string;
  logo: string | null;
}

/** Where to watch in one country, a code like "BR". */
export interface Watch {
  country: string;
  offers: Offer[];
}

export interface Trailer {
  url: string;
  name: string;
}

export interface Fact {
  key: string;
  value: string;
}

export interface Popularity {
  rank: number | null;
  members: number | null;
}

export interface ExternalRating {
  origin: string;
  value: number;
  /** 5, 10 or 100. */
  out_of: number;
  shown: string;
  votes: number | null;
  via: string | null;
  fetched_on: string;
}

export interface WorkCard {
  id: number;
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  /** Only searched, never drawn on the card. */
  original_title: string | null;
  cover: string | null;
  status: Status;
  score: number | null;
  topics: string[];
  tags: string[];
  changed_at: string;
  /** The latest day a pass of the work was finished. */
  finished_on: string | null;
  /** Progress of the newest pass. */
  done: number;
  total: number | null;
  release: Release | null;
  latest: string | null;
}

/** `color` is "#rrggbb" in lowercase, or null. */
export interface Tag {
  name: string;
  color: string | null;
}

/** `work_ids` are in the order of the collection, and include works of types that are turned off. */
export interface CollectionCard {
  id: number;
  name: string;
  description: string;
  work_ids: number[];
}

export interface Tier {
  key: string;
  name: string;
  min: number;
  color: string;
}

/** One entry of a reorderable, hideable list. */
export interface Slot {
  key: string;
  shown: boolean;
}

/** Colors are "#rrggbb" in lowercase; the optional ones are derived from the base when null. */
export interface Colors {
  background: string;
  panel: string;
  text: string;
  accent: string;
  sidebar: string | null;
  raised: string | null;
  border: string | null;
  text_muted: string | null;
  text_on_accent: string | null;
}

export interface MyTheme {
  name: string;
  base: Base;
  colors: Colors;
}

export interface Settings {
  score_format: ScoreFormat;
  /** "system", a preset key, or "my:<name>" of one of `my_themes`. */
  theme: string;
  my_themes: MyTheme[];
  tiers: Tier[];
  joke_tier: boolean;
  backup_folder: string | null;
  font: Font;
  text_size: number;
  density: Density;
  corners: number;
  cover_size: number;
  card_topics: number;
  menu_side: Side;
  brand: Brand;
  menu_top: Slot[];
  menu_types: Slot[];
  home_rows: Slot[];
  /** The sections of the work page, in order; see `SectionKey`. */
  work_sections: Slot[];
  /** What manga and books are scored by. */
  read_by: "volumes" | "chapters";
  date_format: DateFormat;
  clock: Clock;
  /** 0 is Sunday. */
  week_start: number;
  /** Sources turned off. */
  sources_off: string[];
  /** Whether search shows adult results. */
  show_adult: boolean;
  /** Per Media Type, the Sources that serve it, in the order they answer. */
  source_order: Record<MediaType, string[]>;
  /** Whether the Catalogs that were downloaded renew themselves when their period is over. */
  catalog_refresh: boolean;
  /** Whether the IMDb Catalog is downloaded with the cast (1.1 GB more). */
  imdb_cast: boolean;
  /** Catalogs the app already offered to download. */
  catalogs_offered: string[];
  /** Whether works from a Source are checked in the background when the app opens. */
  check_at_open: boolean;
  /** The country whose places to watch a work keeps: two capital letters, like "BR". */
  watch_country: string;
}

export interface Boot {
  problem: string | null;
  backup_problem: string | null;
  covers_dir: string;
  version: string;
}

export type Period = "this_year" | "last_12" | "all" | { year: number };

export interface Highlight {
  work: WorkCard;
  on: string | null;
  times: number | null;
}

export interface Bucket {
  /** The first day of the month, or of the year when `by_year`. */
  start: string;
  /** [id, title, score] of each finish. */
  works: [number, string, number | null][];
  last_year: number;
}

export interface Group {
  /** A type is its database spelling ("board_game"); a decade reads "1990s". */
  name: string;
  scores: number[];
}

export interface Stats {
  /** Newest first. */
  years: number[];
  finished_by_type: [MediaType, number][];
  numbers: {
    finished: number;
    finished_before: number | null;
    average: number | null;
    average_before: number | null;
    active_days: number;
    streak: number;
    best_streak: number;
    /** 0 is Sunday. */
    busiest_weekday: number | null;
  };
  highlights: { first: Highlight | null; last: Highlight | null; highest: Highlight | null; lowest: Highlight | null; year_ago: Highlight | null; most_times: Highlight | null };
  days: [string, number][];
  months: Bucket[];
  by_year: boolean;
  /** Weekday (Sunday is 0) by hour. */
  when: number[][];
  /** 101 counts: how many works got each score. */
  scores: number[];
  /** Each scored work with a day, oldest first. */
  timeline: { id: number; title: string; score: number; on: string }[];
  groups: { topics: Group[]; creators: Group[]; types: Group[]; decades: { decade: number; scores: number[] }[] };
  pile: { planned: number; in_progress: number; finished: number; dropped: number; months_to_clear: number | null; drop_rate: number | null };
}

export type JournalKind = "finished" | "dropped" | "scored" | "reviewed" | "progress" | "planned";

export interface JournalEntry {
  work_id: number;
  title: string;
  media_type: MediaType;
  cover: string | null;
  kinds: JournalKind[];
  ticket: boolean;
  score: number | null;
  done: number | null;
  total: number | null;
  /** HH:MM, or null for an old event. */
  at: string | null;
  review: string | null;
}

export interface JournalDay {
  /** YYYY-MM-DD. */
  day: string;
  entries: JournalEntry[];
}

/** What Rust reports for each Source the app uses. */
export interface SourceState {
  id: string;
  types: MediaType[];
  needs_key: boolean;
  key_saved: boolean;
  on: boolean;
  checked_at: string | null;
  problem: string | null;
  auth_failed: boolean;
}

/** How a saved key's test call went: `Odd` carries the code the Source answered with. */
export type Saved = "Ok" | "NoAnswer" | { Odd: number };

/** A search result of a Source. Only Rust downloads `thumb` (see `searchThumb`). */
export interface Found {
  source: string;
  code: string;
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  thumb: string | null;
  adult: boolean;
  /** Japanese animation that came from a film or a series. */
  anime_like: boolean;
}

/** `source` is the Source that answered; null when no Source of the type is ready. */
export interface SearchReply {
  source: string | null;
  /** The Source's Catalog, on this computer, answered. */
  catalog: boolean;
  found: Found[];
  /** The works of the list that the answer found, each once. They are not in `found`. */
  in_list: number[];
  /** The live Source has another page, for `searchMore`. */
  more: boolean;
  /** Every Source this answer asked, in order: a Catalog as `catalog:<id>`, a live Source as `<id>`. The next ask skips them. */
  asked: string[];
}

/** The popular works of a type. `source`: who gave `found`, or who failed; null when no Source of the type has a list and no Catalog can give one. */
export interface DiscoverReply {
  source: string | null;
  /** The Source's Catalog, on this computer, answered: `found` is the whole list, the best known first, and there is no other page. */
  catalog: boolean;
  /** Works that are in the list too. */
  found: Found[];
  /** The live Source has another page. */
  more: boolean;
  /** The Source whose Catalog knows the works of the type by votes, for `bestKnown`. */
  titles: string | null;
  /** Why the Source gave nothing, in a sentence. */
  problem: string | null;
}

/** A result as its page shows it, before the person decides. Nothing of it is in the list. */
export interface Preview {
  /** As it would be added, with `id` 0 and no `cover`. Null when `listed`. */
  work: Work | null;
  /** The work of the list that the result already is. */
  listed: number | null;
  /** Its cover, for `thumbUrl`. */
  cover: string | null;
  missed: string[];
}

export interface Added {
  id: number;
  /** The work was already in the list: nothing was added. */
  existing: boolean;
  /** The Sources that would have filled gaps but did not answer. */
  missed: string[];
}

export interface Installed {
  bytes: number;
  /** `YYYY-MM-DDTHH:MM:SS`. */
  built_at: string;
  cast: boolean;
}

/** `done` and `total` are of the current file of the current step; a percent needs a known total. */
export interface JobView {
  step: "waiting" | "download" | "read" | "index" | "stopping";
  done: number;
  total: number | null;
}

export interface CatalogState {
  id: string;
  installed: Installed | null;
  /** On disk of its files, finished or not. */
  partial_bytes: number;
  /** Any file of this Catalog is on disk, whatever its age or cast choice. */
  on_disk: boolean;
  download_bytes: number;
  need_bytes: number;
  job: JobView | null;
  /** How the last job ended, in a sentence. A stop is not a problem. */
  problem: string | null;
  refresh_days: number | null;
}
