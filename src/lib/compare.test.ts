import { expect, test } from "vitest";
import { compare, criticsSentence, moodOf, publicOf, publicRating, toHundred } from "./compare";
import { work } from "./test-works";
import type { ExternalRating, MediaType } from "./types";

const rating = (origin: string, value: number, out_of = 10, votes: number | null = 1000): ExternalRating => ({ origin, value, out_of, shown: `${value}/${out_of}`, votes, via: null, fetched_on: "2026-12-04" });
/** The public at a score from 0 to 100, as IMDb gives it. */
const pub = (of100: number, votes: number | null = 1000) => rating("imdb", of100 / 10, 10, votes);
const said = (score: number, r: ExternalRating) => compare(score, r, "ten")?.sentence;

test("the_spec_examples", () => {
  expect(said(98, pub(95))).toBe("You and most people agree.");
  expect(said(100, pub(85))).toBe("You and most people agree.");
  expect(said(92, pub(73))).toBe("You loved it. Most people like it.");
  expect(said(90, pub(35))).toBe("You loved it. Most people hate it.");
  expect(said(67, pub(85))).toBe("You thought it was fine. Most people love it.");
  expect(said(35, rating("openlibrary", 4.1, 5))).toBe("You hated it. Most people love it.");
  expect(said(0, pub(65))).toBe("You hated it. Most people find it fine.");
  expect(said(85, pub(80))).toBe("You and most people agree."); // 5 points apart is still agreeing
});

test("the_gap_follows_the_score_format", () => {
  expect(compare(84, pub(79), "ten")!.gap).toBe("you gave 0.5 more");
  expect(compare(84, pub(79), "hundred")!.gap).toBe("you gave 5 more");
  expect(compare(92, pub(79), "percent")!.gap).toBe("you gave 13 more"); // points, not a relative change
  expect(compare(74, pub(79), "hundred")!.gap).toBe("you gave 5 less");
  expect(compare(84, pub(79), "letters")!.gap).toBeNull();
  expect(compare(84, pub(79), "stars")!.gap).toBeNull();
  expect(compare(79, pub(79), "ten")!.gap).toBe("the same as yours");
});

test("fewer_than_50_votes_give_no_comparison", () => {
  expect(compare(80, pub(79, 49), "ten")).toBeNull();
  expect(compare(80, pub(79, 50), "ten")).not.toBeNull();
  expect(compare(80, pub(79, null), "ten")).not.toBeNull();
});

test("the_public_is_imdb_for_movies_and_myanimelist_for_anime_with_fallbacks", () => {
  const imdb = rating("imdb", 7.9), tmdb = rating("tmdb", 78, 100), rt = rating("rotten_tomatoes", 91, 100);
  expect(publicRating(work({ media_type: "movie", ratings: [rt, tmdb, imdb] }))).toBe(imdb);
  expect(publicRating(work({ media_type: "movie", ratings: [rt, tmdb] }))).toBe(tmdb);
  expect(publicRating(work({ media_type: "movie", ratings: [rt] }))).toBeNull();
  const tvmaze = rating("tvmaze", 8.2);
  expect(publicRating(work({ media_type: "series", ratings: [tmdb, tvmaze] }))).toBe(tvmaze);
  const mal = rating("myanimelist", 7.48), kitsu = rating("kitsu", 82, 100);
  expect(publicRating(work({ media_type: "anime", ratings: [kitsu, mal] }))).toBe(mal);
  expect(publicRating(work({ media_type: "anime", ratings: [kitsu] }))).toBe(kitsu);
  const mangadex = rating("mangadex", 8.6), mangaupdates = rating("mangaupdates", 7.7);
  expect(publicRating(work({ media_type: "manga", ratings: [mangadex, mangaupdates] }))).toBe(mangaupdates);
  expect(publicRating(work({ media_type: "manga", ratings: [kitsu] }))).toBeNull();
  const ol = rating("openlibrary", 3.7, 5);
  expect(publicRating(work({ media_type: "book", ratings: [ol] }))).toBe(ol);
  expect(publicRating(work({ media_type: "game", ratings: [imdb] }))).toBeNull();
  // A game is measured by Metacritic, and those are critics.
  const metacritic = rating("metacritic", 94, 100, null), steam = rating("steam", 96, 100);
  expect(publicRating(work({ media_type: "game", ratings: [steam, metacritic] }))).toBe(metacritic);
  expect(publicRating(work({ media_type: "game", ratings: [steam] }))).toBe(steam);
  expect([said(95, metacritic), said(50, metacritic)]).toEqual(["You and most critics agree.", "You did not like it. Most critics love it."]);
});

test("a_rating_out_of_5_is_compared_out_of_100", () => {
  expect(toHundred({ value: 3.7, out_of: 5 })).toBe(74);
  expect(toHundred({ value: 7.9, out_of: 10 })).toBe(79);
  expect(toHundred({ value: 91, out_of: 100 })).toBe(91);
  expect(compare(74, rating("openlibrary", 3.7, 5), "ten")!.gap).toBe("the same as yours");
});

test("a rating that is off gives its place to the next one, and each site has its own line between good and bad", () => {
  expect(publicRating(work({ media_type: "movie", ratings: [rating("imdb", 8), rating("tmdb", 7)] }), ["imdb"])!.origin).toBe("tmdb");
  expect(publicOf({ media_type: "movie", rated: [["imdb", 80], ["tmdb", 70]] }, ["imdb"])).toBe(70);
  expect(publicOf({ media_type: "movie", rated: [["imdb", 80]] }, ["imdb"])).toBeNull();
  const mood = (origin: string, value: number, type: MediaType = "movie") => moodOf({ origin, value, out_of: 100 }, type);
  expect([mood("rotten_tomatoes", 60), mood("rotten_tomatoes_audience", 59)]).toEqual(["good", "bad"]);
  expect([mood("metacritic", 61), mood("metacritic", 60), mood("metacritic", 39)]).toEqual(["good", "mixed", "bad"]);
  expect([mood("metacritic", 74, "game"), mood("metacritic", 49, "game")]).toEqual(["mixed", "bad"]);
});

test("the_critics_sentence_says_like_or_unlike_only_at_the_ends", () => {
  expect(criticsSentence(90, 81)).toBe("81% of critics liked it, like you.");
  expect(criticsSentence(40, 81)).toBe("81% of critics liked it, unlike you.");
  expect(criticsSentence(70, 81)).toBe("81% of critics liked it.");
  expect(criticsSentence(null, 81)).toBe("81% of critics liked it.");
  expect(criticsSentence(30, 60)).toBe("60% of critics liked it, unlike you.");
  expect(criticsSentence(85, 60)).toBe("60% of critics liked it, like you.");
});
