import * as api from "./api";
import { fromAToZ } from "./alphabet";
import { TYPES } from "./library";
import { sourceName } from "./sources";
import { app, blankPopular, fail, keyOf, say, sentence } from "./state.svelte";
import { t } from "./strings";
import type { DiscoverReply, Found, MediaType } from "./types";

const NOBODY: DiscoverReply = { source: null, catalog: false, found: [], more: false, titles: null, problem: null };
/** Pages in a row with nothing new, and the list is over: its Source goes round in circles. */
const IN_A_ROW = 3;

/** The popular works of a type, kept in `app.popular` so that nothing is asked twice. One that was dropped from there may still get an answer, which nobody sees. */
export class Popular {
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

export const kindOf = (type: MediaType) => t.types[type].many.toLowerCase();
export const viaOf = (source: string, here: boolean) => t.discover.via(sourceName(source), here);
/** Why there is no work to show, in a sentence. */
export const whyNone = (type: MediaType, { source, catalog, problem }: DiscoverReply) =>
  problem ?? (source === null ? (t.discover.needs[type] ?? t.found.noSource(kindOf(type))) : t.found.nothing(sourceName(source), catalog));

/** Each work once: the lists of a Source move between two pages, so one may repeat what came before. */
function once(found: Found[]) {
  const have = new Set<string>();
  return found.filter((f) => !have.has(keyOf(f)) && have.add(keyOf(f)));
}

/** Reads out loud what came for a type, if that is still on screen: All shows only the first page, and one type its popular works or the ones from A to Z. */
function tell(type: MediaType, list: Popular, about: "first" | "next" | "titles", text: string) {
  const { route } = app;
  if (app.popular.of[type] !== list || route.screen !== "discover") return;
  const ordered = app.letter !== null && !!list.reply.titles;
  if (route.type === "all" ? about === "first" : route.type === type && (about === "titles") === ordered) say(text);
}

/** Asks for the types that a Source serves; when they cannot be read, every type may have one. Asked on every visit: once another Source or Catalog is ready, such as one that finished downloading, the lists are asked for again. Not under a person who came back to the middle of one. */
export async function askTypes() {
  const mine = app.popular;
  const [live, here] = await Promise.all([api.sourcesState().catch(() => null), api.catalogsState().catch(() => null)]);
  if (mine !== app.popular) return;
  const types = live?.flatMap((s) => s.types) ?? TYPES;
  const ready = live && here ? JSON.stringify([live.map((s) => [s.id, s.on, s.key_saved, s.auth_failed]), here.map((c) => [c.id, !!c.installed])]) : "";
  if (!mine.types) Object.assign(mine, { types, ready });
  else if (ready && ready !== mine.ready && !app.scroll) app.popular = { ...blankPopular(), types, ready };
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
      next = await api.discover(type, list.page ? list.reply.source : null, list.page + 1);
    } catch (error) {
      next = { ...NOBODY, problem: sentence(error) };
    }
    if (next.problem) {
      list.reply = { ...list.reply, source: list.reply.source ?? next.source, titles: next.titles ?? list.reply.titles, problem: next.problem };
      break;
    }
    list.page++;
    list.reply = { ...next, found: once([...before, ...next.found]) };
    if (!next.more || list.reply.found.length > before.length || app.popular.of[type] !== list) break;
    if (i === IN_A_ROW - 1) list.reply = { ...list.reply, more: false };
  }
  list.busy = false;
  const { source, catalog, found, problem } = list.reply;
  const about = before.length ? "next" : "first";
  if (problem || !found.length) tell(type, list, about, whyNone(type, list.reply));
  else tell(type, list, about, before.length ? t.discover.soFar(found.length, kindOf(type)) : t.discover.arrived(kindOf(type), viaOf(source!, catalog)));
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
