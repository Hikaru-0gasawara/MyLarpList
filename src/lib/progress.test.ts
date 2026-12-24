import { expect, test } from "vitest";
import { numbersOf, progressLines, timeLeft } from "./progress";
import { t } from "./strings";
import { DEFAULTS } from "./test-settings";
import { card } from "./test-works";

const manga = (title: string, done: number, total: number | null) => card(title, { media_type: "manga", status: "in_progress", done, total });

test("a manga at 45 of 120 is 37 percent, with 75 left", () => {
  const [line] = progressLines([manga("Berserk", 45, 120)], "all", "left", DEFAULTS);
  expect(line).toMatchObject({ unit: "chapter", done: 45, total: 120, percent: 37, left: 75 });
});

test("without a total there is no percent and nothing left", () => {
  const [line] = progressLines([manga("Berserk", 45, null)], "all", "left", DEFAULTS);
  expect(line).toMatchObject({ done: 45, total: null, percent: null, left: null });
});

test("done above the total stops at 100 percent and 0 left", () => {
  const [line] = progressLines([manga("A", 130, 120)], "all", "left", DEFAULTS);
  expect([line.percent, line.left]).toEqual([100, 0]);
});

test("only works in progress, and only the chosen type", () => {
  const works = [manga("A", 1, 10), card("B", { media_type: "manga", status: "planned" }), card("C", { media_type: "book", status: "in_progress", done: 3, total: 9 })];
  expect(progressLines(works, "all", "left", DEFAULTS).map((l) => l.work.title).sort()).toEqual(["A", "C"]);
  expect(progressLines(works, "book", "left", DEFAULTS).map((l) => l.work.title)).toEqual(["C"]);
});

test("the order left puts 2 left before 75 and no total at the end", () => {
  const works = [manga("none", 4, null), manga("far", 45, 120), manga("near", 8, 10)];
  expect(progressLines(works, "all", "left", DEFAULTS).map((l) => l.work.title)).toEqual(["near", "far", "none"]);
});

test("the order closest puts the highest percent first and no total at the end", () => {
  const works = [manga("none", 4, null), manga("half", 5, 10), manga("most", 9, 10)];
  expect(progressLines(works, "all", "closest", DEFAULTS).map((l) => l.work.title)).toEqual(["most", "half", "none"]);
});

test("the order recent keeps the order given", () => {
  const works = [manga("b", 1, 10), manga("a", 9, 10)];
  expect(progressLines(works, "all", "recent", DEFAULTS).map((l) => l.work.title)).toEqual(["b", "a"]);
});

test("a movie in progress shows with no unit", () => {
  const [line] = progressLines([card("Dune", { status: "in_progress" })], "all", "left", DEFAULTS);
  expect(line.unit).toBeNull();
});

test("latest_is_a_provisional_total_marked_so_far", () => {
  const [line] = progressLines([card("Berserk", { media_type: "manga", status: "in_progress", done: 12, total: null, latest: "1131" })], "all", "left", DEFAULTS);
  expect(line).toMatchObject({ total: 1131, soFar: true, left: 1119 });
  expect(t.progress.ofSoFar(line.done, line.total!)).toBe("12 of 1,131 so far");
});

test("caught_up_with_the_latest_keeps_so_far_but_has_no_percent_and_nothing_left", () => {
  const ongoing = (title: string, done: number) => card(title, { media_type: "manga", status: "in_progress", done, total: null, latest: "1131" });
  for (const done of [1131, 1140]) {
    const [line] = progressLines([ongoing("Berserk", done)], "all", "left", DEFAULTS);
    expect(line).toMatchObject({ total: 1131, soFar: true, percent: null, left: null });
  }
  // It sorts with the lines with no total, never first.
  const works = [ongoing("caught up", 1131), manga("none", 4, null), manga("half", 5, 10)];
  expect(progressLines(works, "all", "closest", DEFAULTS).map((l) => l.work.title)).toEqual(["half", "caught up", "none"]);
  expect(progressLines(works, "all", "left", DEFAULTS).map((l) => l.work.title)).toEqual(["half", "caught up", "none"]);
});

test("a_non_integer_latest_uses_its_whole_part", () => {
  const [line] = progressLines([card("A", { media_type: "manga", status: "in_progress", done: 5, total: null, latest: "12.5" })], "all", "left", DEFAULTS);
  expect(line).toMatchObject({ total: 12, soFar: true });
  const [odd] = progressLines([card("B", { media_type: "series", status: "in_progress", done: 5, total: null, latest: "S02E05" })], "all", "left", DEFAULTS);
  expect(odd).toMatchObject({ total: null, soFar: false });
});

test("numbers_of_a_work_match_its_progress_line", () => {
  const ongoing = (done: number) => card("Berserk", { media_type: "manga", status: "in_progress", done, total: null, latest: "1131" });
  for (const w of [manga("A", 45, 120), manga("B", 45, null), manga("C", 130, 120), ongoing(12), ongoing(1131), card("D", { status: "in_progress" })]) {
    const { work, ...line } = progressLines([w], "all", "recent", DEFAULTS)[0];
    expect(work).toBe(w);
    expect(numbersOf(w)).toEqual(line);
  }
  expect(numbersOf({ media_type: "series", done: 40, total: 44, latest: null, release: null })).toEqual({ unit: "episode", done: 40, total: 44, soFar: false, caught: false, percent: 90, left: 4 });
});

test("a_real_total_wins_over_latest", () => {
  const [line] = progressLines([card("A", { media_type: "manga", status: "in_progress", done: 5, total: 120, latest: "130" })], "all", "left", DEFAULTS);
  expect(line).toMatchObject({ total: 120, soFar: false });
});

test("the time left is the Source's length when it gives one, else an estimate, and nothing without a total", () => {
  const left = (over: Parameters<typeof card>[1]) => timeLeft(progressLines([card("A", { status: "in_progress", ...over })], "all", "recent", DEFAULTS)[0], DEFAULTS);
  expect(left({ media_type: "series", done: 2, total: 10, runtime: 47 })).toEqual({ minutes: 376, estimated: 0 });
  expect(left({ media_type: "series", done: 2, total: 10 })).toEqual({ minutes: 0, estimated: 240 });
  expect(left({ media_type: "anime", done: 2, total: 12 })).toEqual({ minutes: 0, estimated: 230 });
  expect(left({ media_type: "book", done: 100, total: 400 })).toEqual({ minutes: 0, estimated: 330 });
  expect(left({ media_type: "movie", done: 45, total: 117 })).toEqual({ minutes: 72, estimated: 0 });
  expect(left({ media_type: "series", done: 2, total: null })).toBeNull();
  expect(left({ media_type: "game", done: 20, total: 60 })).toBeNull();
  expect(left({ media_type: "podcast", done: 2, total: 60 })).toBeNull(); // from five minutes to five hours: no usual length
});

test("the order by time puts the shortest first and the ones without a time at the end", () => {
  const now = (title: string, over: Parameters<typeof card>[1]) => card(title, { status: "in_progress", ...over });
  const works = [now("no total", { media_type: "manga", done: 3 }), now("long", { media_type: "book", total: 900 }), now("caught up", { media_type: "series", done: 8, total: 8, release: "running" }), now("one episode", { media_type: "series", done: 9, total: 10, runtime: 47 }), now("ten chapters", { media_type: "manga", done: 1, total: 11 })];
  expect(progressLines(works, "all", "time", DEFAULTS).map((l) => l.work.title)).toEqual(["one episode", "ten chapters", "long", "no total", "caught up"]);
});

test("all seen of a work still coming out is caught up, never nothing left", () => {
  const of = (over: Parameters<typeof card>[1]) => { const { caught, left } = numbersOf(card("A", { media_type: "series", done: 10, total: 10, ...over })); return [caught, left]; };
  expect([of({ release: "running" }), of({ release: "ended" }), of({}), of({ release: "running", total: 12 })]).toEqual([[true, null], [false, 0], [false, 0], [false, 2]]);
  expect(of({ total: null, latest: "10" })).toEqual([true, null]);
  expect(of({ total: null, latest: "10", release: "ended" })).toEqual([false, 0]);
});
