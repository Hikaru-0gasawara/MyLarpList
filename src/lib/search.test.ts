import { expect, test } from "vitest";
import { whereSent } from "./search";
import type { MediaType } from "./types";

const row = (type: MediaType, source: string, catalog = false) => ({ type, source, catalog });

test("where_the_text_went_in_one_sentence", () => {
  expect(whereSent([row("movie", "imdb", true), row("series", "tvmaze"), row("anime", "kitsu"), row("manga", "mangadex"), row("book", "openlibrary", true)])).toBe(
    "Movies and books were searched on this computer. For series, anime and manga, the text was sent to TVmaze, Kitsu and MangaDex.",
  );
  expect(whereSent([row("series", "tvmaze"), row("anime", "kitsu")])).toBe("For series and anime, the text was sent to TVmaze and Kitsu.");
  expect(whereSent([])).toBe("");
  // A type in both halves: its Catalog answered, then the next ready Source.
  expect(whereSent([row("game", "vndb", true), row("game", "vndb")])).toBe("Visual novels were searched on this computer. For games, the text was sent to VNDB.");
  expect(whereSent([row("movie", "imdb", true), row("movie", "tmdb")])).toBe("Movies were searched on this computer. For movies, the text was sent to TMDB.");
  // No type and no Source twice.
  expect(whereSent([row("movie", "tmdb"), row("series", "tvmaze"), row("series", "tmdb")])).toBe("For movies and series, the text was sent to TMDB and TVmaze.");
});
