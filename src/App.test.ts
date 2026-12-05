import { act, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import * as api from "./lib/api";
import { app, fail, notify } from "./lib/state.svelte";
import { t } from "./lib/strings";
import { DEFAULTS } from "./lib/test-settings";
import { card, HEREDITARY, WORKS } from "./lib/test-works";

vi.mock("./lib/api");

// jsdom has no media queries. This one answers for "prefers-color-scheme: light".
const system = new (class extends EventTarget {
  matches = false;
  change(matches: boolean) {
    this.matches = matches;
    this.dispatchEvent(new Event("change"));
  }
})();

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => system);
  system.matches = false;
  app.ready = false;
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers" });
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  vi.mocked(api.coverUrl).mockImplementation((name) => `asset://${name}`);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const open = async () => {
  const view = render(App);
  await vi.waitFor(() => expect(app.ready).toBe(true));
  await act();
  return view;
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const press = (name: string | RegExp) => fireEvent.click(button(name));
const cards = () => [...document.querySelectorAll("[data-work]")].map((e) => e.getAttribute("aria-label")?.split(",")[0]);
const field = () => screen.getByLabelText(t.search.label) as HTMLInputElement;
const main = () => screen.getByRole("main");

test("nothing is drawn until everything was read", async () => {
  let answer!: (works: typeof WORKS) => void;
  vi.mocked(api.listWorks).mockReturnValue(new Promise((r) => (answer = r)));
  const { container } = render(App);
  await act();
  expect(container.textContent).toBe("");
  answer(WORKS);
  await vi.waitFor(() => expect(cards()).toHaveLength(4));
});

test("the menu shows every type with its count, and marks the one that is open", async () => {
  await open();
  const menu = within(screen.getByRole("navigation"));
  expect(menu.getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual(["Everything 4", "Movies 1", "Series 0", "Anime 1", "Manga 0", "Books 2"]);
  await press(/^Books/);
  expect(button(/^Books/).getAttribute("aria-current")).toBe("page");
  expect(button(/^Everything/).getAttribute("aria-current")).toBeNull();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Books");
  expect(cards()).toEqual(["The Shining", "Dune"]);
});

test("a card says title, type, year, and the score with the name of its tier", async () => {
  await open();
  expect(button("Hereditary, Movie, 2018. 9.2, Awesome")).toBeTruthy();
  expect(button("Dune, Book, 1965. No score yet")).toBeTruthy();
});

test("a work without a year does not leave a comma behind", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([card("Loose")]);
  await open();
  expect(button("Loose, Movie. No score yet").textContent).not.toContain("Movie,");
});

test("status and topics filter the list, and Clear filters brings it back", async () => {
  await open();
  await press("Horror");
  expect(button("Horror").getAttribute("aria-pressed")).toBe("true");
  expect(cards()).toEqual(["Hereditary", "The Shining"]);
  expect(button(/^All/).textContent).toContain("2");
  await press(/^Planned/);
  expect(screen.getByText(t.library.noMatch)).toBeTruthy();
  await press(t.library.clear);
  expect(cards()).toHaveLength(4);
  expect(button("Horror").getAttribute("aria-pressed")).toBe("false");
});

test("the table is a real one, opened by the title", async () => {
  await open();
  await press(t.library.views.table);
  expect(screen.getAllByRole("columnheader").every((h) => h.getAttribute("scope") === "col")).toBe(true);
  const row = within(screen.getByRole("rowheader", { name: "Hereditary" }).closest("tr")!);
  expect(row.getByText(/Awesome/)).toBeTruthy();
  await fireEvent.click(row.getByRole("button"));
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary");
});

test("Back and Alt+Left return to the same filters, scroll and card", async () => {
  await open();
  await press("Horror");
  main().scrollTop = 120;
  await fireEvent.scroll(main());
  const opened = button(/^Hereditary/);
  opened.focus();
  await fireEvent.click(opened);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary");
  expect(main().scrollTop).toBe(0);
  expect(document.activeElement).toBe(main());
  await press(t.back);
  expect(cards()).toEqual(["Hereditary", "The Shining"]);
  expect(main().scrollTop).toBe(120);
  expect(document.activeElement).toBe(button(/^Hereditary/));

  await press(/^The Shining/);
  // Left alone, the program would also walk the history of the page.
  expect(await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true })).toBe(false);
  expect(cards()).toEqual(["Hereditary", "The Shining"]);
  expect(await fireEvent.keyDown(document.body, { key: "ArrowLeft" })).toBe(true);
});

test("the search shows what is in the list, or says that nothing is", async () => {
  await open();
  await fireEvent.input(field(), { target: { value: "POKEMON" } });
  expect(cards()).toEqual(["Pokémon"]);
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("In your list 1");
  await fireEvent.input(field(), { target: { value: "Pokemon 2" } });
  expect(screen.getByText("Nothing in your list matches “Pokemon 2”.")).toBeTruthy();
  await press(/^Books/);
  expect(field().value).toBe("");
});

test("an empty list offers the first step, which leads to the field", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([]);
  await open();
  expect(screen.getByText(t.library.empty)).toBeTruthy();
  expect(screen.queryByLabelText(t.library.sort)).toBeNull();
  button(t.library.addFirst).focus();
  await press(t.library.addFirst);
  expect(app.route.screen).toBe("search");
  expect(document.activeElement).toBe(field());
});

test("a type without works says so, and has no filters to clear", async () => {
  await open();
  await press(/^Manga/);
  expect(screen.getByText("No manga in your list yet.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: t.library.clear })).toBeNull();
});

test("a cover that fails to load gives way to the title", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([card("Broken", { cover: "own-1-1.png" })]);
  await open();
  const art = button(/^Broken/).querySelector(".art")!;
  expect(art.textContent).not.toContain("Broken");
  await fireEvent.error(art.querySelector("img")!);
  expect(art.querySelector("img")).toBeNull();
  expect(art.textContent).toContain("Broken");
});

test("a list that could not be opened shows the problem and nothing else", async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: "The list file is damaged. The file is C:\\data\\mylarplist.db.", backup_problem: null, covers_dir: "" });
  await open();
  expect(screen.getByText("The list file is damaged. The file is C:\\data\\mylarplist.db.")).toBeTruthy();
  expect(screen.getByText(t.problem.unchanged)).toBeTruthy();
  expect(screen.queryByRole("navigation")).toBeNull();
  expect(screen.queryByLabelText(t.search.label)).toBeNull();
});

test("a list that could not be read is a problem, not an empty list", async () => {
  vi.mocked(api.listWorks).mockRejectedValue("The list could not be read or saved. Details: x.");
  await open();
  expect(screen.getByText("The list could not be read or saved. Details: x.")).toBeTruthy();
  expect(screen.queryByText(t.library.empty)).toBeNull();
});

test("a missed backup copy is told at the top until it is dismissed", async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: "The folder is gone.", covers_dir: "" });
  await open();
  expect(screen.getByText(/The folder is gone\./).textContent).toContain(t.backupProblem);
  expect(cards()).toHaveLength(4);
  await press(t.dismiss);
  expect(screen.queryByText(/The folder is gone\./)).toBeNull();
});

test("an error stays until it is dismissed, and no notice covers it", async () => {
  await open();
  vi.useFakeTimers();
  fail("That work could not be found.");
  notify("Saved.");
  await act();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(screen.getByRole("alert").textContent).toContain("That work could not be found.");
  await press(t.dismiss);
  expect(screen.getByRole("alert").textContent).toBe("");
});

test("a notice goes away by itself, and a new one gets its whole time", async () => {
  await open();
  vi.useFakeTimers();
  const notice = () => document.querySelector(".toasts [role=status]")!.textContent!.trim();
  notify("First.");
  await act();
  expect(notice()).toBe("First.");
  await vi.advanceTimersByTimeAsync(5000);
  notify("Second.");
  await act();
  await vi.advanceTimersByTimeAsync(5000);
  expect(notice()).toBe("Second.");
  await vi.advanceTimersByTimeAsync(2000);
  expect(notice()).toBe("");
});

test("the theme follows the system live, unless the person chose one", async () => {
  await open();
  const theme = () => document.documentElement.dataset.theme;
  expect(theme()).toBe("dark");
  system.change(true);
  await act();
  expect(theme()).toBe("light");
  app.settings = { ...DEFAULTS, theme: "dark" };
  await act();
  expect(theme()).toBe("dark");
  app.settings = { ...DEFAULTS, theme: "light" };
  system.change(false);
  await act();
  expect(theme()).toBe("light");
});
