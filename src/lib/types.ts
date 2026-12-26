// Mirrors the structs that cross the bridge. Field names and spellings are the Rust ones (snake_case).
// Dates are local days written "YYYY-MM-DD". Option<T> is T | null.

export type MediaType = "movie" | "series" | "anime" | "manga" | "book" | "comic" | "music" | "game" | "podcast" | "audiobook" | "board_game" | "video";
/** Where a work is in its release. */
export type Release = "upcoming" | "running" | "ended";
export type Status = "planned" | "in_progress" | "finished" | "dropped";
/** What tries a score, drops the one being tried, and stores one. ScoreInput is one, for the big scores that stand apart from it. */
export type Scorer = { trying: (v: number) => void; back: () => void; save: (v: number | null) => void };
export type ScoreFormat = "ten" | "hundred" | "percent" | "letters" | "stars";
export type Base = "dark" | "light";
export type Font = "segoe" | "bahn" | "sitka" | "mono";
export type Density = "comfortable" | "compact";
/** Whether what is on the screen moves. `windows`: as its own setting of animation effects says. */
export type Motion = "on" | "windows" | "off";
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
  /** How long it took, when the person says so. */
  minutes: number | null;
}

/** Minutes that are known, and minutes that are an Estimate. */
export interface Spent {
  minutes: number;
  estimated: number;
}

export interface Work {
  id: number;
  media_type: MediaType;
  /** It is also among the works of the other type, movie or anime. */
  anime_film: boolean;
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
  /** The time of every pass. */
  spent: Spent;
  added_on: string;
  /** How many there are, when known. */
  total: number | null;
  /** How many volumes a manga has, or has so far. */
  volumes: number | null;
  /** The page of Wikipedia the synopsis is from. */
  article: string | null;
  /** How many Notes the person wrote on it. */
  notes: number;
  /** The Source it came from; null when made by hand. */
  source: string | null;
  /** Its code at each Source that knows it. */
  codes: [string, string][];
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
  /** The volumes of a manga, as a list has them, with the days they came out in each edition. */
  listed: Shown<Volume[]> | null;
  /** The edition the person follows. */
  edition: Edition | null;
  /** How many volumes of an edition are out, as the person typed it. */
  volumes_out: [Edition, number][];
  /** The works that the person linked to it. */
  links: number[];
  /** The last day of a movie in theaters, as the person writes it. */
  theaters_until: string | null;
}

/** The first one, in the country of the work, and those of Brazil, of Portugal and in English. */
export type Edition = "original" | "br" | "pt" | "en";
/** Each day is "2026-12-23", "2026-12" or "2026", or null when nobody wrote it. */
export type Volume = { number: number } & Record<Edition, string | null>;

/** A work of the list that a person is in, and what they do there. `cast`: the role is a character, not a job. */
export interface Credit {
  id: number;
  role: string;
  cast: boolean;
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
  /** The person has this volume on the shelf. */
  owned: boolean;
}

/** When more of a work comes out, as the person knows it. The days and the hour are those of `zone`. */
export interface Rule {
  work_id: number | null;
  /** Empty with a work, which has its own. */
  title: string;
  repeat: "weekly" | "every" | "once";
  /** 0 is Sunday. */
  weekdays: number[];
  every_days: number | null;
  /** HH:MM; null is the whole day. */
  time: string | null;
  zone: string;
  starts_on: string;
  ends_on: string | null;
  /** What came before this day stays. Rust writes today in a new pause. */
  paused_on: string | null;
  /** The day it comes back, which counts. */
  paused_until: string | null;
}

export interface Schedule extends Rule {
  id: number;
}

/** An episode or an issue with a day. `at`: the exact moment in UTC, when the Source told it. */
export interface PartDate {
  work_id: number;
  unit: PartUnit;
  season: number;
  number: number;
  on: string;
  at: string | null;
  source: string;
}

/** The Schedules, and the dates the Sources gave. */
export interface CalendarDates {
  schedules: Schedule[];
  parts: PartDate[];
  releases: { work_id: number; on: string; source: string }[];
  /** The anime on the air: one episode a week after `airs` ("2026-10-04" or "2026-10-04T00:30", in Japan), until `until` when it is known. */
  airing: { work_id: number; airs: string; until: string | null; source: string }[];
  /** The last day of a movie in theaters, as the person wrote it. */
  theaters: { work_id: number; on: string }[];
}

export interface Note {
  id: number;
  title: string;
  /** Its board, as `board.ts` writes it. */
  body: string;
  /** `YYYY-MM-DDTHH:MM:SS`. */
  changed_at: string;
}

/** A Canvas in the list of them, which has the one opened last first. Opened, it is read as a Note is. */
export interface Sheet {
  id: number;
  title: string;
  work_ids: number[];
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
  /** The seal of Rotten Tomatoes: Certified Fresh, or Verified Hot of its audience. */
  certified?: boolean;
}

export interface WorkCard {
  id: number;
  media_type: MediaType;
  anime_film: boolean;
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
  /** Whose rating, and what it is out of 100. Those with few votes are left out. */
  rated: [origin: string, percent: number][];
  /** Minutes: of one episode, or of the whole of what has none. */
  runtime: number | null;
  /** The Folders it is in, one for each place at most. */
  folders: number[];
}

/** `color` is "#rrggbb" in lowercase, or null. */
export interface Tag {
  name: string;
  color: string | null;
}

/** One that stands among the works of a type, or among everything without one. `icon`: a drawing of `Icon.svelte`, or a letter or an emoji. Without its own icon, color or cover, it is drawn from its type, the theme and what is in it. */
export interface Folder {
  id: number;
  media_type: MediaType | null;
  name: string;
  icon: string | null;
  color: string | null;
  cover: string | null;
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
  motion: Motion;
  menu_side: Side;
  /** Whether the menu is out of sight, so that the page has its room too. */
  menu_hidden: boolean;
  brand: Brand;
  menu_top: Slot[];
  menu_types: Slot[];
  home_rows: Slot[];
  /** The sections of the work page, in order; see `SectionKey`. */
  work_sections: Slot[];
  /** What manga and books are scored by. */
  read_by: "volumes" | "chapters";
  /** Whether the name of an episode is hidden until it was seen once. */
  hide_unseen: boolean;
  date_format: DateFormat;
  clock: Clock;
  /** 0 is Sunday. */
  week_start: number;
  /** "1h 30m" or "90 min". */
  duration: "hours" | "minutes";
  /** What the Estimates of Time Spent suppose. */
  words_per_page: number;
  words_per_minute: number;
  chapter_minutes: number;
  issue_minutes: number;
  /** Sources turned off. */
  sources_off: string[];
  /** The External Ratings the person does not want to see, by origin. */
  ratings_off: string[];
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
  /** Whether the Calendar shows what comes out besides the works in the list, and the types it shows nothing of. */
  releases: boolean;
  releases_off: MediaType[];
  /** Whether it shows the dates of the works that are planned. */
  calendar_planned: boolean;
  /** The city whose cinemas are looked at, like "São Paulo, SP", and the chains (by name) and cinemas (by code) the person goes to: none is every one of the city. */
  cinema_city: string | null;
  cinemas: string[];
  /** Whether Discover and the Home suggest works, and whether those with a warning are among them. */
  suggestions: boolean;
  warned: boolean;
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

/** What was done with a work in the stretch: finishes, days, the minutes that are known, those that are an Estimate besides them, and how much of what the type counts. */
export interface Seen {
  id: number;
  times: number;
  days: number;
  minutes: number | null;
  estimated: number;
  done: number;
}

export type Job = "director" | "writer" | "cast" | "musician" | "artist" | "composer" | "developer" | "designer" | "narrator";

/** Someone of the works of the stretch. `source`: whose photo it is. */
export interface Talent {
  job: Job;
  name: string;
  source: string | null;
  photo: string | null;
  works: number[];
}

/** Days in a row with something done, by the first and the last of them. `current` is of now, `best` is the longest of the stretch. */
export interface Streak {
  current: [from: string, to: string] | null;
  best: [from: string, to: string] | null;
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
    /** The days of the stretch that went by, the quiet ones too. */
    days: number;
    active_days: number;
    streak: Streak;
    /** 0 is Sunday. */
    busiest_weekday: number | null;
  };
  /** The types that have one, the longest of now first. */
  streaks: [MediaType, Streak][];
  highlights: { first: Highlight | null; last: Highlight | null; highest: Highlight | null; lowest: Highlight | null; year_ago: Highlight | null; most_times: Highlight | null };
  days: [string, number][];
  months: Bucket[];
  by_year: boolean;
  /** Weekday (Sunday is 0) by hour. */
  when: number[][];
  /** 101 counts: how many works got each score. */
  scores: number[];
  /** The works of those scores. */
  scored: number[];
  /** Each scored work with a day, oldest first. */
  timeline: { id: number; title: string; score: number; on: string }[];
  groups: { topics: Group[]; creators: Group[]; types: Group[]; decades: { decade: number; scores: number[] }[] };
  pile: { planned: number; in_progress: number; finished: number; dropped: number; months_to_clear: number | null; drop_rate: number | null };
  /** Those with more days first. */
  seen: Seen[];
  /** Forty of each job at most, those with more works first. */
  people: Talent[];
  /** The series with three scored seasons or more, of all time. */
  seasons: { id: number; scores: [season: number, score: number][] }[];
  /** The works linked by the person, two by two. */
  links: [number, number][];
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
/** What came of one key of a file: how it was saved, or why it was not. */
export interface KeyRead {
  source: string;
  saved: Saved | null;
  problem: string | null;
}

/** A search result of a Source. Only Rust downloads `thumb` (see `searchThumb`). */
/** What came out of the files of other services (see `import/job.rs`). */
export interface ImportState {
  /** Their names. */
  services: string[];
  works: number;
  /** How many were looked for, and whether the search goes on. */
  done: number;
  looking: boolean;
  /** Why some were not found, when a Source failed. */
  problem: string | null;
  left: ImportLeft[];
  /** How many days the files say only in part. */
  vague: number;
  lists: number;
  tags: number;
}
/** What did not come in, and why. */
export interface ImportLeft {
  title: string;
  why: string;
}
/** A work that a row may be. `work_id`: it is in the list already. */
export interface ImportMatch {
  work_id: number | null;
  found: Found;
  /** It has the title of the file. */
  exact: boolean;
}
/** A work of the files, to review. `sure`: the first of `found` is the one. `looked`: everything that could tell was asked. */
export interface ImportLine {
  title: string;
  /** False: the file gives only a number, which is in the place of the title. */
  named: boolean;
  year: number | null;
  creator: string;
  media_type: MediaType;
  status: Status | null;
  score: number | null;
  times: number;
  last: string | null;
  found: ImportMatch[];
  sure: boolean;
  looked: boolean;
}
/** What the person says of a line: left out, added by hand, or the match in that place. */
export type ImportPick = "out" | "hand" | { one: number };
/** `plans`: works that are only planned take the Status of the file. `unsaid`: the Status when the file gives none. */
export interface ImportOptions {
  lists: boolean;
  tags: boolean;
  plans: boolean;
  unsaid: Status;
}
export interface ImportReport {
  added: number;
  filled: number;
  same: number;
  left: ImportLeft[];
  /** What the list says in another way than the file, and stays. */
  kept: ImportLeft[];
  /** What the files had that was no work to review, and what else there is to know of them. */
  unread: ImportLeft[];
  /** How many wait for the key of each Source, by its name. */
  waiting: [string, number][];
  backup: string;
  /** Nothing completes the new works by itself. */
  check_off: boolean;
}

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
  /** The topics of the app it has, when its Source says them in a list. */
  topics?: string[];
  /** The day it came out, or comes out: `YYYY-MM-DD`. */
  on?: string | null;
}

/** A work that may be suggested. `because`: the liked works that a Source takes it for alike to. */
export type Candidate = Found & { because: number[] };

/** The queue at the top of Discover (see `queue.ts`). */
export interface Queue {
  made_on: string;
  items: Candidate[];
  /** How many were seen. */
  at: number;
  /** The ones passed over, by "source/code", and the day of it. */
  skipped: Record<string, string>;
}

/** What Rust keeps for a day of a type. `asked_at`: null when no Source could be asked yet. */
export interface Suggested {
  asked_at: string | null;
  found: Candidate[];
  problem: string | null;
}
export interface ReleaseList {
  kind: "new" | "soon" | "chapters";
  source: string;
  found: Found[];
}
export interface Releases {
  asked_at: string | null;
  lists: ReleaseList[];
  problem: string | null;
}

/** One thing that comes out, in the list or not, with its day in `on` (see `dated::Out` in Rust). `kind`: "work", "early" (early access), "abroad" (its first day anywhere), "season" or "volume", with their number in `part`; in the list of a season, the format of its Source ("tv", "manhwa") or "continuing". */
export type Out = Found & {
  kind: string;
  part: string | null;
  /** The very moment in UTC, when it is known. */
  at: string | null;
  /** Of an anime with an episode a week, and until when, as in its facts. */
  airs: string | null;
  until: string | null;
  /** The title of a movie where it is from. */
  original: string | null;
};
/** What Rust keeps of some days, or of a season. `asked_at`: null when no Source could be asked yet. */
export interface Released {
  asked_at: string | null;
  out: Out[];
  problem: string | null;
}

/** A cinema of Brazil. `chain`: none of one that stands alone. `told`: the last day it told of. */
export interface Cinema {
  id: string;
  name: string;
  chain: string | null;
  city: string;
  district: string;
  told: string;
}
/** A cinema that the person writes, as it tells nobody what it shows. `city`: null when it is there in every one. `works`: the movies that the person says are in it. */
export interface OwnCinema {
  id: number;
  name: string;
  country: string;
  city: string | null;
  works: number[];
}
/** What the cinemas of a city showed in the last week that each told of. `left`: a week before it, and no more. `year`: no movie is newer than it. `until`: the last day that most cinemas told of; null before the first read. */
export interface Playing {
  asked_at: string | null;
  until: string | null;
  cities: string[];
  cinemas: Cinema[];
  movies: { title: string; original: string | null; year: number | null; at: { cinema: string; last: string; left: boolean }[] }[];
  problem: string | null;
}

/** "New for you": what came of a work after the person finished it. `found`: the sequel, which is not in the list. */
export interface News {
  id: number;
  work_id: number;
  said: string;
  found_on: string;
  found: Found | null;
}

/** What the list of a type is narrowed to. `decade` is its first year. */
export interface Narrow {
  best: boolean;
  topic: string | null;
  decade: number | null;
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
  /** Why the Source did not answer. */
  problem?: string;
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
  /** What the list may be narrowed to, said with the first page of what is popular. */
  topics?: string[];
  best?: boolean;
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
