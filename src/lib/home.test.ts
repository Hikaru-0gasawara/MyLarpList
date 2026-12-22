import { expect, test } from "vitest";
import { firstPage, homeRows, pageRoute, pickPlanned } from "./home";
import { DEFAULTS } from "./test-settings";
import { card } from "./test-works";
import type { Settings, Slot } from "./types";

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

test("an empty row disappears, except in progress", () => {
  const none = [E];
  expect(homeRows(none, rows(on("in_progress", "up_next", "recently_finished", "planned")))).toEqual([
    { key: "in_progress", works: [], total: 0 },
    { key: "planned", works: [E], total: 1 },
  ]);
  expect(titles(homeRows(WORKS, rows(on("in_progress", "planned"))))).toEqual([["A"], ["E", "F"]]);
});

test("a row holds 20 works at most, and keeps its full count", () => {
  const many = Array.from({ length: 25 }, (_, i) => card(`P${i}`, { status: "planned" }));
  const [row] = homeRows(many, rows(on("planned")));
  expect(row.works).toHaveLength(20);
  expect(row.total).toBe(25);
});

test("pickPlanned takes a planned work by the random number, and null without any", () => {
  expect(pickPlanned(WORKS, () => 0.99)).toBe(F);
  expect(pickPlanned(WORKS, () => 0)).toBe(E);
  expect(pickPlanned([A, B])).toBeNull();
});

test("the first page is the first visible one of menu_top", () => {
  expect(pageRoute("home")).toEqual({ screen: "home" });
  expect(pageRoute("discover")).toEqual({ screen: "discover", type: "all" });
  expect(firstPage(DEFAULTS)).toEqual({ screen: "home" });
  expect(firstPage({ ...DEFAULTS, menu_top: [{ key: "home", shown: false }] })).toEqual({ screen: "library" });
});

test("up next holds the works in progress with a known total and something left, the closest first", () => {
  const mk = (title: string, done: number, total: number | null) => card(title, { media_type: "manga", status: "in_progress", done, total });
  const works = [mk("no total", 3, null), mk("half", 5, 10), mk("complete", 10, 10), mk("most", 9, 10)];
  const [row] = homeRows(works, rows(on("up_next")));
  expect(row.works.map((w) => w.title)).toEqual(["most", "half"]);
  expect(pageRoute("progress")).toEqual({ screen: "progress" });
});

const prog = (n: number) => Array.from({ length: n }, (_, i) => card(`W${String(i).padStart(2, "0")}`, { media_type: "manga", status: "in_progress", done: 1 + (i % 5), total: 10 }));

test("up next leaves out the works the In progress row shows", () => {
  const out = homeRows(prog(3), rows(on("in_progress", "up_next")));
  expect(out.map((r) => r.key)).toEqual(["in_progress"]);
});

test("up next keeps works the In progress row has no room for", () => {
  const works = prog(22);
  const out = homeRows(works, rows(on("in_progress", "up_next")));
  const shown = new Set(out[0].works.map((w) => w.title));
  expect(out[1].key).toBe("up_next");
  expect(out[1].works).toHaveLength(2);
  expect(out[1].works.every((w) => !shown.has(w.title))).toBe(true);
});

test("with In progress off, up next shows them all", () => {
  const out = homeRows(prog(3), rows([{ key: "in_progress", shown: false }, ...on("up_next")]));
  expect(out.map((r) => [r.key, r.works.length])).toEqual([["up_next", 3]]);
});
