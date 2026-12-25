import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, onTestFinished, test, vi } from "vitest";
import App from "./App.svelte";
import * as api from "./lib/api";
import { app, back, dropWork, fail, forward, go, inOrder, notify, PAGE, refreshWorks, start } from "./lib/state.svelte";
import { t } from "./lib/strings";
import { modals } from "./lib/test-dialog";
import { DEFAULTS, LIBRARY } from "./lib/test-settings";
import { card, HEREDITARY, work, WORKS } from "./lib/test-works";
import type { Found, SearchReply, Work } from "./lib/types";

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
  modals();
  vi.stubGlobal("matchMedia", () => system);
  system.matches = false;
  app.ready = false;
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.catalogThumb).mockResolvedValue(null);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.collectionsOfWork).mockResolvedValue([]);
  vi.mocked(api.listCollections).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue(["Grief", "Horror"]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  vi.mocked(api.discover).mockResolvedValue({ source: null, catalog: false, found: [], more: false, titles: null, problem: null });
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.getWork).mockImplementation(async (id) => work(WORKS.find((w) => w.id === id) as Partial<Work>));
  vi.mocked(api.createWork).mockReset();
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
/** The window of the filters, once its button opened it. */
const filters = () => within(screen.getByRole("dialog", { name: t.filter.title }));
/** Checks these in the window of the filters, and applies them. */
const narrow = async (...names: string[]) => {
  button(new RegExp(`^${t.filter.title}`)).focus();
  await press(new RegExp(`^${t.filter.title}`));
  for (const name of names) await fireEvent.click(filters().getByLabelText(name));
  await fireEvent.click(filters().getByRole("button", { name: /^Show / }));
};
const cards = () => [...document.querySelectorAll("[data-work]")].map((e) => e.getAttribute("aria-label")?.split(",")[0]);
const field = () => screen.getByLabelText(t.search.label) as HTMLInputElement;
const main = () => screen.getByRole("main");
const heading = async (name: string) => vi.waitFor(() => expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(name));
const search = (value: string) => fireEvent.input(field(), { target: { value } });
const title = () => screen.queryByLabelText(t.form.title) as HTMLInputElement | null;
const SQL = "The list could not be read or saved. Details: x.";
/** What Tauri does when the person closes the window: the window closes unless `preventDefault` is called. */
const shut = (event = { preventDefault: vi.fn() }) => vi.mocked(api.onClose).mock.lastCall![0](event);
const reviews = () => vi.mocked(api.setReview).mock.calls.map(([, text]) => text);

test("nothing is drawn until everything was read", async () => {
  let answer!: (works: typeof WORKS) => void;
  vi.mocked(api.listWorks).mockReturnValue(new Promise((r) => (answer = r)));
  const { container } = render(App);
  await act();
  expect(container.textContent).toBe("");
  answer(WORKS);
  await vi.waitFor(() => expect(cards()).toHaveLength(4));
});

test("the open list of a select keeps its keys from the page around it, but not Back", async () => {
  render(App);
  const option = (await screen.findByRole("combobox", { name: t.search.type })).querySelector("option")!;
  const heard = vi.fn();
  document.body.addEventListener("keydown", heard, { once: true });
  onTestFinished(() => document.body.removeEventListener("keydown", heard));
  await fireEvent.keyDown(option, { key: "Escape" });
  expect(heard).not.toHaveBeenCalled();
  await fireEvent.keyDown(option, { key: "ArrowLeft", altKey: true });
  expect(heard).toHaveBeenCalled();
});

test("the menu shows every type with its count, and marks the one that is open", async () => {
  await open();
  const menu = within(screen.getByRole("navigation"));
  expect(menu.getAllByRole("button").map((b) => b.textContent?.replace(/\s+/g, " ").trim())).toEqual(["Everything", "Movies 1", "Series 0", "Anime 1", "Manga 0", "Books 2", "Settings"]);
  await press(/^Books/);
  expect(button(/^Books/).getAttribute("aria-current")).toBe("page");
  expect(button(/^Everything/).getAttribute("aria-current")).toBeNull();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Books");
  expect(cards()).toEqual(["The Shining", "Dune"]);
});

test("Settings is the last entry of the menu, marked while it is open, and opening it again is not another place", async () => {
  await open();
  await press(/^Books/);
  await press(t.settings.title);
  await heading(t.settings.title);
  expect(button(t.settings.title).getAttribute("aria-current")).toBe("page");
  expect(button(/^Books/).getAttribute("aria-current")).toBeNull();
  await press(t.settings.title);
  await press(t.settings.title);
  await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true });
  await heading("Books");
});

test("a score format chosen in Settings is the one the library shows", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  await open();
  await press(t.settings.title);
  await fireEvent.click(screen.getByRole("tab", { name: t.settings.tabs.scores }));
  await press(t.settings.formats.letters);
  await press(/^Everything/);
  await vi.waitFor(() => expect(button("Hereditary, Movie, 2018. A-, Awesome. In your list: Watched.")).toBeTruthy());
});

test("closing the window waits for the tier name that is being typed to be stored", async () => {
  let end!: () => void;
  vi.mocked(api.saveSettings).mockReset().mockImplementation((s) => new Promise((r) => (end = () => r(s))));
  await open();
  await press(t.settings.title);
  await fireEvent.click(screen.getByRole("tab", { name: t.settings.tabs.scores }));
  const name = within(screen.getByRole("group", { name: "Peak Fiction" })).getByLabelText(t.settings.name);
  name.focus();
  await fireEvent.input(name, { target: { value: "Peak" } });
  const event = { preventDefault: vi.fn() };
  const closed = vi.fn();
  void shut(event).then(closed);
  await vi.waitFor(() => expect(vi.mocked(api.saveSettings).mock.calls.map(([s]) => s.tiers[1].name)).toEqual(["Peak"]));
  await new Promise((r) => setTimeout(r, 50));
  expect(closed).not.toHaveBeenCalled();
  end();
  await vi.waitFor(() => expect(closed).toHaveBeenCalled());
  expect(event.preventDefault).not.toHaveBeenCalled();
});

test("a card says title, type, year, and the score with the name of its tier", async () => {
  await open();
  expect(button("Hereditary, Movie, 2018. 9.2, Awesome. In your list: Watched.")).toBeTruthy(); // with every status on screen, each cover has its ribbon
  expect(document.querySelectorAll(".poster .ribbon")).toHaveLength(4);
  expect(button(/^Dune, Book, 1965\. No score yet\. /)).toBeTruthy();
});

test("a work without a year does not leave a comma behind", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([card("Loose")]);
  await open();
  expect(button(/^Loose, Movie\. No score yet\. /).textContent).not.toContain("Movie,");
});

test("status and topics filter the list, and Clear filters brings it back", async () => {
  await open();
  // Nothing changes until it is applied, and the button says how many works there will be.
  await press(t.filter.title);
  await fireEvent.click(filters().getByLabelText("Horror"));
  expect(filters().getByRole("button", { name: t.filter.show(2) })).toBeTruthy();
  expect(cards()).toHaveLength(4);
  await fireEvent.click(filters().getByRole("button", { name: t.form.cancel }));
  expect(cards()).toHaveLength(4);
  await press(t.filter.title);
  expect((filters().getByLabelText("Horror") as HTMLInputElement).checked).toBe(false); // what was not applied is gone
  await fireEvent.click(filters().getByRole("button", { name: t.form.cancel }));
  await narrow("Horror");
  expect(cards()).toEqual(["Hereditary", "The Shining"]);
  // What is in use stays in sight, and one click takes it off.
  expect(document.activeElement).toBe(button(t.filter.on(1)));
  await press(t.filter.remove("Horror"));
  expect(cards()).toHaveLength(4);
  expect(document.activeElement).toBe(button(t.filter.title));
  await narrow("Horror");
  await press(/^Planned/);
  expect(screen.getByText(t.library.noMatch)).toBeTruthy();
  await press(t.library.clear);
  expect(cards()).toHaveLength(4);
  expect(document.activeElement).toBe(button(t.filter.title)); // the button that was pressed is gone
  expect(screen.queryByRole("button", { name: t.filter.remove("Horror") })).toBeNull();
});

test("the table is a real one, opened by the title", async () => {
  await open();
  await press(t.library.views.table);
  expect(screen.getAllByRole("columnheader").every((h) => h.getAttribute("scope") === "col")).toBe(true);
  const row = within(screen.getByRole("rowheader", { name: "Hereditary" }).closest("tr")!);
  expect(row.getByText(/Awesome/)).toBeTruthy();
  await fireEvent.click(row.getByRole("button"));
  await heading("Hereditary");
});

test("Back and Alt+Left return to the same filters, scroll and card", async () => {
  await open();
  await narrow("Horror");
  main().scrollTop = 120;
  await fireEvent.scroll(main());
  const opened = button(/^Hereditary/);
  opened.focus();
  await fireEvent.click(opened);
  await heading("Hereditary");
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

test("the side buttons of the mouse and Alt with the arrows go back and forward, and the other buttons do not", async () => {
  await open();
  await press(/^Movies/);
  main().scrollTop = 120;
  await fireEvent.scroll(main());
  await press(/^Books/);
  const title = () => screen.getByRole("heading", { level: 1 }).textContent;
  const release = (button: number) => fireEvent.mouseUp(main(), { button });
  for (const b of [0, 1, 2]) expect(await release(b)).toBe(true);
  expect(title()).toBe("Books");
  // Left alone, the program would also walk the history of the page.
  expect(await release(3)).toBe(false);
  expect(title()).toBe("Movies");
  expect(main().scrollTop).toBe(120);
  expect(await release(4)).toBe(false);
  expect(title()).toBe("Books");
  await release(3);
  expect(await fireEvent.keyDown(document.body, { key: "ArrowRight", altKey: true })).toBe(false);
  expect(title()).toBe("Books");
  // Some mice send these keys in place of their buttons.
  expect(await fireEvent.keyDown(document.body, { key: "BrowserBack" })).toBe(false);
  expect(title()).toBe("Movies");
  await fireEvent.keyDown(document.body, { key: "BrowserForward" });
  expect(title()).toBe("Books");
  expect(await fireEvent.keyDown(document.body, { key: "ArrowRight" })).toBe(true);
});

test("Back only takes a window over the page away, and a topic that is unchecked in it can be checked again", async () => {
  // More common topics than the window offers, so that Horror is there only because it is in use.
  const common = Array.from({ length: 14 }, (_, i) => `Topic ${i}`);
  vi.mocked(api.listWorks).mockResolvedValue([...WORKS, ...["One", "Two", "Three"].map((x) => card(x, { topics: common }))]);
  await open();
  app.filters = { ...app.filters, topics: ["Horror"] };
  await act();
  const page = app.route;
  await press(t.filter.on(1));
  await fireEvent.click(filters().getByLabelText("Horror"));
  expect(filters().getByLabelText<HTMLInputElement>("Horror").checked).toBe(false);
  const clear = filters().getByRole("button", { name: t.filter.clear });
  expect([clear.getAttribute("aria-disabled"), clear.hasAttribute("disabled")]).toEqual(["true", false]); // off, and with the focus still on it
  await fireEvent.keyDown(document.body, { key: "ArrowRight", altKey: true }); // Forward would lose what is checked
  expect(screen.getByRole("dialog")).toBeTruthy();
  await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true });
  expect(screen.queryByRole("dialog")).toBeNull();
  expect([app.route, app.filters.topics]).toEqual([page, ["Horror"]]);
});

test("a tab of Settings with the focus gets its scroll back with Alt and the arrows", async () => {
  await open();
  await press(t.settings.title);
  const tab = (name: string) => screen.getByRole("tab", { name });
  await fireEvent.click(tab(t.settings.tabs.menu));
  await fireEvent.click(tab(t.settings.tabs.appearance));
  tab(t.settings.tabs.appearance).focus();
  main().scrollTop = 300;
  await fireEvent.scroll(main());
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft", altKey: true });
  await act();
  expect(document.activeElement).toBe(tab(t.settings.tabs.menu));
  expect(main().scrollTop).toBe(0);
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowRight", altKey: true });
  await act();
  expect(document.activeElement).toBe(tab(t.settings.tabs.appearance));
  expect(main().scrollTop).toBe(300);
});

test("Back and Forward between two searches show each its own form", async () => {
  await open();
  const year = () => screen.getByLabelText<HTMLInputElement>(t.form.year);
  const form = () => [title()?.value, year().value];
  await search("zzz");
  await fireEvent.input(year(), { target: { value: "1111" } });
  await act(() => go({ screen: "search" })); // as when the place between them is gone
  await search("yyy");
  await fireEvent.input(year(), { target: { value: "2222" } });
  await act(back);
  expect(form()).toEqual(["zzz", "1111"]);
  await act(forward);
  expect(form()).toEqual(["yyy", "2222"]);
});

const many = (n: number) => Array.from({ length: n }, (_, i) => card(`Work ${i}`, { id: 1000 + i, topics: ["Horror"] }));
/** jsdom lays nothing out: the screen is 600 px high and the list 10000 px long. */
const scrollTo = (top: number) => {
  Object.defineProperties(main(), { clientHeight: { value: 600, configurable: true }, scrollHeight: { value: 10000, configurable: true } });
  main().scrollTop = top;
  return fireEvent.scroll(main());
};

test("a long list draws a page of works, and the next page while there is still a screen of it left", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  expect(cards()).toHaveLength(PAGE);
  await scrollTo(8000);
  expect(cards()).toHaveLength(PAGE);
  await scrollTo(8900);
  expect(cards()).toHaveLength(PAGE + 50);
  await scrollTo(9400);
  expect(app.limit).toBe(2 * PAGE); // everything is drawn: no more pages
});

test("Back returns to a work of a later page, at the same scroll and with the focus on it", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  await scrollTo(8900);
  const late = button(/^Work 230,/);
  late.focus();
  await fireEvent.click(late);
  await heading("Dune");
  expect(cards()).toHaveLength(0);
  await press(t.back);
  expect(main().scrollTop).toBe(8900);
  expect(document.activeElement).toBe(button(/^Work 230,/));
});

test("another filter, type, order or view draws its list from the first page again", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  const deeper = async () => {
    await scrollTo(8900);
    expect(cards()).toHaveLength(PAGE + 50);
  };
  await deeper();
  await narrow("Horror");
  expect(cards()).toHaveLength(PAGE);
  await deeper();
  await press(/^Movies/);
  expect(cards()).toHaveLength(PAGE);
  await deeper();
  await press(t.library.views.table);
  expect(cards()).toHaveLength(PAGE);
  await deeper();
  await narrow(t.library.sorts.title);
  expect(cards()).toHaveLength(PAGE);
});

test("Clear filters draws the list from its first page", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  await narrow("Horror");
  await scrollTo(8900);
  expect(cards()).toHaveLength(PAGE + 50);
  await press(/^Work 230,/);
  await heading("Dune");
  app.works = many(PAGE + 50).map((w) => ({ ...w, topics: [] })); // meanwhile the topic left every work
  await press(t.back);
  expect(screen.getByText(t.library.noMatch)).toBeTruthy();
  await scrollTo(0); // as a window does by itself, with nothing left to scroll
  await press(t.library.clear);
  expect(cards()).toHaveLength(PAGE);
});

test("the last work drawn brings the next page when it gets the focus already in view", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  // Nothing scrolls: the end of what is drawn is less than a screen below.
  Object.defineProperties(main(), { clientHeight: { value: 600, configurable: true }, scrollHeight: { value: 1000, configurable: true } });
  button(/^Work 199,/).focus();
  await act();
  expect(cards()).toHaveLength(PAGE + 50);
});

test("a search draws a page of what it finds, and another text starts again from the first page", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  await search("work");
  expect(cards()).toHaveLength(PAGE);
  await scrollTo(8900);
  expect(cards()).toHaveLength(PAGE + 50);
  await search("wor");
  expect(cards()).toHaveLength(PAGE);
});

test("after a Bookmark, See all still brings its next page", async () => {
  const zama = { source: "tmdb", code: "tmdb-zama", media_type: "movie", title: "Zama", year: 2017, creator: "", thumb: null, adult: false, anime_like: false } as const;
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", types: ["movie"], needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false }]);
  vi.mocked(api.searchSources).mockImplementation(async (_type, _text, skip = []) => ({ source: skip.length ? null : "tmdb", catalog: false, found: skip.length ? [] : [zama], in_list: [], more: false, asked: ["tmdb"] }));
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 900, existing: false, missed: [] });
  vi.mocked(api.listWorks).mockResolvedValue(many(PAGE + 50));
  await open();
  app.search.type = "movie";
  await search("work");
  field().focus();
  await fireEvent.keyDown(field(), { key: "Enter" });
  const bookmark = await screen.findByRole("button", { name: t.found.bookmark("Zama") });
  vi.mocked(api.listWorks).mockResolvedValue([card("Zama", { id: 900, status: "planned", year: 2017 }), ...many(PAGE + 50)]);
  await fireEvent.click(bookmark);
  await screen.findByRole("button", { name: t.found.changeOf("Zama") });
  await press(`${t.home.seeAll} ${t.home.works(PAGE + 50)}`);
  const grid = () => document.querySelectorAll(".posters [data-work]");
  expect(grid()).toHaveLength(PAGE); // and Zama's cover in its row has a `data-work` too
  await scrollTo(8900);
  expect(grid()).toHaveLength(PAGE + 50);
});

test("the search shows what is in the list, or says that nothing is", async () => {
  await open();
  await fireEvent.input(field(), { target: { value: "POKEMON" } });
  expect(cards()).toEqual(["Pokémon"]);
  expect(screen.getByRole("heading", { level: 2, name: /^In your list/ }).textContent).toBe("In your list 1");
  await fireEvent.input(field(), { target: { value: "Pokemon 2" } });
  expect(screen.getByText("Nothing in your list matches “Pokemon 2”.")).toBeTruthy();
  await press(/^Books/);
  expect(field().value).toBe("");
});

test("an empty list offers the first step, which is Discover", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([]);
  await open();
  expect(screen.getByText(t.library.empty)).toBeTruthy();
  expect(screen.queryByLabelText(t.library.sort)).toBeNull();
  expect(screen.queryByRole("button", { name: t.add.button })).toBeNull(); // one button for the same thing
  await press(t.add.byHand); // what no Source has is written by the person
  await heading(t.add.title);
  expect(document.activeElement).toBe(title());
  await act(back);
  await press(t.library.addFirst);
  await heading(t.pages.discover);
  expect(app.route).toEqual({ screen: "discover", type: "all" });
});

test("Add opens the form, with the focus in the title", async () => {
  await open();
  button(t.add.button).focus();
  await press(t.add.button);
  await heading(t.add.title);
  expect(field().value).toBe("");
  expect(title()!.value).toBe("");
  expect(document.activeElement).toBe(title());
});

test("the page of each type has its own Add, on that type, and the bar at the top has only the search", async () => {
  await open();
  expect(document.querySelector("header button")).toBeNull();
  for (const [name, type] of [[/^Books/, "book"], [/^Anime/, "anime"]] as const) {
    await press(name);
    await press(t.add.button);
    await heading(t.add.title);
    expect((document.querySelector("form select") as HTMLSelectElement).value).toBe(type);
    expect((screen.getByLabelText(t.search.type) as HTMLSelectElement).value).toBe("all");
  }
  await press(t.settings.title);
  expect(screen.queryByRole("button", { name: t.add.button })).toBeNull();
});

test("the first one of an empty type is looked for in Discover, on that type", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([]);
  await open();
  await press(/^Manga/);
  await press(t.library.addFirst);
  await heading(t.pages.discover);
  expect(app.route).toEqual({ screen: "discover", type: "manga" });
});

test("with no result the form is already open, follows the search, and never takes the focus from it", async () => {
  await open();
  field().focus();
  await search("zzz");
  expect(title()!.value).toBe("zzz");
  expect(document.activeElement).toBe(field());
  await fireEvent.change(screen.getByLabelText(t.search.type), { target: { value: "manga" } });
  await search("zzzz");
  expect(title()!.value).toBe("zzzz");
  expect((document.querySelector("form select") as HTMLSelectElement).value).toBe("manga");
  expect(document.activeElement).toBe(field());
});

test("after the results there is always Add by hand, with what was typed as the title", async () => {
  await open();
  await search("hereditary");
  expect(cards()).toEqual(["Hereditary"]);
  expect(title()).toBeNull();
  button(t.add.byHand).focus();
  await press(t.add.byHand);
  expect(title()!.value).toBe("hereditary");
  expect(document.activeElement).toBe(title());
  expect(screen.getByText(t.form.have)).toBeTruthy();
});

test("once the person is in the form, searching again does not take it away", async () => {
  await open();
  await search("zzz");
  const year = screen.getByLabelText(t.form.year) as HTMLInputElement;
  year.focus();
  await fireEvent.input(year, { target: { value: "2018" } });
  await search("hereditary");
  expect(cards()).toEqual(["Hereditary"]);
  expect((screen.getByLabelText(t.form.year) as HTMLInputElement).value).toBe("2018");
  await search("");
  expect((screen.getByLabelText(t.form.year) as HTMLInputElement).value).toBe("2018");
});

test("a work added from the search opens its page, and Back goes to the library as it was", async () => {
  const made = work({ id: 900, title: "Zama", media_type: "movie" });
  vi.mocked(api.createWork).mockResolvedValue(made);
  vi.mocked(api.getWork).mockResolvedValue(made);
  await open();
  await narrow("Horror");
  await search("Zama");
  vi.mocked(api.listWorks).mockResolvedValue([card("Zama", { id: 900, topics: ["Horror"] }), ...WORKS]);
  await press(t.form.save);
  await heading("Zama");
  expect(vi.mocked(api.createWork).mock.calls.map(([w]) => w.title)).toEqual(["Zama"]);
  expect(field().value).toBe("");
  await press(t.back);
  await vi.waitFor(() => expect(cards()).toEqual(["Zama", "Hereditary", "The Shining"]));
  expect(button(t.filter.remove("Horror"))).toBeTruthy();
});

test("a work that is stored after the person left the form does not pull them back", async () => {
  let end!: (w: Work) => void;
  vi.mocked(api.createWork).mockReturnValue(new Promise((r) => (end = r)));
  await open();
  await search("Zama");
  await press(t.form.save);
  await press(/^Books/);
  end(work({ id: 900, title: "Zama" }));
  await vi.waitFor(() => expect(document.querySelector(".toasts")!.textContent).toContain(t.add.added("Zama")));
  await heading("Books");
});

test("a work refused after the person left the form is not lost in silence", async () => {
  let refuse!: (e: unknown) => void;
  vi.mocked(api.createWork).mockReturnValue(new Promise((_, r) => (refuse = r)));
  await open();
  await search("Zama");
  await press(t.form.save);
  await press(/^Books/);
  refuse(SQL);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: SQL }));
  await heading("Books");
});

test("Open on the work already in the list, then Back, finds the form as the person left it", async () => {
  await open();
  await search("hereditary");
  await press(t.add.byHand);
  const fill = (text: string, value: string) => fireEvent.input(screen.getByLabelText(text), { target: { value } });
  await fill(t.form.year, "2017");
  await fill(t.form.creator, "Ari Aster");
  await fill(t.form.synopsis, "A family.");
  await fireEvent.change(document.querySelector("form select:not(:first-of-type)")!, { target: { value: "dropped" } });
  await press(t.form.open);
  await heading("Hereditary");
  await press(t.back);
  await vi.waitFor(() => expect(title()?.value).toBe("hereditary"));
  const value = (text: string) => (screen.getByLabelText(text) as HTMLInputElement).value;
  expect([value(t.form.year), value(t.form.creator), value(t.form.synopsis)]).toEqual(["2017", "Ari Aster", "A family."]);
  expect(document.querySelector<HTMLSelectElement>("form select:not(:first-of-type)")!.value).toBe("dropped");
});

// What the search found, kept while the person is on the page of a work.

const OBSESSION = card("Obsession", { media_type: "movie", status: "planned" });
const hit = (title: string): Found => ({ source: "imdb", code: title, media_type: "movie", title, year: 2025, creator: "", thumb: null, adult: false, anime_like: false });
const imdb = (found: Found[], ...in_list: number[]): SearchReply => ({ source: "imdb", catalog: true, found, in_list, more: false, asked: ["catalog:imdb"] });
const NONE: SearchReply = { source: null, catalog: false, found: [], in_list: [], more: false, asked: [] };
const found = (title: string) => screen.findByRole("button", { name: new RegExp(`^${title}, Movie, 2025. Opens its page, without`) });
/** Opens the page of a result, and there adds it as Planned. */
const take = async (title: string) => (await click(await found(title)), press(/^Planned$/));
const badge = (id: number) => document.querySelector<HTMLElement>(`.found [data-work="${id}"] .state`)?.title;
/** A click as a mouse does it: the focus goes to what was clicked. */
const click = (e: HTMLElement) => (e.focus(), fireEvent.click(e));
const asks = () => vi.mocked(api.searchSources).mock.calls.length;
/** The list holds these works, and "Obsessão" is searched in movies: the first Source gives `first`, and no other is ready. */
async function obsessao(first: () => SearchReply | Promise<SearchReply>, works = [OBSESSION]) {
  vi.mocked(api.listWorks).mockResolvedValue(works);
  vi.mocked(api.getWork).mockImplementation(async (id) => work(app.works.find((w) => w.id === id) as Partial<Work>));
  vi.mocked(api.searchSources).mockReset().mockImplementation(async (_type, _text, skip = []) => (skip.length ? NONE : first()));
  vi.mocked(api.previewFromSource).mockReset().mockImplementation(async (_type, _source, title) => ({ work: work({ id: 0, title, year: 2025 }), listed: null, cover: null, missed: [] }));
  await open();
  app.search.type = "movie";
  await search("Obsessão");
  await fireEvent.keyDown(field(), { key: "Enter" });
}
/** An add from a result gives this id, and the list then has the work too. */
function adds(title: string, id: number, ...others: typeof WORKS) {
  vi.mocked(api.addFromSource).mockReset().mockImplementation(async () => {
    vi.mocked(api.listWorks).mockResolvedValue([card(title, { id, media_type: "movie", year: 2025, status: "planned" }), ...others]);
    return { id, existing: false, missed: [] };
  });
}

test("Back from a work finds the search as it was, and asks no Source again", async () => {
  await obsessao(() => imdb([hit("Obsessed")], OBSESSION.id));
  await found("Obsessed");
  await vi.waitFor(() => expect(asks()).toBe(2)); // and the next ready Source
  await click(button(/^Obsession, Movie/));
  await heading("Obsession");
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  expect(cards()).toEqual(["Obsession"]);
  expect(document.activeElement?.getAttribute("data-work")).toBe(String(OBSESSION.id));
  expect(await found("Obsessed")).toBeTruthy();
  expect(title()).toBeNull(); // the form to add by hand is closed: the work is in the list
  expect(asks()).toBe(2);
});

test("a result that was only looked at is the same result on Back, with the focus, and nothing was added", async () => {
  await obsessao(() => imdb([hit("Obsessed"), hit("Obsession 2")]), []);
  vi.mocked(api.addFromSource).mockReset();
  const lists = vi.mocked(api.listWorks).mock.calls.length;
  await click(await found("Obsession 2"));
  await heading("Obsession 2");
  expect(api.previewFromSource).toHaveBeenCalledExactlyOnceWith("movie", "imdb", "Obsession 2");
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  expect(document.activeElement).toBe(await found("Obsession 2"));
  expect(await found("Obsessed")).toBeTruthy();
  expect(asks()).toBe(2); // what was found was kept
  expect(api.addFromSource).not.toHaveBeenCalled();
  expect(vi.mocked(api.listWorks).mock.calls.length).toBe(lists);
});

test("a result added on its page is a work of the list on Back, with the focus, and one more Back leaves the search", async () => {
  await obsessao(() => imdb([hit("Obsessed"), hit("Obsession 2")]), []);
  adds("Obsessed", 900);
  await take("Obsessed");
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 900 }));
  await heading("Obsessed");
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  expect(badge(900)).toBe("Planned");
  expect(cards()).toEqual(["Obsessed"]); // in its row, and not in your list as well
  // It counts as in the list all the same: nothing on the screen says that it is not there, nor offers to add it by hand.
  expect(document.getElementById("in-list")?.textContent).toBe("In your list 1");
  expect(screen.getByText(t.search.below)).toBeTruthy();
  expect(app.said).toBe("1 in your list.");
  expect(screen.queryByText(t.search.none("Obsessão"))).toBeNull();
  expect(title()).toBeNull();
  expect(document.activeElement?.getAttribute("data-work")).toBe("900");
  expect(await found("Obsession 2")).toBeTruthy();
  await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true });
  await heading("Everything");
});

test("a Source still asked when the person left is asked again on Back, and its old answer is dropped", async () => {
  const come: ((r: SearchReply) => void)[] = [];
  await obsessao(() => new Promise((r) => come.push(r)), [OBSESSION, card("Obsessão Fatal", { media_type: "movie" })]);
  await vi.waitFor(() => expect(come).toHaveLength(1));
  await click(button(/^Obsessão Fatal, Movie/));
  await heading("Obsessão Fatal");
  await press(t.back);
  await vi.waitFor(() => expect(come).toHaveLength(2));
  come[0](imdb([hit("Old")]));
  await act();
  expect(asks()).toBe(2); // the old answer asks no next Source either
  come[1](imdb([hit("New")], OBSESSION.id));
  expect(await found("New")).toBeTruthy();
  expect(screen.queryByText("Old")).toBeNull();
  expect(cards()).toEqual(["Obsessão Fatal", "Obsession"]);
});

test("a Bookmark that ends after the person left shows on its cover on Back", async () => {
  await obsessao(() => imdb([hit("Obsessed")], OBSESSION.id));
  let end!: () => void;
  vi.mocked(api.addFromSource).mockReset().mockReturnValue(new Promise((r) => (end = () => r({ id: 900, existing: false, missed: [] }))));
  await fireEvent.click(await screen.findByRole("button", { name: t.found.bookmark("Obsessed") }));
  await click(button(/^Obsession, Movie/));
  await heading("Obsession");
  vi.mocked(api.listWorks).mockResolvedValue([card("Obsessed", { id: 900, media_type: "movie", year: 2025, status: "planned" }), OBSESSION]);
  end();
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.bookmarked("Obsessed")));
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  await vi.waitFor(() => expect(badge(900)).toBe("Planned"));
});

test("opening Settings forgets the answers, as the Sources may change there", async () => {
  await obsessao(() => imdb([hit("Obsessed")], OBSESSION.id));
  await found("Obsessed");
  await click(button(/^Obsession, Movie/));
  await heading("Obsession");
  await press(t.settings.title);
  await heading(t.settings.title);
  await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true });
  await heading("Obsession");
  await press(t.back);
  await vi.waitFor(() => expect(field().value).toBe("Obsessão"));
  expect(button(t.found.button)).toBeTruthy();
  expect(cards()).toEqual([]);
  expect(asks()).toBe(2);
});

test("a work deleted from its page is a result again, and the next work with its id does not take its cover", async () => {
  await obsessao(() => imdb([hit("Obsessed"), hit("Obsession 2")], OBSESSION.id));
  // SQLite gives the id of the last work, once deleted, to the next one: here to both that this test deletes.
  for (const open of [() => click(button(/^Obsession, Movie/)), async () => (adds("Obsessed", OBSESSION.id), take("Obsessed"))]) {
    await found("Obsession 2");
    await open();
    await vi.waitFor(() => expect(app.route.screen).toBe("work"));
    vi.mocked(api.listWorks).mockResolvedValue([]);
    await refreshWorks();
    dropWork(OBSESSION.id);
    await heading(t.found.results("Obsessão"));
  }
  expect(await found("Obsessed")).toBeTruthy();
  adds("Obsession 2", OBSESSION.id);
  await press(t.found.bookmark("Obsession 2"));
  await vi.waitFor(() => expect(badge(OBSESSION.id)).toBe("Planned"));
  expect(cards()).toEqual(["Obsession 2"]);
  expect(await found("Obsessed")).toBeTruthy();
});

test("a listed work deleted from its page leaves the row, which still says what it found, and its id to the next work", async () => {
  await obsessao(() => imdb([], OBSESSION.id));
  const only = t.found.onlyListed("IMDb", true);
  expect(await screen.findByText(only)).toBeTruthy();
  await click(button(/^Obsession, Movie/));
  await heading("Obsession");
  // The next work gets its id: it is another one, that this search did not find.
  vi.mocked(api.listWorks).mockResolvedValue([card("Dune", { id: OBSESSION.id, media_type: "movie" })]);
  await refreshWorks();
  dropWork(OBSESSION.id);
  await heading(t.found.results("Obsessão"));
  expect(cards()).toEqual([]);
  expect(screen.getByText(only)).toBeTruthy();
});

test("an add from the page of a result that ends after Back leaves the focus on its cover, which is now the work's", async () => {
  for (const existing of [false, true]) {
    await obsessao(() => imdb([hit("Obsessed"), hit("Obsession 2")]), []);
    let end!: () => void;
    vi.mocked(api.addFromSource).mockReset().mockReturnValue(new Promise((r) => (end = () => r({ id: 900, existing, missed: [] }))));
    await take("Obsessed");
    await press(t.back);
    await heading(t.found.results("Obsessão"));
    expect(document.activeElement).toBe(await found("Obsessed"));
    vi.mocked(api.listWorks).mockResolvedValue([card("Obsessed", { id: 900, media_type: "movie", year: 2025, status: "planned" })]);
    end();
    await vi.waitFor(() => expect(document.activeElement?.getAttribute("data-work")).toBe("900"));
    cleanup();
    app.ready = false;
  }
});

test("a result that was already in the list under another code opens it, and on Back is in your list", async () => {
  await obsessao(() => imdb([hit("Obsessed"), hit("Obsession")]));
  vi.mocked(api.previewFromSource).mockReset().mockResolvedValue({ work: null, listed: OBSESSION.id, cover: null, missed: [] });
  await click(await found("Obsession"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: OBSESSION.id }));
  expect(app.toast?.text).toBe(t.found.already("Obsession"));
  await heading("Obsession");
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  expect(cards()).toEqual(["Obsession"]);
  expect(badge(OBSESSION.id)).toBeUndefined(); // not in the row of the Source, which keeps the others
  expect(document.activeElement?.getAttribute("data-work")).toBe(String(OBSESSION.id));
  expect(await found("Obsessed")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Obsession, Movie, 2025. Opens its page/ })).toBeNull();
});

test("a Source still asked for a text that changed is not asked again on Back, nor when the text is typed back", async () => {
  await obsessao(() => new Promise(() => {}), [card("Obsessão Fatal", { media_type: "movie" })]);
  await vi.waitFor(() => expect(asks()).toBe(1));
  await search("Obsessão f"); // no Enter
  await click(button(/^Obsessão Fatal, Movie/));
  await heading("Obsessão Fatal");
  await press(t.back);
  await vi.waitFor(() => expect(field().value).toBe("Obsessão f"));
  await search("Obsessão");
  expect(button(t.found.button)).toBeTruthy(); // and no row that searches for ever
  expect(asks()).toBe(1);
});

test("a restored backup starts with no work added from a result", async () => {
  app.added = { "imdb/Obsessed": OBSESSION.id };
  await obsessao(() => imdb([hit("Obsessed")]));
  expect(await found("Obsessed")).toBeTruthy();
  expect(app.added).toEqual({});
});

test("See all is still open on Back", async () => {
  await obsessao(() => imdb([]), Array.from({ length: 22 }, (_, i) => card(`Obsessão ${i + 1}`, { media_type: "movie" })));
  await fireEvent.click(await screen.findByRole("button", { name: "See all 22 works" }));
  await click(button(/^Obsessão 22, Movie/));
  await heading("Obsessão 22");
  await press(t.back);
  await heading(t.found.results("Obsessão"));
  expect(cards()).toHaveLength(22);
  expect(document.activeElement?.getAttribute("aria-label")).toMatch(/^Obsessão 22,/);
});

test("how many were found is read out loud, in a region that was there before the search", async () => {
  await open();
  const region = document.querySelector(".sr[role=status]")!;
  expect(region.textContent).toBe("");
  await search("horror");
  expect(region.isConnected).toBe(true);
  expect(region.textContent).toBe(t.search.count(2));
  await search("zzz");
  expect(region.textContent).toBe(t.search.count(0));
  await search("");
  expect(region.textContent).toBe("");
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
  vi.mocked(api.boot).mockResolvedValue({ problem: "The list file is damaged. The file is C:\\data\\mylarplist.db.", backup_problem: null, covers_dir: "", version: "0.1.0" });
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

test("a missed backup copy is told at the top until it is dismissed, even after a restore", async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: "The folder is gone.", covers_dir: "", version: "0.1.0" });
  await open();
  expect(screen.getByText(/The folder is gone\./).textContent).toContain(t.backupProblem);
  expect(cards()).toHaveLength(4);
  await act(start); // what a restore does
  expect(screen.getByText(/The folder is gone\./)).toBeTruthy();
  screen.getByRole("button", { name: t.dismiss }).focus();
  await press(t.dismiss);
  expect(screen.queryByText(/The folder is gone\./)).toBeNull();
  expect(document.activeElement).toBe(main()); // the button that was pressed went away with the warning
  await act(start);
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

const BOOKMARKED = "Bookmarked: Dune is in Planned.";
const toastRegion = () => document.querySelector(".toasts [role=status]")!;

test("an_undo_notice_stays_eight_seconds_and_its_button_runs_it", async () => {
  await open();
  vi.useFakeTimers();
  const undo = vi.fn();
  notify(BOOKMARKED, undo);
  await act();
  // Only a screen reader hears where the button is.
  expect(toastRegion().querySelector("p")!.textContent).toBe(`${BOOKMARKED} ${t.undoAt}`);
  expect(toastRegion().querySelector(".sr")!.textContent!.trim()).toBe(t.undoAt);
  await vi.advanceTimersByTimeAsync(7000); // a notice with nothing to undo would be gone
  expect(toastRegion().textContent).toContain(BOOKMARKED);
  await vi.advanceTimersByTimeAsync(1000);
  expect(toastRegion().textContent).toBe("");
  expect(undo).not.toHaveBeenCalled();
  notify(BOOKMARKED, undo);
  await act();
  await press(t.undo);
  expect(undo).toHaveBeenCalledTimes(1);
  expect(toastRegion().textContent).toBe("");
});

test("undo moves the focus once, from its button straight to the Bookmark of the cover", async () => {
  const zama = { source: "tmdb", code: "tmdb-zama", media_type: "movie", title: "Zama", year: 2017, creator: "", thumb: null, adult: false, anime_like: false } as const;
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", types: ["movie"], needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false }]);
  vi.mocked(api.searchSources).mockImplementation(async (_type, _text, skip = []) => ({ source: skip.length ? null : "tmdb", catalog: false, found: skip.length ? [] : [zama], in_list: [], more: false, asked: ["tmdb"] }));
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 900, existing: false, missed: [] });
  vi.mocked(api.deleteWork).mockResolvedValue();
  await open();
  app.search.type = "movie";
  await search("zama");
  field().focus();
  await fireEvent.keyDown(field(), { key: "Enter" });
  const bookmark = () => screen.getByRole("button", { name: t.found.bookmark("Zama") });
  await vi.waitFor(() => bookmark());
  vi.mocked(api.listWorks).mockResolvedValue([card("Zama", { id: 900, status: "planned", year: 2017 }), ...WORKS]);
  bookmark().focus();
  await fireEvent.click(bookmark());
  await vi.waitFor(() => expect(app.toast?.undo).toBeTruthy());
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  button(t.undo).focus();
  const went: (string | null)[] = [];
  const log = (e: FocusEvent) => went.push((e.target as HTMLElement).getAttribute("aria-label"));
  document.addEventListener("focusin", log);
  onTestFinished(() => document.removeEventListener("focusin", log));
  await press(t.undo);
  await vi.waitFor(() => expect(document.activeElement).toBe(bookmark()));
  expect(api.deleteWork).toHaveBeenCalledWith(900);
  expect(went).toEqual([t.found.bookmark("Zama")]);
});

test("an undo that moves the focus nowhere leaves it in the search field, not on the page", async () => {
  await open();
  app.route = { screen: "search" };
  await act();
  notify(BOOKMARKED, async () => {});
  await act();
  button(t.undo).focus();
  await press(t.undo);
  await vi.waitFor(() => expect(document.activeElement).toBe(field()));
});

test("an_undo_notice_waits_while_it_has_the_focus_or_the_pointer", async () => {
  await open();
  vi.useFakeTimers();
  notify(BOOKMARKED, vi.fn());
  await act();
  // The pointer on the notice is on its region too: pointerenter is sent to each box it enters.
  await fireEvent.pointerEnter(toastRegion());
  await vi.advanceTimersByTimeAsync(20_000);
  expect(toastRegion().textContent).toContain(BOOKMARKED);
  await fireEvent.pointerLeave(toastRegion());
  await vi.advanceTimersByTimeAsync(7000); // its whole time again, from when the pointer left
  expect(toastRegion().textContent).toContain(BOOKMARKED);
  await vi.advanceTimersByTimeAsync(1000);
  expect(toastRegion().textContent).toBe("");
  notify(BOOKMARKED, vi.fn());
  await act();
  button(t.undo).focus();
  await vi.advanceTimersByTimeAsync(20_000);
  expect(toastRegion().textContent).toContain(BOOKMARKED);
  button(t.undo).blur();
  await vi.advanceTimersByTimeAsync(7000);
  expect(toastRegion().textContent).toContain(BOOKMARKED);
  await vi.advanceTimersByTimeAsync(1000);
  expect(toastRegion().textContent).toBe("");
});

test("a notice that replaces the one with the focus waits too, and the focus never falls to the page", async () => {
  await open();
  vi.useFakeTimers();
  notify(BOOKMARKED, vi.fn());
  await act();
  button(t.undo).focus();
  notify("Bookmarked: Dune Messiah is in Planned.", vi.fn());
  await act();
  expect(document.activeElement).toBe(button(t.undo));
  await vi.advanceTimersByTimeAsync(20_000);
  expect(toastRegion().textContent).toContain("Dune Messiah");
  // Another window takes the focus, with nowhere to go here: the notice still waits.
  const away = vi.spyOn(document, "hasFocus").mockReturnValue(false);
  await fireEvent.focusOut(button(t.undo), { relatedTarget: null });
  await vi.advanceTimersByTimeAsync(20_000);
  expect(toastRegion().textContent).toContain("Dune Messiah");
  away.mockRestore();
  // A notice with nothing to undo takes the button away: the focus goes to the page, not to nowhere.
  notify("Saved.");
  await act();
  expect(document.activeElement).toBe(main());
  await vi.advanceTimersByTimeAsync(6000);
  expect(toastRegion().textContent).toBe("");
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

test("the colors of the theme are on the root, and a preview replaces them until it is dropped", async () => {
  await open();
  const bg = () => document.documentElement.style.getPropertyValue("--bg");
  expect(bg()).toBe("#161512");
  app.settings = { ...DEFAULTS, theme: "dracula" };
  await act();
  expect(bg()).toBe("#21222c");
  app.preview = { name: "Day", base: "light", colors: { background: "#ffffff", panel: "#f0f0f0", text: "#101010", accent: "#3040c0" } };
  await act();
  expect([bg(), document.documentElement.dataset.theme]).toEqual(["#ffffff", "light"]);
  app.preview = null;
  await act();
  expect([bg(), document.documentElement.dataset.theme]).toEqual(["#21222c", "dark"]);
});

test("Back from the notes of a work finds its page where it was left, on the button that opened them", async () => {
  vi.mocked(api.getWork).mockResolvedValue(work({ id: WORKS[0].id, title: WORKS[0].title }));
  vi.mocked(api.listNotes).mockResolvedValue([]);
  await open();
  await press(new RegExp(`^${WORKS[0].title}`));
  await heading(WORKS[0].title);
  main().scrollTop = 700;
  await fireEvent.scroll(main());
  await press(t.notes.first);
  expect(app.route).toMatchObject({ screen: "notes", id: WORKS[0].id });
  expect(main().scrollTop).toBe(0);
  expect(button(/^Movies/)).toBeTruthy(); // the way to anywhere else stays
  await press(t.notes.back(WORKS[0].title));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.notes.first)));
  expect(main().scrollTop).toBe(700);
});

test("a work that does not exist sends the person back with the sentence", async () => {
  vi.mocked(api.getWork).mockRejectedValue("That work could not be found. It may have been deleted.");
  await open();
  await narrow("Horror");
  await press(/^Hereditary/);
  await vi.waitFor(() => expect(screen.getByRole("alert").textContent).toContain("That work could not be found."));
  expect(cards()).toEqual(["Hereditary", "The Shining"]);
});

test("the library is right when the person goes back to it", async () => {
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  vi.mocked(api.setScore).mockImplementation(async (_, score) => work({ ...(HEREDITARY as Partial<Work>), score }));
  vi.mocked(api.listWorks).mockResolvedValue([{ ...HEREDITARY, score: 50 }, ...WORKS.filter((w) => w !== HEREDITARY)]);
  await fireEvent.change(screen.getByLabelText(t.score.label), { target: { value: "5" } });
  await press(t.back);
  await vi.waitFor(() => expect(cards()[0]).toBe("Hereditary"));
  expect(button(/^Hereditary, Movie, 2018\. 5\.0, Bad\. /)).toBeTruthy();
});

test("the page of another work is another page", async () => {
  vi.mocked(api.setReview).mockImplementation(async (id, review) => work({ id, review }));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.input(screen.getByLabelText(t.work.review), { target: { value: "About Hereditary" } });
  app.route = { screen: "work", id: WORKS[3].id };
  await heading("Dune");
  expect((screen.getByLabelText(t.work.review) as HTMLTextAreaElement).value).toBe("");
  await vi.waitFor(() => expect(vi.mocked(api.setReview).mock.calls).toEqual([[HEREDITARY.id, "About Hereditary"]]));
});

test("closing the window waits for the review to be saved", async () => {
  let end!: (w: Work) => void;
  vi.mocked(api.setReview).mockReset().mockReturnValue(new Promise((r) => (end = r)));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.input(screen.getByLabelText(t.work.review), { target: { value: "Last words" } });
  const closed = vi.fn();
  void shut().then(closed);
  await vi.waitFor(() => expect(vi.mocked(api.setReview).mock.calls).toEqual([[HEREDITARY.id, "Last words"]]));
  await new Promise((r) => setTimeout(r, 50));
  expect(closed).not.toHaveBeenCalled();
  end(work({ id: HEREDITARY.id }));
  await vi.waitFor(() => expect(closed).toHaveBeenCalled());
});

test("what the check at open wrote is read once it ends", async () => {
  const listened = vi.mocked(api.onChecked).mock.calls.length;
  await open();
  expect(vi.mocked(api.onChecked).mock.calls.length).toBe(listened + 1);
  vi.mocked(api.listWorks).mockResolvedValue([...WORKS, card("Akira", { media_type: "book" })]);
  await act(() => vi.mocked(api.onChecked).mock.lastCall![0]());
  await vi.waitFor(() => expect(cards()).toContain("Akira"));
});

test("closing the window also saves the field that is being used", async () => {
  vi.mocked(api.setScore).mockReset().mockImplementation(async (id, score) => work({ id, score }));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  const score = screen.getByLabelText(t.score.typeLabel);
  score.focus();
  await fireEvent.input(score, { target: { value: "4.5" } });
  await shut();
  expect(vi.mocked(api.setScore).mock.calls).toEqual([[HEREDITARY.id, 45]]);
});

test("the window closes after 2 seconds even when a change never ends", async () => {
  let end!: (w: Work) => void;
  vi.mocked(api.setStatus).mockReset().mockReturnValue(new Promise((r) => (end = r)));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.change(screen.getByLabelText(t.work.status), { target: { value: "dropped" } });
  vi.useFakeTimers();
  const event = { preventDefault: vi.fn() };
  const closed = vi.fn();
  void shut(event).then(closed);
  await vi.advanceTimersByTimeAsync(1900);
  expect(closed).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(100);
  expect(closed).toHaveBeenCalled();
  expect(event.preventDefault).not.toHaveBeenCalled();
  end(work({ id: HEREDITARY.id, status: "dropped" }));
});

test("a review still waiting after 2 seconds keeps the window open once, with a sentence", async () => {
  let free!: () => void;
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  void inOrder(() => new Promise<void>((r) => (free = r))); // a copy being made holds the line, as Back up now does
  onTestFinished(() => free());
  await fireEvent.input(screen.getByLabelText(t.work.review), { target: { value: "Last words" } });
  vi.useFakeTimers();
  const first = { preventDefault: vi.fn() };
  const one = shut(first);
  await vi.advanceTimersByTimeAsync(2000);
  await one;
  expect(first.preventDefault).toHaveBeenCalled();
  expect(app.toast).toEqual({ kind: "error", text: t.notSavedYet });
  const second = { preventDefault: vi.fn() };
  const two = shut(second);
  await vi.advanceTimersByTimeAsync(2000);
  await two;
  expect(second.preventDefault).not.toHaveBeenCalled();
});

test("closing the window waits for the answer to a change, not only for sending it", async () => {
  let end!: (w: Work) => void;
  vi.mocked(api.setStatus).mockReset().mockReturnValue(new Promise((r) => (end = r)));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.change(screen.getByLabelText(t.work.status), { target: { value: "dropped" } });
  const closed = vi.fn();
  void shut().then(closed);
  await new Promise((r) => setTimeout(r, 50));
  expect(closed).not.toHaveBeenCalled();
  end(work({ id: HEREDITARY.id, status: "dropped" }));
  await vi.waitFor(() => expect(closed).toHaveBeenCalled());
});

test("a review still on its way when the person left the page is saved before the window closes", async () => {
  let one!: (w: Work) => void;
  let two!: (w: Work) => void;
  vi.mocked(api.setReview)
    .mockReset()
    .mockImplementation(async (id, review) => work({ id, review }))
    .mockReturnValueOnce(new Promise((r) => (one = r)))
    .mockReturnValueOnce(new Promise((r) => (two = r)));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  const review = screen.getByLabelText(t.work.review);
  await fireEvent.input(review, { target: { value: "one" } });
  await fireEvent.blur(review);
  await fireEvent.input(review, { target: { value: "one two" } });
  await press(/^Books/);
  const closed = vi.fn();
  void shut().then(closed);
  one(work({ id: HEREDITARY.id }));
  await new Promise((r) => setTimeout(r, 50));
  expect(reviews()).toContain("one two");
  expect(closed).not.toHaveBeenCalled();
  two(work({ id: HEREDITARY.id }));
  await vi.waitFor(() => expect(closed).toHaveBeenCalled());
});

test("a review that could not be saved even on leaving the page is tried again when the window closes", async () => {
  vi.mocked(api.setReview).mockReset().mockImplementation(async (id, review) => work({ id, review })).mockRejectedValueOnce(SQL).mockRejectedValueOnce(SQL);
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  const review = screen.getByLabelText(t.work.review);
  await fireEvent.input(review, { target: { value: "Precious" } });
  await fireEvent.blur(review);
  await press(/^Books/);
  await vi.waitFor(() => expect(reviews()).toEqual(["Precious", "Precious"]));
  const event = { preventDefault: vi.fn() };
  await shut(event);
  expect(reviews()).toEqual(["Precious", "Precious", "Precious"]);
  expect(event.preventDefault).not.toHaveBeenCalled();
});

test("a save refused while the window closes keeps it open once, with the sentence", async () => {
  vi.mocked(api.setReview).mockReset().mockRejectedValue(SQL);
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.input(screen.getByLabelText(t.work.review), { target: { value: "Last words" } });
  const first = { preventDefault: vi.fn() };
  await shut(first);
  expect(first.preventDefault).toHaveBeenCalled();
  expect(app.toast).toEqual({ kind: "error", text: SQL });
  const second = { preventDefault: vi.fn() };
  await shut(second);
  expect(second.preventDefault).not.toHaveBeenCalled();
});

test("two clicks on X while a refused review is on its way keep the window open", async () => {
  vi.mocked(api.setReview).mockReset().mockImplementation(() => new Promise((_, no) => setTimeout(() => no(SQL), 50)));
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  await fireEvent.input(screen.getByLabelText(t.work.review), { target: { value: "Last words" } });
  const first = { preventDefault: vi.fn() };
  const second = { preventDefault: vi.fn() };
  const one = shut(first);
  await new Promise((r) => setTimeout(r, 20));
  await Promise.all([one, shut(second)]);
  expect(first.preventDefault).toHaveBeenCalled();
  expect(second.preventDefault).toHaveBeenCalled();
});

test("after a close that saved everything, a refusal warns again", async () => {
  vi.mocked(api.setReview).mockReset().mockRejectedValueOnce(SQL).mockImplementationOnce(async (id, review) => work({ id, review })).mockRejectedValueOnce(SQL);
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  const review = screen.getByLabelText(t.work.review);
  await fireEvent.input(review, { target: { value: "One" } });
  const first = { preventDefault: vi.fn() };
  await shut(first);
  expect(first.preventDefault).toHaveBeenCalled();
  await shut(); // the review is stored this time: nothing refused
  await fireEvent.input(review, { target: { value: "Two" } });
  const third = { preventDefault: vi.fn() };
  await shut(third);
  expect(third.preventDefault).toHaveBeenCalled();
});

test("the app opens on the Home, with the rows of the list", async () => {
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  await open();
  expect(button(t.pages.home).getAttribute("aria-current")).toBe("page");
  await heading(t.pages.home);
  expect(screen.getByRole("heading", { level: 2, name: new RegExp("^" + t.home.rows.planned) })).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2, name: t.home.rows.continue })).toBeTruthy();
  expect(screen.getByText(t.home.nothingInProgress)).toBeTruthy();
  expect(screen.queryByRole("heading", { name: new RegExp("^" + t.home.rows.highest) })).toBeNull();
});

test("on the Home, the title of a row opens the library on that status", async () => {
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  await open();
  await press(new RegExp("^" + t.home.rows.planned));
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Everything");
  expect(app.filters.status).toBe("planned");
});

test("Back to the Home brings the cover into view in its row, and the page keeps its scroll", async () => {
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  const asked: [Element, unknown][] = [];
  // jsdom has none. A browser may scroll the page too, which this one does.
  Element.prototype.scrollIntoView = function (this: Element, options?: unknown) {
    asked.push([this, options]);
    main().scrollTop = 0;
  };
  onTestFinished(() => void delete (Element.prototype as Partial<Element>).scrollIntoView);
  await open();
  main().scrollTop = 120;
  await fireEvent.scroll(main());
  const cover = main().querySelector<HTMLElement>("ul [data-work]")!;
  cover.focus();
  await fireEvent.click(cover);
  await vi.waitFor(() => expect(app.route.screen).toBe("work"));
  asked.length = 0; // only what Back does
  await press(t.back);
  const back = main().querySelector<HTMLElement>(`[data-work="${cover.dataset.work}"]`);
  expect(document.activeElement).toBe(back);
  expect(asked).toEqual([[back, { block: "nearest", inline: "nearest" }]]);
  expect(main().scrollTop).toBe(120);
});

test("an empty list shows the Home with only the sentence and the button to add", async () => {
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  await open();
  expect(screen.getByText(t.library.empty)).toBeTruthy();
  expect(button(t.library.addFirst)).toBeTruthy();
  expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
});

test("the side of the menu goes to the layout, and the brand can be turned off", async () => {
  vi.mocked(api.getSettings).mockResolvedValue({ ...LIBRARY, menu_side: "left", brand: "off" });
  const { container } = await open();
  expect(container.querySelector(".app")?.getAttribute("data-side")).toBe("left");
  expect(within(screen.getByRole("navigation")).queryByText(t.appName)).toBeNull();
  expect(container.querySelector("nav .brand")).toBeNull();
});

test("the brand shows the name, the logo or both", async () => {
  vi.mocked(api.getSettings).mockResolvedValue({ ...LIBRARY, brand: "both" });
  const { container } = await open();
  expect(within(screen.getByRole("navigation")).getByText(t.appName)).toBeTruthy();
  expect(container.querySelector("nav .brand svg")).toBeTruthy();
});

test("works that are all in types turned off do not say the list is empty, and lead to the menu settings", async () => {
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, menu_types: DEFAULTS.menu_types.map((s) => ({ ...s, shown: s.key === "movie" })) });
  vi.mocked(api.listWorks).mockResolvedValue([card("A book", { media_type: "book" })]);
  await open();
  expect(screen.queryByText(t.library.empty)).toBeNull();
  expect(screen.getByText(t.library.allOff)).toBeTruthy();
  await press(t.library.turnOn);
  expect(app.route).toEqual({ screen: "settings", tab: "menu" });
});

test("what is typed after the warning of a close warns again", async () => {
  vi.mocked(api.setReview).mockReset().mockRejectedValue(SQL);
  await open();
  await press(/^Hereditary/);
  await heading("Hereditary");
  const review = screen.getByLabelText(t.work.review);
  await fireEvent.input(review, { target: { value: "One" } });
  await shut();
  await fireEvent.input(review, { target: { value: "One, and more" } });
  const second = { preventDefault: vi.fn() };
  await shut(second);
  expect(second.preventDefault).toHaveBeenCalled();
  const third = { preventDefault: vi.fn() };
  await shut(third); // the person read the sentence, and insists
  expect(third.preventDefault).not.toHaveBeenCalled();
});

test("Back from a work linked to another returns to its card, and going on to it does not", async () => {
  const [a, b] = WORKS;
  vi.mocked(api.getWork).mockImplementation(async (id) => work({ ...WORKS.find((w) => w.id === id), links: [id === a.id ? b.id : a.id] } as Partial<Work>));
  await open();
  go({ screen: "work", id: a.id });
  await heading(a.title);
  const to = (id: number) => main().querySelector<HTMLElement>(`[data-work="${id}"]`)!;
  to(b.id).focus();
  await fireEvent.click(to(b.id));
  await heading(b.title);
  await vi.waitFor(() => expect(to(a.id)).toBeTruthy());
  expect(document.activeElement).not.toBe(to(a.id));
  await press(t.back);
  await heading(a.title);
  await vi.waitFor(() => expect(document.activeElement).toBe(to(b.id)));
});

const key = (k: string, more: KeyboardEventInit = {}, at: Element = document.body) => fireEvent.keyDown(at, { key: k, ctrlKey: !more.altKey, ...more });
const nav = () => screen.queryByRole("navigation");
/** Every page is in the menu, and what is saved comes back. */
const whole = () => {
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  vi.mocked(api.saveSettings).mockReset().mockImplementation(async (s) => s);
};

test("Ctrl+S hides the menu and brings it back, is saved, and never loses the focus", async () => {
  whole();
  await open();
  button(/^Progress/).focus();
  expect(await key("s")).toBe(false); // or WebView2 would answer too
  await vi.waitFor(() => expect(nav()).toBeNull());
  expect(vi.mocked(api.saveSettings).mock.lastCall![0].menu_hidden).toBe(true);
  await vi.waitFor(() => expect(document.activeElement).toBe(main())); // what had it went away with the menu
  expect(app.said).toBe(t.menuHidden);
  field().focus();
  await key("S"); // Caps Lock
  await vi.waitFor(() => expect(nav()).toBeTruthy());
  expect(document.activeElement).toBe(field());
  expect(app.settings.menu_hidden).toBe(false);
});

test("without the menu a button of the top bar brings it back, and gives it the focus", async () => {
  whole();
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, menu_hidden: true });
  await open();
  expect(nav()).toBeNull();
  button(t.showMenu).focus();
  await press(t.showMenu);
  await vi.waitFor(() => expect(nav()).toBeTruthy());
  expect(screen.queryByRole("button", { name: t.showMenu })).toBeNull();
  await vi.waitFor(() => expect(document.activeElement).toBe(button(/^Home/)));
});

test("Ctrl and Alt with a number open the pages and the types in the order of the menu, also when it is hidden", async () => {
  whole();
  const menu_top = DEFAULTS.menu_top.map((x) => ({ ...x, shown: x.key !== "discover" }));
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, menu_top, menu_hidden: true });
  await open();
  await key("2");
  expect(app.route.screen).toBe("progress"); // Discover is not in the menu
  await key("3", { altKey: true });
  await heading("Series");
  expect(await key("9")).toBe(true); // the menu has seven pages
  expect(await key("1", { altKey: true, ctrlKey: true })).toBe(true); // AltGr
  expect(await key("1", { altKey: true, location: 3 })).toBe(true); // the code of a character
  expect(await key("1", { shiftKey: true })).toBe(true);
  await heading("Series");
  await fireEvent.keyDown(document.body, { key: "ArrowLeft", altKey: true });
  expect(app.route.screen).toBe("progress"); // a place like any other
});

test("the names of the menu say their keys", async () => {
  whole();
  await open();
  expect([button(/^Home/).title, button(/^Everything/).title, button(t.settings.title).title]).toEqual(["Home (Ctrl+1)", "Everything (Alt+1)", "Settings (Ctrl+,)"]);
});

test("Ctrl+N adds a work of the type that is open, and Ctrl+, opens Settings", async () => {
  whole();
  await open();
  await key("2", { altKey: true });
  await heading("Movies");
  await key("n");
  await heading(t.add.title);
  expect(app.search.form.type).toBe("movie");
  await vi.waitFor(() => expect(document.activeElement).toBe(title()));
  await key(",");
  await heading(t.settings.title);
});

test("a key that leaves the page leaves the field first, and one that does not leave gives the focus back", async () => {
  whole();
  await open();
  const left = vi.fn();
  field().addEventListener("blur", left);
  field().focus();
  await key("1", {}, field()); // Home is open already
  expect([left.mock.calls.length, document.activeElement]).toEqual([1, field()]);
  await key("3", {}, field());
  expect(app.route.screen).toBe("progress");
  expect([left.mock.calls.length, document.activeElement]).toEqual([2, main()]);
});

test("a held key and a window over the page do nothing, and Windows does not get the key", async () => {
  whole();
  await open();
  expect(await key("s", { repeat: true })).toBe(false);
  await key("1", { altKey: true });
  await heading("Everything");
  await press(new RegExp(`^${t.filter.title}`));
  for (const k of ["s", "1", "n", ","]) expect(await key(k)).toBe(false);
  await act();
  expect(app.route.screen).toBe("library");
  expect(api.saveSettings).not.toHaveBeenCalled();
});

test("Ctrl+Z undoes what the notice says, but of a text typed after it", async () => {
  await open();
  const undo = vi.fn();
  expect(await key("z")).toBe(true); // there is nothing to undo
  notify("Done.", undo);
  await act();
  await fireEvent.input(field(), { target: { value: "" } });
  expect(await key("z", {}, field())).toBe(true);
  expect(undo).not.toHaveBeenCalled();
  expect(await key("z")).toBe(false);
  expect(undo).toHaveBeenCalledTimes(1);
  expect(app.toast).toBeNull();
  // A field that only took the focus, as the one beside a tier that was removed, has nothing of its own to undo.
  notify("Done.", undo);
  await act();
  expect(await key("z", {}, field())).toBe(false);
  expect(undo).toHaveBeenCalledTimes(2);
});

test("in a narrow window one button says the status in use, and opens the others", async () => {
  await open();
  const one = () => screen.getByRole("button", { name: /^Status: / });
  expect(one().getAttribute("aria-label")).toBe("Status: All, 4");
  await fireEvent.click(one());
  const choices = within(screen.getByRole("group", { name: "Status: All, 4" }));
  expect(choices.getAllByRole("button")).toHaveLength(5);
  await fireEvent.click(choices.getByRole("button", { name: /^Planned/ }));
  expect(app.filters.status).toBe("planned");
  expect([one().getAttribute("aria-expanded"), document.activeElement]).toEqual(["false", one()]);
  expect(one().getAttribute("aria-label")).toMatch(/^Status: Planned, /);
});

test("a refused Ctrl+S says why, and not that the menu moved", async () => {
  whole();
  vi.mocked(api.saveSettings).mockRejectedValue(SQL);
  await open();
  app.said = "";
  await key("s");
  await vi.waitFor(() => expect(app.toast).toMatchObject({ kind: "error", text: SQL }));
  expect([app.said, !!nav()]).toEqual(["", true]);
});

test("Ctrl+S waits while the menu of a cover is open: it would stay where its button was", async () => {
  whole();
  await open();
  const menu = document.body.appendChild(document.createElement("div"));
  menu.setAttribute("role", "menu");
  onTestFinished(() => menu.remove());
  await key("s");
  expect(api.saveSettings).not.toHaveBeenCalled();
});

test("a shortcut pressed while Ctrl+S is being saved keeps the focus it gave", async () => {
  whole();
  let saved!: () => void;
  vi.mocked(api.saveSettings).mockImplementation((s) => new Promise((r) => (saved = () => r(s))));
  await open();
  button(/^Progress/).focus();
  await key("s");
  await key("n");
  await vi.waitFor(() => expect(document.activeElement).toBe(title()));
  saved();
  await vi.waitFor(() => expect(nav()).toBeNull());
  await act();
  expect(document.activeElement).toBe(title());
});

test("a date that is none is said when a shortcut leaves its field and its page at once", async () => {
  whole();
  const dune = WORKS.find((w) => w.title === "Dune")!;
  vi.mocked(api.getWork).mockResolvedValue(work({ ...dune, status: "in_progress", passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 0, minutes: null }] } as Partial<Work>));
  await open();
  go({ screen: "work", id: dune.id });
  await heading("Dune");
  const started = screen.getByLabelText(t.work.started) as HTMLInputElement;
  started.focus();
  await fireEvent.input(started, { target: { value: "abc" } });
  await key("1", {}, started);
  expect(app.route.screen).toBe("home");
  await vi.waitFor(() => expect(app.toast).toMatchObject({ kind: "error", text: t.badDate }));
});
