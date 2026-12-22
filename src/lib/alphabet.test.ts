import { expect, test } from "vitest";
import { fromAToZ } from "./alphabet";
import type { Found } from "./types";

const works = (...titles: string[]): Found[] => titles.map((title) => ({ source: "imdb", code: title, media_type: "movie", title, year: null, creator: "", thumb: null, adult: false, anime_like: false }));
const order = (...titles: string[]) => fromAToZ(works(...titles)).found.map((f) => f.title);

test("a leading The, A or An does not count, nor case, accents or leading signs", () => {
  expect(order("The Matrix", "zodiac", "A Bug's Life", "An American Werewolf", "Élite", "...And Justice for All", "The 'Burbs", "Eden")).toEqual(["An American Werewolf", "...And Justice for All", "A Bug's Life", "The 'Burbs", "Eden", "Élite", "The Matrix", "zodiac"]);
});

test("a title that is only The, or starts with letters like them, keeps them", () => {
  const { found, starts } = fromAToZ(works("Them!", "The", "A", "Anora", "The A Word"));
  expect(found.map((f) => f.title)).toEqual(["A", "The A Word", "Anora", "The", "Them!"]);
  expect(starts).toEqual({ A: 0, T: 3 });
});

test("numbers come first, in the order of their value, then the other scripts, all under #", () => {
  const { found, starts } = fromAToZ(works("Alien", "千と千尋の神隠し", "12 Monkeys", "!!!", "8 Mile", "(500) Days of Summer", "Æon Flux"));
  expect(found.slice(-2).map((f) => f.title)).toEqual(["Æon Flux", "Alien"]);
  expect(found.map((f) => f.title).filter((x) => /\d/.test(x))).toEqual(["8 Mile", "12 Monkeys", "(500) Days of Summer"]);
  expect(starts).toEqual({ "#": 0, A: 5 });
});
