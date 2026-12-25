import { tierOf } from "./tier";
import { TYPES } from "./library";
import { publicOf } from "./compare";
import { formatScore, stepsOf } from "./score";
import type { Bucket, Group, Job, MediaType, Period, ScoreFormat, Seen, Settings, Spent, Stats, Streak, Talent, Tier, WorkCard } from "./types";

/** The choice of the period control: "this_year", "last_12", "all", or "y:2025". */
export const periodOf = (choice: string): Period => (choice.startsWith("y:") ? { year: Number(choice.slice(2)) } : (choice as Period));

export function addDays(day: string, n: number): string {
  const d = new Date(`${day}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + n);
  return d.toISOString().slice(0, 10);
}

/** The first and last day of the Every day grid: the last 365 days when the period has no end of its own. */
export function gridRange(choice: string, today: string): [string, string] {
  if (choice === "this_year") return [`${today.slice(0, 4)}-01-01`, today];
  if (choice.startsWith("y:")) return [`${choice.slice(2)}-01-01`, `${choice.slice(2)}-12-31`];
  return [addDays(today, -365), today];
}

/** Where the days between two of them fall, from 0 to 100, and five of those days, as far apart as they can be. */
export function spread(from: string, to: string): { of: (day: string) => number; ticks: string[] } {
  const no = (day: string) => Date.parse(`${day}T00:00:00Z`) / 86_400_000;
  const days = no(to) - no(from);
  return {
    of: (day) => (days ? (100 * (no(day) - no(from))) / days : 50),
    ticks: days ? [...new Set([0, 1, 2, 3, 4].map((i) => addDays(from, Math.round((i * days) / 4))))] : [from],
  };
}

/** The average score of each month, or year, that has one, on the middle one of its days. `list` goes from the oldest. */
export function monthlyMeans(list: { on: string; score: number }[], byYear: boolean): [string, number][] {
  const months = new Map<string, typeof list>();
  for (const d of list) {
    const month = d.on.slice(0, byYear ? 4 : 7);
    months.set(month, [...(months.get(month) ?? []), d]);
  }
  return [...months.values()].map((m) => [m[m.length >> 1].on, m.reduce((a, d) => a + d.score, 0) / m.length]);
}

/** How many tiers of darkness a day has, from 1 to 4. */
export const levelOf = (n: number) => (n >= 5 ? 4 : n >= 3 ? 3 : n >= 2 ? 2 : 1);

/** Hour cells: from 1 (lightest) to 4 (darkest), relative to the busiest. */
export const heat = (n: number, max: number) => Math.max(1, Math.ceil((4 * n) / max));

/** The tiers that hold at least one work, in the order of the settings. */
export function tierCounts(scores: number[], s: Settings): { tier: Tier; n: number }[] {
  const counts = new Map<string, number>();
  scores.forEach((n, score) => {
    const key = tierOf(score, s)?.key;
    if (key && n) counts.set(key, (counts.get(key) ?? 0) + n);
  });
  return s.tiers.filter((x) => counts.has(x.key)).map((tier) => ({ tier, n: counts.get(tier.key) as number }));
}

export type Order = "high" | "low" | "split";
export type Row = { name: string; scores: number[]; average: number };

/** The groups with their average, in an order; ten rows at most. */
export function groupRows(groups: Group[], order: Order): Row[] {
  const rows = groups.map((g) => ({ ...g, average: g.scores.reduce((a, b) => a + b, 0) / g.scores.length }));
  const spread = (r: Row) => Math.max(...r.scores) - Math.min(...r.scores);
  const by = { high: (a: Row, b: Row) => b.average - a.average, low: (a: Row, b: Row) => a.average - b.average, split: (a: Row, b: Row) => spread(b) - spread(a) };
  return rows.sort((a, b) => by[order](a, b) || a.name.localeCompare(b.name)).slice(0, 10);
}

const meanOf = (works: WorkCard[]): number | null => {
  const scores = works.flatMap((w) => w.score ?? []);
  return scores.length ? scores.reduce((a, b) => a + b, 0) / scores.length : null;
};
const byScore = (a: WorkCard, b: WorkCard) => (b.score ?? -1) - (a.score ?? -1);

/** A work of the stretch, with what was done with it. */
export type Entry = Seen & { work: WorkCard };
export function entriesOf(seen: Seen[], works: WorkCard[]): Entry[] {
  const of = new Map(works.map((w) => [w.id, w]));
  return seen.flatMap((s) => (of.has(s.id) ? [{ ...s, work: of.get(s.id)! }] : []));
}

export type ContentBy = "score" | "time" | "days";
/** The works that lead the stretch, and by how much. */
export function topContent(list: Entry[], by: ContentBy, most = 6): { work: WorkCard; value: number }[] {
  const value = (e: Entry) => (by === "score" ? e.work.score : by === "time" ? (e.minutes ?? 0) + e.estimated : e.days);
  return list
    .flatMap((e) => (value(e) ? [{ work: e.work, value: value(e)! }] : []))
    .sort((a, b) => b.value - a.value || byScore(a.work, b.work) || a.work.title.localeCompare(b.work.title))
    .slice(0, most);
}

/** The time of all these works. */
export const timeOf = (list: Entry[]): Spent => list.reduce((sum, e) => ({ minutes: sum.minutes + (e.minutes ?? 0), estimated: sum.estimated + e.estimated }), { minutes: 0, estimated: 0 });

export type InterestBy = "topics" | "makers" | "types" | "decades";
/** What a work counts in: its topics, its maker, its type, or the first year of its decade. */
function namesOf(w: WorkCard, by: InterestBy): string[] {
  const names = by === "topics" ? w.topics : by === "makers" ? [w.creator.trim()] : by === "types" ? [w.media_type] : w.year ? [String(Math.floor(w.year / 10) * 10)] : [];
  return [...new Set(names.filter(Boolean))];
}
function groupsOf<T>(list: T[], by: InterestBy, work: (x: T) => WorkCard): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const x of list) for (const name of namesOf(work(x), by)) groups.set(name, [...(groups.get(name) ?? []), x]);
  return groups;
}

const allOf = (x: Spent) => x.minutes + x.estimated;
/** Where the time went, the most first, with the works that took it, the longest first. A work counts in full in each of its topics. */
export function timeBy(list: Entry[], by: InterestBy, most = 12): (Spent & { name: string; works: WorkCard[] })[] {
  const took = (e: Entry) => (e.minutes ?? 0) + e.estimated;
  return [...groupsOf(list.filter(took), by, (e) => e.work)]
    .map(([name, of]) => ({ name, ...timeOf(of), works: of.sort((a, b) => took(b) - took(a)).map((e) => e.work) }))
    .sort((a, b) => allOf(b) - allOf(a) || a.name.localeCompare(b.name))
    .slice(0, most);
}

/** With fewer scores than this, an average is of those works and not of the group: the same as in `stats.rs`. */
const LEAST: Record<InterestBy, number> = { topics: 3, makers: 2, types: 1, decades: 1 };
/** The average score of each group, the highest first. `works` have a score, and the best comes first. */
export function scoreBy(works: WorkCard[], by: InterestBy, most = 12): { name: string; works: WorkCard[]; mean: number }[] {
  return [...groupsOf(works, by, (w) => w)]
    .filter(([, of]) => of.length >= LEAST[by])
    .map(([name, of]) => ({ name, works: of.sort(byScore), mean: meanOf(of)! }))
    .sort((a, b) => b.mean - a.mean || b.works.length - a.works.length || a.name.localeCompare(b.name))
    .slice(0, most);
}

/** The scores in columns, the lowest first: one for each letter or quarter of a star, and for each ten of the other formats. `scores` has 101 counts. `label` is short, for under the column. */
export function scoreSteps(scores: number[], f: ScoreFormat): { from: number; label: string; name: string; n: number }[] {
  const from = [...(stepsOf(f) ?? Array.from({ length: 11 }, (_, i) => 100 - i * 10))].reverse();
  return from.map((low, i) => {
    const high = (from[i + 1] ?? 101) - 1;
    const [a, b] = [formatScore(low, f), formatScore(high, f)];
    const label = f === "stars" ? (low % 20 ? "" : a) : f === "ten" ? String(low / 10) : a;
    return { from: low, label, name: a === b ? a : `${a}–${b}`, n: scores.slice(low, high + 1).reduce((sum, n) => sum + n, 0) };
  });
}

/** How many days a streak has, from its first to its last. */
export const streakDays = (run: Streak["best"]): number => (run ? (Date.parse(run[1]) - Date.parse(run[0])) / 86_400_000 + 1 : 0);

/** A score beside the public one, out of 100. */
export type Beside = { work: WorkCard; they: number; gap: number };
/** The works that were liked more and less than by most people, the widest apart first, and how many were liked about the same: at most 5 points away, as in `compare`. */
export function besidePublic(works: WorkCard[], off: string[]): { more: Beside[]; same: number; less: Beside[] } {
  const all = works.flatMap((work): Beside[] => {
    const they = publicOf(work, off);
    return work.score === null || they === null ? [] : [{ work, they, gap: work.score - they }];
  });
  const more = all.filter((b) => b.gap > 5).sort((a, b) => b.gap - a.gap), less = all.filter((b) => b.gap < -5).sort((a, b) => a.gap - b.gap);
  return { more, same: all.length - more.length - less.length, less };
}

/** The works linked by the person that tell the same story in two ways: of two types, both with a score, the one liked most first. */
export function pairsOf(links: [number, number][], works: WorkCard[], type: MediaType | "all"): [WorkCard, WorkCard][] {
  const of = new Map(works.map((w) => [w.id, w]));
  return links.flatMap(([a, b]): [WorkCard, WorkCard][] => {
    const pair = [of.get(a), of.get(b)];
    if (!pair[0] || !pair[1] || pair[0].media_type === pair[1].media_type || pair.some((w) => w!.score === null)) return [];
    return type === "all" || pair.some((w) => w!.media_type === type) ? [(pair as [WorkCard, WorkCard]).sort(byScore)] : [];
  });
}

/** `name`: a topic, a maker, the key of a type, or the first year of a decade. `works`: the best scored first. `share`: of the works of the stretch, from 0 to 100. */
export type Interest = { name: string; works: WorkCard[]; share: number };
export function topInterests(list: Entry[], by: InterestBy, most = 6): Interest[] {
  return [...groupsOf(list.map((e) => e.work), by, (w) => w)]
    .map(([name, works]) => ({ name, works: works.sort(byScore), share: (100 * works.length) / list.length, mean: meanOf(works) ?? -1 }))
    .sort((a, b) => b.works.length - a.works.length || b.mean - a.mean || a.name.localeCompare(b.name))
    .slice(0, most)
    .map(({ name, works, share }) => ({ name, works, share }));
}

export type LeaderBy = "works" | "score";
/** Someone, with their works of the stretch, the best scored first. */
export type Leader = Talent & { cards: WorkCard[]; mean: number | null };
function leader(person: Talent, list: Entry[]): Leader {
  const cards = list.filter((e) => person.works.includes(e.id)).map((e) => e.work).sort(byScore);
  return { ...person, cards, mean: meanOf(cards) };
}
/** Who leads a job. By score, one good score is luck: whoever has two of them comes before. */
export function leadersOf(people: Talent[], list: Entry[], job: Job, by: LeaderBy, most = 8): Leader[] {
  const scored = (x: Leader) => Math.min(2, x.cards.filter((w) => w.score !== null).length);
  const all = people.filter((p) => p.job === job).map((p) => leader(p, list)).filter((x) => x.cards.length);
  const first = by === "works" ? all : all.filter((x) => x.mean !== null).sort((a, b) => scored(b) - scored(a));
  return first
    .sort((a, b) => (by === "works" ? b.cards.length - a.cards.length : scored(b) - scored(a)) || (b.mean ?? -1) - (a.mean ?? -1) || a.name.localeCompare(b.name))
    .slice(0, most);
}
/** Who the page opens on: the one with the most works, when they have two or more, else a maker of the best scored one. */
export function featuredOf(people: Talent[], list: Entry[]): Leader | null {
  const all = people.map((p) => leader(p, list)).filter((x) => x.cards.length);
  const best = topContent(list, "score", 1)[0]?.work.id;
  const often = all.filter((x) => x.cards.length > 1);
  const from = often.length ? often : all.filter((x) => x.job !== "cast" && x.cards.some((w) => w.id === best));
  return from.sort((a, b) => b.cards.length - a.cards.length || (b.mean ?? -1) - (a.mean ?? -1) || Number(!!b.photo) - Number(!!a.photo))[0] ?? null;
}

/** What was finished in a month, or a year, and what stood out in it. `name`: the topic or the type it is told by. */
export type Chapter = { start: string; n: number; types: [MediaType, number][]; works: WorkCard[]; kind: "busiest" | "topic" | "back" | "title"; name: string };

const countTypes = (works: WorkCard[]): [MediaType, number][] =>
  TYPES.map((type): [MediaType, number] => [type, works.filter((w) => w.media_type === type).length]).filter(([, n]) => n).sort((a, b) => b[1] - a[1]);

/** The newest first; a month with nothing has no chapter. */
export function storyOf(months: Bucket[], works: WorkCard[]): Chapter[] {
  const of = new Map(works.map((w) => [w.id, w]));
  const all = months.map((m) => ({ start: m.start, finished: m.works.flatMap(([id]) => of.get(id) ?? []) }));
  const most = Math.max(...all.map((m) => m.finished.length), 0);
  const once = all.filter((m) => m.finished.length === most).length === 1 && all.filter((m) => m.finished.length).length > 1;
  const last = new Map<MediaType, number>(); // where each type was finished before
  return all
    .flatMap(({ start, finished }, i): Chapter[] => {
      const n = finished.length;
      if (!n) return [];
      const list = [...new Set(finished)].sort(byScore);
      const types = countTypes(finished);
      const [topic] = topInterests(list.map((work) => ({ id: work.id, times: 1, days: 1, minutes: null, estimated: 0, done: 0, work })), "topics", 1);
      const back = types.find(([type]) => i - (last.get(type) ?? i) > 2);
      types.forEach(([type]) => last.set(type, i));
      const [kind, name]: [Chapter["kind"], string] =
        once && n === most && n > 2 ? ["busiest", ""] : topic && topic.works.length > 2 && topic.share >= 50 ? ["topic", topic.name] : back ? ["back", back[0]] : ["title", list[0].title];
      return [{ start, n, types, works: list, kind, name }];
    })
    .reverse();
}

/** A column of a chart. `parts` stack from the bottom. */
export type Column = { key: string; label: string; tip: string; parts: { key: string; n: number; color?: string }[] };

export type TrendBy = "months" | "weekdays" | "hours";
/** How much was done in each month, weekday (Sunday is 0) or hour. */
export function trendOf(stats: Pick<Stats, "days" | "when">, by: TrendBy): [string, number][] {
  if (by === "hours") return Array.from({ length: 24 }, (_, h) => [String(h), stats.when.reduce((sum, day) => sum + day[h], 0)]);
  const sums = new Map<string, number>();
  if (by === "weekdays") for (let d = 0; d < 7; d++) sums.set(String(d), 0);
  for (const [day, n] of stats.days) {
    const key = by === "months" ? day.slice(0, 7) : String(new Date(`${day}T00:00:00Z`).getUTCDay());
    sums.set(key, (sums.get(key) ?? 0) + n);
  }
  if (by === "weekdays" || !stats.days.length) return [...sums];
  // The months between with nothing are told too.
  const out: [string, number][] = [];
  const keys = [...sums.keys()].sort();
  for (let at = keys[0]; at <= keys[keys.length - 1]; at = addDays(`${at}-01`, 32).slice(0, 7)) out.push([at, sums.get(at) ?? 0]);
  return out;
}

/** The color of a type in a chart: eight that are told apart, and one for the four that are the rarest. It never changes with what is shown. */
export const hueOfType = (type: MediaType) => (TYPES.indexOf(type) < 8 ? `var(--s${TYPES.indexOf(type) + 1})` : "var(--s0)");
