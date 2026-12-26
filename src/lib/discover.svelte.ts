import * as api from "./api";
import { fromAToZ } from "./alphabet";
import { onTypes, TYPES } from "./library";
import { sourceName } from "./sources";
import { formatDay, today } from "./dates";
import { formatScore } from "./score";
import { canSuggest, likedTopics, likedWorks, suggest, tastes, type Suggestion, type Warning } from "./suggest";
import { anyWork, app, blankPopular, fail, inOrder, keyOf, say, sentence, shownWorks, type Picks } from "./state.svelte";
import { t } from "./strings";
import type { DiscoverReply, Found, MediaType, Narrow, Settings, Suggested } from "./types";

const NOBODY: DiscoverReply = { source: null, catalog: false, found: [], more: false, titles: null, problem: null };
/** Pages in a row with nothing new, and the list is over: its Source goes round in circles. */
const IN_A_ROW = 3;

/** The popular works of a type, kept in `app.popular` so that nothing is asked twice. One that was dropped from there may still get an answer, which nobody sees. */
export class Popular {
  /** What it is narrowed to: nothing, for the popular works. */
  constructor(readonly filter: Narrow = anyWork()) {}
  /** The last answer, with the works of every page in `found`. Its `problem` is of the last ask. */
  reply = $state.raw(NOBODY);
  busy = $state(false);
  /** The last page read. */
  page = 0;
  /** The best known works from A to Z, null until they are read. */
  titles = $state.raw<ReturnType<typeof fromAToZ> | null>(null);
  titlesBusy = false;
  titlesProblem = $state("");
}

/** An answer that is replaced as a whole, and whether another is on its way. */
export class Answer<T> {
  reply = $state.raw<T | null>(null);
  busy = $state(false);
}

export const kindOf = (type: MediaType) => t.types[type].many.toLowerCase();
export const viaOf = (source: string, here: boolean) => t.discover.via(sourceName(source), here);
/** Why there is no work to show, in a sentence. */
export const whyNone = (type: MediaType, { filter, reply: { source, catalog, problem } }: Popular) =>
  problem ?? (narrowKey(type, filter) ? t.discover.noneNarrow : source === null ? (t.discover.needs[type] ?? t.found.noSource(kindOf(type))) : t.found.nothing(sourceName(source), catalog));

/** An anime film comes from the Sources of movies and from the ones of anime, under two names: where both are listed together, only the one of anime stays. `all`: what is listed there. */
export const apart = <T extends Found>(found: T[], all: Found[] = found): T[] => (all.some((f) => f.media_type === "anime") ? found.filter((f) => !(f.anime_like && f.media_type === "movie")) : found);

/** Each work once: the lists of a Source move between two pages, so one may repeat what came before. */
export function once(found: Found[]) {
  const have = new Set<string>();
  return apart(found).filter((f) => !have.has(keyOf(f)) && have.add(keyOf(f)));
}

/** Reads out loud what came for a type, if that is still on screen: All shows only the first page, and one type its popular works or the ones from A to Z. */
function tell(type: MediaType, list: Popular, about: "first" | "next" | "titles", text: string) {
  const { route } = app;
  if (route.screen !== "discover" || (route.view && route.view !== "popular") || (app.picks.types.length && !app.picks.types.includes(type))) return;
  if (!narrowsOf(type, app.picks).some((narrow) => listOf(type, narrow) === list)) return;
  const ordered = app.letter !== null && !!list.reply.titles;
  if (route.type === "all" ? about === "first" : route.type === type && (about === "titles") === ordered) say(text);
}

/** No Source has a list of the popular works of these types, whatever is turned on. */
const UNLISTED: MediaType[] = ["comic", "video"];

/** Asks for the types that a Source serves; when they cannot be read, every type may have one. Asked on every visit: once another Source or Catalog is ready, such as one that finished downloading, the lists are asked for again. Not under a person who came back to the middle of one. */
export async function askTypes() {
  const mine = app.popular;
  const [live, here] = await Promise.all([api.sourcesState().catch(() => null), api.catalogsState().catch(() => null)]);
  if (mine !== app.popular) return;
  const types = (live?.flatMap((s) => s.types) ?? TYPES).filter((x) => !UNLISTED.includes(x));
  const ready = live && here ? JSON.stringify([live.map((s) => [s.id, s.on, s.key_saved, s.auth_failed]), here.map((c) => [c.id, !!c.installed])]) : "";
  if (!mine.types) Object.assign(mine, { types, ready });
  else if (ready && ready !== mine.ready && !app.scroll) app.popular = { ...blankPopular(), types, ready };
}

/** Asks for the first page of each of these types that was not asked for yet. */
export function askFirst(types: MediaType[]) {
  for (const x of types) if (!app.popular.of[x]) void askPage(x, (app.popular.of[x] = new Popular()));
}

const narrowKey = (type: MediaType, { best, topic, decade }: Narrow) => (best || topic !== null || decade !== null ? JSON.stringify([type, best, topic, decade]) : "");
/** The list of a type narrowed so, once it was asked for. */
export function listOf(type: MediaType, narrow: Narrow): Popular | undefined {
  const key = narrowKey(type, narrow);
  return key ? app.popular.narrowed[key] : app.popular.of[type];
}
/** Whether the first answer of a type came, which says what its list may be narrowed to. */
export const isRead = (type: MediaType) => !!app.popular.of[type] && (!app.popular.of[type].busy || app.popular.of[type].page > 0);
/** The lists of a type that these filters ask for: one for each genre in each decade. None when the type cannot be narrowed so: only a Catalog knows the years, and only that of IMDb crosses them, or the ratings, with a genre. */
export function narrowsOf(type: MediaType, { topics, decades, best }: Picks): Narrow[] {
  const base = app.popular.of[type]?.reply;
  // What came of it is what there is to say, but the Catalog on this computer still answers for a decade.
  if (!base || !isRead(type) || (base.problem && !base.found.length && !(base.titles && decades.length && !topics.length))) return [anyWork()];
  if (best && !base.best && !topics.length && !decades.length) return []; // what is popular is not what is best rated
  const crosses = base.titles === "imdb";
  const known = topics.filter((x) => base.topics?.includes(x));
  if ((topics.length && !known.length) || (decades.length && (!base.titles || (topics.length && !crosses)))) return [];
  const rated = best && !!base.best && (crosses || !topics.length);
  return (topics.length ? known : [null]).flatMap((topic) => (decades.length ? decades : [null]).map((decade) => ({ best: rated, topic, decade })));
}
/** What the list of a type is called: "Popular movies", "Best rated horror movies from the 1990s". */
export const nameOf = (type: MediaType, { best, topic, decade }: Narrow) => t.discover.listName(best, topic, kindOf(type), decade);

/** Asks for the first page of a narrowed list, unless it was asked for. */
export function askNarrowed(type: MediaType, narrow: Narrow) {
  const key = narrowKey(type, narrow);
  if (key && !app.popular.narrowed[key]) void askPage(type, (app.popular.narrowed[key] = new Popular(narrow)));
}

/** Asks for what may be suggested of these types, or again of all of them: Rust answers what it kept of today, and asks the Sources otherwise. */
export function askSuggested(types: MediaType[], again = false) {
  const works = shownWorks();
  if (!app.settings.suggestions || !canSuggest(works)) return;
  const topics = likedTopics(tastes(works, today()));
  // What entered the list since, from the search too, is not suggested. One added from its card stays there until the next visit.
  const others = (reply: Suggested): Suggested => ({ ...reply, found: reply.found.filter((f) => !workOf(f)) });
  const send = async (x: MediaType) => others(await api.suggested(x, likedWorks(works, x).map((w) => w.id), topics, again));
  for (const x of types) {
    const kept = app.popular.suggested[x];
    if (kept?.reply) kept.reply = others(kept.reply);
    ask(app.popular.suggested, x, again, () => send(x), (problem) => ({ asked_at: null, found: [], problem }));
  }
}

/** The same for what is new. The albums are read on every visit: Rust keeps the whole month, and an artist may have entered the list since. */
export function askReleases(types: MediaType[], again = false) {
  for (const x of types) if (t.discover.lists[x]) ask(app.popular.releases, x, again || x === "music", () => api.releases(x, again), (problem) => ({ asked_at: null, lists: [], problem }));
}

/** One answer for each key: a type, or a type and its days. A failure keeps what came before, and says why. */
export async function ask<K extends string, T extends { problem: string | null }>(all: Partial<Record<K, Answer<T>>>, key: K, again: boolean, send: () => Promise<T>, failed: (problem: string) => T) {
  if (all[key]?.busy || (all[key] && !again)) return;
  const mine = (all[key] ??= new Answer<T>());
  mine.busy = true;
  try {
    mine.reply = await send();
  } catch (error) {
    mine.reply = mine.reply ? { ...mine.reply, problem: sentence(error) } : failed(sentence(error));
  }
  mine.busy = false;
}

/** A Catalog gives no picture, so it is asked for by the code. */
export const fromCatalog = (f: Found) => !f.thumb && ["imdb", "openlibrary", "manami"].includes(f.source);

/** The work of the list that a result became here, or turned out to be when it was added. */
export const addedId = (f: Found) => app.added[keyOf(f)] ?? app.joined[keyOf(f)];
/** One work under the codes of two Sources. */
export const sameWork = (w: { media_type: MediaType; title: string; year: number | null }) => `${w.media_type}/${w.title.toLowerCase()}/${w.year}`;

/** The work of the list that a result is: added from here, or known by one of its codes. */
export function workOf(f: Found) {
  const id = addedId(f) ?? app.codes[keyOf(f)];
  return id === undefined ? null : (app.works.find((w) => w.id === id) ?? null);
}

/** What a hidden work is known by: another Source may have it too. */
export const hiddenBy = (f: Found) => [keyOf(f), sameWork(f)];

/** Leaves out what the person hid. `unknown`: and what was in the list before, also under a code that the list does not have. One added from here stays in its place. */
export function visible<T extends Found>(found: T[], unknown = false): T[] {
  const have = new Set(unknown ? app.works.flatMap((w) => (w.anime_film ? (["movie", "anime"] as const).map((media_type) => sameWork({ ...w, media_type })) : [sameWork(w)])) : []);
  return found.filter((f) => !app.hidden.has(keyOf(f)) && !app.hidden.has(sameWork(f)) && (!unknown || addedId(f) !== undefined || (app.codes[keyOf(f)] === undefined && !have.has(sameWork(f)))));
}

/** What to suggest of these types, the best first. */
export function suggestionsOf(types: MediaType[]): Suggestion[] {
  if (!app.settings.suggestions) return [];
  const works = shownWorks();
  // One that got a score would be its own reason.
  const found = apart(visible(types.flatMap((x) => app.popular.suggested[x]?.reply?.found ?? []), true)).filter((f) => (workOf(f)?.score ?? null) === null);
  return suggest(found, works, tastes(works, today()), app.settings.warned);
}

/** "New for you", each with the finished work it is about. What the person hid or already has is left out, and so is what the settings of now do not show. */
export function newsShown() {
  const byId = new Map(shownWorks().map((w) => [w.id, w]));
  const on = onTypes(app.settings);
  return app.news.flatMap((news) => {
    const work = byId.get(news.work_id);
    return work && (!news.found || (on.includes(news.found.media_type) && (app.settings.show_adult || !news.found.adult) && visible([news.found], true).length)) ? [{ news, work }] : [];
  });
}

/** "Severance 9.5, Dark 9.3 and Lost 9.1" */
const cited = (works: { title: string; score: number }[], s: Settings) => t.and(works.map((w) => `${w.title} ${formatScore(w.score, s.score_format)}`));
/** `most`: one work under a cover, where there is little room. */
export const reasonOf = ({ because }: Suggestion, s: Settings, most = 2) => t.discover.reason(cited(because.slice(0, most), s));
/** Three works at most: the sentence has to fit a card. */
export const warningText = ({ topic, low, of, liked }: Warning, s: Settings) =>
  liked ? t.discover.warnMixed(low.length, of, topic, cited(low.slice(0, 3), s), cited([liked], s)) : t.discover.warnLow(topic, cited(low.slice(0, 3), s));

/** What stands under a release: when it is out. `kind`: with the type before it, in a row of several. */
export function whenOut(f: Found, kind = false) {
  const season = f.media_type === "series" && f.year !== null && !!f.on && Number(f.on.slice(0, 4)) > f.year;
  return [kind && t.types[f.media_type].one, season && t.discover.newSeason, f.on ? formatDay(f.on, app.settings) : f.year].filter(Boolean).join(", ");
}

/** Reads what the person hid and what is new for them, which other screens and the check at open change. */
export async function readMarks() {
  try {
    const [hidden, news] = await Promise.all([api.listHidden(), api.listNews()]);
    app.hidden = new Set(hidden.flatMap(hiddenBy));
    app.news = news;
  } catch (error) {
    fail(error);
  }
}

/** Takes news away, because the person opened it or does not want it. */
export async function closeNews(id: number) {
  app.news = app.news.filter((n) => n.id !== id);
  try {
    await inOrder(() => api.closeNews(id));
  } catch (error) {
    fail(error);
  }
}

/** Asks for the next page of a type, which at first is the first one, after the one asked before it was answered. */
export async function askPage(type: MediaType, list: Popular) {
  if (list.busy) return;
  list.busy = true;
  const before = list.reply.found;
  list.reply = { ...list.reply, problem: null };
  for (let i = 0; i < IN_A_ROW; i++) {
    let next: DiscoverReply;
    try {
      next = await api.discover(type, list.page ? list.reply.source : null, list.page + 1, $state.snapshot(list.filter));
    } catch (error) {
      next = { ...NOBODY, problem: sentence(error) };
    }
    if (next.problem) {
      list.reply = { ...list.reply, source: list.reply.source ?? next.source, titles: next.titles ?? list.reply.titles, problem: next.problem };
      break;
    }
    list.page++;
    const { topics, best } = list.page > 1 ? list.reply : next; // only the first page says what the list may be narrowed to
    list.reply = { ...next, topics, best, found: once([...before, ...next.found]) };
    if (!next.more || list.reply.found.length > before.length || listOf(type, list.filter) !== list) break;
    if (i === IN_A_ROW - 1) list.reply = { ...list.reply, more: false };
  }
  list.busy = false;
  const { source, catalog, found, problem } = list.reply;
  const about = before.length ? "next" : "first";
  if (problem || !found.length) tell(type, list, about, whyNone(type, list));
  else tell(type, list, about, before.length ? t.discover.soFar(found.length, kindOf(type)) : t.discover.arrived(nameOf(type, list.filter), viaOf(source!, catalog)));
}

/** Reads the best known works of a type, once, and puts them in order. */
export async function askTitles(type: MediaType, list: Popular) {
  if (list.titles || list.titlesBusy) return;
  list.titlesBusy = true;
  list.titlesProblem = "";
  try {
    list.titles = fromAToZ(once(await api.bestKnown(type)));
  } catch (error) {
    list.titlesProblem = sentence(error);
  }
  list.titlesBusy = false;
  tell(type, list, "titles", list.titles ? t.discover.inOrder(list.titles.found.length, kindOf(type)) : list.titlesProblem);
}

let asked = 0; // reads of the codes: only the newest one counts

/** Reads which work of the list each code is. */
export async function readCodes() {
  const mine = ++asked;
  try {
    const codes = await api.listCodes();
    if (mine === asked) app.codes = Object.fromEntries(codes.map(([source, code, work]) => [`${source}/${code}`, work]));
  } catch (error) {
    fail(error);
  }
}
