import { expect, test } from "vitest";
import { filterWorks, KINDS, noFilters, ofType, onTypes, searchWorks, statusCounts, statusName, tagChoices, topicChoices, topTopics, TYPES, workMeta, workTopics, type Filters } from "./library";
import { PATHS } from "./parts/Icon.svelte";
import { t } from "./strings";
import { DEFAULTS } from "./test-settings";
import { card as work, DUNE as dune, WORKS as works } from "./test-works";
import type { WorkCard } from "./types";

const titles = (list: WorkCard[]) => list.map((w) => w.title);
const search = (text: string, type: Filters["type"] = "all", list = works) => titles(searchWorks(list, text, type));
const filter = (f: Partial<Filters>, list = works) => titles(filterWorks(list, { ...noFilters(), ...f }, DEFAULTS));

test("search also matches the original title", () => {
  const found = [work("City of God", { original_title: "Cidade de Deus" }), work("Dune")];
  for (const text of ["cidade de deus", "Cidade", "CIDADE DE DEUS"]) expect(searchWorks(found, text, "all").map((w) => w.title)).toEqual(["City of God"]);
  expect(searchWorks([work("Amélie", { original_title: "Le Fabuleux Destin" })], "amelie le", "all")).toEqual([]); // never across two fields
});

test("search looks at title, creator and topics, and ignores case and accents", () => {
  expect(search("pokemon")).toEqual(["Pokémon"]);
  expect(search("POKÉMON")).toEqual(["Pokémon"]);
  expect(search("HORROR")).toEqual(["Hereditary", "The Shining"]);
  expect(search("aster")).toEqual(["Hereditary"]);
  expect(search("  dune ")).toEqual(["Dune"]);
  expect(search("horror", "book")).toEqual(["The Shining"]);
});

test("a search with nothing to look for finds nothing", () => {
  expect(search("")).toEqual([]);
  expect(search("  ")).toEqual([]);
  expect(search("\u0301")).toEqual([]); // an accent on its own is empty once accents are ignored
});

test("text in another script only finds what really has it", () => {
  expect(search("进")).toEqual([]);
  expect(search("巨人", "all", [...works, work("進撃の巨人")])).toEqual(["進撃の巨人"]);
  // ば and は are different letters, not the same letter with an accent
  expect(search("ば", "all", [work("はな"), work("ばら")])).toEqual(["ばら"]);
});

test("a search does not match across the title and the creator", () => {
  expect(search("dune frank")).toEqual([]);
});

test("titles that start with the text come first, the rest keeps its order", () => {
  const list = [work("The Dune Book"), work("Sand", { topics: ["Dune"] }), dune, work("DUNE: Part Two")];
  expect(search("dune", "all", list)).toEqual(["Dune", "DUNE: Part Two", "The Dune Book", "Sand"]);
});

test("a work needs every chosen topic", () => {
  expect(filter({ topics: ["Horror"] })).toEqual(["Hereditary", "The Shining"]);
  expect(filter({ topics: ["Horror", "Grief"] })).toEqual(["Hereditary"]);
});

test("a work needs every chosen tag, and tags and topics combine with and", () => {
  const owned = work("Owned", { tags: ["DVD", "Gift"], topics: ["Horror"] });
  const dvd = work("Disc", { tags: ["DVD"], topics: ["Horror"] });
  const gift = work("Gift", { tags: ["Gift"] });
  const list = [owned, dvd, gift, ...works];
  expect(filter({ tags: ["DVD"] }, list)).toEqual(["Owned", "Disc"]);
  expect(filter({ tags: ["DVD", "Gift"] }, list)).toEqual(["Owned"]);
  expect(filter({ tags: ["Gift"], topics: ["Horror"] }, list)).toEqual(["Owned"]);
  expect(filter({ tags: ["DVD"], topics: ["Grief"] }, list)).toEqual([]);
  expect(statusCounts(list, { ...noFilters(), tags: ["DVD", "Gift"] }, DEFAULTS).all).toBe(1);
});

test("tag choices follow the same rule as topic choices", () => {
  const list = [work("A", { tags: ["DVD", "Gift"], media_type: "book" }), work("B", { tags: ["DVD"] })];
  expect(tagChoices(list, noFilters())).toEqual(["DVD", "Gift"]);
  expect(tagChoices(list, { ...noFilters(), type: "movie" })).toEqual(["DVD"]);
  expect(tagChoices(list, { ...noFilters(), type: "movie", tags: ["Gift"] })).toEqual(["Gift", "DVD"]); // a chosen one never disappears
});

test("type and status filter together", () => {
  expect(filter({ type: "book", status: "planned" })).toEqual(["Dune"]);
  expect(filter({ type: "movie", status: "planned" })).toEqual([]);
});

test("most recent is the order that Rust sends, and the given list is never reordered", () => {
  expect(filter({})).toEqual(titles(works));
  filter({ sort: "title" });
  expect(titles(works)).toEqual(["Pokémon", "Hereditary", "The Shining", "Dune"]);
});

test("highest score first, then those without a score; zero is a score", () => {
  expect(filter({ sort: "score" }).slice(0, 2)).toEqual(["Hereditary", "The Shining"]);
  expect(filter({ sort: "score" }, [work("None"), work("Zero", { score: 0 })])).toEqual(["Zero", "None"]);
});

test("titles sort without minding case, accents or the size of a number", () => {
  const list = [work("zebra"), work("Édipo"), work("eden"), work("Vol. 10"), work("Vol. 2"), work("Apple")];
  expect(filter({ sort: "title" }, list)).toEqual(["Apple", "eden", "Édipo", "Vol. 2", "Vol. 10", "zebra"]);
});

test("newest year first, works without a year last", () => {
  expect(filter({ sort: "year" }, [work("None"), work("Also none"), ...works])).toEqual(["Hereditary", "Pokémon", "The Shining", "Dune", "None", "Also none"]);
});

test("the most common topics come first, ties in alphabetical order", () => {
  expect(topTopics(works, 2)).toEqual(["Horror", "Adventure"]);
  expect(topTopics(works, 14)).toEqual(["Horror", "Adventure", "Grief", "Sci-fi"]);
});

test("topic choices follow type and status, and a chosen one never disappears", () => {
  const f = { ...noFilters(), type: "book" as const };
  expect(topicChoices(works, f)).toEqual(["Horror", "Sci-fi"]);
  expect(topicChoices(works, { ...f, topics: ["Sci-fi"] })).toEqual(["Horror", "Sci-fi"]); // choosing does not move it
  expect(topicChoices(works, { ...f, status: "planned", topics: ["Horror"] })).toEqual(["Horror", "Sci-fi"]);
  const many = work("Many", { topics: Array.from({ length: 20 }, (_, i) => `T${i + 10}`) });
  expect(topicChoices([many], noFilters())).toHaveLength(14);
  expect(topicChoices([many], { ...noFilters(), topics: ["T29"] })).toEqual(["T29", ...Array.from({ length: 14 }, (_, i) => `T${i + 10}`)]);
});

test("the count of each status respects type and chosen topics, not the chosen status", () => {
  expect(statusCounts(works, noFilters(), DEFAULTS)).toEqual({ all: 4, planned: 1, in_progress: 0, finished: 3, dropped: 0 });
  expect(statusCounts(works, { ...noFilters(), type: "book", status: "planned", topics: ["Horror"] }, DEFAULTS)).toEqual({ all: 1, planned: 0, in_progress: 0, finished: 1, dropped: 0 });
});

test("in progress reads as the type does it", () => {
  expect(statusName("in_progress", "manga")).toBe("Reading");
  expect(statusName("in_progress", "book")).toBe("Reading");
  expect(statusName("in_progress", "anime")).toBe("Watching");
  expect(statusName("in_progress", "all")).toBe("In progress");
  expect(statusName("planned", "book")).toBe("Planned");
  expect(statusName("in_progress", "board_game")).toBe("Playing");
});

test("finished reads as the type does it, and as plain Finished for everything", () => {
  expect(statusName("finished", "podcast")).toBe("Listened");
  expect(statusName("finished", "all")).toBe("Finished");
});

test("every type has a name, a verb and an icon", () => {
  expect(TYPES).toHaveLength(12);
  for (const type of TYPES) {
    expect(t.types[type].one).toBeTruthy();
    expect(t.verbs[KINDS[type].verb].doing).toBeTruthy();
    expect(PATHS[type]).toBeTruthy();
  }
});

test("the types that are on follow the saved order, without Everything or the ones turned off", () => {
  const slots = [{ key: "book", shown: true }, { key: "all", shown: true }, { key: "movie", shown: false }, { key: "game", shown: true }];
  expect(onTypes({ ...DEFAULTS, menu_types: slots })).toEqual(["book", "game"]);
  expect(onTypes(DEFAULTS)).toEqual(["movie", "series", "anime", "manga", "book"]);
});

test("a tier keeps only the works whose score falls in it", () => {
  const hi = work("Hi", { score: 92 });
  const list = [hi, work("Mid", { score: 50 }), work("None")];
  expect(filterWorks(list, { ...noFilters(), tier: "awesome" }, DEFAULTS)).toEqual([hi]);
  expect(filterWorks(list, noFilters(), DEFAULTS)).toHaveLength(3);
});

test("a card shows as many topics as the settings say, from none to three", () => {
  const w = work("Dune", { topics: ["A", "B", "C", "D"] });
  expect([0, 1, 2, 3].map((n) => workTopics(w, n))).toEqual(["", "A", "A, B", "A, B, C"]);
});

test("only an anime film is among the anime and among the movies, and it is there once in all", () => {
  const list = [work("Your Name.", { anime_film: true }), work("Koe no Katachi", { media_type: "anime", anime_film: true }), work("Haikyu!!", { media_type: "anime" }), work("Avatar Aang"), work("Heat")];
  expect(titles(ofType(list, "movie"))).toEqual(["Your Name.", "Koe no Katachi", "Avatar Aang", "Heat"]);
  expect(titles(ofType(list, "anime"))).toEqual(["Your Name.", "Koe no Katachi", "Haikyu!!"]);
  expect(ofType(list, "all")).toHaveLength(5);
  expect(ofType(list, "series")).toEqual([]);
  expect(filter({ type: "movie", status: "all" }, list)).toHaveLength(4);
  expect(search("koe", "movie", list)).toEqual(["Koe no Katachi"]);
  expect(list.map((w) => workMeta(w).split(",")[0])).toEqual(["Anime film", "Anime film", "Anime", "Movie", "Movie"]);
});
