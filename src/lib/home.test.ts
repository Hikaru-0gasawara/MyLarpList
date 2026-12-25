import { expect, test } from "vitest";
import { firstPage, homeRows, mixed, pageRoute } from "./home";
import { DEFAULTS } from "./test-settings";
import { card } from "./test-works";
import type { Found, Settings, Slot } from "./types";

const rows = (home_rows: Slot[]): Settings => ({ ...DEFAULTS, home_rows });
const on = (...keys: string[]): Slot[] => keys.map((key) => ({ key, shown: true }));
const titles = (list: { works: { title: string }[] }[]) => list.map((r) => r.works.map((w) => w.title));

const A = card("A", { status: "in_progress" });
const B = card("B", { status: "finished", finished_on: "2025-01-01", score: 70 });
const C = card("C", { status: "finished", finished_on: "2026-02-01", score: 90 });
const D = card("D", { status: "finished", score: 90 });
const E = card("E", { status: "planned" });
const F = card("F", { status: "planned" });
const WORKS = [A, B, C, D, E, F];

test("rows follow the order of home_rows and hide the ones turned off", () => {
  const all = homeRows(WORKS, rows(on("planned", "in_progress", "recently_finished")));
  expect(all.map((r) => r.key)).toEqual(["planned", "in_progress", "recently_finished"]);
  const off = homeRows(WORKS, rows([{ key: "planned", shown: false }, ...on("in_progress")]));
  expect(off.map((r) => r.key)).toEqual(["in_progress"]);
});

test("highest only appears when it is on, best score first, ties by title", () => {
  expect(homeRows(WORKS, DEFAULTS).map((r) => r.key)).not.toContain("highest");
  const [row] = homeRows(WORKS, rows(on("highest")));
  expect(row.works.map((w) => w.title)).toEqual(["C", "D", "B"]);
});

test("recently finished skips works without a date, newest first", () => {
  const [row] = homeRows(WORKS, rows(on("recently_finished")));
  expect(row.works.map((w) => w.title)).toEqual(["C", "B"]);
});

test("an empty row disappears, except the first works to go on with", () => {
  expect(homeRows([E], rows(on("continue", "in_progress", "recently_finished", "planned")))).toEqual([
    { key: "continue", type: null, works: [], total: 0 },
    { key: "planned", type: null, works: [E], total: 1 },
  ]);
  expect(titles(homeRows(WORKS, rows(on("continue", "planned"))))).toEqual([["A"], ["E", "F"]]);
});

test("a row holds 30 works at most, the first one 12, and both keep their full count", () => {
  const many = (status: "planned" | "in_progress") => Array.from({ length: 35 }, (_, i) => card(`P${i}`, { status }));
  const [planned] = homeRows(many("planned"), rows(on("planned")));
  expect([planned.works.length, planned.total]).toEqual([30, 35]);
  const [first] = homeRows(many("in_progress"), rows(on("continue")));
  expect([first.works.length, first.total]).toEqual([12, 35]);
});

test("what is in progress has a row for each type that is on, in the order of the menu, without the empty ones", () => {
  const works = [card("Dune", { media_type: "book", status: "in_progress" }), card("Berserk", { media_type: "manga", status: "in_progress" }), card("Andor", { media_type: "series", status: "in_progress" }), card("Dark", { media_type: "series", status: "in_progress" }), card("Saga", { media_type: "comic", status: "in_progress" })];
  expect(homeRows(works, rows(on("in_progress"))).map((r) => [r.type, r.works.map((w) => w.title), r.total])).toEqual([["series", ["Andor", "Dark"], 2], ["manga", ["Berserk"], 1], ["book", ["Dune"], 1]]); // comics are off
});

test("planned has first what most people rate highest, by the rating that stands for each type, and what has none last", () => {
  const works = [
    card("Nobody", { status: "planned" }),
    card("Good", { media_type: "movie", status: "planned", rated: [["tmdb", 95], ["imdb", 71]] }), // IMDb goes first
    card("Best", { media_type: "anime", status: "planned", rated: [["myanimelist", 88]] }),
    card("Critics only", { media_type: "movie", status: "planned", rated: [["rotten_tomatoes", 99]] }),
  ];
  expect(titles(homeRows(works, rows(on("planned"))))).toEqual([["Best", "Good", "Nobody", "Critics only"]]);
});

test("what is popular takes one of each type at a time, up to the size of a row", () => {
  const of = (...names: string[]) => names.map((title) => ({ title }) as Found);
  expect(mixed([of("a1", "a2", "a3"), of("b1"), of("c1", "c2")]).map((f) => f.title)).toEqual(["a1", "b1", "c1", "a2", "c2", "a3"]);
  expect(mixed([of("a1", "a2"), of("b1")], 2).map((f) => f.title)).toEqual(["a1", "b1"]);
  expect(mixed([])).toEqual([]);
});

test("the first page is the first visible one of menu_top", () => {
  expect(pageRoute("home")).toEqual({ screen: "home" });
  expect(pageRoute("discover")).toEqual({ screen: "discover", type: "all" });
  expect(pageRoute("progress")).toEqual({ screen: "progress" });
  expect(firstPage(DEFAULTS)).toEqual({ screen: "home" });
  expect(firstPage({ ...DEFAULTS, menu_top: [{ key: "home", shown: false }] })).toEqual({ screen: "library" });
});
