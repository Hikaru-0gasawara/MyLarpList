import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { app } from "../state.svelte";
import { t } from "../strings";
import type { Slot } from "../types";
import SlotList from "./SlotList.svelte";

const slots = (shown: string[], keys = ["home", "progress", "journal"]): Slot[] => keys.map((key) => ({ key, shown: shown.includes(key) }));
const name = (key: string) => t.pages[key];
const some = (s: Slot[]) => s.some((x) => x.shown);
const keys = (list: Slot[]) => list.map((x) => x.key);

beforeEach(() => (app.said = ""));

function open(list: Slot[]) {
  const onchange = vi.fn();
  render(SlotList, { slots: list, name, keep: some, onchange });
  return onchange;
}

test("Move down swaps two rows, and the move is announced", async () => {
  const onchange = open(slots(["home", "progress", "journal"]));
  await fireEvent.click(screen.getByRole("button", { name: t.collections.moveDown(t.pages.home) }));
  expect(keys(onchange.mock.calls[0][0])).toEqual(["progress", "home", "journal"]);
  expect(app.said).toBe(t.settings.moved(t.pages.home, 2, 3));
});

test("the first row cannot go up and the last cannot go down", () => {
  open(slots(["home"]));
  expect((screen.getByRole("button", { name: t.collections.moveUp(t.pages.home) }) as HTMLButtonElement).disabled).toBe(true);
  expect((screen.getByRole("button", { name: t.collections.moveDown(t.pages.journal) }) as HTMLButtonElement).disabled).toBe(true);
});

test("a row is turned off with its box, and the change keeps the other rows as they are", async () => {
  const onchange = open(slots(["home", "progress"]));
  await fireEvent.click(screen.getByRole("checkbox", { name: t.pages.progress }));
  expect(onchange.mock.calls[0][0]).toEqual(slots(["home"]));
});

test("the last row that is on cannot be turned off, and the sentence says why", async () => {
  const onchange = open(slots(["progress"]));
  const box = screen.getByRole("checkbox", { name: t.pages.progress }) as HTMLInputElement;
  expect(box.disabled).toBe(true);
  expect(screen.getByText(t.settings.keepOne)).toBeTruthy();
  await fireEvent.click(box);
  expect(onchange).not.toHaveBeenCalled();
  // A row that is off can still be turned on.
  expect((screen.getByRole("checkbox", { name: t.pages.home }) as HTMLInputElement).disabled).toBe(false);
});

test("Alt+Down on a menu row moves it down and keeps focus on it", async () => {
  const onchange = open(slots(["home", "progress", "journal"]));
  const box = screen.getByRole("checkbox", { name: t.pages.home });
  box.focus();
  await fireEvent.keyDown(box, { key: "ArrowDown", altKey: true });
  expect(keys(onchange.mock.calls[0][0])).toEqual(["progress", "home", "journal"]);
  expect(app.said).toBe(t.settings.moved(t.pages.home, 2, 3));
  expect(document.activeElement).toBe(box);
});

test("Alt+Up on the first row does nothing", async () => {
  const onchange = open(slots(["home", "progress", "journal"]));
  const box = screen.getByRole("checkbox", { name: t.pages.home });
  await fireEvent.keyDown(box, { key: "ArrowUp", altKey: true });
  expect(onchange).not.toHaveBeenCalled();
});

test("Up and Down without Alt are left alone", async () => {
  const onchange = open(slots(["home", "progress", "journal"]));
  await fireEvent.keyDown(screen.getByRole("checkbox", { name: t.pages.home }), { key: "ArrowDown" });
  expect(onchange).not.toHaveBeenCalled();
});

test("after Alt+Down the focus is still on the same control, in the row that moved", async () => {
  let again: (props: { slots: Slot[] }) => unknown = () => {};
  const { rerender } = render(SlotList, { slots: slots(["home", "progress", "journal"]), name, keep: some, onchange: (next: Slot[]) => again({ slots: next }) });
  again = rerender;
  const box = screen.getByRole("checkbox", { name: t.pages.home });
  box.focus();
  await fireEvent.keyDown(box, { key: "ArrowDown", altKey: true });
  const rows = screen.getAllByRole("listitem");
  await vi.waitFor(() => expect(rows[1].contains(document.activeElement)).toBe(true));
  expect(document.activeElement).toBe(screen.getByRole("checkbox", { name: t.pages.home }));
});
