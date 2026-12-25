import { formatScore } from "./score";
import { t } from "./strings";
import type { ExternalRating, MediaType, ScoreFormat, Work, WorkCard } from "./types";

/** Whose rating stands for most people, first choice first: the site that people of each type look at. For games and albums that is the score of the critics. */
export const PUBLIC: Partial<Record<MediaType, string[]>> = {
  // The rest stands in for one that the person does not want to see.
  movie: ["imdb", "rotten_tomatoes_audience", "tmdb", "letterboxd"],
  series: ["imdb", "tvmaze", "rotten_tomatoes_audience", "tmdb"],
  anime: ["myanimelist", "kitsu"],
  manga: ["myanimelist", "mangaupdates", "mangadex", "mangabaka"],
  book: ["openlibrary", "neodb"],
  comic: [],
  music: ["metacritic", "neodb", "musicbrainz"],
  game: ["metacritic", "opencritic", "vndb", "igdb", "steam", "neodb"],
  podcast: ["neodb"],
  board_game: ["boardgamegeek"],
};
export const CRITICS = ["rotten_tomatoes", "metacritic", "opencritic"];
/** The two scores of Rotten Tomatoes, which are shown and turned off together. */
export const CRITICS_AND_AUDIENCE = ["rotten_tomatoes", "rotten_tomatoes_audience"];

const wanted = (type: MediaType, off: string[]) => (PUBLIC[type] ?? []).filter((o) => !off.includes(o));

/** The first origin of PUBLIC the work has. `off`: the ones that the person does not want to see. */
export const publicRating = (w: Pick<Work, "media_type" | "ratings">, off: string[] = []): ExternalRating | null =>
  wanted(w.media_type, off).map((o) => w.ratings.find((r) => r.origin === o)).find(Boolean) ?? null;

/** The same for a card, out of 100. */
export const publicOf = (w: Pick<WorkCard, "media_type" | "rated">, off: string[]): number | null =>
  wanted(w.media_type, off).map((o) => w.rated.find(([origin]) => origin === o)?.[1]).find((p) => p !== undefined) ?? null;

export const toHundred = (r: Pick<ExternalRating, "value" | "out_of">) => Math.round((r.value * 100) / r.out_of);

export type Mood = "good" | "mixed" | "bad";
/** On which side a rating is, where its site draws the line: at 60% for Rotten Tomatoes; Metacritic has a middle, and asks more of a game. */
export function moodOf(r: Pick<ExternalRating, "origin" | "value" | "out_of">, type: MediaType): Mood {
  const n = toHundred(r);
  if (r.origin.startsWith("rotten_tomatoes")) return n >= 60 ? "good" : "bad";
  const [good, mixed] = type === "game" ? [75, 50] : [61, 40];
  return n >= good ? "good" : n >= mixed ? "mixed" : "bad";
}

/** Fewer votes than this say little about what most people think. */
export const fewVotes = (r: ExternalRating) => r.votes !== null && r.votes < 50;

// The fixed levels of version 1, highest first: the row is how many of them a score is under.
const YOU = [90, 80, 60, 40];
const THEY = [80, 70, 60, 40];
const row = (v: number, levels: number[]) => levels.filter((x) => v < x).length;

export function compare(score: number, pub: ExternalRating, f: ScoreFormat): { sentence: string; gap: string | null } | null {
  if (fewVotes(pub)) return null;
  const p = toHundred(pub), d = score - p;
  const you = row(score, YOU), they = row(p, THEY);
  const s = t.work.scores;
  return {
    sentence: Math.abs(d) <= 5 || you === they ? s.agree(CRITICS.includes(pub.origin)) : s.differ(s.youSay[you], s.theySay[they], CRITICS.includes(pub.origin)),
    // In percent the gap is in points, as in hundred: "13% more" would read as a relative change.
    gap: f === "letters" || f === "stars" ? null : d === 0 ? s.same : s.gap(formatScore(Math.abs(d), f === "percent" ? "hundred" : f), d > 0),
  };
}

/** `rt`: the Rotten Tomatoes percentage. The sentence is about the critics who liked it, so its end follows only you: like you when you liked it, unlike you when you did not. */
export function criticsSentence(score: number | null, rt: number): string {
  const you = score === null ? 2 : row(score, YOU);
  return t.work.scores.critics(rt, you === 2 ? null : you < 2);
}
