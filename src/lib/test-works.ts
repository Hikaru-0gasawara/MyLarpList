import type { Out, Work, WorkCard } from "./types";

// Test data only: the program always gets its works from Rust.
let id = 0;
export const card = (title: string, over: Partial<WorkCard> = {}): WorkCard => ({
  id: ++id, media_type: "movie", anime_film: false, title, year: null, creator: "", original_title: null, cover: null, status: "finished", score: null, topics: [], tags: [], folders: [], changed_at: "2026-12-04T10:00:00", finished_on: null, done: 0, total: null, release: null, latest: null, rated: [], runtime: null, ...over,
});

export const POKEMON = card("Pokémon", { media_type: "anime", topics: ["Adventure"], year: 1997 });
export const HEREDITARY = card("Hereditary", { creator: "Ari Aster", topics: ["Horror", "Grief"], score: 92, year: 2018 });
export const SHINING = card("The Shining", { media_type: "book", creator: "Stephen King", topics: ["Horror"], score: 90, year: 1977 });
export const DUNE = card("Dune", { media_type: "book", creator: "Frank Herbert", topics: ["Sci-fi"], status: "planned", year: 1965 });
export const WORKS = [POKEMON, HEREDITARY, SHINING, DUNE];

/** What a Source says that comes out: a game, on 12 January 2027. */
export const comes = (title: string, over: Partial<Out> = {}): Out => ({ source: "steam", code: title.toLowerCase(), media_type: "game", title, year: null, creator: "", thumb: null, adult: false, anime_like: false, on: "2027-01-12", kind: "work", part: null, at: null, airs: null, until: null, original: null, ...over });

/** The whole work, as its page reads it. */
export const work = (over: Partial<Work> = {}): Work => ({
  id: 1, media_type: "movie", anime_film: false, title: "Dune", year: null, creator: "", synopsis: "", cover: null, banner: null, status: "planned", score: null, review: "", topics: [], tags: [], total: null, volumes: null, article: null, notes: 0, passes: [{ id: 1, started_on: null, finished_on: null, done: 0, minutes: null }], spent: { minutes: 0, estimated: 0 }, added_on: "2026-12-04", source: null, codes: [], original_title: null, release: null, latest: null, ratings: [], fetched_on: null, cast: null, crew: null, watch: null, trailer: null, facts: null, popularity: null, parts: [], listed: null, edition: null, volumes_out: [], links: [], theaters_until: null, ...over,
});
