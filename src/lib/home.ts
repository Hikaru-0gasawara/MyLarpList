import { publicOf } from "./compare";
import { ofType, onTypes } from "./library";
import type { Route } from "./state.svelte";
import type { MediaType, Settings, WorkCard } from "./types";

/** How many covers a row holds before its "See all". */
export const ROW = 30;
/** How many of the last works marked stand at the top. */
const LAST = 12;
const cmpTitle = new Intl.Collator("en", { sensitivity: "base", numeric: true }).compare;

/** The works of each row, in the order Rust sends them unless the row says otherwise. */
const PICK: Record<string, (works: WorkCard[], s: Settings) => WorkCard[]> = {
  continue: (works) => works.filter((w) => w.status === "in_progress"),
  in_progress: (works) => works.filter((w) => w.status === "in_progress"),
  recently_finished: (works) => works.filter((w) => w.finished_on).sort((a, b) => (b.finished_on as string).localeCompare(a.finished_on as string)),
  // What most people rate highest first, and what nobody rated last.
  planned: (works, s) => works.filter((w) => w.status === "planned").sort((a, b) => (publicOf(b, s.ratings_off) ?? -1) - (publicOf(a, s.ratings_off) ?? -1)),
  // Not only works of the list: the screen fills these from what Discover reads.
  news: () => [],
  suggested: () => [],
  popular: () => [],
  highest: (works) => works.filter((w) => w.score !== null).sort((a, b) => (b.score as number) - (a.score as number) || cmpTitle(a.title, b.title)),
};

export type HomeRow = { key: string; /** Its only type, for what is in progress. */ type: MediaType | null; works: WorkCard[]; total: number };

/** The rows that are on, in the saved order, with how many works each has before the cut: what is in progress has one for each type. An empty row is left out, except what is in progress and what the screen fills. */
export function homeRows(works: WorkCard[], s: Settings): HomeRow[] {
  const row = (key: string, type: MediaType | null, all: WorkCard[]): HomeRow => ({ key, type, works: all.slice(0, key === "continue" ? LAST : ROW), total: all.length });
  return s.home_rows
    .filter((x) => x.shown && x.key in PICK)
    .flatMap(({ key }) => {
      const all = PICK[key](works, s);
      return key === "in_progress" ? onTypes(s).map((type) => row(key, type, ofType(all, type))) : [row(key, null, all)];
    })
    .filter((r) => r.works.length || ["continue", "news", "suggested", "popular"].includes(r.key));
}

/** The first of each list, then the second of each, and so on: a row of every type. */
export function mixed<T>(lists: T[][], limit = ROW): T[] {
  const out: T[] = [];
  for (let i = 0; out.length < limit && lists.some((l) => i < l.length); i++) out.push(...lists.flatMap((l) => l.slice(i, i + 1)));
  return out.slice(0, limit);
}

// Later tasks add their pages here.
const ROUTES: Record<string, Route> = { home: { screen: "home" }, discover: { screen: "discover", type: "all" }, progress: { screen: "progress" }, canvas: { screen: "canvas" }, calendar: { screen: "calendar" }, statistics: { screen: "statistics" }, journal: { screen: "journal", day: null }, collections: { screen: "collections" } };

/** Where each page of the top menu goes. */
export const pageRoute = (key: string): Route => ROUTES[key] ?? { screen: "library" };

/** The page the app opens on: the first visible one of the top menu. */
export function firstPage(s: Settings): Route {
  const first = s.menu_top.find((x) => x.shown);
  return first ? pageRoute(first.key) : { screen: "library" };
}
