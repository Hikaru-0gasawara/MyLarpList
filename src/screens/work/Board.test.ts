import { act, fireEvent, render, screen } from "@testing-library/svelte";
import { fromStore, writable } from "svelte/store";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import * as api from "../../lib/api";
import { boundsOf, type Item } from "../../lib/board";
import { app } from "../../lib/state.svelte";
import { t } from "../../lib/strings";
import Board from "./Board.svelte";

vi.mock("../../lib/api");

const x = t.notes.board;
let items: Item[];
const onchange = vi.fn();
const onphoto = vi.fn();

// The page has no layout here: the sheet starts at 0,0 and is as large as its units.
const open = (given: Item[] = []) => {
  items = given;
  const held = fromStore(writable(given));
  render(Board, { get items() { return held.current; }, set items(v) { items = held.current = v; }, onchange, onphoto });
};
const sheet = () => screen.getByRole("group", { name: x.sheet });
const tool = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const point = async (type: "pointerDown" | "pointerMove" | "pointerUp", at: [number, number], target: Element = sheet(), over = {}) => {
  const e = new MouseEvent(type.toLowerCase(), { bubbles: true, cancelable: true, button: 0, clientX: at[0], clientY: at[1], ...over });
  await act(() => void target.dispatchEvent(e));
};
const drag = async (...at: [number, number][]) => {
  await point("pointerDown", at[0]);
  for (const p of at.slice(1)) await point("pointerMove", p);
  await point("pointerUp", at.at(-1)!);
};
const piece = (id: number) => document.querySelector<HTMLElement>(`[data-id="${id}"]`)!;
const kinds = () => items.map((i) => i.t);
const words = (id: number, over = {}): Item => ({ t: "sticky", id, x: 100, y: 100, w: 210, h: 170, text: "Why?", color: "yellow", size: 1, ...over }) as Item;

beforeEach(() => {
  vi.resetAllMocks();
  app.toast = null;
  vi.mocked(api.coverUrl).mockImplementation((name) => `asset://${name}`);
});

test("the pen draws what the pointer did, the highlighter in its own color, and each stroke is one Undo", async () => {
  open();
  expect(screen.getByText(x.empty)).toBeTruthy();
  await tool(x.tool.pen);
  await drag([10, 10], [50, 40], [90, 10]);
  await tool(x.tool.marker);
  await drag([10, 80], [200, 80]);
  expect(items).toMatchObject([{ t: "pen", pts: [10, 10, 50, 40, 90, 10], color: "ink" }, { t: "marker", pts: [10, 80, 200, 80], color: "yellow" }]);
  expect(screen.queryByText(x.empty)).toBeNull();
  await tool(x.undo);
  expect(kinds()).toEqual(["pen"]);
  await fireEvent.keyDown(sheet(), { key: "z", ctrlKey: true });
  expect(kinds()).toEqual([]);
  await fireEvent.keyDown(sheet(), { key: "y", ctrlKey: true });
  expect(kinds()).toEqual(["pen"]);
  expect(onchange).toHaveBeenCalledTimes(5);
});

test("arrows and shapes go from where the pointer went down, straight with Shift, and a click alone leaves nothing", async () => {
  open();
  await tool(x.tool.arrow);
  await point("pointerDown", [100, 100]);
  await point("pointerMove", [200, 108], sheet(), { shiftKey: true });
  await point("pointerUp", [200, 108]);
  await tool(x.tool.rect);
  await drag([300, 300], [250, 200]);
  await drag([400, 400]);
  expect(items).toMatchObject([{ t: "arrow", x: 100, y: 100, x2: 200.3, y2: 100 }, { t: "rect", x: 250, y: 200, w: 50, h: 100 }]);
});

test("a post-it is placed, written, colored, moved, pulled larger and deleted", async () => {
  open();
  await tool(x.tool.sticky);
  await point("pointerDown", [100, 100]);
  const field = () => piece(1).querySelector("textarea")!;
  await vi.waitFor(() => expect(document.activeElement).toBe(field()));
  await fireEvent.input(field(), { target: { value: "I liked the end." } });
  expect(screen.getByRole("button", { name: x.tool.select }).getAttribute("aria-pressed")).toBe("true"); // ready to go on, not to add another
  await tool(x.paint.pink);
  await fireEvent.keyDown(field(), { key: "Escape" });
  expect(document.activeElement).toBe(piece(1));
  await point("pointerDown", [120, 120], piece(1));
  await point("pointerMove", [170, 140]);
  await point("pointerUp", [170, 140]);
  expect(items).toMatchObject([{ t: "sticky", text: "I liked the end.", color: "pink", x: 150, y: 120, w: 210 }]);
  await point("pointerDown", [360, 290], piece(1).querySelector(".corner")!);
  await point("pointerMove", [400, 310]);
  await point("pointerUp", [400, 310]);
  expect(items).toMatchObject([{ w: 250, h: 190 }]);
  await fireEvent.keyDown(piece(1), { key: "ArrowDown" });
  expect(items).toMatchObject([{ y: 130 }]);
  await fireEvent.keyDown(piece(1), { key: "Delete" });
  expect(items).toEqual([]);
  expect(document.activeElement).toBe(sheet());
  await tool(x.undo);
  expect(items).toMatchObject([{ text: "I liked the end.", y: 130 }]);
});

test("a press on words writes in them, one Undo takes back the whole visit, and an empty text goes away", async () => {
  open([words(4)]);
  await point("pointerDown", [120, 120], piece(4));
  await point("pointerUp", [121, 120]);
  const field = piece(4).querySelector("textarea")!;
  await vi.waitFor(() => expect(document.activeElement).toBe(field));
  expect(field.readOnly).toBe(false);
  for (const value of ["Why? B", "Why? Be"]) await fireEvent.input(field, { target: { value } });
  await fireEvent.keyDown(field, { key: "Delete" }); // a key of the field, not of the board
  expect(items).toMatchObject([{ text: "Why? Be" }]);
  await fireEvent.keyDown(field, { key: "Escape" });
  await tool(x.undo);
  expect(items).toMatchObject([{ text: "Why?" }]);
  await tool(x.tool.text);
  await point("pointerDown", [500, 500]);
  expect(kinds()).toEqual(["sticky", "text"]);
  await point("pointerDown", [700, 300]); // somewhere else, with nothing written
  expect(kinds()).toEqual(["sticky"]);
});

test("the eraser takes the strokes it passes over in one Undo, and never the words", async () => {
  open([words(1), { t: "pen", id: 2, pts: [0, 0, 100, 0], color: "ink", size: 1 }, { t: "line", id: 3, x: 0, y: 40, x2: 100, y2: 40, color: "ink", size: 1 }]);
  await tool(x.tool.eraser);
  await drag([50, 0], [50, 40], [150, 150]);
  expect(kinds()).toEqual(["sticky"]);
  await tool(x.undo);
  expect(kinds()).toEqual(["sticky", "pen", "line"]);
});

test("photos are chosen, pasted or dropped, go under the words, and one that is refused says why", async () => {
  const RealImage = window.Image;
  onTestFinished(() => void (window.Image = RealImage));
  window.Image = class { onload = () => {}; naturalWidth = 920; naturalHeight = 460; set src(_: string) { queueMicrotask(() => this.onload()); } } as unknown as typeof Image;
  open([words(1)]);
  const file = new File(["x"], "a.png", { type: "image/png" });
  onphoto.mockResolvedValueOnce("own-7-0-1.png").mockResolvedValueOnce("own-7-0-2.png").mockRejectedValueOnce("That image is larger than 10 MB. Choose a smaller one.");
  const field = document.querySelector<HTMLInputElement>("input[type=file]")!;
  await fireEvent.change(field, { target: { files: [file, new File(["x"], "a.txt", { type: "text/plain" })] } });
  await vi.waitFor(() => expect(items).toMatchObject([{ t: "sticky" }, { t: "photo", file: "own-7-0-1.png", w: 460, h: 230 }]));
  const paste = new Event("paste", { bubbles: true, cancelable: true });
  Object.assign(paste, { clipboardData: { files: [file], getData: () => "" } });
  await act(() => void document.dispatchEvent(paste));
  await vi.waitFor(() => expect(items).toHaveLength(3));
  expect([...document.querySelectorAll(".piece")].map((p) => p.classList.contains("photo"))).toEqual([true, true, false]);
  const drop = new Event("drop", { bubbles: true, cancelable: true });
  Object.assign(drop, { dataTransfer: { files: [file] }, clientX: 600, clientY: 300 });
  await act(() => void sheet().dispatchEvent(drop));
  await vi.waitFor(() => expect(app.toast?.text).toContain("larger than 10 MB"));
  expect([items.length, drop.defaultPrevented]).toEqual([3, true]);
});

test("what a color or a size is chosen for remembers it, and the piece that is selected takes it", async () => {
  open([words(1), { t: "arrow", id: 2, x: 0, y: 0, x2: 50, y2: 50, color: "ink", size: 1 }]);
  await point("pointerDown", [20, 20], piece(2));
  await point("pointerUp", [20, 20]);
  await tool(x.paint.red);
  await tool(x.sizes[3]);
  expect(items).toMatchObject([{ color: "yellow" }, { color: "red", size: 3 }]);
  await tool(x.tool.pen);
  await drag([200, 200], [240, 240]);
  expect(items[2]).toMatchObject({ t: "pen", color: "red", size: 3 });
  expect(boundsOf(items[2])).toEqual({ x: 200, y: 200, w: 40, h: 40 });
});

test("a second finger does not take over the stroke of the first", async () => {
  open();
  await tool(x.tool.pen);
  const by = (type: string, pointerId: number, at: [number, number]) => act(() => void sheet().dispatchEvent(Object.assign(new MouseEvent(type, { bubbles: true, cancelable: true, clientX: at[0], clientY: at[1] }), { pointerId })));
  await by("pointerdown", 1, [10, 10]);
  await by("pointermove", 1, [60, 10]);
  await by("pointerdown", 2, [600, 400]);
  await by("pointermove", 2, [610, 400]);
  await by("pointerup", 2, [610, 400]);
  await by("pointermove", 1, [90, 10]);
  await by("pointerup", 1, [90, 10]);
  expect(items).toMatchObject([{ t: "pen", pts: [10, 10, 60, 10, 90, 10] }]);
});

test("a photo that comes under a pen that draws takes a number of its own and leaves the pen in the hand", async () => {
  const RealImage = window.Image;
  onTestFinished(() => void (window.Image = RealImage));
  window.Image = class { onload = () => {}; naturalWidth = 460; naturalHeight = 230; set src(_: string) { queueMicrotask(() => this.onload()); } } as unknown as typeof Image;
  open();
  let stored!: (name: string) => void;
  onphoto.mockReturnValueOnce(new Promise((done) => (stored = done)));
  await fireEvent.change(document.querySelector("input[type=file]")!, { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await tool(x.tool.pen);
  await point("pointerDown", [10, 10]);
  await point("pointerMove", [50, 10]);
  stored("own-7-0-1.png");
  await vi.waitFor(() => expect(kinds()).toEqual(["photo"]));
  await point("pointerMove", [90, 10]);
  await point("pointerUp", [90, 10]);
  expect(items).toMatchObject([{ t: "photo", id: 1 }, { t: "pen", id: 2, pts: [10, 10, 50, 10, 90, 10] }]);
});

test("words stay open while another window has the focus", async () => {
  open();
  await tool(x.tool.text);
  await point("pointerDown", [100, 100]);
  const field = () => document.querySelector("textarea")!;
  await vi.waitFor(() => expect(document.activeElement).toBe(field()));
  await fireEvent.blur(field()); // the page keeps it as the one with the focus
  expect([kinds(), field().readOnly]).toEqual([["text"], false]);
  await act(() => field().blur());
  expect(kinds()).toEqual([]);
});

test("Undo that takes the focused piece away still hears the next key, and a post-it remembers how tall it was pulled", async () => {
  open();
  await tool(x.tool.sticky);
  await point("pointerDown", [100, 100]);
  await vi.waitFor(() => expect(document.activeElement?.tagName).toBe("TEXTAREA"));
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(piece(1).style.minHeight).toBe("170px");
  await fireEvent.keyDown(piece(1), { key: "z", ctrlKey: true });
  await vi.waitFor(() => expect(document.activeElement).toBe(sheet()));
  await fireEvent.keyDown(sheet(), { key: "y", ctrlKey: true });
  await point("pointerDown", [310, 270], piece(1).querySelector(".corner") ?? piece(1));
  await point("pointerUp", [310, 270]);
  expect(kinds()).toEqual(["sticky"]);
});
