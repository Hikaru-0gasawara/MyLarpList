import { expect, test } from "vitest";
import { canSuggest, highlights, likedTopics, suggest, tastes } from "./suggest";
import { card } from "./test-works";
import type { Candidate, MediaType, WorkCard } from "./types";

const TODAY = "2026-12-22";
const scored = (topic: string, ...scores: number[]) => scores.map((score, i) => card(`${topic} ${i + 1}`, { media_type: "book", topics: [topic], score }));
const candidate = (title: string, media_type: MediaType, topics: string[], because: number[] = []): Candidate => ({ source: "tmdb", code: title, media_type, title, year: 2020, creator: "", thumb: null, adult: false, anime_like: false, topics, because });
const run = (works: WorkCard[], candidates: Candidate[], warned = true) => suggest(candidates, works, tastes(works, TODAY), warned);
const titles = (works: WorkCard[], candidates: Candidate[], warned = true) => run(works, candidates, warned).map((s) => s.found.title);

// The seven examples of the design, which stay when the numbers change.
test("five horror books scored high bring horror of the other types among the first", () => {
  const works = [...scored("Horror", 90, 90, 90, 90, 90), ...scored("Comedy", 70, 72)];
  expect(titles(works, [candidate("Funny film", "movie", ["Comedy"]), candidate("Funny manga", "manga", ["Comedy"]), candidate("Horror manga", "manga", ["Horror"]), candidate("Horror film", "movie", ["Horror"])]).slice(0, 2).sort()).toEqual(["Horror film", "Horror manga"]);
});

test("six high scores of a topic weigh more than a single perfect one", () => {
  const taste = tastes([...scored("Space", 100), ...scored("Heist", 90, 90, 90, 90, 90, 90)], TODAY);
  expect(likedTopics(taste)).toEqual(["Heist", "Space"]);
});

test("a topic with only low scores comes rarely, last and with its warning", () => {
  const works = [...scored("Romance", 35, 50), ...scored("Comedy", 90, 90)];
  const list = run(works, [candidate("Love", "movie", ["Romance"]), candidate("Funny love", "movie", ["Romance", "Comedy"]), ...["A", "B", "C", "D"].map((x) => candidate(x, "movie", ["Comedy"])), candidate("Another love", "movie", ["Comedy", "Romance"])]);
  expect(list.map((s) => s.found.title)).toEqual(["A", "B", "C", "D", "Funny love"]); // one in five, and never without a reason to be there
  expect(list[4].warning).toMatchObject({ topic: "Romance", of: 2, liked: null });
  expect(list[4].warning!.low.map((w) => w.score)).toEqual([50, 35]);
  expect(titles(works, [candidate("Funny love", "movie", ["Romance", "Comedy"])], false)).toEqual([]);
});

test("a topic mostly low with one liked work says which one it was", () => {
  const [s] = run(scored("Supernatural", 52, 58, 85), [candidate("Ghosts", "anime", ["Supernatural"])]);
  expect(s.warning).toMatchObject({ topic: "Supernatural", of: 3 });
  expect([s.warning!.liked!.score, s.warning!.low.map((w) => w.score), s.because.map((w) => w.score)]).toEqual([85, [58, 52], [85]]);
});

test("scores in the middle, a single low one, and one low of two give no warning", () => {
  for (const scores of [[65, 70], [30], [20, 90]]) {
    const works = [...scored("Western", ...scores), ...scored("Comedy", 90, 90)];
    expect(run(works, [candidate("X", "movie", ["Western", "Comedy"])])[0].warning).toBeNull();
  }
  // The single low one still weighs against it.
  expect(titles([...scored("Western", 30), ...scored("Comedy", 90, 90)], [candidate("Funny western", "movie", ["Western", "Comedy"]), candidate("Funny", "movie", ["Comedy"])])).toEqual(["Funny", "Funny western"]);
});

test("a warning with only low scores wins over the other kind", () => {
  const works = [...scored("Supernatural", 52, 58, 85), ...scored("Romance", 35, 50), ...scored("Comedy", 90)];
  expect(run(works, [candidate("X", "movie", ["Supernatural", "Romance", "Comedy"])])[0].warning!.topic).toBe("Romance");
});

test("what a liked work leads to comes first, and is the first reason", () => {
  const works = [...scored("Comedy", 90, 88), card("Loved", { score: 95, topics: ["Space"] }), card("Meh", { score: 60 })];
  const [loved, meh] = [works[2].id, works[3].id];
  const list = run(works, [candidate("Funny", "movie", ["Comedy"]), candidate("Alike", "movie", ["Comedy"], [loved]), candidate("Alike to a meh one", "movie", [], [meh]), candidate("Nothing known", "movie", ["Vikings"])]);
  expect(list.map((s) => s.found.title)).toEqual(["Alike", "Funny"]);
  expect(list[0].because.map((w) => w.title)).toEqual(["Loved", "Comedy 1"]);
  expect(list[1].because.map((w) => w.score)).toEqual([90, 88]);
});

test("a work finished lately counts twice, and one dropped without a score counts against its topics", () => {
  const likes = (works: WorkCard[]) => tastes(works, TODAY).get("Space")?.likes;
  expect(likes([card("A", { topics: ["Space"], score: 95 })])).toBe(10);
  expect(likes([card("A", { topics: ["Space"], score: 95, finished_on: "2026-12-01" })])).toBe(15);
  expect(likes([card("A", { topics: ["Space"], score: 95, finished_on: "2026-09-22" })])).toBe(10);
  expect(likes([card("A", { topics: ["Space"], status: "dropped" })])).toBe(-5);
  expect(likes([card("A", { topics: ["Space"], status: "planned" })])).toBeUndefined();
});

test("the types take turns, and three scores are needed", () => {
  const works = scored("Horror", 90, 90, 90);
  expect(titles(works, [candidate("M1", "movie", ["Horror"]), candidate("M2", "movie", ["Horror"]), candidate("B1", "book", ["Horror"])])).toEqual(["M1", "B1", "M2"]);
  expect([canSuggest(works), canSuggest([...works.slice(1), card("No score")])]).toEqual([true, false]);
});

test("the topics that tell a work are its narrow ones and a broad one", () => {
  expect(highlights(["Drama", "Vampires", "Gothic", "Religion", "Horror"])).toEqual(["Vampires", "Gothic", "Drama"]);
  expect(highlights(["Vampires", "Gothic", "Religion", "Magic"])).toEqual(["Vampires", "Gothic", "Religion"]);
  expect(highlights(["Drama", "Horror"])).toEqual(["Drama", "Horror"]);
});

test("a later season is not suggested to who does not have the anime in the list", () => {
  const works = [...scored("Comedy", 90, 90), card("Paper Tide", { media_type: "anime", score: null })];
  const names = ["Iron Garden Season 2", "Iron Garden 2nd Season", "Iron Garden Final Season", "Iron Garden Part 2", "Iron Garden Season 1", "Four Seasons", "Paper Tide Season 2"];
  expect(titles(works, names.map((x) => candidate(x, "anime", ["Comedy"])))).toEqual(["Iron Garden Season 1", "Four Seasons", "Paper Tide Season 2"]);
  expect(titles(works, [candidate("Orbit Part 2", "movie", ["Comedy"])])).toEqual(["Orbit Part 2"]);
});
