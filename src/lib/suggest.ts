import { mixed } from "./home";
import { ofType } from "./library";
import type { Candidate, MediaType, WorkCard } from "./types";

// What Discover suggests, from the scores of the person alone. Rust brings the candidates once a day; the order, the reasons and the warnings are made here, so that a new score changes them at once.

/** The scores that say "liked", "not liked", and neither. */
export const LIKED = 80;
const LOW = 59;
const MIDDLE = 65;
/** A work dropped without a score counts as this one. */
const DROPPED = 50;
/** As many works of no weight as each topic starts with: one score alone says little. */
const PULL = 2;
const RECENT_DAYS = 90;
/** What a candidate gains when a Source takes it for alike to a liked work. */
const ALIKE = 10;
/** Scored works that suggestions need. */
export const FEWEST = 3;
/** Of the suggestions, at most one in so many has a warning. */
const ONE_IN = 5;

/** The topics that say little of a work: thousands share each. */
const BROAD = new Set(["Action", "Adventure", "Comedy", "Drama", "Fantasy", "Horror", "Mystery", "Romance", "Sci-fi", "Thriller", "Crime", "History", "War", "Western", "Musical", "Documentary", "Family", "Sports", "Slice of life"]);

type Scored = WorkCard & { score: number };
const scoredOf = (works: WorkCard[]) => works.filter((w): w is Scored => w.score !== null).sort((a, b) => b.score - a.score);
export const canSuggest = (works: WorkCard[]) => scoredOf(works).length >= FEWEST;

/** What the person thinks of a topic: above zero they like it. `works`: those with a score, the highest first. */
type Taste = { likes: number; works: Scored[] };

export function tastes(works: WorkCard[], today: string): Map<string, Taste> {
  const recent = new Date(Date.parse(today) - RECENT_DAYS * 86_400_000).toISOString().slice(0, 10);
  const sums = new Map<string, { sum: number; weight: number }>();
  for (const w of works) {
    const score = w.score ?? (w.status === "dropped" ? DROPPED : null);
    if (score === null) continue;
    const weight = w.finished_on !== null && w.finished_on >= recent ? 2 : 1;
    for (const topic of w.topics) {
      const s = sums.get(topic) ?? { sum: 0, weight: 0 };
      sums.set(topic, { sum: s.sum + weight * (score - MIDDLE), weight: s.weight + weight });
    }
  }
  const scored = scoredOf(works);
  return new Map([...sums].map(([topic, { sum, weight }]) => [topic, { likes: sum / (weight + PULL), works: scored.filter((w) => w.topics.includes(topic)) }]));
}

/** The topics the person likes, the most first. */
export const likedTopics = (taste: Map<string, Taste>) => [...taste].filter(([, x]) => x.likes > 0).sort(([, a], [, b]) => b.likes - a.likes).map(([topic]) => topic);

/** The liked works of a type, the most first: the candidates start from them. */
export const likedWorks = (works: WorkCard[], type: MediaType) => scoredOf(ofType(works, type)).filter((w) => w.score >= LIKED);

/** The topics that tell a candidate best: the narrow ones first, with room for a broad one. */
export function highlights(topics: string[]): string[] {
  const broad = topics.filter((x) => BROAD.has(x));
  return [...topics.filter((x) => !BROAD.has(x)).slice(0, broad.length ? 2 : 3), ...broad].slice(0, 3);
}

/** `liked`: the best work of the topic, when the person liked one; without it every score there was low. */
export type Warning = { topic: string; low: Scored[]; of: number; liked: Scored | null };

function warningOf(topics: string[], taste: Map<string, Taste>): Warning | null {
  const all = highlights(topics).flatMap((topic): Warning[] => {
    const works = taste.get(topic)?.works ?? [];
    const low = works.filter((w) => w.score <= LOW);
    const liked = works[0]?.score >= LIKED ? works[0] : null;
    // One low score does not condemn a topic.
    return works.length >= 2 && (low.length === works.length || (liked && low.length * 2 > works.length)) ? [{ topic, low, of: works.length, liked }] : [];
  });
  return all.find((w) => !w.liked) ?? all[0] ?? null;
}

/** `because`: the scored works that brought it here, two at most. */
export type Suggestion = { found: Candidate; because: Scored[]; warning: Warning | null };

/** The end of a title that says it is a later season. */
const LATER = /[\s:,-]*\b(?:(?:the )?final season|season (?:[2-9]|\d\d)|(?:[2-9]|\d\d)(?:nd|rd|th) season|part (?:[2-9]|\d\d))\b.*$/i;
/** Whether an anime starts where the person did not get: a later season of one that is not in the list. */
function tooFar(found: Candidate, works: WorkCard[]): boolean {
  const first = found.title.replace(LATER, "");
  return found.media_type === "anime" && first !== found.title && !works.some((w) => w.title.toLowerCase().startsWith(first.toLowerCase()));
}

/** What to suggest of these candidates, best first, each type in turn. Those with a warning come last, and few. One that no liked work speaks for is left out: every suggestion says why it is there. */
export function suggest(candidates: Candidate[], works: WorkCard[], taste: Map<string, Taste>, warned: boolean): Suggestion[] {
  const byId = new Map(scoredOf(works).map((w) => [w.id, w]));
  const all = candidates.filter((c) => !tooFar(c, works)).flatMap((found): (Suggestion & { points: number })[] => {
    const topics = (found.topics ?? []).flatMap((topic) => taste.get(topic) ?? []);
    const alike = found.because.flatMap((id) => byId.get(id) ?? []).filter((w) => w.score >= LIKED);
    const points = (topics.length ? topics.reduce((sum, x) => sum + x.likes, 0) / topics.length : 0) + (alike.length ? ALIKE : 0);
    const warning = warningOf(found.topics ?? [], taste);
    const best = topics.reduce<Taste | null>((a, b) => (b.likes > (a?.likes ?? 0) ? b : a), null)?.works.filter((w) => w.score > MIDDLE) ?? [];
    const because = [...new Set([...alike, ...best, ...(warning?.liked ? [warning.liked] : [])])].slice(0, 2);
    return because.length && (points > 0 || warning) ? [{ found, because, warning, points }] : [];
  });
  const inTurn = (list: typeof all) => {
    const types = new Map<MediaType, typeof all>();
    for (const x of list.sort((a, b) => b.points - a.points)) types.set(x.found.media_type, [...(types.get(x.found.media_type) ?? []), x]);
    return mixed([...types.values()], Infinity);
  };
  const clean = inTurn(all.filter((x) => !x.warning));
  return [...clean, ...(warned ? inTurn(all.filter((x) => x.warning)).slice(0, Math.max(clean.length ? 0 : 1, Math.floor(clean.length / (ONE_IN - 1)))) : [])];
}
