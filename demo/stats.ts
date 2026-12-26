// The numbers of the Statistics page for the demo: src-tauri/src/stats.rs and people.rs, said again over the works in memory.
// shortcut: a second copy of those rules, which the tests do not hold against the first; compile the Rust one to WebAssembly if they drift apart.
import { fold, isOf, TYPES } from "../src/lib/library";
import { addDays } from "../src/lib/stats";
import type { Bucket, Group, Highlight, Job, MediaType, Period, Seen, Settings, Spent, Stats, Streak, Talent, WorkCard } from "../src/lib/types";
import { over, part, sum, whole, type Row } from "./row";

type Span = { from: string | null; to: string | null };
const days = (a: string, b: string) => Math.round((Date.parse(b) - Date.parse(a)) / 86_400_000);
const weekday = (day: string) => new Date(`${day}T00:00:00Z`).getUTCDay();
const aYearBack = (day: string) => `${Number(day.slice(0, 4)) - 1}${day.slice(4) === "-02-29" ? "-02-28" : day.slice(4)}`;
const has = (s: Span, on: string) => (!s.from || on >= s.from) && (!s.to || on <= s.to);
const hasOrUndated = (s: Span, on: string | null) => (on ? has(s, on) : !s.from && !s.to);
const spanOf = (period: Period, today: string): Span =>
  period === "this_year" ? { from: `${today.slice(0, 4)}-01-01`, to: today } : period === "last_12" ? { from: addDays(today, -365), to: today } : period === "all" ? { from: null, to: null } : { from: `${period.year}-01-01`, to: `${period.year}-12-31` };
const mean = (scores: number[]) => (scores.length ? scores.reduce((a, b) => a + b, 0) / scores.length : null);
const latest = (...all: (string | null | undefined)[]) => all.reduce<string | null>((a, b) => (b && (!a || b > a) ? b : a), null);
const push = <K, V>(map: Map<K, V[]>, key: K, value: V) => void (map.get(key)?.push(value) ?? map.set(key, [value]));

/** `of`: from the oldest, each one once. */
function streakOf(of: string[], now: Span, today: string): Streak {
  const runs = (list: string[]) => list.reduce<[string, string][]>((all, on) => {
    const run = all.at(-1);
    if (run && addDays(run[1], 1) === on) run[1] = on;
    else all.push([on, on]);
    return all;
  }, []);
  const current = runs(of.filter((on) => on <= today)).at(-1);
  const best = runs(of.filter((on) => has(now, on))).reduce<[string, string] | null>((a, b) => (a && days(...a) > days(...b) ? a : b), null);
  return { current: current && current[1] >= addDays(today, -1) ? current : null, best };
}

const MAKERS: Partial<Record<MediaType, Job>> = { movie: "director", series: "writer", manga: "writer", book: "writer", comic: "writer", audiobook: "writer", music: "musician", game: "developer", board_game: "designer" };
const JOBS: Record<string, Job> = { Director: "director", Writer: "writer", Author: "writer", Creator: "writer", Artist: "artist", Penciler: "artist", Composer: "composer", Designer: "designer", Narrator: "narrator" };
const ORDER: Job[] = ["director", "writer", "cast", "musician", "artist", "composer", "developer", "designer", "narrator"];

export function peopleOf(rows: Row[]): Talent[] {
  const all = new Map<string, Talent>();
  for (const { work: w } of rows) {
    const add = (job: Job, name: string, source: string | null, photo: string | null) => {
      const key = `${job}/${fold(name)}`;
      const one = all.get(key) ?? { job, name, source, photo, works: [] };
      if (!one.works.includes(w.id)) one.works.push(w.id);
      all.set(key, one.photo ? one : { ...one, source, photo });
    };
    const maker = MAKERS[w.media_type];
    let told = false;
    for (const p of w.crew?.data ?? []) for (const role of p.role.split(", ")) {
      const job = role === "Artist" && w.media_type === "music" ? "musician" : JOBS[role];
      if (job) add(job, p.name, w.crew!.source, p.photo);
      told ||= !!job && job === maker;
    }
    if (["movie", "series", "anime"].includes(w.media_type)) for (const p of w.cast?.data ?? []) add("cast", p.name, w.cast!.source, p.photo);
    if (maker && !told && w.creator) add(maker, w.creator, null, null);
  }
  const score = new Map(rows.map((r) => [r.work.id, r.work.score]));
  const average = (x: Talent) => mean(x.works.flatMap((id) => score.get(id) ?? [])) ?? 0;
  const sorted = [...all.values()].sort((a, b) => ORDER.indexOf(a.job) - ORDER.indexOf(b.job) || b.works.length - a.works.length || average(b) - average(a) || a.name.localeCompare(b.name));
  return ORDER.flatMap((job) => sorted.filter((x) => x.job === job).slice(0, 40));
}

export function compute(every: Row[], cards: Map<number, WorkCard>, types: MediaType[], period: Period, today: string, s: Settings, links: [number, number][]): Stats {
  const rows = every.filter((r) => isOf(r.work, ...types));
  const under = (r: Row) => (types.includes(r.work.media_type) ? r.work.media_type : "movie");
  const now = spanOf(period, today);

  // The finishes. A work marked finished with no date has one with no day.
  const fins = rows.flatMap((r) => r.work.passes.flatMap((p, i) => (p.finished_on || (r.work.status === "finished" && i === r.work.passes.length - 1) ? [{ r, on: p.finished_on, done: p.done, minutes: p.minutes, time: p.finished_on ? (p.time ?? null) : null }] : [])));
  fins.sort((a, b) => (a.on ?? "").localeCompare(b.on ?? ""));
  const active = new Map<string, Set<Row>>();
  const act = (on: string, r: Row) => void (active.get(on) ?? active.set(on, new Set()).get(on)!).add(r);
  const when = Array.from({ length: 7 }, () => new Array<number>(24).fill(0));
  const tick = (on: string, at: string | null) => at && has(now, on) && when[weekday(on)][Number(at.slice(0, 2))]++;
  for (const r of rows) for (const e of r.events) if (e.kind === "progress") (act(e.on, r), tick(e.on, e.at));
  for (const f of fins) if (f.on) (act(f.on, f.r), tick(f.on, f.time));

  // A score counts on the day the work was finished or dropped, and without them on the day of the last score.
  const lastOf = (r: Row, kind: string) => latest(...r.events.map((e) => (e.kind === kind ? e.on : null)));
  const scoreDay = (r: Row) => latest(...r.work.passes.map((p) => p.finished_on), lastOf(r, "dropped")) ?? lastOf(r, "scored");
  const scoredIn = (span: Span) => rows.flatMap((r) => (r.work.score !== null && hasOrUndated(span, scoreDay(r)) ? [{ r, score: r.work.score, on: scoreDay(r) }] : []));
  const scored = scoredIn(now);
  const before = period === "all" ? null : { from: now.from && aYearBack(now.from), to: now.to && aYearBack(now.to) };

  const sorted = [...active.keys()].sort();
  const streakFor = (type?: MediaType) => streakOf(sorted.filter((on) => !type || [...active.get(on)!].some((r) => isOf(r.work, type))), now, today);
  const length = (run: [string, string] | null) => (run ? days(...run) + 1 : 0);
  const streaks = TYPES.filter((m) => types.includes(m)).map((m): [MediaType, Streak] => [m, streakFor(m)]).filter(([, x]) => x.current || x.best).sort(([, a], [, b]) => length(b.current) - length(a.current) || length(b.best) - length(a.best));
  const inside = sorted.filter((on) => has(now, on));
  const began = now.from ?? sorted[0];
  const week = new Array<number>(7).fill(0);
  for (const on of inside) week[weekday(on)]++;
  const grid = period === "all" ? spanOf("last_12", today) : now;

  // Months, or years when they are more than 24.
  const dated = fins.filter((f): f is typeof f & { on: string } => f.on !== null);
  const [lo, hi] = [now.from ?? dated[0]?.on, now.to ?? dated.at(-1)?.on];
  const monthNo = (day: string) => Number(day.slice(0, 4)) * 12 + Number(day.slice(5, 7)) - 1;
  const span = lo && hi ? monthNo(hi) - monthNo(lo) + 1 : 0;
  const by_year = span > 24;
  const cut = by_year ? 4 : 7;
  const starts = !lo || !hi ? [] : by_year ? Array.from({ length: Number(hi.slice(0, 4)) - Number(lo.slice(0, 4)) + 1 }, (_, i) => `${Number(lo.slice(0, 4)) + i}-01-01`) : Array.from({ length: span }, (_, i) => `${Math.floor((monthNo(lo) + i) / 12)}-${String(((monthNo(lo) + i) % 12) + 1).padStart(2, "0")}-01`);
  const months = starts.map((start): Bucket => ({
    start,
    works: dated.filter((f) => has(now, f.on) && f.on.slice(0, cut) === start.slice(0, cut)).map((f) => [f.r.work.id, f.r.work.title, f.r.work.score]),
    last_year: dated.filter((f) => f.on.slice(0, cut) === aYearBack(start).slice(0, cut)).length,
  }));

  const scores = new Array<number>(101).fill(0);
  const [topics, creators, kinds, decades] = [new Map<string, number[]>(), new Map<string, number[]>(), new Map<string, number[]>(), new Map<number, number[]>()];
  for (const { r, score } of scored) {
    scores[score]++;
    for (const topic of r.work.topics) push(topics, topic, score);
    if (r.work.creator) push(creators, r.work.creator, score);
    push(kinds, under(r), score);
    if (r.work.year) push(decades, Math.floor(r.work.year / 10) * 10, score);
  }
  const groups = (of: Map<string, number[]>, least: number): Group[] => [...of].filter(([, x]) => x.length >= least).sort(([a], [b]) => a.localeCompare(b)).map(([name, x]) => ({ name, scores: x }));

  // What was done in the stretch, of the times that are over and of the one that is not.
  const seen = rows.flatMap((r): Seen[] => {
    const mine = fins.filter((f) => f.r === r && hasOrUndated(now, f.on));
    const spent: Spent[] = mine.map((f) => over(r, f.done, f.minutes, s));
    let done = mine.reduce((a, f) => a + whole(r, f.done), 0);
    const p = r.work.passes.at(-1)!;
    if (!p.finished_on && (r.work.status === "in_progress" || r.work.status === "dropped")) {
      const marks = r.events.filter((e) => e.kind === "progress" && (!p.started_on || e.on >= p.started_on));
      const most = (list: typeof marks) => Math.max(0, ...list.map((e) => e.done ?? 0));
      const stood = now.from ? most(marks.filter((e) => e.on < now.from!)) : 0;
      const went = period === "all" ? p.done : Math.max(0, Math.min(p.done, most(marks.filter((e) => has(now, e.on)))) - stood);
      const end = latest(...marks.map((e) => e.on));
      spent.push(part(r, went, p.minutes !== null && period !== "all" && end && !has(now, end) ? 0 : p.minutes, s));
      done += went;
    }
    const { minutes, estimated } = sum(spent);
    const one = { id: r.work.id, times: mine.length, days: inside.filter((on) => active.get(on)!.has(r)).length, minutes: minutes || null, estimated, done };
    return one.days || one.times || one.done || minutes || estimated ? [one] : [];
  }).sort((a, b) => b.days - a.days || b.times - a.times || a.id - b.id);

  const light = (r: Row, on: string | null, count: number | null = null): Highlight => ({ work: cards.get(r.work.id)!, on, times: count });
  const inStretch = dated.filter((f) => has(now, f.on));
  const byScore = [...scored].sort((a, b) => b.score - a.score || (b.on ?? "").localeCompare(a.on ?? ""));
  const near = dated.map((f) => ({ f, gap: Math.abs(days(aYearBack(today), f.on)) })).filter((x) => x.gap <= 15).sort((a, b) => a.gap - b.gap)[0]?.f;
  const often = seen.filter((x) => x.times >= 2).sort((a, b) => b.times - a.times)[0];
  const oftenRow = often && rows.find((r) => r.work.id === often.id)!;

  const count = (status: string) => rows.filter((r) => r.work.status === status).length;
  const [planned, finished, dropped] = [count("planned"), count("finished"), count("dropped")];
  const pace = dated.filter((f) => has(spanOf("last_12", today), f.on)).length / 12;
  const seasons = rows.map(({ work: w }) => {
    const by = new Map<number, number[]>();
    for (const x of w.parts) if (x.unit === "episode" && x.score !== null) push(by, x.season, x.score);
    return { id: w.id, scores: [...by].sort(([a], [b]) => a - b).map(([season, list]): [number, number] => [season, Math.round(mean(list)!)]) };
  });

  return {
    years: [...new Set([...sorted, ...dated.map((f) => f.on)].map((on) => Number(on.slice(0, 4))))].sort((a, b) => b - a),
    finished_by_type: TYPES.map((m): [MediaType, number] => [m, fins.filter((f) => under(f.r) === m && hasOrUndated(now, f.on)).length]).filter(([, x]) => x).sort(([, a], [, b]) => b - a),
    numbers: {
      finished: fins.filter((f) => hasOrUndated(now, f.on)).length,
      finished_before: (before && dated.filter((f) => has(before, f.on)).length) || null,
      average: mean(scored.map((x) => x.score)),
      average_before: before && mean(scoredIn(before).map((x) => x.score)),
      days: began ? Math.max(0, days(began, now.to && now.to < today ? now.to : today) + 1) : 0,
      active_days: inside.length,
      streak: streakFor(),
      busiest_weekday: inside.length ? week.indexOf(Math.max(...week)) : null,
    },
    streaks,
    highlights: {
      first: inStretch.length ? light(inStretch[0].r, inStretch[0].on) : null,
      last: inStretch.length ? light(inStretch.at(-1)!.r, inStretch.at(-1)!.on) : null,
      highest: byScore.length ? light(byScore[0].r, byScore[0].on) : null,
      lowest: byScore.length ? light(byScore.at(-1)!.r, byScore.at(-1)!.on) : null,
      year_ago: near ? light(near.r, near.on) : null,
      most_times: oftenRow ? light(oftenRow, latest(...oftenRow.work.passes.map((p) => p.finished_on)), often.times) : null,
    },
    days: sorted.filter((on) => has(grid, on)).map((on) => [on, active.get(on)!.size]),
    months,
    by_year,
    when,
    scores,
    scored: scored.map((x) => x.r.work.id),
    timeline: scored.flatMap(({ r, score, on }) => (on ? [{ id: r.work.id, title: r.work.title, score, on }] : [])).sort((a, b) => a.on.localeCompare(b.on) || a.id - b.id),
    groups: { topics: groups(topics, 3), creators: groups(creators, 2), types: groups(kinds, 1), decades: [...decades].sort(([a], [b]) => a - b).map(([decade, x]) => ({ decade, scores: x })) },
    pile: { planned, in_progress: count("in_progress"), finished, dropped, months_to_clear: pace ? planned / pace : null, drop_rate: finished + dropped ? dropped / (finished + dropped) : null },
    seen,
    people: peopleOf(seen.map((x) => rows.find((r) => r.work.id === x.id)!)),
    seasons: seasons.filter((x) => x.scores.length >= 3),
    links,
  };
}
