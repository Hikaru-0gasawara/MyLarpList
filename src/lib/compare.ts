import { formatScore } from "./score";
import { t } from "./strings";
import type { ExternalRating, MediaType, ScoreFormat, Work } from "./types";

/** Whose rating stands for most people, first choice first. */
export const PUBLIC: Partial<Record<MediaType, string[]>> = { movie: ["imdb", "tmdb"], series: ["imdb", "tvmaze", "tmdb"], anime: ["myanimelist", "kitsu"], manga: ["myanimelist", "mangaupdates", "mangadex"], book: ["openlibrary"] };
export const CRITICS = ["rotten_tomatoes", "metacritic"];

/** The first origin of PUBLIC the work has. */
export const publicRating = (w: Pick<Work, "media_type" | "ratings">): ExternalRating | null =>
  (PUBLIC[w.media_type] ?? []).map((o) => w.ratings.find((r) => r.origin === o)).find(Boolean) ?? null;

export const toHundred = (r: Pick<ExternalRating, "value" | "out_of">) => Math.round((r.value * 100) / r.out_of);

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
    sentence: Math.abs(d) <= 5 || you === they ? s.agree : s.differ(s.youSay[you], s.theySay[they]),
    gap: f === "letters" || f === "stars" ? null : d === 0 ? s.same : s.gap(formatScore(Math.abs(d), f), d > 0),
  };
}

/** `rt`: the Rotten Tomatoes percentage. Critics liked it above 60; like or unlike you only when you liked it or did not. */
export function criticsSentence(score: number | null, rt: number): string {
  const you = score === null ? 2 : row(score, YOU);
  return t.work.scores.critics(rt, you === 2 ? null : (you < 2) === (rt > 60));
}
