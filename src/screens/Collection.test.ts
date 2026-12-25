import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, saveAll, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { CollectionCard } from "../lib/types";
import Collection from "./Collection.svelte";
import Collections from "./Collections.svelte";

vi.mock("../lib/api");

const A = card("Alpha");
const HIDDEN = card("Hidden game", { media_type: "game" }); // games are off in the test settings
const B = card("Bravo");
let stored: CollectionCard;

beforeEach(async () => {
  stored = { id: 5, name: "Saga", description: "", work_ids: [A.id, HIDDEN.id, B.id] };
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B]);
  vi.mocked(api.getCollection).mockImplementation(async () => structuredClone(stored));
  vi.mocked(api.listCollections).mockImplementation(async () => [structuredClone(stored)]);
  vi.mocked(api.moveInCollection).mockResolvedValue(undefined);
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  Element.prototype.getAnimations = () => []; // jsdom has none, and Svelte asks a row that leaves
  await start();
});

test("a work of a type that is off is neither shown nor counted, and stays in the collection", async () => {
  render(Collections);
  expect(await screen.findByText(t.collections.count(2))).toBeTruthy();
  app.route = { screen: "home" };
  render(Collection, { id: 5 });
  expect(await screen.findByText("Bravo")).toBeTruthy();
  expect(screen.queryByText("Hidden game")).toBeNull();
  expect(screen.getByText(t.collections.hidden(1))).toBeTruthy();
});

test("Move up acts on the shown works: Bravo goes before Alpha, and the hidden one keeps its place after it", async () => {
  render(Collection, { id: 5 });
  await fireEvent.click(await screen.findByRole("button", { name: t.collections.moveUp("Bravo") }));
  expect(api.moveInCollection).toHaveBeenCalledWith(5, B.id, 0);
});

test("Alt+Down on a collection work moves it, through moveInCollection, and focus stays on its control", async () => {
  vi.mocked(api.moveInCollection).mockImplementation(async () => {
    stored = { ...stored, work_ids: [HIDDEN.id, B.id, A.id] };
  });
  render(Collection, { id: 5 });
  const open = (await screen.findByText("Alpha")).closest("button") as HTMLButtonElement;
  open.focus();
  await fireEvent.keyDown(open, { key: "ArrowDown", altKey: true });
  expect(api.moveInCollection).toHaveBeenCalledWith(5, A.id, 2);
  await vi.waitFor(() => expect(screen.getAllByRole("listitem")[1].contains(document.activeElement)).toBe(true));
  expect(document.activeElement).toBe(screen.getByText("Alpha").closest("button"));
});

test("closing right after typing saves the text, and a refusal stops the close", async () => {
  vi.mocked(api.editCollection).mockResolvedValue(undefined);
  render(Collection, { id: 5 });
  const box = await screen.findByLabelText(t.collections.description);
  await fireEvent.input(box, { target: { value: "New words" } });
  expect(await saveAll()).toBe(false);
  expect(api.editCollection).toHaveBeenCalledWith(5, "Saga", "New words");

  vi.mocked(api.editCollection).mockRejectedValue("Another collection already has that name.");
  await fireEvent.input(box, { target: { value: "More words" } });
  expect(await saveAll()).toBe(true);
  expect(await screen.findByText(/Another collection already has that name/)).toBeTruthy();
});

test("a blank name is not sent while typing, only when the field is left", async () => {
  vi.useFakeTimers();
  vi.mocked(api.editCollection).mockRejectedValue("A collection needs a name.");
  render(Collection, { id: 5 });
  const name = await screen.findByLabelText(t.collections.name);
  await fireEvent.input(name, { target: { value: "" } });
  await vi.advanceTimersByTimeAsync(1000);
  expect(api.editCollection).not.toHaveBeenCalled();
  await fireEvent.blur(name);
  await vi.advanceTimersByTimeAsync(10);
  expect(api.editCollection).toHaveBeenCalledWith(5, "", "");
  vi.useRealTimers();
});

const yes = async () => fireEvent.click(await screen.findByRole("button", { name: t.collections.remove, hidden: true }));

test("removing a work from a collection asks first, and Cancel keeps it", async () => {
  render(Collection, { id: 5 });
  const button = await screen.findByRole("button", { name: t.collections.removeFrom("Alpha") });
  await fireEvent.click(button);
  expect(screen.getByRole("heading", { name: t.collections.removeAsk("Alpha"), hidden: true })).toBeTruthy();
  await fireEvent.click(screen.getAllByRole("button", { name: t.form.cancel, hidden: true })[0]);
  expect(api.removeFromCollection).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(button);
});

test("after Remove, focus goes to the next row's Remove, or the heading when none is left", async () => {
  stored.work_ids = [A.id, B.id];
  vi.mocked(api.removeFromCollection).mockImplementation(async (_, w) => void (stored.work_ids = stored.work_ids.filter((x) => x !== w)));
  render(Collection, { id: 5 });
  (await screen.findByRole("button", { name: t.collections.removeFrom("Alpha") })).focus();
  await fireEvent.click(document.activeElement!);
  await yes();
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: t.collections.removeFrom("Bravo") })));
  await fireEvent.click(document.activeElement!);
  await yes();
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: t.collections.order })));
});

test("leaving with a blank name reports the refusal, since its field is gone", async () => {
  vi.mocked(api.editCollection).mockRejectedValue("A collection needs a name.");
  const view = render(Collection, { id: 5 });
  await fireEvent.input(await screen.findByLabelText(t.collections.name), { target: { value: "" } });
  view.unmount();
  await vi.waitFor(() => expect(app.toast?.text).toBe("A collection needs a name."));
});

test("the field offers only works not in the collection, of types that are on", async () => {
  const C = card("Charlie");
  const D = card("Déjà vu");
  const OFF = card("Charlie game", { media_type: "game" });
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B, C, D, OFF]);
  await start();
  render(Collection, { id: 5 });
  const field = await screen.findByRole("combobox", { name: t.collections.addWork });
  await fireEvent.input(field, { target: { value: "" } });
  await fireEvent.keyDown(field, { key: "ArrowDown" });
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Charlie Movie", "Déjà vu Movie"]);
  await fireEvent.input(field, { target: { value: "deja" } });
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Déjà vu Movie"]);
});

test("Enter adds the chosen work and keeps focus in the field", async () => {
  const C = card("Charlie");
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B, C]);
  vi.mocked(api.addToCollection).mockImplementation(async () => {
    stored = { ...stored, work_ids: [...stored.work_ids, C.id] };
  });
  await start();
  render(Collection, { id: 5 });
  const field = await screen.findByRole("combobox", { name: t.collections.addWork });
  field.focus();
  await fireEvent.input(field, { target: { value: "char" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  expect(api.addToCollection).toHaveBeenCalledWith(5, C.id);
  await vi.waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(3));
  expect((field as HTMLInputElement).value).toBe("");
  expect(document.activeElement).toBe(field);
});

test("a refused add shows the sentence and keeps the text", async () => {
  const C = card("Charlie");
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B, C]);
  vi.mocked(api.addToCollection).mockRejectedValue("That work is already in the collection.");
  await start();
  render(Collection, { id: 5 });
  const field = (await screen.findByRole("combobox", { name: t.collections.addWork })) as HTMLInputElement;
  await fireEvent.input(field, { target: { value: "char" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await vi.waitFor(() => expect(app.toast?.text).toBe("That work is already in the collection."));
  expect(field.value).toBe("char");
});

async function field(works: ReturnType<typeof card>[]) {
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B, ...works]);
  await start();
  render(Collection, { id: 5 });
  return (await screen.findByRole("combobox", { name: t.collections.addWork })) as HTMLInputElement;
}

test("matches are ranked before the cap: exact, then prefix, then word start, then contains", async () => {
  const recent = ["Mother", "Other", "Hereditary", "Her story", "Ather", "Whether", "Hermit", "The Her", "Cipher"].map((n) => card(n));
  const old = card("Her", { changed_at: "2020-01-01T00:00:00" });
  const input = await field([...recent, old]);
  await fireEvent.input(input, { target: { value: "her" } });
  const names = screen.getAllByRole("option").map((o) => o.textContent);
  expect(names).toHaveLength(8);
  expect(names.slice(0, 4)).toEqual(["Her Movie", "Her story Movie", "Hereditary Movie", "Hermit Movie"]); // exact, then prefix by title
  expect(names[4]).toBe("The Her Movie"); // a word that starts with it, before the ones that only contain it
});

test("works with the same title are told apart by type and year, in the option's name", async () => {
  const input = await field([card("The Shining", { media_type: "book", year: 1977 }), card("The Shining", { year: 1980 })]);
  await fireEvent.input(input, { target: { value: "shining" } });
  expect(screen.getByRole("option", { name: "The Shining Book, 1977" })).toBeTruthy();
  expect(screen.getByRole("option", { name: "The Shining Movie, 1980" })).toBeTruthy();
});

test("the active option is scrolled into view", async () => {
  const many = Array.from({ length: 9 }, (_, i) => card(`Work ${i}`));
  const input = await field(many);
  const scrolled = vi.fn();
  Element.prototype.scrollIntoView = scrolled;
  await fireEvent.keyDown(input, { key: "ArrowUp" });
  const options = screen.getAllByRole("option");
  expect(options).toHaveLength(8);
  await vi.waitFor(() => expect(scrolled.mock.contexts.at(-1)).toBe(options[7]));
  expect(scrolled).toHaveBeenLastCalledWith({ block: "nearest" });
});

test("opening the list by a click, or after an add, starts on the first option", async () => {
  const C = card("Charlie");
  const D = card("Delta");
  const E = card("Echo");
  vi.mocked(api.addToCollection).mockImplementation(async () => {
    stored = { ...stored, work_ids: [...stored.work_ids, D.id] };
  });
  const input = await field([C, D, E]);
  await fireEvent.keyDown(input, { key: "ArrowDown" });
  await fireEvent.keyDown(input, { key: "ArrowDown" });
  await fireEvent.keyDown(input, { key: "ArrowDown" });
  expect(input.getAttribute("aria-activedescendant")).toMatch(/-add-2$/);
  await fireEvent.keyDown(input, { key: "Escape" });
  await fireEvent.click(input);
  expect(input.getAttribute("aria-activedescendant")).toMatch(/-add-0$/);
  await fireEvent.keyDown(input, { key: "ArrowDown" });
  await fireEvent.keyDown(input, { key: "ArrowDown" });
  await fireEvent.keyDown(input, { key: "Enter" }); // Echo
  await vi.waitFor(() => expect(screen.queryByRole("option")).toBeNull()); // the add is done: the list is closed
  await fireEvent.click(input);
  expect(input.getAttribute("aria-activedescendant")).toMatch(/-add-0$/);
});
