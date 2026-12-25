import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import Library from "../../screens/Library.svelte";
import * as api from "../api";
import { firstSign, paint, peeking } from "../folders";
import { app, back, openType, start } from "../state.svelte";
import { t } from "../strings";
import { modals } from "../test-dialog";
import { LIBRARY } from "../test-settings";
import { card } from "../test-works";
import type { Folder, WorkCard } from "../types";
import StateByHand from "./StateByHand.svelte";

// The Folders of the library: where they stand, their window, and the covers that are let go over them.
vi.mock("../api");

const x = t.folders;
let works: WorkCard[];
let folders: Folder[];
let under: Element | null;
const folder = (id: number, name: string, over: Partial<Folder> = {}): Folder => ({ id, name, media_type: "movie", icon: null, color: null, cover: null, ...over });

beforeEach(async () => {
  vi.resetAllMocks();
  modals();
  folders = [folder(1, "Ghibli"), folder(2, "Everything good", { media_type: null })];
  works = [card("Heat", { id: 1, status: "planned" }), card("Spirited Away", { id: 2, folders: [1, 2] }), card("Ponyo", { id: 3, folders: [1], cover: "own-3-1.png" }), card("Emma", { id: 4, media_type: "book", folders: [2] })];
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockImplementation(async () => folders);
  vi.mocked(api.listWorks).mockImplementation(async () => works);
  vi.mocked(api.coverUrl).mockImplementation((name) => name);
  vi.mocked(api.putInFolder).mockImplementation(async (id, work, on) => void (works = works.map((w) => (w.id === work ? { ...w, folders: on ? [...w.folders, id] : w.folders.filter((f) => f !== id) } : w))));
  vi.mocked(api.saveFolder).mockResolvedValue(9);
  document.elementFromPoint = () => under;
  await start();
  app.route = { screen: "library" };
  app.filters.type = "movie";
  render(Library);
  render(StateByHand);
});

const loose = () => [...document.querySelectorAll("[data-carry] [data-work] b")].map((b) => b.textContent);
const tiles = () => screen.queryAllByRole("button", { name: /, folder\./ }).map((b) => b.getAttribute("aria-label"));
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const dialog = () => within(screen.getByRole("dialog", { name: /folder$/i }));
const row = (title: RegExp) => dialog().getByRole("checkbox", { name: title });
const submit = () => fireEvent.submit(document.querySelector("dialog form")!);

test("a folder stands before the works of its type, which are in it and not on the page, and a status shows them all again", async () => {
  expect([tiles(), loose()]).toEqual([["Ghibli, folder. 2 works"], ["Heat"]]);
  expect(screen.getByRole("button", { name: /^All/ }).textContent).toContain("3");
  await act(() => (app.filters.status = "finished"));
  expect([tiles(), loose()]).toEqual([[], ["Spirited Away", "Ponyo"]]);
  await act(() => openType("all"));
  expect([tiles(), loose()]).toEqual([["Everything good, folder. 2 works"], ["Heat", "Ponyo"]]);
});

test("a folder opens as a library of its own, and Back and its name lead out of it", async () => {
  await press(/^Ghibli/);
  expect([tiles(), loose()]).toEqual([[], ["Spirited Away", "Ponyo"]]);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Ghibli");
  await fireEvent.click(within(screen.getByRole("group", { name: t.library.status })).getByRole("button", { name: /^Planned/ }));
  expect(screen.getByText(t.library.noMatch)).toBeTruthy();
  await act(back);
  expect(tiles()).toHaveLength(1);
  await press(/^Ghibli/);
  await press(x.backTo("Movies"));
  expect([app.route, tiles().length]).toEqual([{ screen: "library" }, 1]);
});

test("a new folder is saved with its name, icon, color, picture and works", async () => {
  await press(x.new);
  await fireEvent.input(dialog().getByLabelText(x.name), { target: { value: "Heists" } });
  await fireEvent.click(dialog().getByLabelText("Blue"));
  await fireEvent.input(dialog().getByLabelText(x.emoji), { target: { value: "👨‍👩‍👧 family" } });
  await fireEvent.click(row(/^Heat/));
  expect(row(/^Ponyo/).closest("label")!.textContent).toContain("Ghibli"); // where it is now
  await fireEvent.click(dialog().getByLabelText(x.ownPicture));
  const file = new File([new Uint8Array([1, 2, 3])], "a.png", { type: "image/png" });
  await fireEvent.change(dialog().getByLabelText(x.choose, { selector: "input" }), { target: { files: [file] } });
  await waitFor(() => expect(document.querySelector(".look img")?.getAttribute("src")).toMatch(/^data:image\/png/));
  await submit();
  await waitFor(() => expect(api.setFolderCover).toHaveBeenCalled());
  expect(api.saveFolder).toHaveBeenCalledExactlyOnceWith(null, "movie", { name: "Heists", icon: "👨‍👩‍👧", color: "#2f6fd0" }, [1]);
  const [id, bytes] = vi.mocked(api.setFolderCover).mock.calls[0];
  expect([id, bytes.byteLength]).toEqual([9, 3]);
  expect(document.querySelector("dialog form")?.closest("dialog")?.open ?? false).toBe(false);
});

test("a picture that is refused keeps the window open, and saving again changes the folder that was made", async () => {
  vi.mocked(api.saveFolder).mockRejectedValueOnce("Another folder here already has that name.");
  vi.mocked(api.setFolderCover).mockRejectedValueOnce("That file is not an image.");
  await press(x.new);
  await fireEvent.input(dialog().getByLabelText(x.name), { target: { value: "Ghibli" } });
  await submit();
  expect((await dialog().findByRole("alert")).textContent).toBe("Another folder here already has that name.");
  await fireEvent.change(dialog().getByLabelText(x.choose, { selector: "input" }), { target: { files: [new File(["text"], "a.png")] } });
  await waitFor(() => expect(document.querySelector(".look img")).toBeTruthy());
  await submit();
  await waitFor(() => expect(dialog().getByRole("alert").textContent).toBe("That file is not an image."));
  await submit();
  await waitFor(() => expect(api.setFolderCover).toHaveBeenCalledTimes(2));
  expect(vi.mocked(api.saveFolder).mock.calls.map((c) => c[0])).toEqual([null, null, 9]);
});

test("Customize opens with what the folder has, keeps what a type that is off hides, and Delete leads out of it", async () => {
  folders = [folder(2, "Everything good", { media_type: null, icon: "star", color: "#2f6fd0", cover: "own-0-1.png" })];
  await start();
  await act(() => (app.settings = { ...LIBRARY, menu_types: LIBRARY.menu_types.map((m) => (m.key === "book" ? { ...m, shown: false } : m)) }));
  await act(() => ((app.route = { screen: "library" }), openType("all")));
  await press(/^Everything good/);
  await press(x.editShort);
  expect([x.icons.star, "Blue", x.ownPicture].map((name) => (dialog().getByLabelText(name) as HTMLInputElement).checked)).toEqual([true, true, true]);
  await fireEvent.click(dialog().getByLabelText(x.fromInside));
  await fireEvent.click(row(/^Heat/));
  await submit();
  await waitFor(() => expect(api.removeFolderCover).toHaveBeenCalledWith(9));
  expect(api.saveFolder).toHaveBeenCalledExactlyOnceWith(2, null, { name: "Everything good", icon: "star", color: "#2f6fd0" }, [2, 1, 4]);
  await press(x.editShort);
  await press(x.delete);
  folders = [];
  await fireEvent.click(screen.getByRole("button", { name: x.deleteYes }));
  await waitFor(() => expect(api.deleteFolder).toHaveBeenCalledExactlyOnceWith(2));
  await waitFor(() => expect(app.route).toEqual({ screen: "library" }));
});

async function drop(id: number, to: string) {
  await fireEvent.pointerDown(document.querySelector(`[data-work="${id}"]`)!, { clientX: 10, clientY: 10, buttons: 1 });
  await fireEvent.pointerMove(document, { clientX: 60, clientY: 90, buttons: 1 });
  under = document.querySelector(to);
  await fireEvent.pointerMove(document, { clientX: 70, clientY: 99, buttons: 1 });
  await fireEvent.pointerUp(document);
}

test("a cover let go over a folder goes into it, Undo takes it out, and the tray of an open folder takes one out", async () => {
  await drop(1, "[data-folder='1'] .front");
  expect(api.putInFolder).toHaveBeenLastCalledWith(1, 1, true);
  await waitFor(() => expect(tiles()).toEqual(["Ghibli, folder. 3 works"]));
  expect(app.toast?.text).toBe("Heat is in Ghibli.");
  await act(() => app.toast!.undo!() as Promise<void>);
  await waitFor(() => expect(loose()).toEqual(["Heat"]));
  await press(/^Ghibli/);
  await drop(3, ".tray [data-drop=out]");
  expect(api.putInFolder).toHaveBeenLastCalledWith(1, 3, false);
  await waitFor(() => expect(loose()).toEqual(["Spirited Away"]));
  expect(api.setStatus).not.toHaveBeenCalled();
});

test("a sign is one letter or emoji, whole; a color says what is read over it; and what has a cover sticks out first", () => {
  expect(["👨‍👩‍👧‍👦 x", " abc", "🇧🇷", "", "  "].map(firstSign)).toEqual(["👨‍👩‍👧‍👦", "a", "🇧🇷", null, null]);
  expect([paint("#2f6fd0"), paint("#ffe066"), paint("red;"), paint(null)]).toEqual(["--c:#2f6fd0;--on-c:#fff", "--c:#ffe066;--on-c:#15171b", "", ""]);
  expect(peeking([card("A"), card("B", { cover: "b" }), card("C"), card("D", { cover: "d" })]).map((w) => w.title)).toEqual(["B", "D", "A"]);
});
