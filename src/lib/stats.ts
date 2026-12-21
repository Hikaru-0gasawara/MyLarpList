import { tierOf } from "./tier";
import type { Group, Period, Settings, Tier } from "./types";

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
