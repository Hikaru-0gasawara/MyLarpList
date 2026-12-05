import type { WorkCard } from "./types";

// Test data only: the program always gets its works from Rust.
let id = 0;
export const card = (title: string, over: Partial<WorkCard> = {}): WorkCard => ({
  id: ++id, media_type: "movie", title, year: null, creator: "", cover: null, status: "finished", score: null, topics: [], changed_at: "2026-12-04T10:00:00", ...over,
});

export const POKEMON = card("Pokémon", { media_type: "anime", topics: ["Adventure"], year: 1997 });
export const HEREDITARY = card("Hereditary", { creator: "Ari Aster", topics: ["Horror", "Grief"], score: 92, year: 2018 });
export const SHINING = card("The Shining", { media_type: "book", creator: "Stephen King", topics: ["Horror"], score: 90, year: 1977 });
export const DUNE = card("Dune", { media_type: "book", creator: "Frank Herbert", topics: ["Sci-fi"], status: "planned", year: 1965 });
export const WORKS = [POKEMON, HEREDITARY, SHINING, DUNE];
