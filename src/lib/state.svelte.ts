import { tick } from "svelte";
import * as api from "./api";
import type { View } from "./board";
import type { Answer, Popular } from "./discover.svelte";
import { firstPage, pageRoute } from "./home";
import { isOf, noFilters, onTypes, type Filters } from "./library";
import type { ThemeFile } from "./themes";
import type { Folder, Found, MediaType, Narrow, News, OwnCinema, Playing, Queue, Released, Releases, Settings, Status, Suggested, Tag, WorkCard } from "./types";

/** The parts of Discover. Without one, the lists to browse. */
export type DiscoverView = "popular" | "suggestions" | "new";
export type SettingsTab = "appearance" | "menu" | "scores" | "sources" | "data";
export const SETTINGS_TABS: SettingsTab[] = ["appearance", "menu", "scores", "sources", "data"];
export type Route = { screen: "home" } | { screen: "library"; folder?: number } | { screen: "work"; id: number } | { screen: "notes"; id: number } | { screen: "found"; found: Found } | { screen: "search" } | { screen: "settings"; tab: SettingsTab; source?: string } | { screen: "discover"; type: MediaType | "all"; view?: DiscoverView } | { screen: "progress" } | { screen: "canvas"; id?: number } | { screen: "calendar" } | { screen: "import"; service?: string } | { screen: "statistics" } | { screen: "collections" } | { screen: "journal"; day: string | null } | { screen: "collection"; id: number };
/** What the person wrote in the form to add a work. Without `title` or `type` the form follows the search. */
export type AddFields = { title?: string; type?: MediaType; year: string; creator: string; synopsis: string; topics: string[]; status: Status; when: "unknown" | "today" | "another"; date: string };
export const blankAdd = (): AddFields => ({ year: "", creator: "", synopsis: "", topics: [], status: "planned", when: "unknown", date: "" });
/** One answer for a type. `skip`: what the rows before it asked, so that this one asks the next ready Source. `page`: the last one read; `more`: the Source has another; `adding`: it was asked for. */
/** `skip`: the Sources asked before this row; `asked`: the ones it asked; `failed`: its last answer was a failure, also while it is asked again. */
export type AnswerRow = { id: number; state: "busy" | "found" | "error" | "none"; source: string | null; catalog: boolean; found: Found[]; in_list: number[]; error: string; failed: boolean; skip: string[]; asked: string[]; page: number; more: boolean; adding: boolean; said: string };
/** What the last search of the Sources found: for each type an answer from each ready Source, in the order they were asked. `ran`: what was searched. */
export type Answers = { ran: { text: string; type: string } | null; sections: { type: MediaType; rows: AnswerRow[] }[]; showAll: boolean };
export const blankAnswers = (): Answers => ({ ran: null, sections: [], showAll: false });
// `adding`: the form to add a work stays open, whatever the search finds. `form` and `answers`: kept here, so that Back finds them.
type Search = { text: string; type: MediaType | "all"; adding: boolean; form: AddFields; answers: Answers };
const blankSearch = (): Search => ({ text: "", type: "all", adding: false, form: blankAdd(), answers: blankAnswers() });
/** What Discover read for the session: the types that a Source serves, null until that is known, the Sources and Catalogs that were ready then, and the lists of each type: the popular works, those narrowed (by `narrowKey`), what may be suggested, and what is new. */
export const blankPopular = (): { types: MediaType[] | null; ready: string; of: Partial<Record<MediaType, Popular>>; narrowed: Record<string, Popular>; suggested: Partial<Record<MediaType, Answer<Suggested>>>; releases: Partial<Record<MediaType, Answer<Releases>>> } => ({ types: null, ready: "", of: {}, narrowed: {}, suggested: {}, releases: {} });
export const anyWork = (): Narrow => ({ best: false, topic: null, decade: null });
/** What Discover is filtered to: the types when they are several (one alone is in the route), the genres, the decades by their first year, and the best rated first. Nothing checked is everything. */
export type Picks = { types: MediaType[]; topics: string[]; decades: number[]; best: boolean };
export const noPicks = (): Picks => ({ types: [], topics: [], decades: [], best: false });
// `undo`: what the Undo button of a notice runs.
type Toast = { kind: "error" | "notice"; text: string; undo?: () => unknown };

/** How many works a list draws at first, and how many more each time the person nears its end. Hundreds cost tens of ms. */
export const PAGE = 200;
/** Whether less than a screen of the page is left below what is in view. */
export const nearEnd = (main: HTMLElement) => main.scrollHeight - main.scrollTop - main.clientHeight < main.clientHeight;

class App {
  /** False until `start()` ends, so nothing is drawn before there is something true to show. */
  ready = $state(false);
  /** Why the list could not be opened. Nothing else is drawn then. */
  problem = $state<string | null>(null);
  backupProblem = $state<string | null>(null);
  // Raw: both are only ever replaced, and there may be thousands of works.
  works = $state.raw<WorkCard[]>([]);
  settings = $state.raw({} as Settings);
  /** Every tag with its color: a work card only carries the names. */
  tags = $state.raw<Tag[]>([]);
  /** Every Folder of the library, by name. A work card carries the numbers of the ones it is in. */
  folders = $state.raw<Folder[]>([]);
  route = $state.raw<Route>({ screen: "library" });
  /** Which way the person went to get here: a page that Back brings comes in from the other side. */
  way = $state<"on" | "back">("on");
  /** The tab of the settings the person was last on: the menu opens it again. */
  settingsTab = $state<SettingsTab>("appearance");
  /** The version of the program, from Rust. */
  version = $state("");
  filters = $state(noFilters());
  search = $state(blankSearch());
  /** The works added from a result of a Source, by `source/code`: the result's cover is then that work's. One that was already in the list is not here. */
  added = $state<Record<string, number>>({});
  /** The results that turned out to be in the list under another code, by `source/code`. The list does not keep that code, so only this says it, to Discover. */
  joined = $state<Record<string, number>>({});
  /** The work of each code of the list, by `source/code`, as Discover read them last. */
  codes = $state.raw<Record<string, number>>({});
  popular = $state(blankPopular());
  /** The queue at the top of Discover; undefined until it is read. */
  queue = $state.raw<Queue | null | undefined>(undefined);
  /** What the person hid from Discover, by `source/code`. */
  hidden = $state.raw<ReadonlySet<string>>(new Set());
  /** "New for you", as Rust sent it last. */
  news = $state.raw<News[]>([]);
  /** Where the person left the Calendar: a month as `YYYY-MM`, none for the one of today, and the view, none for the one that fits the window. `open`: the days whose releases all show in the list. `find`: only what has this in its title shows. */
  calendar = $state<{ month: string | null; view: "month" | "list" | "season" | "theaters" | null; whole: boolean; open: string[]; find: string }>({ month: null, view: null, whole: false, open: [], find: "" });
  /** Where the person left the seasons of the Calendar: its first day, none for the one of today. */
  season = $state<{ day: string | null; type: MediaType; sort: "popular" | "day" | "title" }>({ day: null, type: "anime", sort: "popular" });
  /** Where the person left each Canvas, by its number. One that is not here opens with everything on it in sight. */
  views = $state<Record<number, View | undefined>>({});
  /** What comes out, by type and days (see `released.svelte.ts`). */
  released = $state<Record<string, Answer<Released>>>({});
  /** What the cinemas show, by city; "" is only which cities there are. */
  playing = $state<Record<string, Answer<Playing>>>({});
  /** The cinemas that the person wrote, of every place. */
  cinemas = $state.raw<OwnCinema[]>([]);
  toast = $state.raw<Toast | null>(null);
  /** Read out loud by a screen reader, never drawn. The region is always there, in App.svelte. */
  said = $state.raw("");
  /** How far the screen is scrolled. App.svelte writes it as the person scrolls and reads it after each navigation. */
  scroll = 0;
  /** How many works the library, the search and Discover draw. App.svelte adds a page as the person nears the end. */
  limit = $state(PAGE);
  /** How Discover shows one type: null by popularity; from A to Z, the letter its grid starts at, "" until one is pressed. */
  letter = $state<string | null>(null);
  /** What is checked in the filters of Discover. */
  picks = $state.raw(noPicks());
  /** How many times the person asked to search the Sources (Enter in the field): the search screen answers each. */
  asked = $state(0);
  /** How many times the check in the background said it wrote into works: the page of a work reads it again. */
  checks = $state(0);
  /** The theme in use before the last change of theme, for one Undo. Only in memory: it is gone when the program closes. */
  previousTheme = $state<string | null>(null);
  /** A theme file read and shown on screen, not saved yet. */
  preview = $state.raw<ThemeFile | null>(null);
  /** Whether Windows is in its light mode, written by App.svelte. */
  prefersLight = $state(false);
  /** Asks for more of the list on screen when it is not a list of works (the Journal, Discover). App.svelte calls it near the end. */
  more: (() => void) | null = null;
}
export const app = new App();

/** The works of the types that are on. Turning a type off hides its works, never deletes them. */
export function shownWorks(): WorkCard[] {
  const on = onTypes(app.settings);
  return app.works.filter((w) => isOf(w, ...on));
}

/** A type that was turned off, or a tier that was removed, cannot stay chosen: the library and the search show everything instead. */
function dropGone() {
  const on: string[] = onTypes(app.settings);
  if (app.filters.type !== "all" && !on.includes(app.filters.type)) app.filters.type = "all";
  if (app.search.type !== "all" && !on.includes(app.search.type)) app.search.type = "all";
  if (app.filters.tier && !app.settings.tiers.some((x) => x.key === app.filters.tier)) app.filters.tier = null;
}

// The places the person left, as in a browser: `past` for Back and `future` for Forward, the nearest last in both.
// The order and the view of the library are preferences, not places. What the person did is never undone by them.
type Place = { route: Route; filters: Pick<Filters, "type" | "status" | "topics" | "tags" | "tier">; search: Search; scroll: number; limit: number; letter: string | null; picks: Picks };
let past: Place[] = [];
let future: Place[] = [];

/** Reviews typed and not stored yet, by work: one that could not be saved is still there when the person comes back. */
export const drafts = new Map<number, string>();

/** What to tell the person. Rust answers with whole sentences. */
export const sentence = (error: unknown) => (error instanceof Error ? error.message : String(error));

let asked = 0; // lists asked for
let shown = 0; // which of them is on screen
let patched = false; // a work on screen was changed by hand since the list was read

/** Reads the list, and drops it when a newer one is already on screen. */
async function readWorks() {
  if (patched) await settled(); // without a change still on its way, it would bring the old number back
  const mine = ++asked;
  const works = await api.listWorks();
  if (mine < shown) return;
  shown = mine;
  if (patched) {
    const place = new Map(app.works.map((w, i) => [w.id, i]));
    works.sort((a, b) => (place.get(a.id) ?? -1) - (place.get(b.id) ?? -1));
  }
  app.works = works;
}

/** Shows a small change of a work without reading the list again: Rust puts what changed last first, and the work would move from under the pointer. A list read meanwhile keeps the places too, until `freshOrder`. */
export function patchWork(id: number, change: Partial<WorkCard>) {
  shown = ++asked; // a list asked for before this does not have the change
  patched = true;
  app.works = app.works.map((w) => (w.id === id ? { ...w, ...change } : w));
}

/** Gives the works their real order again, when `patchWork` held it. */
export async function freshOrder() {
  if (!patched) return;
  patched = false;
  await settled();
  await refreshWorks();
}

/** Reads everything from Rust and shows the library, with nothing to go back to. */
export async function start() {
  patched = false;
  try {
    const { problem, backup_problem, version } = await api.boot();
    app.problem = problem;
    app.version = version;
    // The copy of this launch: after a restore, a warning the person dismissed stays dismissed.
    if (!app.ready) app.backupProblem = backup_problem;
    if (!problem) [, app.settings, app.tags, app.folders] = await Promise.all([readWorks(), api.getSettings(), api.listTags(), api.listFolders()]);
  } catch (error) {
    // Without the works the library would say that the list is empty, which is not true.
    app.problem = sentence(error);
  }
  past = [];
  future = [];
  drafts.clear();
  unsaved.clear(); // no page with text is open here, and what one left behind is of the list before
  app.route = app.problem ? { screen: "library" } : firstPage(app.settings);
  app.filters = noFilters();
  app.search = blankSearch();
  app.views = {};
  app.released = {};
  app.playing = {};
  app.added = {};
  app.joined = {};
  app.codes = {};
  app.queue = undefined;
  app.popular = blankPopular();
  app.hidden = new Set();
  app.news = [];
  app.toast = null;
  app.scroll = 0;
  app.limit = PAGE;
  app.letter = null;
  app.picks = noPicks();
  app.ready = true;
}

export async function refreshWorks() {
  try {
    await readWorks();
  } catch (error) {
    fail(error);
  }
}

/** Reads the tags again: they change when a work gets a new one, and when one is renamed, recolored or deleted. */
export async function refreshTags() {
  try {
    app.tags = await api.listTags();
  } catch (error) {
    fail(error);
  }
}

/** Reads the Folders again, and the works, which say where they are. */
export async function refreshFolders() {
  try {
    [app.folders] = await Promise.all([api.listFolders(), readWorks()]);
  } catch (error) {
    fail(error);
  }
}

function here(): Place {
  const { type, status, topics, tags, tier } = $state.snapshot(app.filters);
  return { route: app.route, filters: { type, status, topics, tags, tier }, search: $state.snapshot(app.search), scroll: app.scroll, limit: app.limit, letter: app.letter, picks: app.picks };
}

export function go(route: Route) {
  past.push(here());
  open(route);
}

/** An Undo deletes what was just added: on another screen the person may have opened it and changed it. */
const dropUndo = () => {
  if (app.toast?.undo) app.toast = null;
};

function show(route: Route) {
  dropUndo();
  void freshOrder();
  app.route = route;
  // The Sources and the types may change there, and a kept answer would then be wrong.
  if (route.screen !== "settings") return;
  for (const place of [...past, ...future]) place.search.answers = blankAnswers();
  app.popular = blankPopular();
  app.released = {};
}

/** A new place: there is nothing to go forward to any more. */
function open(route: Route) {
  future = [];
  app.way = "on";
  show(route);
  app.search.text = "";
  app.search.adding = false;
  app.search.form = blankAdd();
  app.search.answers = blankAnswers();
  app.scroll = 0;
  app.limit = PAGE;
  app.letter = null;
  app.picks = noPicks();
}

/** A work of a type that is off is hidden everywhere, so nothing lands on its page, nor on that type of Discover, nor on the page of a result that is in the list by now. */
function isGone({ route }: Place) {
  const on = onTypes(app.settings);
  if (route.screen === "found") return app.added[keyOf(route.found)] !== undefined;
  if (route.screen === "discover") return route.type !== "all" && !on.includes(route.type);
  return (route.screen === "work" || route.screen === "notes") && app.works.some((w) => w.id === route.id && !isOf(w, ...on));
}

/** Goes to the nearest place of one pile, and leaves this one on the other. */
function step(from: Place[], to: Place[]) {
  let place = from.pop();
  while (place && isGone(place)) place = from.pop();
  if (!place) return;
  to.push(here());
  app.way = from === past ? "back" : "on";
  show(place.route);
  app.filters = { ...app.filters, ...place.filters };
  app.search.text = place.search.text;
  app.search.adding = place.search.adding;
  app.search.form = place.search.form;
  app.search.answers = place.search.answers;
  // Outside a result, the type is whatever the person last chose in the field.
  if (place.route.screen === "search") app.search.type = place.search.type;
  app.scroll = place.scroll;
  app.limit = place.limit; // the works above that scroll are drawn again, so it lands on the same place
  app.letter = place.letter;
  app.picks = place.picks;
  dropGone();
}

export const back = () => step(past, future);
/** To the page of a work: Back when the person came from it, so that it is where it was left. */
export function toWork(id: number) {
  const from = past.at(-1)?.route;
  if (from?.screen === "work" && from.id === id) back();
  else go({ screen: "work", id });
}
export const forward = () => step(future, past);
/** Whether Back led here from that page. */
export const cameBack = (left: Route) => future.at(-1)?.route === left;

/** Opens a tab of the settings, which is a place like any other. From the open card of a Source, the Sources tab leads to the cards. */
export function setTab(tab: SettingsTab) {
  const { route } = app;
  if (route.screen !== "settings" || route.tab !== tab || route.source) go({ screen: "settings", tab });
}

/** Opens a page of the menu. The one that is open is not another place, but one type, one part or a filter of Discover leads to all of it, and one Canvas to all of them. */
export function openPage(key: string) {
  const { route, picks } = app;
  const narrowed = picks.best || picks.types.length + picks.topics.length + picks.decades.length > 0;
  if (route.screen !== pageRoute(key).screen || (route.screen === "canvas" && route.id) || (route.screen === "discover" && (route.type !== "all" || route.view || narrowed))) go(pageRoute(key));
}

/** Opens the settings on the tab that was used last. */
export function openSettings() {
  if (app.route.screen !== "settings") go({ screen: "settings", tab: app.settingsTab });
}

/** Opens the library on a type, without status or topics. Order and view stay as they are. */
export function openType(type: Filters["type"]) {
  const { filters, route } = app;
  if (route.screen === "library" && !route.folder && filters.type === type && filters.status === "all" && !filters.topics.length && !filters.tags.length && !filters.tier) return;
  go({ screen: "library" });
  app.filters = { ...filters, type, status: "all", topics: [], tags: [], tier: null };
}

/** Opens a Folder: the library with only what is in it, on the type where it stands. */
export function openFolder({ id, media_type }: Folder) {
  go({ screen: "library", folder: id });
  app.filters = { ...app.filters, type: media_type ?? "all", status: "all", topics: [], tags: [], tier: null };
}

/** Opens the works of a row of the Home: the library on its type and status, or sorted by score for the highest. The last works marked open Progress, and what is not in the list opens Discover. */
export function openRow(key: string, type: MediaType | null = null) {
  if (key === "continue") return go({ screen: "progress" });
  if (key === "news") return go({ screen: "discover", type: "all" });
  if (key === "popular" || key === "suggested") return go({ screen: "discover", type: "all", view: key === "popular" ? "popular" : "suggestions" });
  const status = ({ in_progress: "in_progress", recently_finished: "finished", planned: "planned" } as Record<string, Status>)[key] ?? "all";
  go({ screen: "library" });
  app.filters = { ...app.filters, type: type ?? "all", status, topics: [], tags: [], tier: null, sort: key === "highest" ? "score" : app.filters.sort };
}

/** Opens the library on one topic, of every type. */
export function openTopic(topic: string) {
  go({ screen: "library" });
  app.filters = { ...app.filters, type: "all", status: "all", topics: [topic], tags: [], tier: null };
}

/** Opens the library on one tag, of every type. */
export function openTag(name: string) {
  go({ screen: "library" });
  app.filters = { ...app.filters, type: "all", status: "all", topics: [], tags: [name], tier: null };
}

/** Opens the library on the works of one tier, of every type. */
/** The library with only these works. */
export function openGroup(only: Partial<Pick<Filters, "type" | "topics" | "tier">>) {
  go({ screen: "library" });
  app.filters = { ...app.filters, type: "all", status: "all", topics: [], tags: [], tier: null, ...only };
}
export const openTier = (key: string) => openGroup({ tier: key });

/** Opens the search with the form to add a work, on the type of the page it is asked from. From a result, the text stays and becomes the title. */
export async function openAdd(type: Filters["type"] = "all") {
  if (app.route.screen !== "search") go({ screen: "search" });
  if (type !== "all") app.search.form.type = type; // not the type of the search field, which would stay on it for the next searches
  app.search.adding = true;
  await tick();
  document.querySelector<HTMLElement>("form [name=title]")?.focus();
}

/** Opens a work in place of where it came from, the form or the page of a result, which is not a place to go back to. */
export const openAdded = (id: number) => open({ screen: "work", id });

/** Names a result of a Source, as in `app.added`. */
export const keyOf = (f: Found) => `${f.source}/${f.code}`;

/** Where the focus goes when its control went away: the search field on the search screen, otherwise the page. */
export const landing = () => document.querySelector<HTMLElement>(app.route.screen === "search" ? "#search-field" : "main");

/** Adds a result to the list with this status. One that was already there keeps its own. */
export async function addResult(f: Found, status: Status) {
  const added = await api.addFromSource(f.media_type, f.source, f.code); // not queued: it only creates a work, and Rust serialises it
  // The Calendar also shows what comes out of the types that are off: a work of one of them would be added and never seen.
  if (!onTypes(app.settings).includes(f.media_type)) await changeSettings((s) => ({ ...s, menu_types: s.menu_types.map((x) => (x.key === f.media_type ? { ...x, shown: true } : x)) })).catch(fail);
  if (added.existing) {
    app.joined[keyOf(f)] = added.id;
    return added;
  }
  // Before the status: one that cannot be saved still leaves the work, which the cover then shows as it is.
  app.added[keyOf(f)] = added.id;
  if (status !== "planned") await inOrder(() => api.setStatus(added.id, status));
  return added;
}

/** A result that was in the list under another code: for Back, it joins the works of the list that its Source knew, and is that work in Discover. */
export function joinListed(f: Found, id: number) {
  if (app.added[keyOf(f)] === id) return; // added from its own row, which shows it as that work
  app.joined[keyOf(f)] = id;
  const isIt = (x: Found) => keyOf(x) === keyOf(f);
  for (const { search } of [...past, ...future, app])
    for (const { rows } of search.answers.sections)
      for (const row of rows) if (row.found.some(isIt)) Object.assign(row, { found: row.found.filter((x) => !isIt(x)), in_list: [...row.in_list, id] });
}

function drop(isIt: (route: Route) => boolean) {
  const others = (place: Place) => !isIt(place.route);
  past = past.filter(others);
  if (isIt(app.route)) back();
  future = future.filter(others); // after: Back left its page there
}

/** Takes a work that no longer exists out of the history and of what the searches found, and leaves its page when it is open. */
export function dropWork(id: number) {
  // SQLite gives its id to the next work, which must not show in its place.
  for (const found of [app.added, app.joined]) for (const key of Object.keys(found)) if (found[key] === id) delete found[key];
  app.codes = Object.fromEntries(Object.entries(app.codes).filter(([, work]) => work !== id));
  // 0 is no work: its row can still say that all it found was in the list.
  for (const { search } of [...past, ...future, app]) for (const { rows } of search.answers.sections) for (const row of rows) row.in_list = row.in_list.map((w) => (w === id ? 0 : w));
  drop((route) => (route.screen === "work" || route.screen === "notes") && route.id === id);
}

/** The same for a collection that was deleted. */
export const dropCollection = (id: number) => drop((route) => route.screen === "collection" && route.id === id);
export const dropFolder = (id: number) => drop((route) => route.screen === "library" && route.folder === id);
export const dropCanvas = (id: number) => drop((route) => route.screen === "canvas" && route.id === id);

/** Typing opens the result once; erasing goes back to where the person was, unless the form is open. Spaces alone are not a search. */
export function setSearch(text: string) {
  const searching = app.route.screen === "search";
  if (text.trim()) {
    if (!searching) go({ screen: "search" });
    app.scroll = 0; // another text is another result
    app.limit = PAGE;
  } else if (searching && !app.search.adding && app.search.text.trim()) {
    back();
  }
  app.search.text = text;
}

/** Asks the search screen to search the Sources for the text in the field. Spaces alone are not a search. */
export function askSources() {
  if (app.route.screen === "search" && app.search.text.trim()) app.asked++;
}

/** Shows the sentence that came from Rust. It stays until the person dismisses it. */
export function fail(error: unknown) {
  app.toast = { kind: "error", text: sentence(error) };
}

/** Says that something worked. It goes away by itself, and never covers an error, unless it can be undone: then it is what matters now. */
export function notify(text: string, undo?: () => unknown) {
  if (undo || app.toast?.kind !== "error") app.toast = { kind: "notice", text, undo };
}

export const say = (text: string) => {
  app.said = text;
};

let line: Promise<unknown> = Promise.resolve();
let refused = 0; // changes refused so far

/** Sends a change only after the one before it was answered: Rust runs two at once in any order. */
export function inOrder<T>(send: () => Promise<T>): Promise<T> {
  const answer = line.then(send);
  line = answer.catch(() => void refused++);
  return answer;
}

const newSettings = (send: () => Promise<Settings>) =>
  inOrder(async () => {
    app.settings = await send();
    dropGone();
  });

/** Saves a change to the settings. Rust gets them whole, so the change is made on the newest ones when its turn comes. */
export const changeSettings = (change: (s: Settings) => Settings) => newSettings(() => api.saveSettings(change(app.settings)));

/** Gives the original tiers back. */
export const resetTiers = () => newSettings(api.resetTiers);

/** Saves a change that picks another theme. The one it replaces is kept for `undoTheme`. */
export const switchTheme = (change: (s: Settings) => Settings) => {
  const was = app.settings.theme;
  return changeSettings(change).then(() => {
    if (app.settings.theme !== was) app.previousTheme = was;
  });
};

/** Goes back to the theme before the last change of theme, once. */
export function undoTheme() {
  const back = app.previousTheme;
  app.previousTheme = null;
  return back === null ? Promise.resolve() : changeSettings((s) => ({ ...s, theme: back }));
}

/** Ends when everything sent with `inOrder` was answered. */
export const settled = () => line;

/** Pages with text typed and not stored yet register here: each answers true when something is still unsaved after it tried. */
export const unsaved = new Set<() => Promise<boolean>>();

/** Sends every review not stored yet and waits for every answer. True when something was refused meanwhile. */
export async function saveAll() {
  const before = refused;
  for (const id of drafts.keys()) {
    inOrder(async () => {
      const text = drafts.get(id);
      if (text === undefined) return; // stored, or its work deleted, while it waited
      await api.setReview(id, text);
      if (drafts.get(id) === text) drafts.delete(id);
    }).catch(fail);
  }
  const left = await Promise.all([...unsaved].map((flush) => flush()));
  await settled();
  return refused > before || left.some(Boolean);
}
