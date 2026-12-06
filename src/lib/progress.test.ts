import { expect, test } from "vitest";
import { progressLines } from "./progress";
import { card } from "./test-works";

const manga = (title: string, done: number, total: number | null) => card(title, { media_type: "manga", status: "in_progress", done, total });

test("a manga at 45 of 120 is 37 percent, with 75 left", () => {
  const [line] = progressLines([manga("Berserk", 45, 120)], "all", "left");
  expect(line).toMatchObject({ unit: "chapter", done: 45, total: 120, percent: 37, left: 75 });
});

test("without a total there is no percent and nothing left", () => {
  const [line] = progressLines([manga("Berserk", 45, null)], "all", "left");
  expect(line).toMatchObject({ done: 45, total: null, percent: null, left: null });
});

test("done above the total stops at 100 percent and 0 left", () => {
  const [line] = progressLines([manga("A", 130, 120)], "all", "left");
  expect([line.percent, line.left]).toEqual([100, 0]);
});

test("only works in progress, and only the chosen type", () => {
  const works = [manga("A", 1, 10), card("B", { media_type: "manga", status: "planned" }), card("C", { media_type: "book", status: "in_progress", done: 3, total: 9 })];
  expect(progressLines(works, "all", "left").map((l) => l.work.title).sort()).toEqual(["A", "C"]);
  expect(progressLines(works, "book", "left").map((l) => l.work.title)).toEqual(["C"]);
});

test("the order left puts 2 left before 75 and no total at the end", () => {
  const works = [manga("none", 4, null), manga("far", 45, 120), manga("near", 8, 10)];
  expect(progressLines(works, "all", "left").map((l) => l.work.title)).toEqual(["near", "far", "none"]);
});

test("the order closest puts the highest percent first and no total at the end", () => {
  const works = [manga("none", 4, null), manga("half", 5, 10), manga("most", 9, 10)];
  expect(progressLines(works, "all", "closest").map((l) => l.work.title)).toEqual(["most", "half", "none"]);
});

test("the order recent keeps the order given", () => {
  const works = [manga("b", 1, 10), manga("a", 9, 10)];
  expect(progressLines(works, "all", "recent").map((l) => l.work.title)).toEqual(["b", "a"]);
});

test("a movie in progress shows with no unit", () => {
  const [line] = progressLines([card("Dune", { status: "in_progress" })], "all", "left");
  expect(line.unit).toBeNull();
});
