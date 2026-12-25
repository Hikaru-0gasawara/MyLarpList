import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import * as api from "../lib/api";
import { read, write, type Item } from "../lib/board";
import App from "../App.svelte";
import { app, back, go, saveAll } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card, work as full } from "../lib/test-works";
import type { Note, Work } from "../lib/types";

vi.mock("../lib/api");

const x = t.canvas;
const b = t.notes.board;
let stored: (Note & { used: number })[];
let clock: number;
const WORKS = [card("Akira", { id: 1, media_type: "anime", year: 1988, score: 94 }), card("Dune", { id: 2, media_type: "book", year: 1965 }), card("Uno", { id: 3, media_type: "board_game" })];
const note = ({ id, title, body, changed_at }: Note) => ({ id, title, body, changed_at });
const stamp = () => `2026-12-24T10:00:${String(++clock).padStart(2, "0")}`;
const find = (id: number) => {
  const found = stored.find((s) => s.id === id);
  if (!found) throw "That canvas could not be found. It may have been deleted.";
  return found;
};

beforeEach(() => {
  clock = 0;
  vi.resetAllMocks();
  app.ready = false;
  app.toast = null;
  vi.stubGlobal("matchMedia", () => new EventTarget());
  onTestFinished(() => void vi.unstubAllGlobals());
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue({ ...LIBRARY, menu_top: LIBRARY.menu_top.map((s) => ({ ...s, shown: s.key === "canvas" })) }); // the program opens on it
  vi.mocked(api.getWork).mockImplementation(async (id) => full(WORKS.find((w) => w.id === id) as Partial<Work>));
  vi.mocked(api.collectionsOfWork).mockResolvedValue([]);
  vi.mocked(api.listCollections).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  stored = [];
  vi.mocked(api.listCanvases).mockImplementation(async () => {
    const works = (s: Note) => read(s.body).flatMap((i) => (i.t === "work" && i.work ? [i.work] : []));
    return [...stored].sort((a, b) => b.used - a.used).map((s) => ({ id: s.id, title: s.title, work_ids: [...new Set(works(s))] }));
  });
  vi.mocked(api.openCanvas).mockImplementation(async (id) => note(Object.assign(find(id), { used: ++clock })));
  vi.mocked(api.addCanvas).mockImplementation(async (title, body) => {
    stored = [...stored, { id: 100 + ++clock, title, body, changed_at: stamp(), used: ++clock }];
    return note(stored.at(-1)!);
  });
  vi.mocked(api.saveCanvas).mockImplementation(async (id, title, body) => note(Object.assign(find(id), { title, body, changed_at: stamp() })));
  vi.mocked(api.deleteCanvas).mockImplementation(async (id) => {
    const gone = find(id);
    stored = stored.filter((s) => s !== gone);
    return note(gone);
  });
});

const has = (...sheets: [title: string, items?: Item[]][]) => (stored = sheets.map(([title, items], i) => ({ id: i + 1, title, body: write(items ?? []), changed_at: stamp(), used: i })));
const work = (id: number, px: number, py = 0, over = {}): Item => ({ t: "work", id, work: id, title: `Work ${id}`, x: px, y: py, w: 250, h: 100, ...over }) as Item;
/** The whole program, because a canvas leads to other pages. On the last one of `has`, or with 0 on the start of them all. */
const open = async (id = stored.at(-1)!.id) => {
  render(App);
  await waitFor(() => expect(app.ready).toBe(true));
  if (id) await act(() => go({ screen: "canvas", id }));
  await waitFor(() => expect(id ? sheet() : (screen.queryByText(x.none) ?? cards()[0])).toBeTruthy());
};
const cards = () => [...document.querySelectorAll<HTMLElement>("[data-canvas]")];
/** One of the canvases in the menu of the name. */
const other = (title: string) => within(screen.getByRole("list", { name: x.all })).getByRole("button", { name: title });
const sheet = () => screen.getByRole("group", { name: x.sheet });
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const name = () => document.querySelector<HTMLElement>("[data-name]")!;
const piece = (id: number) => document.querySelector<HTMLElement>(`[data-id="${id}"]`)!;
const saved = async (id = stored.at(-1)!.id) => (await saveAll(), read(find(id).body));
const key = (k: string, over = {}) => fireEvent.keyDown(document.activeElement!, { key: k, ...over });
const files = () => document.querySelector<HTMLInputElement>("input[type=file]")!;
const photosLoad = () => {
  const RealImage = window.Image;
  onTestFinished(() => void (window.Image = RealImage));
  window.Image = class { onload = () => {}; naturalWidth = 460; naturalHeight = 230; set src(_: string) { queueMicrotask(() => this.onload()); } } as unknown as typeof Image;
};
// The page has no layout here: the sheet starts at 0,0, seen at 100%.
const point = async (type: string, at: [number, number], target: Element = sheet(), over = {}) => act(() => void target.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, button: 0, clientX: at[0], clientY: at[1], ...over })));
const drag = async (from: [number, number], to: [number, number], target?: Element, over = {}) => {
  await point("pointerdown", from, target, over);
  await point("pointermove", to, sheet(), over);
  await point("pointerup", to, sheet(), over);
};

test("the start has a card for each canvas, with its name and its works, and Back returns to the card that was used", async () => {
  has(["Neon cities", [work(1, 0), work(3, 0, 200), work(9, 0, 400, { work: null })]], ["", [work(2, 0), work(1, 300)]], ["Ideas"]);
  await open(0);
  expect(cards().map((c) => c.textContent!.replace(/\s+/g, " ").trim())).toEqual([expect.stringContaining("Ideas No works on it"), expect.stringContaining(`${x.untitled} 2 works`), expect.stringContaining("Neon cities 1 work")]); // board games are off
  expect(cards().map((c) => c.querySelectorAll(".art").length)).toEqual([0, 2, 1]);
  await fireEvent.click(cards()[2]);
  await waitFor(() => expect(name().textContent).toBe("Neon cities"));
  expect(app.route).toEqual({ screen: "canvas", id: 1 });
  // What is changed a moment before is on the card.
  await fireEvent.click(name());
  await fireEvent.input(screen.getByLabelText(x.name), { target: { value: "Neon" } });
  await key("Enter");
  await act(() => piece(1).focus());
  await key("Delete");
  await act(back);
  await waitFor(() => expect(cards()[0].textContent).toMatch(/Neon\s+No works on it/));
  expect(document.activeElement).toBe(cards()[0]); // the one opened last is the first now
});

test("the second click of a double-click opens and makes nothing", async () => {
  has(["One"], ["Two"]);
  await open(0);
  await fireEvent.click(cards()[0], { detail: 2 }); // as after Delete, whose Undo would go away
  await fireEvent.click(button(x.new), { detail: 2 });
  expect(app.route).toEqual({ screen: "canvas" });
  await fireEvent.click(cards()[0], { detail: 1 });
  await waitFor(() => expect(sheet()).toBeTruthy());
  await fireEvent.click(name());
  for (const label of [x.new, x.start]) await fireEvent.click(button(label), { detail: 2 });
  expect([app.route, stored.length]).toEqual([{ screen: "canvas", id: 2 }, 2]);
});

test("only a canvas made now asks for its name", async () => {
  await open(0);
  await fireEvent.click(button(x.new));
  await screen.findByLabelText(x.name);
  await key("Escape");
  await act(back);
  await waitFor(() => expect(cards()).toHaveLength(1));
  await fireEvent.click(cards()[0]);
  await waitFor(() => expect(sheet()).toBeTruthy());
  await act(() => new Promise((r) => setTimeout(r)));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("the menu of the program leads from one canvas to all of them, and so does the menu of its name", async () => {
  has(["One"], ["Two"]);
  await open();
  await fireEvent.click(screen.getByRole("button", { name: t.pages.canvas }));
  await waitFor(() => expect(cards()).toHaveLength(2));
  expect(app.route).toEqual({ screen: "canvas" });
  await fireEvent.click(cards()[1]);
  await waitFor(() => expect(name().textContent).toBe("One"));
  await fireEvent.click(name());
  await fireEvent.click(button(x.start));
  await waitFor(() => expect(cards()).toHaveLength(2));
});

test("the first canvas is one click away and asks for its name, which goes with the sheet through one save", async () => {
  await open(0);
  await fireEvent.click(button(x.new));
  const field = await screen.findByLabelText(x.name);
  expect(document.activeElement).toBe(field);
  expect(name().textContent).toBe(x.untitled);
  await fireEvent.input(field, { target: { value: "Neon cities" } });
  await key("Enter");
  await waitFor(() => expect(document.activeElement).toBe(name()));
  expect(name().textContent).toBe("Neon cities");
  await fireEvent.click(button(b.tool.sticky));
  await point("pointerdown", [40, 40]);
  await fireEvent.input(document.activeElement!, { target: { value: "Rain" } });
  expect(await saved()).toMatchObject([{ t: "sticky", text: "Rain" }]);
  expect(find(stored[0].id).title).toBe("Neon cities"); // the save of the sheet did not bring the old name back
});

test("another canvas is a pick away, and what was left on the way is stored", async () => {
  has(["One", [work(1, 0)]], ["Two"]);
  await open();
  expect(name().textContent).toBe("Two");
  await fireEvent.click(button(b.tool.text));
  await point("pointerdown", [40, 40]);
  await fireEvent.input(document.activeElement!, { target: { value: "Later" } });
  await fireEvent.click(name());
  await fireEvent.click(other("One"));
  await waitFor(() => expect(name().textContent).toBe("One"));
  expect(screen.queryByRole("dialog")).toBeNull();
  await waitFor(() => expect(read(find(2).body)).toMatchObject([{ text: "Later" }]));
});

test("a deleted canvas comes back whole with Undo, also with the change made a moment before", async () => {
  has(["One"], ["Two", [work(1, 0)]]);
  await open();
  await act(() => piece(1).focus());
  await key("ArrowRight");
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Two") }));
  expect([app.route, stored.map((s) => s.title)]).toEqual([{ screen: "canvas" }, ["One"]]); // where the person came from
  await fireEvent.click(button(t.undo));
  await waitFor(() => expect(name().textContent).toBe("Two"));
  expect(read(find(stored[1].id).body)).toMatchObject([{ t: "work", x: 10 }]);
});

test("the only canvas can be deleted, and one that is refused stays", async () => {
  has(["One"]);
  await open(0);
  await fireEvent.click(cards()[0]);
  await waitFor(() => expect(name().textContent).toBe("One"));
  vi.mocked(api.deleteCanvas).mockRejectedValueOnce("The list is busy.");
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "error", text: "The list is busy." }));
  expect(name().textContent).toBe("One");
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await waitFor(() => expect(button(x.new)).toBeTruthy());
  expect([cards().length, document.activeElement === document.body]).toEqual([0, false]);
});

test("a work is found in the list and shown as the list has it, and only its title is left when it is gone or its type is off", async () => {
  has(["One", [work(1, 0), work(9, 0, 200, { work: null, title: "Deleted" }), work(3, 0, 400, { title: "Uno" })]]);
  await open();
  expect(piece(1).getAttribute("aria-label")).toBe("Work: Akira, Anime, 1988, 9.4");
  expect([piece(9), piece(3)].map((p) => [p.textContent!.includes(x.gone), p.dataset.work])).toEqual([[true, undefined], [true, undefined]]); // board games are off
  await act(() => (app.works = app.works.map((w) => (w.id === 1 ? { ...w, title: "AKIRA", score: 100 } : w))));
  expect(piece(1).getAttribute("aria-label")).toBe("Work: AKIRA, Anime, 1988, 10");
  button(x.work).focus(); // as a real click does
  await fireEvent.click(button(x.work));
  const field = screen.getByLabelText(x.find);
  expect(within(screen.getByRole("dialog")).getAllByRole("listitem").map((l) => l.textContent!.includes(x.there))).toEqual([true, false]);
  await fireEvent.input(field, { target: { value: "dun" } });
  await key("Enter");
  expect(screen.getByRole("dialog")).toBeTruthy(); // for the next one
  await key("Escape");
  expect(document.activeElement).toBe(button(x.work));
  expect((await saved()).at(-1)).toMatchObject({ t: "work", work: 2, title: "Dune" });
});

test("two clicks or Enter open the page of a work, and one click only picks it", async () => {
  has(["One", [work(1, 0)]]);
  await open();
  await drag([10, 10], [10, 10], piece(1));
  expect([app.route.screen, piece(1).classList.contains("picked")]).toEqual(["canvas", true]);
  await point("dblclick", [10, 10]); // the first of the two clicks was on the card that opened this
  expect(app.route.screen).toBe("canvas");
  await drag([10, 10], [10, 10], piece(1));
  await point("dblclick", [10, 10]); // the sheet is told, for it has the pointer
  expect(app.route).toEqual({ screen: "work", id: 1 });
  await act(back);
  await waitFor(() => expect(document.activeElement).toBe(piece(1))); // where it was left
  await key("Enter");
  expect(app.route).toEqual({ screen: "work", id: 1 });
});

test("an arrow holds on to two works by a drag, by two clicks and by the keyboard, follows them and takes a word", async () => {
  has(["One", [work(1, 0), work(2, 500)]]);
  await open();
  const tool = () => fireEvent.click(button(x.tool.arrow));
  const line = async () => (await saved()).filter((i) => i.t === "arrow");
  await tool();
  await drag([100, 50], [600, 50]);
  expect(await line()).toMatchObject([{ from: 1, to: 2, x: 258, x2: 492 }]);
  expect(piece(3).getAttribute("aria-label")).toBe("Arrow from Akira to Dune");
  // It is picked, with a place for a word.
  await waitFor(() => expect(document.activeElement).toBe(piece(3)));
  await key("Enter");
  await fireEvent.input(document.activeElement!, { target: { value: "inspired" } });
  await key("Escape");
  expect(piece(3).getAttribute("aria-label")).toBe("Arrow from Akira to Dune: inspired");
  // It goes where they go, and is not taken from them.
  await drag([510, 10], [510, 210], piece(2));
  expect(await line()).toMatchObject([{ from: 1, to: 2, text: "inspired", y: 103.2 }]);
  const before = await saved();
  await drag([300, 60], [300, 400], piece(3));
  expect(await saved()).toEqual(before);
  // Two clicks.
  await tool();
  await drag([100, 50], [100, 50]);
  expect(piece(1).classList.contains("aim")).toBe(true);
  await point("pointerdown", [600, 250]);
  expect((await line()).at(-1)).toMatchObject({ from: 1, to: 2 });
  // Enter on each.
  await tool();
  await act(() => piece(2).focus());
  await key("Enter");
  expect(app.said).toBe(x.from("Dune"));
  await act(() => piece(1).focus());
  await key("Enter");
  expect((await line()).at(-1)).toMatchObject({ from: 2, to: 1 });
  // Without one of them there is no arrow, and Undo brings all of it back.
  await act(() => piece(1).focus());
  await key("Delete");
  expect((await saved()).map((i) => i.t)).toEqual(["work"]);
  await key("z", { ctrlKey: true });
  expect(await line()).toHaveLength(3);
});

test("a group is drawn around works, takes a name, and takes them along by the mouse and by the arrows", async () => {
  has(["One", [work(1, 0), work(2, 900)]]);
  await open();
  await fireEvent.click(button(x.tool.group));
  await drag([-50, -50], [400, 300]);
  await waitFor(() => expect(document.activeElement?.tagName).toBe("TEXTAREA"));
  await fireEvent.input(document.activeElement!, { target: { value: "Neon" } });
  await key("Escape");
  expect(piece(3).getAttribute("aria-label")).toBe("Group: Neon");
  await drag([-40, 200], [60, 300], piece(3));
  const at = async () => (await saved()).map((i) => [i.t, "x" in i && i.x, "y" in i && i.y]);
  expect(await at()).toEqual([["work", 100, 100], ["work", 900, 0], ["group", 50, 50]]);
  // By the keys it does not gather what it passes over.
  for (let i = 0; i < 60; i++) await key("ArrowRight", { repeat: i > 0 });
  expect(await at()).toEqual([["work", 700, 100], ["work", 900, 0], ["group", 650, 50]]);
  await key("z", { ctrlKey: true });
  expect(await at()).toEqual([["work", 100, 100], ["work", 900, 0], ["group", 50, 50]]);
  // Without the group, what was in it stays.
  await key("Delete");
  expect((await at()).map(([kind]) => kind)).toEqual(["work", "work"]);
});

test("a sticker lands on the sheet with the focus, and its size changes by the keyboard", async () => {
  has(["One"]);
  await open();
  await fireEvent.click(button(x.addSticker));
  await fireEvent.click(button(x.stickers.star));
  await waitFor(() => expect(document.activeElement).toBe(piece(1)));
  expect(piece(1).getAttribute("aria-label")).toBe("Sticker: Star");
  await key("ArrowRight", { shiftKey: true });
  expect(await saved()).toMatchObject([{ t: "sticker", name: "star", w: 94, h: 94 }]);
  expect(screen.queryByRole("group", { name: b.color })).toBeNull(); // it has the colors of the theme
});

test("the background, the space bar, the middle button and the arrows move the sheet, and the wheel zooms", async () => {
  has(["One", [work(1, 0)]]);
  await open();
  const view = () => app.views[1];
  await drag([600, 400], [650, 380]);
  expect(view()).toMatchObject({ x: 50, y: -20, z: 1 });
  await fireEvent.click(button(b.tool.pen));
  await drag([600, 400], [650, 380], sheet(), { button: 1 });
  expect(view()).toMatchObject({ x: 100, y: -40 });
  await act(() => sheet().focus());
  await key(" ");
  await drag([600, 400], [500, 440]);
  await fireEvent.keyUp(window, { key: " " });
  expect(view()).toMatchObject({ x: 0, y: 0 });
  await key("ArrowRight");
  expect(view()).toMatchObject({ x: -60, y: 0 });
  await key("+");
  expect(view()!.z).toBeCloseTo(1.2);
  await fireEvent.click(button(new RegExp(x.actual)));
  await fireEvent.wheel(sheet(), { deltaY: -100, clientX: 0, clientY: 0 });
  expect(view()!.z).toBeCloseTo(1.1);
  expect(await saved()).toMatchObject([{ t: "work", x: 0 }]); // nothing was drawn, and nothing moved
  expect(api.saveCanvas).not.toHaveBeenCalled();
});

test("Undo waits for the end of a drag, and then takes all of it back", async () => {
  has(["One", [work(1, 0)]]);
  await open();
  await point("pointerdown", [10, 10], piece(1));
  await point("pointermove", [60, 10]);
  await key("z", { ctrlKey: true });
  await point("pointermove", [110, 10]);
  await point("pointerup", [110, 10]);
  expect(await saved()).toMatchObject([{ x: 100 }]);
  await key("z", { ctrlKey: true });
  expect(await saved()).toMatchObject([{ x: 0 }]);
});

test("a line that was started is given up with its piece, by a second click on it, and not by a photo that arrives", async () => {
  has(["One", [work(1, 0), work(2, 500)]]);
  await open();
  await fireEvent.click(button(x.tool.arrow));
  await drag([100, 50], [100, 50]);
  expect(piece(1).classList.contains("aim")).toBe(true);
  await point("pointerdown", [100, 50]);
  expect([piece(1).classList.contains("aim"), document.activeElement === sheet()]).toEqual([false, true]);
  expect(await saved()).toHaveLength(2);
  // By the keyboard, and then without the piece.
  await act(() => piece(1).focus());
  await key("Enter");
  await key("Delete");
  await act(() => piece(2).focus());
  await key("Enter");
  expect(app.said).toBe(x.from("Dune"));
  await point("pointermove", [300, 300]);
  expect(await saved()).toMatchObject([{ t: "work", work: 2 }]);
  // A photo that was on its way does not take the tool away in the middle.
  photosLoad();
  vi.mocked(api.addPhoto).mockResolvedValue("own-0-1-1.png");
  await fireEvent.change(files(), { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await waitFor(() => expect(document.querySelector(".photo")).toBeTruthy());
  expect(button(x.tool.arrow).getAttribute("aria-pressed")).toBe("true");
});

test("an arrow from a work to a blank place of its own group ends where it was clicked", async () => {
  has(["One", [{ t: "group", id: 9, x: -100, y: -100, w: 1000, h: 600, text: "All", color: "ink" }, work(1, 0)]]);
  await open();
  await fireEvent.click(button(x.tool.arrow));
  await drag([100, 50], [100, 50]);
  await point("pointermove", [600, 60]);
  expect(piece(9).classList.contains("aim")).toBe(false);
  await point("pointerdown", [600, 60]);
  expect((await saved()).at(-1)).toMatchObject({ from: 1, x2: 600, y2: 60 });
  expect((await saved()).at(-1)).not.toHaveProperty("to");
});

test("two works side by side are tied also from far away", async () => {
  has(["One", [work(1, 0), work(2, 274)]]);
  await open();
  await act(() => (app.views[1] = { x: 0, y: 0, z: 0.5 }));
  await fireEvent.click(button(x.tool.arrow));
  await drag([60, 25], [200, 25]);
  expect((await saved()).at(-1)).toMatchObject({ t: "arrow", from: 1, to: 2 });
});

test("a drag right after a click moves the work and does not open it", async () => {
  has(["One", [work(1, 0)]]);
  await open();
  await drag([10, 10], [10, 10], piece(1));
  await drag([10, 10], [60, 10], piece(1));
  await point("dblclick", [60, 10]);
  expect(app.route.screen).toBe("canvas");
  expect(await saved()).toMatchObject([{ x: 50 }]);
});

test("a group is dragged right after its name was typed, and the smaller of two keeps the keys as it passes under", async () => {
  has(["One", [{ t: "group", id: 8, x: 0, y: 0, w: 300, h: 300, text: "A", color: "ink" }, { t: "group", id: 9, x: 600, y: 0, w: 285, h: 300, text: "B", color: "ink" }]]);
  await open();
  await act(() => piece(8).focus());
  await key("Enter");
  expect(document.activeElement?.tagName).toBe("TEXTAREA");
  await drag([200, 200], [240, 200], piece(8));
  expect((await saved())[0]).toMatchObject({ x: 40 });
  await key("ArrowLeft", { shiftKey: true });
  await key("ArrowLeft", { shiftKey: true });
  await key("ArrowLeft", { shiftKey: true });
  expect((await saved())[0]).toMatchObject({ w: 270 });
  expect(document.activeElement).not.toBe(document.body);
});

test("the keys go on working after Escape, after a click on a color, and from a piece to its colors and back", async () => {
  has(["One", [{ t: "sticky", id: 1, x: 0, y: 0, w: 200, h: 170, min: 170, text: "One", color: "yellow", size: 1 }, { t: "sticky", id: 2, x: 300, y: 0, w: 200, h: 170, min: 170, text: "Two", color: "yellow", size: 1 }]]);
  await open();
  await fireEvent.click(button(b.tool.text));
  expect(document.activeElement).toBe(sheet());
  await key("Enter");
  expect(document.activeElement?.tagName).toBe("TEXTAREA");
  await key("Escape"); // an empty text goes away
  await act(() => new Promise((r) => setTimeout(r)));
  expect([document.activeElement, (button(b.remove) as HTMLButtonElement).disabled]).toEqual([sheet(), true]);
  await act(() => piece(1).focus());
  await key("c");
  expect(document.activeElement).toBe(button(b.paint.yellow));
  await fireEvent.click(button(b.paint.red)); // by the keyboard: the focus stays in the bar
  expect(document.activeElement).not.toBe(sheet());
  await key("Escape");
  expect(document.activeElement).toBe(piece(1));
  button(b.paint.blue).focus();
  await fireEvent.click(button(b.paint.blue), { detail: 1 });
  expect(document.activeElement).toBe(sheet());
  expect((await saved()).map((i) => "color" in i && i.color)).toEqual(["blue", "yellow"]);
  await key("Delete");
  expect(await saved()).toMatchObject([{ text: "Two" }]);
  await act(() => piece(2).focus());
  await key("Escape");
  expect(document.activeElement).toBe(sheet());
});

test("Undo of a deleted canvas is there again when it is refused", async () => {
  has(["One"], ["Two", [work(1, 0)]]);
  await open();
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Two") }));
  vi.mocked(api.addCanvas).mockRejectedValueOnce("The disk is full.");
  await fireEvent.click(button(t.undo));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: "The disk is full." }));
  await fireEvent.click(button(t.undo));
  await waitFor(() => expect(name().textContent).toBe("Two"));
  expect(read(find(stored.at(-1)!.id).body)).toMatchObject([{ t: "work" }]);
});

test("Undo brings back what was on screen, also what could not be stored", async () => {
  has(["One", [work(1, 0)]]);
  await open();
  vi.mocked(api.saveCanvas).mockRejectedValue("Busy.");
  await act(() => piece(1).focus());
  await key("ArrowRight");
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("One") }));
  await fireEvent.click(button(t.undo));
  await waitFor(() => expect(sheet()).toBeTruthy());
  expect(read(find(stored[0].id).body)).toMatchObject([{ x: 10 }]);
});

test("a photo that holds a deletion back takes neither its Undo away, nor lets the window close in silence", async () => {
  has(["One"], ["Two"]);
  await open();
  let arrive = (_: string) => {};
  vi.mocked(api.addPhoto).mockImplementation(() => new Promise((r) => (arrive = r)));
  photosLoad();
  await fireEvent.change(files(), { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await act(back);
  await act(() => go({ screen: "library" }));
  vi.useFakeTimers();
  const event = { preventDefault: vi.fn() };
  const closing = vi.mocked(api.onClose).mock.calls[0][0](event as unknown as Parameters<Parameters<typeof api.onClose>[0]>[0]);
  await vi.advanceTimersByTimeAsync(5_000);
  await closing;
  vi.useRealTimers();
  expect([event.preventDefault.mock.calls.length, app.toast]).toEqual([1, { kind: "error", text: t.notSavedYet }]);
  // To the canvas again, before the photo came.
  await act(() => go({ screen: "canvas", id: 2 }));
  await act(() => arrive("own-0-1-1.png"));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Two") }));
  await act(() => new Promise((r) => setTimeout(r)));
  expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Two") });
});

test("a deletion that waits for a photo does not take the person out of the canvas they went to", async () => {
  has(["One"], ["Two"], ["Three"]);
  await open();
  let arrive = (_: string) => {};
  vi.mocked(api.addPhoto).mockImplementation(() => new Promise((r) => (arrive = r)));
  photosLoad();
  await fireEvent.change(files(), { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await fireEvent.click(name());
  await fireEvent.click(other("One"));
  await waitFor(() => expect(name().textContent).toBe("One"));
  await act(() => arrive("own-0-1-1.png"));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Three") }));
  expect([name().textContent, stored.map((s) => s.title)]).toEqual(["One", ["One", "Two"]]);
  await fireEvent.click(button(t.undo));
  await waitFor(() => expect(name().textContent).toBe("Three"));
  expect(await saved()).toMatchObject([{ t: "photo", file: "own-0-1-1.png" }]);
  await act(back);
  await waitFor(() => expect(name().textContent).toBe("One"));
  await act(back);
  expect(app.route).toEqual({ screen: "canvas" }); // the one that was deleted is not a place any more
});

test("the start waits for a deletion that a photo holds back, and does not show that canvas", async () => {
  has(["One"], ["Two"]);
  await open();
  let arrive = (_: string) => {};
  vi.mocked(api.addPhoto).mockImplementation(() => new Promise((r) => (arrive = r)));
  photosLoad();
  await fireEvent.change(files(), { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await fireEvent.click(name());
  await fireEvent.click(button(x.delete));
  await fireEvent.click(name());
  await fireEvent.click(button(x.start));
  await act(() => arrive("own-0-1-1.png"));
  await waitFor(() => expect(cards().map((c) => c.title)).toEqual(["One"]));
  expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Two") });
});

test("a new canvas that is refused does not hand the old one over to be renamed", async () => {
  has(["Cyberpunk"]);
  await open();
  vi.mocked(api.addCanvas).mockRejectedValueOnce("The disk is full.");
  await fireEvent.click(name());
  await fireEvent.click(button(x.new));
  await waitFor(() => expect(app.toast).toMatchObject({ kind: "error" }));
  await waitFor(() => expect(document.activeElement).toBe(name()));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a name that was refused and taken back does not return, and one that is stored later is shown", async () => {
  has(["Winter"]);
  await open();
  const refusal = () => document.querySelector(".editor .err")!.textContent;
  const type = async (text: string) => {
    await fireEvent.click(name());
    await fireEvent.input(screen.getByLabelText(x.name), { target: { value: text } });
    await key("Enter");
  };
  vi.mocked(api.saveCanvas).mockRejectedValueOnce("Busy.");
  await type("Winters");
  await act(() => saveAll());
  expect(refusal()).toContain("Busy.");
  await type("Winter");
  await act(() => saveAll());
  expect(refusal()).toBe("");
  vi.mocked(api.saveCanvas).mockRejectedValueOnce("Busy.");
  await type("Spring");
  await act(() => saveAll());
  vi.mocked(api.saveCanvas).mockRejectedValueOnce("Busy.");
  await act(() => go({ screen: "canvas" }));
  await waitFor(() => expect(cards()[0].title).toBe("Winter")); // the one that is stored
  await fireEvent.click(cards()[0]);
  await waitFor(() => expect(name().textContent).toBe("Spring")); // before it is stored
  await act(() => saveAll());
  expect([find(1).title, name().textContent]).toEqual(["Spring", "Spring"]);
});

test("the list of canvases is one stop of Tab, with the arrows between them", async () => {
  has(["One"], ["Two"], ["Three"]);
  await open();
  await fireEvent.click(name());
  const all = await within(screen.getByRole("list", { name: x.all })).findAllByRole("button");
  expect(all.map((o) => [o.title, o.tabIndex])).toEqual([["Three", 0], ["Two", -1], ["One", -1]]);
  await act(() => all[0].focus());
  await key("ArrowDown");
  expect(document.activeElement).toBe(all[1]);
});
