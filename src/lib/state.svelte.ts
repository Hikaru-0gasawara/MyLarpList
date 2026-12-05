import * as api from "./api";
import { NO_FILTERS, type Filters } from "./library";
import type { MediaType, Settings, WorkCard } from "./types";

export type Route = { screen: "library" } | { screen: "work"; id: number } | { screen: "search" } | { screen: "settings" };
type Search = { text: string; type: MediaType | "all" };
type Toast = { kind: "error" | "notice"; text: string };

class App {
  /** False until `start()` ends, so nothing is drawn before there is something true to show. */
  ready = $state(false);
  /** Why the list could not be opened. Nothing else is drawn then. */
  problem = $state<string | null>(null);
  backupProblem = $state<string | null>(null);
  // Raw: both are only ever replaced, and there may be thousands of works.
  works = $state.raw<WorkCard[]>([]);
  settings = $state.raw({} as Settings);
  route = $state.raw<Route>({ screen: "library" });
  filters = $state<Filters>({ ...NO_FILTERS });
  search = $state<Search>({ text: "", type: "all" });
  toast = $state.raw<Toast | null>(null);
  /** How far the screen is scrolled. App.svelte writes it as the person scrolls and reads it after each navigation. */
  scroll = 0;
}
export const app = new App();

// Every place the person left, oldest first.
const past: { route: Route; filters: Filters; search: Search; scroll: number }[] = [];

const sentence = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** Reads everything from Rust and shows the library, with nothing to go back to. */
export async function start() {
  try {
    const { problem, backup_problem } = await api.boot();
    app.problem = problem;
    app.backupProblem = backup_problem;
    if (!problem) [app.works, app.settings] = await Promise.all([api.listWorks(), api.getSettings()]);
  } catch (error) {
    // Without the works the library would say that the list is empty, which is not true.
    app.problem = sentence(error);
  }
  past.length = 0;
  app.route = { screen: "library" };
  app.filters = { ...NO_FILTERS };
  app.search = { text: "", type: "all" };
  app.toast = null;
  app.scroll = 0;
  app.ready = true;
}

export async function refreshWorks() {
  try {
    app.works = await api.listWorks();
  } catch (error) {
    fail(error);
  }
}

export function go(route: Route) {
  past.push({ route: app.route, filters: $state.snapshot(app.filters), search: $state.snapshot(app.search), scroll: app.scroll });
  app.route = route;
  app.search.text = "";
  app.scroll = 0;
}

export function back() {
  const place = past.pop();
  if (!place) return;
  app.route = place.route;
  app.filters = place.filters;
  app.search.text = place.search.text;
  // Outside a result, the type is whatever the person last chose in the field.
  if (place.route.screen === "search") app.search.type = place.search.type;
  app.scroll = place.scroll;
}

/** Opens the library on a type, without status or topics. Order and view stay as they are. */
export function openType(type: Filters["type"]) {
  const { filters, route } = app;
  if (route.screen === "library" && filters.type === type && filters.status === "all" && !filters.topics.length) return;
  go({ screen: "library" });
  app.filters = { ...filters, type, status: "all", topics: [] };
}

/** Typing opens the result once; erasing goes back to where the person was. Spaces alone are not a search. */
export function setSearch(text: string) {
  const searching = app.route.screen === "search";
  if (text.trim()) {
    if (!searching) go({ screen: "search" });
    app.scroll = 0; // another text is another result
  } else if (searching && app.search.text.trim()) {
    back();
  }
  app.search.text = text;
}

/** Shows the sentence that came from Rust. It stays until the person dismisses it. */
export function fail(error: unknown) {
  app.toast = { kind: "error", text: sentence(error) };
}

/** Says that something worked. It goes away by itself, and never covers an error. */
export function notify(text: string) {
  if (app.toast?.kind !== "error") app.toast = { kind: "notice", text };
}
