import { act, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../App.svelte";
import * as api from "../lib/api";
import { anyWork, app, back, blankPopular, dropWork, go, PAGE, refreshWorks } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { modals } from "../lib/test-dialog";
import { LIBRARY } from "../lib/test-settings";
import { card, work } from "../lib/test-works";
import type { CatalogState, DiscoverReply, Found, MediaType, SourceState, WorkCard } from "../lib/types";

vi.mock("../lib/api");

const live = (id: string, types: MediaType[]): SourceState => ({ id, types, needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false });
const found = (type: MediaType, source: string, ...titles: string[]): Found[] => titles.map((title) => ({ source, code: title, media_type: type, title, year: 2020, creator: "", thumb: null, adult: false, anime_like: false }));
const reply = (source: string | null, list: Found[] = [], over: Partial<DiscoverReply> = {}): DiscoverReply => ({ source, catalog: false, found: list, more: false, titles: null, problem: null, ...over });
const names = (n: number, from = 0) => Array.from({ length: n }, (_, i) => `W${from + i}`);
const later = <T>() => {
  let come!: (v: T) => void;
  return { reply: new Promise<T>((r) => (come = r)), come: (v: T) => come(v) };
};

type Answer = DiscoverReply | Promise<DiscoverReply>;
/** What each type answers for a page; the types left out have one work each. */
const answers = (of: Partial<Record<MediaType, (page: number, source: string | null) => Answer>>) =>
  vi.mocked(api.discover).mockImplementation(async (type, source, page) => of[type]?.(page, source) ?? reply("kitsu", found(type, "kitsu", `Some ${type}`)));
/** The asks made for a type, as [source, page]. */
const asks = (type: MediaType) => vi.mocked(api.discover).mock.calls.filter(([x]) => x === type).map(([, source, page]) => [source, page]);

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const press = (name: string | RegExp) => fireEvent.click(button(name));
/** The button of the filters, and their window. */
const funnel = () => button(new RegExp(`^${t.filter.title}`));
const filters = () => within(screen.getByRole("dialog", { name: t.filter.title }));
/** Checks only these in the window of the filters, and applies them. None is every type. */
async function pick(...names: string[]) {
  await click(funnel());
  await settle();
  await fireEvent.click(filters().getByRole("button", { name: t.filter.clear }));
  for (const name of names) await fireEvent.click(filters().getByLabelText(name));
  await fireEvent.click(filters().getByRole("button", { name: t.filter.apply }));
}
const main = () => screen.getByRole("main");
const grid = () => document.querySelector<HTMLElement>(".grid")!;
/** The titles in the row or the grid of what is popular. */
const titles = (label = t.discover.popular("movies")) => [...(screen.queryByRole("list", { name: label })?.querySelectorAll("[data-i] b") ?? [])].map((b) => b.textContent);
const order = () => titles(t.discover.listOf("Movies"));
const cover = (title: string) => screen.getByRole("button", { name: new RegExp(`^${title}, .*Opens its page`) });
const settle = () => new Promise((r) => setTimeout(r, 5));
/** A click as a mouse does it: the focus goes to what was clicked. */
const click = (e: HTMLElement) => (e.focus(), fireEvent.click(e));

beforeEach(async () => {
  vi.resetAllMocks();
  modals();
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  app.ready = false;
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  // Only Discover in the menu, so that the app opens on it.
  vi.mocked(api.getSettings).mockResolvedValue({ ...LIBRARY, menu_top: LIBRARY.menu_top.map((x) => ({ ...x, shown: x.key === "discover" })) });
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue([]);
  vi.mocked(api.collectionsOfWork).mockResolvedValue([]);
  vi.mocked(api.catalogThumb).mockResolvedValue(null);
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.getWork).mockImplementation(async (id) => work({ id, title: app.works.find((w) => w.id === id)?.title }));
  vi.mocked(api.previewFromSource).mockImplementation(async (_type, _source, code) => ({ work: work({ id: 0, title: code }), listed: null, cover: null, missed: [] }));
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie", "series"]), live("kitsu", ["anime", "manga"]), live("openlibrary", ["book"])]);
  answers({ movie: () => reply("tmdb", found("movie", "tmdb", "Heat", "Alien")) });
});
afterEach(() => vi.unstubAllGlobals());

const open = async () => {
  render(App);
  await vi.waitFor(() => expect(app.ready).toBe(true));
  await settle();
};
/** Opens Discover on movies, where these are the answers. */
async function movies(answer: (page: number, source: string | null) => Answer) {
  answers({ movie: answer });
  await open();
  await pick("Movies");
  await settle();
}
/** Movies with the IMDb Catalog on this computer, which has these titles, in A to Z. */
async function ordered(...list: string[]) {
  vi.mocked(api.bestKnown).mockResolvedValue(found("movie", "imdb", ...list));
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat"), { titles: "imdb" }));
  await pick("Movies", t.discover.fromAToZ);
  await settle();
}
/** The list holds this work, known by these codes. */
async function listed(w: WorkCard, ...codes: string[]) {
  vi.mocked(api.listWorks).mockResolvedValue([w]);
  vi.mocked(api.listCodes).mockResolvedValue(codes.map((c) => [...c.split("/"), w.id] as unknown as [string, string, number]));
}

// All.

test("All has a row for each type that is on and served, each with who gave it, and asks once for each", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie", "series"]), live("openlibrary", ["book", "comic"])]); // nobody serves anime, and comics are off
  answers({ movie: () => reply("tmdb", found("movie", "tmdb", ...names(35)), { more: true }), book: () => reply("openlibrary", found("book", "openlibrary", "Dune"), { catalog: true }) });
  await open();
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Popular movies", "Popular series", "Popular books"]);
  await click(funnel());
  expect(within(filters().getByRole("group", { name: "Media type" })).getAllByRole<HTMLInputElement>("checkbox").map((b) => [b.parentElement!.textContent!.trim(), b.checked])).toEqual([["Movies", false], ["Series", false], ["Books", false]]);
  expect(titles()).toEqual(names(30));
  expect(screen.getByText("via TMDB")).toBeTruthy();
  expect(screen.getByText("Open Library, on this computer")).toBeTruthy();
  expect(vi.mocked(api.discover).mock.calls).toEqual(["movie", "series", "book"].map((x) => [x, null, 1, anyWork()]));
});

test("each row arrives on its own, and is read out loud once", async () => {
  const [film, book] = [later<DiscoverReply>(), later<DiscoverReply>()];
  answers({ movie: () => film.reply, book: () => book.reply });
  await open();
  expect(screen.getByText(t.discover.loading("popular books"))).toBeTruthy();
  expect(app.said).toBe("Popular manga, via Kitsu."); // the last one that came, and no word of the ones on their way
  film.come(reply("tmdb", found("movie", "tmdb", "Heat")));
  await vi.waitFor(() => expect(titles()).toEqual(["Heat"]));
  expect(screen.getByText("Popular movies, via TMDB.").getAttribute("role")).toBe("status");
  expect(screen.getByText(t.discover.loading("popular books"))).toBeTruthy();
  book.come(reply("openlibrary", found("book", "openlibrary", "Dune")));
  await vi.waitFor(() => expect(titles(t.discover.popular("books"))).toEqual(["Dune"]));
});

test("a filter and the title of a row are places, and Back finds everything without another ask", async () => {
  await open();
  const asked = vi.mocked(api.discover).mock.calls.length;
  await press("Popular movies");
  expect(app.route).toEqual({ screen: "discover", type: "movie" });
  expect(button(t.filter.remove("Movies"))).toBeTruthy(); // the filter in use is in sight
  expect(titles()).toEqual(["Heat", "Alien"]);
  await pick("Books");
  expect(app.route).toEqual({ screen: "discover", type: "book" });
  expect(document.activeElement).toBe(funnel());
  await act(back);
  expect(app.route).toEqual({ screen: "discover", type: "movie" });
  await act(back);
  expect(app.route).toEqual({ screen: "discover", type: "all" });
  expect(titles()).toEqual(["Heat", "Alien"]);
  await settle();
  expect(vi.mocked(api.discover).mock.calls.length).toBe(asked);
});

test("the menu marks Discover on every type, and from one type leads to All", async () => {
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat")));
  expect(button(t.pages.discover).getAttribute("aria-current")).toBe("page");
  await press(t.pages.discover);
  expect(app.route).toEqual({ screen: "discover", type: "all" });
  await press(t.pages.discover); // and it is not another place
  await act(back);
  expect(app.route).toEqual({ screen: "discover", type: "movie" });
});

test("Back from a cover of a row gives it the focus", async () => {
  await open();
  await click(cover("Alien"));
  await vi.waitFor(() => expect(app.route.screen).toBe("found"));
  await act(back);
  expect(document.activeElement).toBe(cover("Alien"));
});

test("with no type served it says so and leads to the Sources", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  await open();
  expect(screen.getByText(t.found.noneServed)).toBeTruthy();
  expect(api.discover).not.toHaveBeenCalled();
  await press(t.found.openSources);
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
});

// One type, by popularity.

test("near the end the same Source is asked for the next page, and what it repeats is dropped", async () => {
  const two = later<DiscoverReply>();
  await movies((page) => (page === 1 ? reply("tmdb", found("movie", "tmdb", "A", "B"), { more: true }) : page === 2 ? two.reply : reply("tmdb", found("movie", "tmdb", "D"))));
  app.more!();
  app.more!(); // one ask at a time
  await act();
  expect(screen.getByText(t.discover.loadingMore)).toBeTruthy();
  two.come(reply("tmdb", found("movie", "tmdb", "B", "C"), { more: true }));
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B", "C"]));
  expect(app.said).toBe("3 movies so far.");
  expect(screen.queryByText(t.discover.loadingMore)).toBeNull();
  app.more!();
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B", "C", "D"]));
  app.more!(); // there is no more
  await settle();
  expect(asks("movie")).toEqual([[null, 1], ["tmdb", 2], ["tmdb", 3]]);
});

test("a page with nothing new asks the next one, three times in a row at most", async () => {
  await movies((page) => reply("tmdb", found("movie", "tmdb", page === 3 ? "B" : "A"), { more: true }));
  app.more!();
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B"]));
  expect(asks("movie")).toHaveLength(3);
  app.more!();
  await settle();
  app.more!();
  await settle();
  expect(asks("movie").map(([, page]) => page)).toEqual([1, 2, 3, 4, 5, 6]);
});

test("a window taller than the first page is filled without any scroll", async () => {
  answers({ movie: (page) => reply("tmdb", found("movie", "tmdb", ...names(2, page * 2)), { more: true }) });
  await open();
  // Without it every size is 0, and nothing is near the end.
  const sized = (height: number) => Object.defineProperties(main(), { clientHeight: { value: height, configurable: true }, scrollHeight: { get: () => 200 * document.querySelectorAll(".grid li").length, configurable: true } });
  sized(500);
  await pick("Movies");
  await vi.waitFor(() => expect(titles()).toHaveLength(6)); // 1,200 high: a window more than what is in view
  await settle();
  expect(asks("movie")).toHaveLength(3);
  sized(900);
  await fireEvent(window, new Event("resize"));
  await vi.waitFor(() => expect(titles()).toHaveLength(10));
  await settle();
  expect(asks("movie")).toHaveLength(5);
});

test("a Catalog gives the whole list at once, drawn a page of covers at a time", async () => {
  await movies(() => reply("imdb", found("movie", "imdb", ...names(PAGE + 50)), { catalog: true, titles: "imdb" }));
  expect(screen.getByText("IMDb, on this computer")).toBeTruthy();
  expect(titles()).toHaveLength(PAGE);
  app.more!();
  await act();
  expect(titles()).toHaveLength(PAGE + 50);
  app.more!();
  await settle();
  expect(asks("movie")).toEqual([[null, 1]]);
});

test("a next page that fails says why at the foot, and Try again asks for the same page", async () => {
  let down = true;
  await movies((page) => (page === 1 ? reply("tmdb", found("movie", "tmdb", "A"), { more: true }) : down ? reply("tmdb", [], { problem: "TMDB did not answer." }) : reply("tmdb", found("movie", "tmdb", "B"))));
  app.more!();
  expect(await screen.findByText("TMDB did not answer.", { selector: ".foot p" })).toBeTruthy();
  expect(app.said).toBe("TMDB did not answer.");
  app.more!(); // it waits for the person
  await settle();
  expect(asks("movie")).toHaveLength(2);
  down = false;
  await click(button(t.found.retry));
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B"]));
  expect(document.activeElement).toBe(cover("A")); // the button is gone: the arrows go on from here to what came
  expect(asks("movie").at(-1)).toEqual(["tmdb", 2]);
});

test("the arrows walk the grid by its lines, with one Tab stop", async () => {
  await movies(() => reply("tmdb", found("movie", "tmdb", ...names(8))));
  const real = window.getComputedStyle.bind(window);
  vi.spyOn(window, "getComputedStyle").mockImplementation((e, p) => (e === grid() ? ({ gridTemplateColumns: "148px 148px 148px" } as CSSStyleDeclaration) : real(e, p)));
  cover("W0").focus();
  const walk = async (key: string) => (await fireEvent.keyDown(document.activeElement!, { key }), document.activeElement!.querySelector("b")!.textContent);
  expect([await walk("ArrowRight"), await walk("ArrowDown"), await walk("ArrowLeft"), await walk("ArrowDown"), await walk("ArrowDown"), await walk("ArrowUp"), await walk("End"), await walk("Home")]).toEqual(["W1", "W4", "W3", "W6", "W6", "W3", "W7", "W0"]);
  await walk("ArrowDown");
  expect([...grid().querySelectorAll<HTMLElement>("[data-i]")].filter((c) => c.tabIndex === 0)).toEqual([cover("W3")]);
  vi.mocked(window.getComputedStyle).mockRestore();
});

// Nobody can answer, or the Source failed.

test("comics and videos have no list of popular works, so nothing offers one", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "x", types: ["movie", "comic", "video"] }] as never);
  await open();
  await vi.waitFor(() => expect(app.popular.types).toEqual(["movie"]));
});

test("with nobody to answer it says what the type needs, with the Sources and the form at hand", async () => {
  answers({ movie: () => reply(null) });
  await open();
  const row = screen.getByRole("region", { name: "Popular movies" });
  expect(within(row).getByText("Movies need a free TMDB key, or the IMDb Catalog on this computer.")).toBeTruthy();
  expect(within(row).queryByRole("button", { name: "Popular movies" })).toBeNull();
  await fireEvent.click(within(row).getByRole("button", { name: t.add.byHand }));
  await act();
  expect([app.route.screen, app.search.form.type]).toEqual(["search", "movie"]);
  expect(document.activeElement).toBe(screen.getByLabelText(t.form.title));
  await act(back);
  await fireEvent.click(within(screen.getByRole("region", { name: "Popular movies" })).getByRole("button", { name: t.found.openSources }));
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
});

test("a Catalog that finished downloading since gives its works on the next visit, and nothing is asked twice while nothing changed", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([{ id: "imdb", installed: null } as CatalogState]);
  answers({ movie: () => reply(null) });
  await open();
  const visit = async (name: string) => (await pick(...(name === "All" ? [] : [name])), await settle());
  await visit("Movies");
  await visit("All");
  expect([asks("movie").length, asks("anime").length]).toEqual([1, 1]);
  vi.mocked(api.catalogsState).mockResolvedValue([{ id: "imdb", installed: { bytes: 1, built_at: "2026-12-21T10:00:00", cast: false } } as CatalogState]);
  answers({ movie: () => reply("imdb", found("movie", "imdb", "Heat"), { catalog: true, titles: "imdb" }) });
  await visit("Movies");
  expect(titles()).toEqual(["Heat"]);
  expect(document.activeElement).toBe(funnel());
  await click(funnel());
  expect(filters().getByLabelText(t.discover.fromAToZ)).toBeTruthy();
  await fireEvent.click(filters().getByRole("button", { name: t.form.cancel }));
  await visit("All");
  expect(asks("movie").length).toBe(2);
});

test("a Catalog that finished meanwhile does not take the middle of a list from a person who comes back to it", async () => {
  await movies(() => reply("tmdb", found("movie", "tmdb", ...names(3))));
  main().scrollTop = 400;
  await fireEvent.scroll(main());
  await click(cover("W2"));
  await settle();
  vi.mocked(api.catalogsState).mockResolvedValue([{ id: "imdb", installed: {} } as CatalogState]);
  back();
  await settle();
  expect([asks("movie").length, titles().length, main().scrollTop]).toEqual([1, 3, 400]);
});

test("a Source that failed is told in its place, and Try again asks only for that type", async () => {
  answers({ movie: () => reply("tmdb", [], { problem: "TMDB did not answer." }) });
  await open();
  expect(screen.getByText("TMDB did not answer. Your list is not affected.")).toBeTruthy();
  expect(titles(t.discover.popular("books"))).toEqual(["Some book"]);
  const back = later<DiscoverReply>();
  answers({ movie: () => back.reply });
  await click(button(t.found.retry));
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Popular movies" })));
  back.come(reply("tmdb", found("movie", "tmdb", "Heat")));
  await vi.waitFor(() => expect(titles()).toEqual(["Heat"]));
  expect([asks("movie"), asks("book")]).toEqual([[[null, 1], [null, 1]], [[null, 1]]]);
});

test("Popular now of every type waits for the types to be known, and Try again asks each one that failed", async () => {
  const down = () => reply("tmdb", [], { problem: "No connection." });
  answers({ movie: down, series: down, anime: down, manga: down, book: down });
  await open();
  await act(() => go({ screen: "discover", type: "all", view: "popular" }));
  await settle();
  expect(main().textContent).toContain("No connection.");
  answers({ movie: () => reply("tmdb", found("movie", "tmdb", "Heat")) });
  await click(button(t.found.retry));
  await settle();
  expect([...grid().querySelectorAll("b")].map((b) => b.textContent)).toEqual(["Heat", "Some series", "Some anime", "Some manga", "Some book"]);
  // What was kept is dropped while the person is away: the page comes back before anyone says which types there are.
  await act(() => go({ screen: "library" }));
  const types = later<SourceState[]>();
  vi.mocked(api.sourcesState).mockReturnValue(types.reply);
  await act(() => void (app.popular = blankPopular()));
  await act(back);
  expect(main().textContent).toContain(t.discover.loading(t.discover.views.popular));
  await act(() => types.come([live("tmdb", ["movie"])]));
  await settle();
  expect([...grid().querySelectorAll("b")].map((b) => b.textContent)).toEqual(["Heat"]);
});

test("the works of one type in Popular now are read out loud when they come", async () => {
  await open();
  app.said = "";
  const movies = later<DiscoverReply>();
  answers({ movie: () => movies.reply });
  await act(() => (void (app.popular = { ...blankPopular(), types: ["movie"] }), go({ screen: "discover", type: "movie", view: "popular" })));
  await act(() => movies.come(reply("tmdb", found("movie", "tmdb", "Heat"))));
  await settle();
  expect(app.said).toBe("Popular movies, via TMDB.");
});

test("a command that is refused is told like a Source that failed", async () => {
  vi.mocked(api.discover).mockRejectedValue("The list of works could not be read.");
  await open();
  await pick("Movies");
  expect(screen.getByText("The list of works could not be read. Your list is not affected.")).toBeTruthy();
});

test("while the Source fails, A to Z still works with the Catalog", async () => {
  vi.mocked(api.bestKnown).mockResolvedValue(found("movie", "imdb", "The Matrix"));
  await movies(() => reply("tmdb", [], { problem: "TMDB did not answer.", titles: "imdb" }));
  await pick("Movies", t.discover.fromAToZ);
  await vi.waitFor(() => expect(order()).toEqual(["The Matrix"]));
  await pick("Movies");
  expect(screen.getByText("TMDB did not answer. Your list is not affected.")).toBeTruthy();
});

// From A to Z.

test("the order is only offered when a Catalog knows the works by votes", async () => {
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat")));
  await click(funnel());
  expect(filters().queryByRole("group", { name: t.discover.order })).toBeNull();
});

test("A to Z reads the Catalog once, in order, with the letters that have works", async () => {
  await ordered("The Matrix", "Heat", "8 Mile", "A Bug's Life", "Élite");
  expect(order()).toEqual(["8 Mile", "A Bug's Life", "Élite", "Heat", "The Matrix"]);
  expect(screen.getByText("The 5 best known movies, in order. “The” and “A” do not count.", { selector: "main p" })).toBeTruthy();
  expect(screen.getByText("IMDb, on this computer")).toBeTruthy();
  const letters = within(screen.getByRole("group", { name: t.discover.letters })).getAllByRole<HTMLButtonElement>("button");
  expect(letters).toHaveLength(27);
  expect(letters[0].getAttribute("aria-label")).toBe(t.discover.numbers);
  expect(letters.filter((b) => !b.disabled).map((b) => b.textContent)).toEqual(["#", "B", "E", "H", "M"]);
  await press(t.filter.remove(t.discover.fromAToZ)); // the order is a filter in use as any other
  expect(titles()).toEqual(["Heat"]);
  await pick("Movies", t.discover.fromAToZ);
  await settle();
  expect(api.bestKnown).toHaveBeenCalledExactlyOnceWith("movie");
});

test("without numbers there is no # among the letters", async () => {
  await ordered("Heat");
  expect(within(screen.getByRole("group", { name: t.discover.letters })).getAllByRole("button")).toHaveLength(26);
});

test("a letter starts the grid at its first work, which takes the focus, and draws a page from there", async () => {
  await ordered(...names(PAGE + 10), "Heat", "Alien", "The Hours");
  await click(button("H"));
  await vi.waitFor(() => expect(document.activeElement).toBe(cover("Heat")));
  expect(button("H").getAttribute("aria-pressed")).toBe("true");
  expect(order().slice(0, 3)).toEqual(["Heat", "The Hours", "W0"]);
  expect(order()).toHaveLength(PAGE);
  app.more!();
  await act();
  expect(order()).toHaveLength(PAGE + 12);
  expect(asks("movie")).toHaveLength(1); // the end of the Catalog asks no Source
});

test("Back from a work finds the order, the letter, the scroll and the cover, and a new place starts over", async () => {
  await ordered("Heat", "Alien", "Hunger", "Zama");
  await click(button("H"));
  main().scrollTop = 300;
  await fireEvent.scroll(main());
  await click(cover("Hunger"));
  await vi.waitFor(() => expect(app.route.screen).toBe("found"));
  await act(back);
  expect(order()).toEqual(["Heat", "Hunger", "Zama"]);
  expect(button("H").getAttribute("aria-pressed")).toBe("true");
  expect(document.activeElement).toBe(cover("Hunger"));
  expect(main().scrollTop).toBe(300);
  await pick();
  await pick("Movies");
  expect(titles()).toEqual(["Heat"]);
  expect(main().scrollTop).toBe(0);
  expect(api.bestKnown).toHaveBeenCalledTimes(1);
});

test("only what is on screen is read out loud, whichever order an answer is for", async () => {
  const next = later<DiscoverReply>();
  const best = later<Found[]>();
  vi.mocked(api.bestKnown).mockReturnValue(best.reply);
  const first = reply("tmdb", found("movie", "tmdb", "Heat"), { more: true, titles: "imdb" });
  await movies((page) => (page === 1 ? first : next.reply));
  await pick("Movies", t.discover.fromAToZ);
  app.said = "";
  next.come(reply("tmdb", found("movie", "tmdb", "Alien"), { titles: "imdb" }));
  await settle();
  expect(app.said).toBe(""); // of the popular ones, with A to Z on screen
  await pick("Movies");
  best.come(found("movie", "imdb", "Heat"));
  await settle();
  expect(app.said).toBe(""); // and the other way round
});

test("a Catalog that cannot be read says why, and Try again reads it", async () => {
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat"), { titles: "imdb" }));
  vi.mocked(api.bestKnown).mockRejectedValueOnce("The IMDb Catalog could not be read.").mockResolvedValue(found("movie", "imdb", "Alien"));
  await pick("Movies", t.discover.fromAToZ);
  expect(await screen.findByText("The IMDb Catalog could not be read. Your list is not affected.")).toBeTruthy();
  await click(button(t.found.retry));
  await vi.waitFor(() => expect(order()).toEqual(["Alien"]));
  expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
});

// What is in the list.

const HEAT = card("Heat", { id: 7, status: "planned", year: 1995 });

test("a work of the list keeps its place, with its status, and opens its page", async () => {
  await listed({ ...HEAT, status: "finished", score: 80 }, "tvdb/9", "tmdb/Heat");
  await open();
  expect(titles()).toEqual(["Heat", "Alien"]);
  const heat = document.querySelector<HTMLElement>("[data-work='7']")!;
  expect(heat.querySelector<HTMLElement>(".state")?.title).toBe("Watched");
  expect(screen.queryByRole("button", { name: t.found.bookmark("Heat") })).toBeNull();
  await click(heat);
  expect(app.route).toEqual({ screen: "work", id: 7 });
  await act();
  await act(back);
  expect(document.activeElement).toBe(document.querySelector("[data-work='7']"));
  // Deleted elsewhere: a result again.
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  await act(refreshWorks);
  await settle();
  expect(cover("Heat")).toBeTruthy();
});

test("Bookmark adds, and Undo takes it out again, with the focus on the cover both times", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: false, missed: [] });
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat", "Alien")));
  await listed(HEAT, "tmdb/Heat");
  await click(button(t.found.bookmark("Heat")));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.found.changeOf("Heat"))));
  expect(document.querySelector<HTMLElement>("[data-work='7'] .state")?.title).toBe("Planned");
  expect(titles()).toEqual(["Heat", "Alien"]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  await click(button(t.undo));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.found.bookmark("Heat"))));
  expect(api.deleteWork).toHaveBeenCalledExactlyOnceWith(7);
  expect(cover("Heat")).toBeTruthy();
});

test("an Undo whose cover is not drawn any more puts the focus on the page", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: false, missed: [] });
  await ordered("Heat", "Zama");
  await click(button(t.found.bookmark("Heat")));
  await vi.waitFor(() => expect(app.toast?.undo).toBeTruthy());
  await click(button("Z"));
  await click(button(t.undo));
  await vi.waitFor(() => expect(document.activeElement).toBe(main()));
});

test("an add that ends on another type has no Undo", async () => {
  const added = later<{ id: number; existing: boolean; missed: string[] }>();
  vi.mocked(api.addFromSource).mockReturnValue(added.reply);
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat")));
  await click(button(t.found.bookmark("Heat")));
  await pick("Books");
  await listed(HEAT, "tmdb/Heat");
  added.come({ id: 7, existing: false, missed: [] });
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.bookmarked("Heat")));
  expect(app.toast?.undo).toBeUndefined();
  await act(back);
  expect(document.querySelector("[data-work='7']")).toBeTruthy();
});

test("a result that is in the list under another code shows that work from then on, until it is deleted", async () => {
  await listed(HEAT, "imdb/tt1"); // the list never learns the code of TMDB
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: true, missed: [] });
  await movies(() => reply("tmdb", found("movie", "tmdb", "Heat", "Alien")));
  await click(button(t.found.bookmark("Heat")));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.found.changeOf("Heat"))));
  expect(app.toast).toEqual({ kind: "notice", text: t.found.already("Heat") });
  await act(refreshWorks);
  await settle();
  expect(document.querySelector("[data-work='7']")).toBeTruthy();
  await act(() => dropWork(7));
  expect(cover("Heat")).toBeTruthy(); // SQLite gives its id to the next work, which must not show here
});

test("so does one whose page said it, and the focus is on it on Back", async () => {
  await listed(HEAT, "imdb/tt1");
  vi.mocked(api.previewFromSource).mockResolvedValue({ work: null, listed: 7, cover: null, missed: [] });
  await open();
  await click(cover("Heat"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  await act();
  await act(back);
  expect(document.activeElement).toBe(document.querySelector("[data-work='7']"));
});

test("an add from the page of a result that ends after Back leaves the focus on its cover", async () => {
  const added = later<{ id: number; existing: boolean; missed: string[] }>();
  vi.mocked(api.addFromSource).mockReturnValue(added.reply);
  await open();
  await click(cover("Heat"));
  await press(/^Planned$/);
  await act(back);
  expect(document.activeElement).toBe(cover("Heat"));
  await listed(HEAT, "tmdb/Heat");
  added.come({ id: 7, existing: false, missed: [] });
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("data-work")).toBe("7"));
});

// The Settings.

test("the Settings drop the lists, and an answer that comes later for one of them is ignored", async () => {
  const old = later<DiscoverReply>();
  await movies(() => old.reply);
  await press(t.settings.title);
  answers({ movie: () => reply("imdb", found("movie", "imdb", "New"), { catalog: true }) });
  await settle();
  expect(asks("movie")).toHaveLength(1); // not while they are open
  await act(back);
  await vi.waitFor(() => expect(titles()).toEqual(["New"]));
  old.come(reply("tmdb", found("movie", "tmdb", "Old"), { more: true }));
  await settle();
  expect(titles()).toEqual(["New"]);
  expect(asks("movie")).toEqual([[null, 1], [null, 1]]);
});

test("movies of IMDb say why they have no picture, while TMDB waits for a key", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([{ ...live("tmdb", ["movie"]), needs_key: true }]);
  answers({ movie: () => reply("imdb", found("movie", "imdb", "Heat"), { catalog: true, titles: "imdb" }) });
  await open();
  expect(await screen.findByText(t.found.noPictures)).toBeTruthy();
  await pick("Movies");
  expect(await screen.findByText(t.found.noPictures)).toBeTruthy();
  go({ screen: "home" });
});
