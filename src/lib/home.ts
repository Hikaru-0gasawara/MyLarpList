import { progressLines } from "./progress";
import type { Route } from "./state.svelte";
import type { Settings, WorkCard } from "./types";

const ROW = 20;
const cmpTitle = new Intl.Collator("en", { sensitivity: "base", numeric: true }).compare;

/** The works of each row, in the order Rust sends them unless the row says otherwise. */
const PICK: Record<string, (works: WorkCard[]) => WorkCard[]> = {
  in_progress: (works) => works.filter((w) => w.status === "in_progress"),
  up_next: (works) => progressLines(works, "all", "closest").filter((l) => l.left).map((l) => l.work),
  recently_finished: (works) => works.filter((w) => w.finished_on).sort((a, b) => (b.finished_on as string).localeCompare(a.finished_on as string)),
  planned: (works) => works.filter((w) => w.status === "planned"),
  highest: (works) => works.filter((w) => w.score !== null).sort((a, b) => (b.score as number) - (a.score as number) || cmpTitle(a.title, b.title)),
};

/** The rows that are on, in the saved order, with how many works each has before the cut. An empty row is left out, except what is in progress. */
export function homeRows(works: WorkCard[], s: Settings): { key: string; works: WorkCard[]; total: number }[] {
  const on = s.home_rows.filter((x) => x.shown && x.key in PICK);
  // Up next leaves out what the In progress row already shows.
  const seen = on.some((x) => x.key === "in_progress") ? new Set(PICK.in_progress(works).slice(0, ROW)) : new Set<WorkCard>();
  return on
    .map(({ key }) => {
      const all = key === "up_next" ? PICK[key](works).filter((w) => !seen.has(w)) : PICK[key](works);
      return { key, works: all.slice(0, ROW), total: all.length };
    })
    .filter((r) => r.works.length || r.key === "in_progress");
}

/** One planned work, chosen by `random` (a number from 0 up to 1), or null when nothing is planned. */
export function pickPlanned(works: WorkCard[], random = Math.random): WorkCard | null {
  const planned = works.filter((w) => w.status === "planned");
  return planned[Math.floor(random() * planned.length)] ?? null;
}

// Later tasks add their pages here.
const ROUTES: Record<string, Route> = { home: { screen: "home" }, discover: { screen: "discover", type: "all" }, progress: { screen: "progress" }, statistics: { screen: "statistics" }, journal: { screen: "journal", day: null }, collections: { screen: "collections" } };

/** Where each page of the top menu goes. */
export const pageRoute = (key: string): Route => ROUTES[key] ?? { screen: "library" };

/** The page the app opens on: the first visible one of the top menu. */
export function firstPage(s: Settings): Route {
  const first = s.menu_top.find((x) => x.shown);
  return first ? pageRoute(first.key) : { screen: "library" };
}
