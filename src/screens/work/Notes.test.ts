import { act, fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import * as api from "../../lib/api";
import { read, write } from "../../lib/board";
import { app, saveAll, unsaved } from "../../lib/state.svelte";
import { t } from "../../lib/strings";
import type { Note } from "../../lib/types";
import Notes from "./Notes.svelte";

vi.mock("../../lib/api");

const ID = 7;
let stored: Note[];
let last: number;
const words = (text: string) => write([{ t: "text", id: 1, x: 40, y: 40, w: 300, h: 40, text, color: "ink", size: 1 }]);
const wordsOf = (body: string) => read(body).map((i) => ("text" in i ? i.text : i.t));
const at = () => `2026-12-04T10:00:${String(++last).padStart(2, "0")}`;

beforeEach(() => {
  last = 10;
  stored = [{ id: 2, title: "Ghouls", body: words("What do they eat?"), changed_at: "2026-12-03T10:00:00" }, { id: 1, title: "", body: words("Kaneki reads.\nA lot."), changed_at: "2026-12-02T10:00:00" }];
  vi.resetAllMocks();
  unsaved.clear();
  app.toast = null;
  vi.mocked(api.listNotes).mockImplementation(async () => structuredClone(stored));
  vi.mocked(api.addNote).mockImplementation(async (_work, title, body) => {
    const note = { id: Math.max(0, ...stored.map((n) => n.id)) + 1, title, body, changed_at: at() };
    stored = [note, ...stored];
    return { ...note };
  });
  vi.mocked(api.saveNote).mockImplementation(async (_work, id, title, body) => {
    const note = { id, title, body, changed_at: at() };
    stored = stored.map((n) => (n.id === id ? note : n));
    return { ...note };
  });
  vi.mocked(api.deleteNote).mockImplementation(async (_work, id) => {
    const gone = stored.find((n) => n.id === id)!;
    stored = stored.filter((n) => n !== gone);
    return gone;
  });
});

const title = () => screen.getByLabelText(t.notes.titleField) as HTMLInputElement;
const sheet = () => screen.getByRole("group", { name: t.notes.board.sheet });
const body = () => [...sheet().querySelectorAll("textarea")].map((x) => x.value);
/** Types in the only words of the open note. */
const type = async (value: string) => {
  await act(() => sheet().querySelector<HTMLElement>("[data-id]")!.focus());
  await fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await fireEvent.input(sheet().querySelector("textarea")!, { target: { value } });
};
const names = () => [...document.querySelectorAll("[data-note]")].map((b) => b.textContent!.trim());
const open = async () => {
  const onchange = vi.fn();
  const view = render(Notes, { id: ID, onchange });
  await vi.waitFor(() => expect(title()).toBeTruthy());
  return { ...view, onchange };
};

test("the newest note opens, and one without a title goes by its first line", async () => {
  await open();
  expect(names()).toEqual(["Ghouls", "Kaneki reads."]);
  expect([title().value, body()]).toEqual(["Ghouls", ["What do they eat?"]]);
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  expect(body()).toEqual(["Kaneki reads.\nA lot."]);
});

test("what is typed goes with its note, also when another opens before it is saved, and the list does not jump", async () => {
  await open();
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  await fireEvent.input(title(), { target: { value: "Books" } });
  await fireEvent.click(screen.getByRole("button", { name: /^Ghouls/ }));
  await vi.waitFor(() => expect(api.saveNote).toHaveBeenCalledWith(ID, 1, "Books", words("Kaneki reads.\nA lot.")));
  await vi.waitFor(() => expect(names()).toEqual(["Ghouls", "Books"]));
});

test("a new note takes the focus, and the closing window saves what is in it", async () => {
  const { onchange } = await open();
  await fireEvent.click(screen.getByRole("button", { name: t.notes.new }));
  await vi.waitFor(() => expect(document.activeElement).toBe(title()));
  expect([names()[0], onchange.mock.calls.length]).toEqual([t.notes.untitled, 1]);
  await fireEvent.click(screen.getByRole("button", { name: t.notes.board.tool.sticky }));
  await fireEvent.keyDown(sheet(), { key: "Enter" });
  await fireEvent.input(sheet().querySelector("textarea")!, { target: { value: "Last words." } });
  expect(await act(saveAll)).toBe(false);
  expect(wordsOf(stored[0].body)).toEqual(["Last words."]);
});

test("a text that is refused says so, and is still there after another note was open", async () => {
  await open();
  vi.mocked(api.saveNote).mockRejectedValue("The disk is full.");
  await type("Changed.");
  expect(await act(saveAll)).toBe(true);
  expect(screen.getByRole("alert").textContent).toContain("The disk is full.");
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  await vi.waitFor(() => expect(app.toast?.text).toBe("The disk is full."));
  await fireEvent.click(screen.getByRole("button", { name: /^Ghouls/ }));
  expect(body()).toEqual(["Changed."]);
});

test("a deleted note comes back with Undo, and the focus goes to the one that opens", async () => {
  const { onchange } = await open();
  await type("Changed.");
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }));
  await vi.waitFor(() => expect(names()).toEqual(["Kaneki reads."]));
  expect(document.activeElement?.textContent).toContain("Kaneki reads.");
  await act(() => app.toast!.undo!() as Promise<void>);
  expect(names()).toEqual(["Ghouls", "Kaneki reads."]);
  expect([body(), onchange.mock.calls.length]).toEqual([["Changed."], 2]);
});

test("a double click on Delete takes one note, the one it was pressed on", async () => {
  stored.push({ id: 3, title: "Third", body: "", changed_at: "2026-12-01T10:00:00" });
  await open();
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }), { detail: 1 });
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }), { detail: 2 });
  await vi.waitFor(() => expect(names()).toEqual(["Kaneki reads.", "Third"]));
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }), { detail: 2 });
  await act(() => {});
  expect([stored.map((n) => n.id), !!app.toast?.undo]).toEqual([[1, 3], true]);
});

test("the note that was asked to go is the one that goes, also when another opens before", async () => {
  await open();
  await fireEvent.input(title(), { target: { value: "Books" } });
  let answer!: () => void;
  const save = vi.mocked(api.saveNote).getMockImplementation()!;
  vi.mocked(api.saveNote).mockImplementationOnce((...a) => new Promise((done) => (answer = () => done(save(...a)))));
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }));
  await vi.waitFor(() => expect(answer).toBeTruthy());
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  answer();
  await vi.waitFor(() => expect(names()).toEqual(["Kaneki reads."]));
  expect(api.deleteNote).toHaveBeenCalledWith(ID, 2);
});

test("a new note stays open when an older one was still waiting to open", async () => {
  const RealImage = window.Image;
  onTestFinished(() => void (window.Image = RealImage));
  window.Image = class { onload = () => {}; naturalWidth = 460; naturalHeight = 230; set src(_: string) { queueMicrotask(() => this.onload()); } } as unknown as typeof Image;
  await open();
  let done!: (name: string) => void;
  vi.mocked(api.addPhoto).mockReturnValueOnce(new Promise((r) => (done = r)));
  await fireEvent.change(document.querySelector("input[type=file]")!, { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  await fireEvent.click(screen.getByRole("button", { name: /^Ghouls/ })); // its photo is on its way: it waits
  await fireEvent.click(screen.getByRole("button", { name: t.notes.new }));
  await vi.waitFor(() => expect(names()[0]).toBe(t.notes.untitled));
  done("own-7-0-1.png");
  await act(() => saveAll());
  expect(document.querySelector("[data-note][aria-pressed=true]")!.textContent).toBe(t.notes.untitled);
});

test("a photo still on its way is waited for by the closing window, and by its note when that opens again", async () => {
  const RealImage = window.Image;
  onTestFinished(() => void (window.Image = RealImage));
  window.Image = class { onload = () => {}; naturalWidth = 460; naturalHeight = 230; set src(_: string) { queueMicrotask(() => this.onload()); } } as unknown as typeof Image;
  await open();
  let done!: (name: string) => void;
  vi.mocked(api.addPhoto).mockReturnValueOnce(new Promise((r) => (done = r)));
  await fireEvent.change(document.querySelector("input[type=file]")!, { target: { files: [new File(["x"], "a.png", { type: "image/png" })] } });
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  await vi.waitFor(() => expect(title().value).toBe(""));
  await fireEvent.click(screen.getByRole("button", { name: /^Ghouls/ }));
  const closing = saveAll();
  done("own-7-0-1.png");
  expect(await act(() => closing)).toBe(false);
  expect(wordsOf(stored.find((n) => n.id === 2)!.body)).toEqual(["What do they eat?", "photo"]);
  await vi.waitFor(() => expect(title().value).toBe("Ghouls"));
  expect(sheet().querySelectorAll(".photo")).toHaveLength(1);
});

test("what was refused is sent again when the window closes from another note", async () => {
  await open();
  vi.mocked(api.saveNote).mockRejectedValueOnce("The disk is full.").mockRejectedValueOnce("The disk is full.");
  await type("Changed.");
  expect(await act(saveAll)).toBe(true);
  await fireEvent.click(screen.getByRole("button", { name: /^Kaneki reads/ }));
  await vi.waitFor(() => expect(app.toast?.text).toBe("The disk is full."));
  expect(await act(saveAll)).toBe(false);
  expect(wordsOf(stored.find((n) => n.id === 2)!.body)).toEqual(["Changed."]);
});

test("Undo shows the note in the tab that was opened again meanwhile", async () => {
  const { unmount } = await open();
  await fireEvent.click(screen.getByRole("button", { name: t.notes.delete }));
  await vi.waitFor(() => expect(names()).toEqual(["Kaneki reads."]));
  unmount();
  await open();
  await act(() => app.toast!.undo!() as Promise<void>);
  expect(names()).toEqual(["Ghouls", "Kaneki reads."]);
});
