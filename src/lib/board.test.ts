import { expect, test } from "vitest";
import { boundsOf, boxOf, firstWords, headOf, heightOf, moved, nextId, pathOf, read, resized, touches, write, type Item } from "./board";

const pen = (pts: number[]): Item => ({ t: "pen", id: 1, pts, color: "ink", size: 1 });
const photo = (file: string): Item => ({ t: "photo", id: 2, x: 0, y: 0, w: 200, h: 100, file });
const text = (id: number, y: number, words: string): Item => ({ t: "text", id, x: 0, y, w: 300, h: 40, text: words, color: "ink", size: 1 });

test("a board is read as it was written, without what this program could not have put there", () => {
  const items = [pen([1, 2, 3, 4]), photo("own-7-0-1766.png"), text(3, 0, "“Why?”\nBecause.")];
  expect(read(write(items))).toEqual(items);
  expect(read(write([...items, photo("..\\..\\x.png"), { ...pen([1, 2]), t: "bomb" } as unknown as Item]))).toEqual(items);
  expect([read(""), write([])]).toEqual([[], ""]);
  // Not a board: kept as a text, never lost.
  expect(read("Only words.")).toMatchObject([{ t: "text", text: "Only words." }]);
  expect(read("{}")).toMatchObject([{ t: "text", text: "{}" }]);
});

test("a note goes by the words nearest the top, and a new piece never takes the number of another", () => {
  expect(firstWords([text(1, 300, "Below"), text(4, 10, " \n"), text(9, 20, "Top\nmore")])).toBe("Top");
  expect(firstWords([pen([1, 2])])).toBe("");
  expect([nextId([]), nextId([text(9, 0, ""), text(2, 0, "")])]).toEqual([1, 10]);
});

test("the sheet grows under what is on it, also under a very long stroke", () => {
  expect(heightOf([])).toBe(640);
  expect(heightOf([text(1, 900, "x")])).toBe(1180);
  expect(boundsOf(pen(Array.from({ length: 400_000 }, (_, n) => n % 1000)))).toEqual({ x: 0, y: 1, w: 998, h: 998 });
});

test("a piece moves whole and never leaves the sheet for good", () => {
  expect(moved(pen([10, 10, 20, 30]), 5, -4)).toMatchObject({ pts: [15, 6, 25, 26] });
  expect(moved({ t: "arrow", id: 1, x: 10, y: 10, x2: 50, y2: 20, color: "red", size: 2 }, 1, 1)).toMatchObject({ x: 11, y: 11, x2: 51, y2: 21 });
  expect(boundsOf(moved(text(1, 50, "x"), -5000, -5000))).toMatchObject({ x: -280, y: 0 });
  expect(boundsOf(moved(text(1, 50, "x"), 5000, 0)).x).toBe(1180);
});

test("a photo keeps its shape when its corner is pulled, and nothing gets too small to take", () => {
  expect(resized(photo("own-1-0-1.png"), 400, 999)).toMatchObject({ w: 400, h: 200 });
  expect(resized(text(1, 0, "x"), 3, 3)).toMatchObject({ w: 80, h: 24 });
  expect(boxOf(90, 80, 10, 20)).toEqual({ x: 10, y: 20, w: 80, h: 60 });
});

test("a dot, a short line and a curve all draw something", () => {
  expect([pathOf([5, 5]), pathOf([5, 5, 9, 9])]).toEqual(["M5 5L5.1 5", "M5 5L9 9"]);
  expect(pathOf([0, 0, 10, 0, 20, 10])).toBe("M0 0Q10 0 15 5L20 10");
  expect(headOf({ t: "arrow", id: 1, x: 0, y: 0, x2: 100, y2: 0, color: "ink", size: 1 })).toBe("M86 -7.7L100 0L86 7.7");
});

test("the eraser takes drawings by their line, not by what is inside, and leaves words and photos", () => {
  const box = { id: 1, x: 100, y: 100, w: 200, h: 200, color: "ink", size: 1 } as const;
  expect([touches(pen([0, 0, 100, 0]), 50, 8), touches(pen([0, 0, 100, 0]), 50, 30), touches(pen([5, 5]), 8, 8)]).toEqual([true, false, true]);
  expect([touches({ t: "rect", ...box }, 100, 200), touches({ t: "rect", ...box }, 200, 200)]).toEqual([true, false]);
  expect([touches({ t: "oval", ...box }, 200, 102), touches({ t: "oval", ...box }, 200, 200), touches({ t: "oval", ...box }, 102, 102)]).toEqual([true, false, false]);
  expect([touches(text(1, 0, "x"), 5, 5), touches(photo("own-1-0-1.png"), 5, 5)]).toEqual([false, false]);
});
