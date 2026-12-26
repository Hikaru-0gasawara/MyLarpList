import * as api from "./api";
import type { Coming } from "./calendar";
import { Answer, apart, ask, visible, workOf } from "./discover.svelte";
import { isOf, onTypes } from "./library";
import { app, inOrder, sentence } from "./state.svelte";
import type { MediaType, Out, OwnCinema, Playing, Released, WorkCard } from "./types";

// What comes out besides the works in the list, for the Calendar and for Season. Kept in `app.released`, so that Back finds it; Rust keeps it for a day, and is asked on every visit, as another Source may be ready since.

/** The types with a Source that says the day of what comes out, and those that come out in seasons. Nobody says it honestly of the others. */
export const DATED: MediaType[] = ["movie", "series", "anime", "manga", "game", "music"];
export const SEASONAL: MediaType[] = ["anime", "manga"];

const failed = (problem: string): Released => ({ asked_at: null, out: [], problem });

export const releasedOf = (type: MediaType, from: string, to: string): Answer<Released> | undefined => app.released[`${type}/${from}/${to}`];
export function askReleased(types: MediaType[], from: string, to: string, again = false) {
  for (const x of types) void ask(app.released, `${x}/${from}/${to}`, true, () => api.released(x, from, to, again), failed);
}

/** `first`: the first day of the season. */
export const seasonAnswer = (type: MediaType, first: string): Answer<Released> | undefined => app.released[`${type}/${first}`];
export const askSeason = (type: MediaType, first: string, again = false) => void ask(app.released, `${type}/${first}`, true, () => api.season(type, first, again), failed);

/** `city`: null for only which cities there are. */
export const playingIn = (city: string | null): Answer<Playing> | undefined => app.playing[city ?? ""];
export const askPlaying = (city: string | null, again = false) => void ask(app.playing, city ?? "", true, () => api.cinemas(city, again), (problem) => ({ asked_at: null, until: null, cities: [], cinemas: [], movies: [], problem }));

/** Reads the cinemas that the person wrote, or changes one of them. */
export const ownCinemas = async (send: () => Promise<OwnCinema[]> = api.listOwnCinemas) => void (app.cinemas = await inOrder(send));
/** Those of the country and the city that are looked at. */
export const ownHere = () => app.cinemas.filter((c) => c.country === app.settings.watch_country && (!c.city || !app.settings.cinema_city || c.city === app.settings.cinema_city));

/** Whether nobody could be asked: every Source of the type is off, or waits for a key. */
export const nobody = (a: Answer<Released> | undefined) => !!a?.reply && !a.reply.asked_at && !a.reply.problem;

/** What came of these answers, each with the work of the list that it is. What the person hid or dropped is left out, and so is what they planned while the Calendar does not show it. */
export function comingFrom(answers: (Answer<Released> | undefined)[], planned = app.settings.calendar_planned): Coming[][] {
  // Many albums have the same title, so of music the artist counts too.
  const nameOf = (type: MediaType, title: string, creator: string) => [type, title, type === "music" ? creator : ""].join("/").toLowerCase();
  const byName = new Map<string, WorkCard>();
  for (const w of app.works) for (const type of w.anime_film ? (["movie", "anime"] as const) : [w.media_type]) for (const title of [w.original_title, w.title]) if (title) byName.set(nameOf(type, title, w.creator), w);
  // By its code, or by its name, as another Source may have given the work. Not a new one with the name of an old one: by its code, one of 1997 may be back in the theaters.
  const own = (o: Out) => {
    const known = workOf(o);
    if (known) return known;
    const w = byName.get(nameOf(o.media_type, o.title, o.creator));
    return w && (o.year === null || w.year === null || Math.abs(o.year - w.year) <= 1) ? w : null;
  };
  // A work of a type that is off in the menu shows nowhere, so its release stands as that of any other.
  const on = onTypes(app.settings);
  const all = answers.flatMap((a) => a?.reply?.out ?? []);
  return answers.map((a) => visible(apart(a?.reply?.out ?? [], all)).map((out) => ({ out, work: own(out) })).filter((c) => c.work?.status !== "dropped" && (planned || c.work?.status !== "planned")).map((c) => (c.work && !isOf(c.work, ...on) ? { ...c, work: null } : c)));
}
