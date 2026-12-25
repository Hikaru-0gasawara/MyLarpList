import { expect, test } from "vitest";
import { boundsOf, boxOf, firstWords, headOf, heightOf, inside, moved, nextId, pathOf, pieceAt, read, resized, roomAt, stacked, tied, toSee, touches, viewOf, write, zoomed, type Group, type Item, type Line } from "./board";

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

const card = (id: number, x: number, y: number, over = {}): Item => ({ t: "work", id, work: id, title: `Work ${id}`, x, y, w: 200, h: 100, ...over }) as Item;
const group = (id: number, x: number, y: number, w: number, h: number): Group => ({ t: "group", id, x, y, w, h, text: "", color: "ink" });
const arrow = (id: number, over = {}): Line => ({ t: "arrow", id, x: 0, y: 0, x2: 9, y2: 9, color: "ink", size: 1, ...over });

test("the pieces of a Canvas are read as they were written, but not a sticker nobody drew", () => {
  const items = [card(1, 0, 0), card(2, 400, 0, { work: null }), group(3, 0, 0, 300, 200), { t: "sticker", id: 4, name: "heart", x: 0, y: 0, w: 84, h: 84 } as Item];
  expect(read(write([...items, { ...items[3], id: 5, name: "constructor" } as unknown as Item]))).toEqual(items);
});

test("an arrow goes from edge to edge of the pieces it joins, follows them, and goes away with them", () => {
  const joined = arrow(9, { from: 1, to: 2 });
  const at = (items: Item[]) => tied(items).find((i) => i.id === 9);
  expect(at([card(1, 0, 0), card(2, 400, 0), joined])).toMatchObject({ x: 208, y: 50, x2: 392, y2: 50 });
  expect(at([card(1, 0, 0), card(2, 0, 300), joined])).toMatchObject({ x: 100, y: 108, x2: 100, y2: 292 });
  expect(at([card(1, 0, 0), joined])).toBeUndefined();
  // One end alone, and the other where it was dropped.
  expect(at([card(1, 0, 0), arrow(9, { from: 1, x2: 500, y2: 50 })])).toMatchObject({ x: 208, y: 50, x2: 500, y2: 50 });
  // Over one another it never turns around, and in the same place it is left as it was: a number that is not one would break the sheet.
  expect(at([card(1, 0, 0), card(2, 150, 0), joined])).toMatchObject({ x: 100, x2: 250 });
  expect(at([card(1, 0, 0), card(2, 0, 0), joined])).toEqual(joined);
  const loose = [card(1, 0, 0), arrow(9)];
  expect(tied(loose)).toBe(loose);
});

test("the end of an arrow takes the piece on top, and what is around it only from outside", () => {
  const items = [group(1, 0, 0, 1000, 600), group(2, 50, 50, 400, 400), card(3, 100, 100), { ...photo("own-1-0-1.png"), id: 4, x: 100, y: 100 }];
  expect(stacked([...items].reverse()).map((i) => i.id)).toEqual([1, 2, 4, 3]); // the smaller group is over the larger
  expect([pieceAt(items, 110, 110), pieceAt(items, 60, 400), pieceAt(items, 900, 500), pieceAt(items, 2000, 0)]).toEqual([3, 2, 1, undefined]);
  // Drawn inside the small group, from one blank place to another: it holds on to neither, but it leaves it for the large one.
  expect([pieceAt(items, 60, 400, [400, 60]), pieceAt(items, 900, 500, [60, 400]), pieceAt(items, 60, 400, [900, 500])]).toEqual([undefined, undefined, 2]);
});

test("a group takes along what has its middle in it, and what goes along with a group in it, but never one that is around it", () => {
  const items = [group(1, 0, 0, 1200, 800), group(2, 400, 250, 400, 300), card(3, 450, 300), card(4, 1150, 0), group(5, 1000, 600, 300, 300), card(6, 1150, 820), pen([500, 400, 520, 410])];
  items[6] = { ...items[6], id: 7 };
  expect([...inside(items, items[1] as Group)].sort()).toEqual([2, 3, 7]);
  expect([...inside(items, items[0] as Group)].sort()).toEqual([1, 2, 3, 5, 6, 7]); // 6 is only in the group 5, which sticks out; 4 is only touched
});

test("a free sheet has no edges, a piece finds room beside the others, and the eraser reaches as far as it looks", () => {
  expect(boundsOf(moved(text(1, 50, "x"), -5000, -5000, true))).toMatchObject({ x: -5000, y: -4950 });
  expect(resized(card(1, 0, 0), 400, 0)).toMatchObject({ w: 400, h: 200 });
  expect(roomAt([], 5, 5, 200, 100)).toEqual([5, 5]);
  expect(roomAt([card(1, 0, 0)], 0, 0, 200, 100)).toEqual([224, 0]);
  expect(roomAt([card(1, 0, 0), card(2, 224, 0), card(3, 448, 0)], 0, 0, 200, 100)).toEqual([0, 124]);
  expect([touches(pen([0, 0, 100, 0]), 50, 60), touches(pen([0, 0, 100, 0]), 50, 60, 10)]).toEqual([false, true]);
});

test("the wheel keeps what is under the pointer, and everything on a sheet can be brought into sight", () => {
  const view = zoomed({ x: 10, y: 20, z: 1 }, 2, 110, 120);
  expect(view).toEqual({ x: -90, y: -80, z: 2 });
  expect((110 - view.x) / view.z).toBe(100);
  expect([zoomed(view, 99, 0, 0).z, zoomed(view, 0.0001, 0, 0).z]).toEqual([4, 0.1]);
  expect(viewOf([], 800, 600)).toEqual({ x: 0, y: 0, z: 1 });
  expect(viewOf([card(1, 100, 100)], 800, 600)).toEqual({ x: 200, y: 150, z: 1 }); // in the middle, no closer than it is
  const wide = viewOf([card(1, 0, 0), card(2, 1800, 0)], 840, 600);
  expect(wide).toMatchObject({ x: 40, z: 0.38 });
  // Only as far as it takes to see the piece.
  const eye = { x: 0, y: 0, z: 1 };
  expect(toSee({ x: 100, y: 100, w: 200, h: 100 }, eye, 800, 600)).toEqual(eye);
  expect(toSee({ x: 900, y: -100, w: 200, h: 100 }, eye, 800, 600)).toEqual({ x: -324, y: 124, z: 1 });
  // Larger than the window: from its first line, or to its last one while it is written.
  const tall = { x: 100, y: 0, w: 200, h: 2000 };
  expect([toSee(tall, { x: 0, y: 24, z: 1 }, 800, 600).y, toSee(tall, eye, 800, 600, true).y]).toEqual([24, -1424]);
  expect(toSee({ x: 400, y: 24, w: 1260, h: 100 }, eye, 1064, 600, true).x).toBe(-376); // too wide: the start of the lines, where the words begin
});
