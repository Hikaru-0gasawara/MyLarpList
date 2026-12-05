// Mirrors the structs that cross the bridge. Field names and spellings are the Rust ones (snake_case).
// Dates are local days written "YYYY-MM-DD". Option<T> is T | null.

export type MediaType = "movie" | "series" | "anime" | "manga" | "book";
export type Status = "planned" | "in_progress" | "finished" | "dropped";
export type ScoreFormat = "ten" | "hundred" | "percent" | "letters" | "stars";
export type Theme = "system" | "dark" | "light";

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
}

export interface Work {
  id: number;
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  synopsis: string;
  cover: string | null;
  status: Status;
  score: number | null;
  review: string;
  topics: string[];
  passes: Pass[];
  added_on: string;
}

export interface WorkCard {
  id: number;
  media_type: MediaType;
  title: string;
  year: number | null;
  creator: string;
  cover: string | null;
  status: Status;
  score: number | null;
  topics: string[];
  changed_at: string;
}

export interface Tier {
  key: string;
  name: string;
  min: number;
  color: string;
}

export interface Settings {
  score_format: ScoreFormat;
  theme: Theme;
  tiers: Tier[];
  joke_tier: boolean;
  backup_folder: string | null;
}

export interface Boot {
  problem: string | null;
  backup_problem: string | null;
  covers_dir: string;
}
