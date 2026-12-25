import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { PATHS } from "../lib/parts/Icon.svelte";
import TopBar from "../lib/parts/TopBar.svelte";
import { card } from "../lib/test-works";
import { app, back, go, settled, start } from "../lib/state.svelte";
import { statusName } from "../lib/library";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import type { Found, MediaType, SearchReply, SourceState, Work } from "../lib/types";
import Search from "./Search.svelte";

vi.mock("../lib/api");

const live = (id: string, types: MediaType[]): SourceState => ({ id, types, needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false });
const found = (media_type: MediaType, source: string, title: string, year: number | null = 2018, thumb: string | null = null): Found => ({ source, code: `${source}-${title}`, media_type, title, year, creator: "", thumb, adult: false, anime_like: false });
// In `asked`, a live Source is its id and a Catalog is `catalog:<id>`.
const reply = (source: string | null, ...list: Found[]): SearchReply => ({ source, catalog: false, found: list, in_list: [], more: false, asked: source ? [source] : [] });
const here = (source: string, ...list: Found[]): SearchReply => ({ source, catalog: true, found: list, in_list: [], more: false, asked: [`catalog:${source}`] });
/** The same answer, which also found these works of the list. */
const knows = (r: SearchReply, ...in_list: number[]): SearchReply => ({ ...r, in_list });
const NONE = reply(null);
/** The first ask of each type gets `first`; the asks after it get `next`, which by default finds none left, and none is left once its Source was asked. */
const answer = (first: (type: MediaType) => SearchReply | Promise<SearchReply>, next: (type: MediaType) => SearchReply | Promise<SearchReply> = () => NONE) =>
  vi.mocked(api.searchSources).mockImplementation(async (type, _text, skip = []) => {
    if (!skip.length) return first(type);
    const r = await next(type);
    return r.source && skip.some((s) => s === r.source || s === `catalog:${r.source}`) ? NONE : r;
  });

const field = () => screen.getByLabelText(t.search.label) as HTMLInputElement;
const typeText = (text: string) => fireEvent.input(field(), { target: { value: text } });
const enter = () => { field().focus(); return fireEvent.keyDown(field(), { key: "Enter" }); };
/** The types asked first, each once; the asks of the next ready Source carry what to skip. */
const calls = () => vi.mocked(api.searchSources).mock.calls.filter(([, , skip]) => !skip?.length).map(([type]) => type).sort();
const region = (type: MediaType) => screen.findByRole("region", { name: t.types[type].many });
/** The covers of a row, without the buttons over them. */
const covers = (row: HTMLElement) => [...row.querySelectorAll<HTMLElement>("[data-i]:not(.all)")];
let view: ReturnType<typeof render>;

beforeEach(async () => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie", "series"]), live("tvmaze", ["series"]), live("openlibrary", ["book"])]);
  vi.mocked(api.catalogThumb).mockResolvedValue(null);
  answer(() => reply("tmdb"));
  await start();
  render(TopBar);
  view = render(Search);
});

test("a_video_is_searched_by_its_link_and_a_link_only_among_videos", async () => {
  app.settings = { ...app.settings, menu_types: app.settings.menu_types.map((x) => (x.key === "video" ? { ...x, shown: true } : x)) };
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie"]), live("youtube", ["video"])]);
  await typeText("hereditary");
  await enter();
  await vi.waitFor(() => expect(calls()).toEqual(["movie"]));
  vi.mocked(api.searchSources).mockClear();
  await typeText("https://youtu.be/jNQXAC9IVRw");
  await enter();
  await vi.waitFor(() => expect(calls()).toEqual(["video"]));
});

test("typing_alone_asks_no_source", async () => {
  await typeText("hereditary");
  expect(await screen.findByText(t.found.hint)).toBeTruthy();
  expect(screen.getByRole("button", { name: t.found.button })).toBeTruthy();
  expect(api.searchSources).not.toHaveBeenCalled();
});

test("enter_asks_each_turned_on_type_with_a_source_once", async () => {
  answer((type) => (type === "series" ? reply("tvmaze", found("series", "tvmaze", "Hereditary")) : reply("tmdb")));
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  expect(calls()).toEqual(["book", "movie", "series"]); // anime and manga: no Source serves them
  expect(api.searchSources).toHaveBeenCalledWith("series", "hereditary", []);
  expect(document.activeElement).toBe(field());
});

test("a type that was chosen asks only that type", async () => {
  app.search.type = "book";
  await typeText("dune");
  await fireEvent.click(await screen.findByRole("button", { name: t.found.button }));
  await vi.waitFor(() => expect(calls()).toEqual(["book"]));
});

test("each_type_is_a_row_of_covers_with_its_source_and_count", async () => {
  answer((type) =>
    type === "movie" ? reply("tmdb", found("movie", "tmdb", "Hereditary"), found("movie", "tmdb", "Midsommar", 2019)) : type === "series" ? reply("tvmaze", found("series", "tvmaze", "Hereditary")) : reply("openlibrary"),
  );
  await typeText("hereditary");
  await enter();
  const movies = await region("movie");
  expect(within(movies).getByRole("heading", { level: 2 }).id).toBe("found-movie");
  expect(within(movies).getByText("TMDB · 2 results")).toBeTruthy();
  const row = within(movies).getByRole("list", { name: t.found.section(t.types.movie.many, "TMDB") });
  expect(covers(row).map((b) => b.getAttribute("aria-label"))).toEqual(["Hereditary, Movie, 2018. Opens its page, without adding it.", "Midsommar, Movie, 2019. Opens its page, without adding it."]);
  expect(within(await region("series")).getByText("TVmaze · 1 result")).toBeTruthy();
  // Each next Source found none left: no row of its own, and nothing says no Source is ready.
  await vi.waitFor(() => expect(api.searchSources).toHaveBeenCalledTimes(6));
  await vi.waitFor(() => expect(document.querySelector(".found [aria-busy=true]")).toBeNull());
  expect(document.querySelectorAll(".found .row").length).toBe(3);
  expect(screen.queryByRole("button", { name: t.found.openSources })).toBeNull();
});

test("an_empty_row_says_nothing_was_found_on_its_source", async () => {
  app.search.type = "movie";
  await typeText("zzz");
  await enter();
  const box = await screen.findByText(t.found.nothing("TMDB"));
  expect(box.closest("[role=status]")).toBeTruthy();
  expect(box.querySelector("path")?.getAttribute("d")).toBe(PATHS.live);
  expect(within(await region("movie")).queryByRole("list")).toBeNull();
});

test("a_failing_source_shows_its_sentence_and_try_again_asks_only_that_type", async () => {
  const sentence = "TVmaze could not be searched online. The site did not answer.";
  answer((type) => {
    if (type === "series") throw new Error(sentence);
    return reply("tmdb");
  });
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText(sentence)).toBeTruthy();
  vi.mocked(api.searchSources).mockClear();
  answer(() => reply("tvmaze", found("series", "tvmaze", "Hereditary")));
  await fireEvent.click(screen.getByRole("button", { name: t.found.retry }));
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  expect(calls()).toEqual(["series"]);
  expect(screen.queryByText(sentence)).toBeNull();
});

test("the next Source is asked after one that failed, and only the first failure is said", async () => {
  const failed = (source: string): SearchReply => ({ ...reply(source), problem: `${source} did not answer.` });
  const replies = [failed("musicbrainz"), failed("other"), reply("itunes", found("music", "itunes", "The Tide"))];
  const next = async (skip: string[] = []) => replies.find((r) => !skip.includes(r.source!)) ?? NONE;
  vi.mocked(api.searchSources).mockImplementation((_type, _text, skip) => next(skip));
  app.search.type = "music";
  await typeText("the tide");
  await enter();
  const music = await region("music");
  await within(music).findByText("The Tide", { selector: "b" });
  expect(within(music).getByText("musicbrainz did not answer.")).toBeTruthy();
  expect(within(music).queryByText("other did not answer.")).toBeNull();
  // Try again asks only the one that failed, and the rows after it stay.
  vi.mocked(api.searchSources).mockClear();
  replies[0] = reply("musicbrainz", found("music", "musicbrainz", "High Tide"));
  let go!: () => void;
  vi.mocked(api.searchSources).mockImplementationOnce((_type, _text, skip) => new Promise((done) => (go = () => done(next(skip)))));
  await fireEvent.click(within(music).getByRole("button", { name: t.found.retry }));
  expect(within(music).queryByText("other did not answer.")).toBeNull(); // not while the first is asked again
  go();
  await within(music).findByText("High Tide", { selector: "b" });
  expect(api.searchSources).toHaveBeenCalledTimes(1);
  expect(within(music).getByText("The Tide", { selector: "b" })).toBeTruthy();
  expect(within(music).getByText("other did not answer.")).toBeTruthy();
});

test("a Source that another row asked is not asked again when the one that failed is off by now", async () => {
  let refused = true;
  const alone = reply("tvmaze", found("series", "tvmaze", "Hereditary"));
  vi.mocked(api.searchSources).mockImplementation(async (_type, _text, skip = []) => {
    if (refused && !skip.includes("tmdb")) return { ...reply("tmdb"), problem: "TMDB refused the saved key." };
    return skip.includes("tvmaze") ? NONE : alone;
  });
  app.search.type = "series";
  await typeText("hereditary");
  await enter();
  const series = await region("series");
  await within(series).findByText("Hereditary", { selector: "b" });
  refused = false; // its key is marked now, so the Rust side passes it over
  await fireEvent.click(within(series).getByRole("button", { name: t.found.retry }));
  await vi.waitFor(() => expect(within(series).queryByRole("button", { name: t.found.retry })).toBeNull());
  await vi.waitFor(() => expect(document.querySelector(".found [aria-busy=true]")).toBeNull());
  expect(within(series).getAllByText("Hereditary", { selector: "b" })).toHaveLength(1);
  expect(within(series).queryByText(t.found.noSource("series"))).toBeNull(); // another row did answer
});

test("no_ready_source_offers_to_open_sources", async () => {
  answer(() => NONE);
  app.search.type = "book";
  await typeText("dune");
  await enter();
  expect(await screen.findByText(t.found.noSource(t.types.book.many.toLowerCase()))).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.found.openSources }));
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
});

test("changing_the_text_after_a_search_shows_the_hint_not_the_old_results", async () => {
  answer(() => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  await typeText("hereditar");
  expect(await screen.findByText(t.found.hint)).toBeTruthy();
  expect(screen.queryByText("Hereditary", { selector: "b" })).toBeNull();
  expect(calls()).toEqual(["movie"]);
});

test("answers_for_an_older_search_are_ignored", async () => {
  let late!: (r: SearchReply) => void;
  vi.mocked(api.searchSources).mockImplementationOnce(() => new Promise((r) => (late = r)));
  app.search.type = "movie";
  await typeText("old");
  await enter();
  await vi.waitFor(() => expect(api.searchSources).toHaveBeenCalledTimes(1));
  await typeText("new");
  answer(() => reply("tmdb", found("movie", "tmdb", "Fresh")));
  await enter();
  expect(await screen.findByText("Fresh", { selector: "b" })).toBeTruthy();
  late(reply("tmdb", found("movie", "tmdb", "Stale")));
  await new Promise((r) => setTimeout(r, 10));
  expect(screen.queryByText("Stale", { selector: "b" })).toBeNull();
  expect(screen.getByText("Fresh", { selector: "b" })).toBeTruthy();
  expect(api.searchSources).toHaveBeenCalledTimes(3); // the old ask, then the new one and its next Source: the old answer asks no next Source
});

const open = (title: string, meta = "Movie, 2018") => screen.findByRole("button", { name: t.found.openLabel(title, meta) });

test("a pending add does not hold the write queue", async () => {
  vi.mocked(api.addFromSource).mockReturnValue(new Promise(() => {}));
  answer(() => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await fireEvent.click(await screen.findByRole("button", { name: t.found.bookmark("Hereditary") }));
  await vi.waitFor(() => expect(api.addFromSource).toHaveBeenCalled());
  await expect(Promise.race([settled().then(() => "settled"), new Promise((r) => setTimeout(() => r("held"), 50))])).resolves.toBe("settled");
});

test("a_click_on_a_source_cover_opens_its_page_and_adds_nothing", async () => {
  const f = found("movie", "tmdb", "Hereditary");
  answer(() => reply("tmdb", f));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await fireEvent.click(await open("Hereditary"));
  expect(app.route).toEqual({ screen: "found", found: f });
  expect(api.addFromSource).not.toHaveBeenCalled();
  expect(api.listWorks).toHaveBeenCalledTimes(1); // start()
});

test("each section tells how many results came, politely", async () => {
  answer(() => reply("tmdb", found("movie", "tmdb", "A"), found("movie", "tmdb", "B")));
  app.search.type = "movie";
  await typeText("x");
  await enter();
  const section = await region("movie");
  await vi.waitFor(() => expect(within(section).getByText(t.found.count(2, "TMDB")).closest("[role=status]")).toBeTruthy());
});

test("try again puts the focus on the heading of that section", async () => {
  answer(() => {
    throw new Error("TMDB could not be searched online. The site did not answer.");
  });
  app.search.type = "movie";
  await typeText("x");
  await enter();
  const retry = await screen.findByRole("button", { name: t.found.retry });
  answer(() => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  await fireEvent.click(retry);
  await screen.findByText("Hereditary", { selector: "b" });
  await vi.waitFor(() => expect(document.activeElement).toBe(document.getElementById("found-movie")));
  expect(document.activeElement?.tagName).toBe("H2");
});

test("try again moves the focus to the heading at once, and it stays there while the source answers", async () => {
  answer(() => {
    throw new Error("TMDB could not be searched online. The site did not answer.");
  });
  app.search.type = "movie";
  await typeText("x");
  await enter();
  const retry = await screen.findByRole("button", { name: t.found.retry });
  let end!: (r: SearchReply) => void;
  answer(() => new Promise((r) => (end = r)));
  retry.focus();
  await fireEvent.click(retry);
  const heading = document.getElementById("found-movie");
  await vi.waitFor(() => expect(document.activeElement).toBe(heading));
  end(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  await screen.findByText("Hereditary", { selector: "b" });
  expect(document.activeElement).toBe(heading);
});

test("the error and the no-source sentences are in a live region that was there before them", async () => {
  answer((type) => {
    if (type === "movie") throw new Error("TMDB could not be searched online. The site did not answer.");
    return NONE;
  });
  await typeText("x");
  await enter();
  expect((await screen.findByText("TMDB could not be searched online. The site did not answer.")).closest("[role=status]")).toBeTruthy();
  expect(screen.getAllByText(t.found.noSource("books"))[0].closest("[role=status]")).toBeTruthy();
});

test("in All, the old results go away at once and nothing serving a type says so", async () => {
  answer(() => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  await typeText("old");
  await enter();
  await screen.findAllByText("Hereditary", { selector: "b" });
  await typeText("new");
  vi.mocked(api.sourcesState).mockReturnValue(new Promise(() => {}));
  await enter();
  expect(screen.queryAllByText("Hereditary", { selector: "b" })).toEqual([]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  await enter();
  expect(await screen.findByText(t.found.noneServed)).toBeTruthy();
});

test("in_your_list_comes_first_with_status_badges", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([card("Dune", { year: 2021 }), card("Dune", { media_type: "book", status: "planned", year: 1965 })]);
  await start();
  await typeText("dune");
  expect(document.querySelector(".state")).toBeNull(); // before Enter, the list is as it was
  await enter();
  expect(await screen.findByRole("heading", { level: 1, name: "Results for “dune”" })).toBeTruthy();
  const row = screen.getByRole("list", { name: t.search.inList });
  const listed = covers(row);
  expect(listed.map((b) => b.getAttribute("aria-label"))).toEqual([
    `${t.card("Dune", "Movie, 2021", t.score.none)}. In your list: Watched.`,
    `${t.card("Dune", "Book, 1965", t.score.none)}. In your list: Planned.`,
  ]);
  expect(listed.map((b) => b.querySelector<HTMLElement>(".state")?.title)).toEqual(["Watched", "Planned"]);
  expect(listed[0].querySelector(".state")?.getAttribute("aria-hidden")).toBe("true");
  expect(row.compareDocumentPosition(await region("movie")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("see_all_turns_in_your_list_into_a_grid", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(Array.from({ length: 21 }, (_, i) => card(`Dune ${i}`)));
  await start();
  app.search.type = "movie";
  await typeText("dune");
  expect(document.querySelectorAll(".posters [data-work]").length).toBe(21); // before Enter, the grid as before
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  expect(covers(screen.getByRole("list", { name: t.search.inList })).length).toBe(20);
  expect(document.querySelector(".posters")).toBeNull();
  await fireEvent.click(screen.getByRole("button", { name: "See all 21 works" }));
  expect(screen.queryByRole("list", { name: t.search.inList })).toBeNull();
  expect(document.querySelectorAll(".posters [data-work]").length).toBe(21);
});

test("See all puts the focus on the list heading, not the body", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(Array.from({ length: 21 }, (_, i) => card(`Dune ${i}`)));
  await start();
  app.search.type = "movie";
  await typeText("dune");
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  await fireEvent.click(screen.getByRole("button", { name: "See all 21 works" }));
  await vi.waitFor(() => expect(document.activeElement).toBe(document.getElementById("in-list")));
});

test("the none-served sentence arrives inside a status region that was already there", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  await typeText("old");
  const region = await screen.findByText(t.found.hint).then(() => document.querySelector(".found [role=status]"));
  expect(region).toBeTruthy();
  expect(region!.textContent).toBe("");
  await enter();
  await vi.waitFor(() => expect(region!.textContent).toContain(t.found.noneServed));
  expect(document.querySelector(".found [role=status]")).toBe(region);
});

test("two results with the same code do not break the list", async () => {
  answer(() => reply("tmdb", found("movie", "tmdb", "Twin"), found("movie", "tmdb", "Twin")));
  app.search.type = "movie";
  await typeText("twin");
  await enter();
  await vi.waitFor(() => expect(screen.getAllByText("Twin", { selector: "b" }).length).toBe(2));
});

test("a_catalog_answer_is_labelled_on_this_computer", async () => {
  answer((type) => (type === "movie" ? here("imdb", found("movie", "imdb", "Hereditary")) : type === "book" ? here("openlibrary") : reply("tmdb")));
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText("IMDb, on this computer · 1 result")).toBeTruthy();
  expect(screen.getByText(t.found.count(1, "IMDb", true))).toBeTruthy();
  const box = screen.getByText(t.found.nothing("Open Library", true));
  expect(box.querySelector("path")?.getAttribute("d")).toBe(PATHS.here);
  expect(screen.getByText("Movies and books were searched on this computer. For series, the text was sent to TMDB.")).toBeTruthy();
});

test("a_catalog_hit_asks_for_its_picture_by_code_and_a_live_one_by_its_address", async () => {
  const url = "https://static.tvmaze.com/uploads/images/medium_portrait/1/1.jpg";
  vi.mocked(api.searchThumb).mockResolvedValue("tvmaze-1.jpg");
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://search/${name}`);
  answer((type) => (type === "movie" ? here("imdb", found("movie", "imdb", "Hereditary"), found("movie", "imdb", "Midsommar")) : type === "series" ? reply("tvmaze", found("series", "tvmaze", "Hereditary", 2018, url)) : NONE));
  vi.mocked(api.catalogThumb).mockImplementation(async (_type, _source, code) => (code === "imdb-Midsommar" ? "code-1.jpg" : null));
  await typeText("hereditary");
  await enter();
  const drawn = await open("Hereditary");
  expect(drawn.querySelector(".drawn")).toBeTruthy();
  const pictured = await open("Hereditary", "Series, 2018");
  await vi.waitFor(() => expect(pictured.querySelector("img")?.getAttribute("src")).toBe("asset://search/tvmaze-1.jpg"));
  await vi.waitFor(async () => expect((await open("Midsommar")).querySelector("img")?.getAttribute("src")).toBe("asset://search/code-1.jpg"));
  expect(drawn.querySelector("img")).toBeNull(); // nobody gave one: the drawn cover stays
  expect(vi.mocked(api.catalogThumb).mock.calls).toEqual([["movie", "imdb", "imdb-Hereditary"], ["movie", "imdb", "imdb-Midsommar"]]);
  expect(vi.mocked(api.searchThumb).mock.calls).toEqual([["tvmaze", url]]);
});

test("the_covers_of_a_catalog_row_come_in_one_call_when_a_source_gives_them_so", async () => {
  app.settings = { ...app.settings, menu_types: app.settings.menu_types.map((x) => (x.key === "game" ? { ...x, shown: true } : x)) };
  const url = "https://t.vndb.org/cv.t/12/1.jpg";
  vi.mocked(api.catalogPictures).mockResolvedValue({ "vndb-Snow Harbor": url });
  vi.mocked(api.searchThumb).mockResolvedValue("vndb-1.jpg");
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://search/${name}`);
  answer(() => here("vndb", found("game", "vndb", "Snow Harbor"), found("game", "vndb", "Red Cellar")));
  app.search.type = "game";
  await typeText("harbor");
  await enter();
  await vi.waitFor(async () => expect((await open("Snow Harbor", "Game, 2018")).querySelector("img")?.getAttribute("src")).toBe("asset://search/vndb-1.jpg"));
  expect((await open("Red Cellar", "Game, 2018")).querySelector(".drawn")).toBeTruthy();
  expect(vi.mocked(api.catalogPictures).mock.calls).toEqual([["game", "vndb", ["vndb-Snow Harbor", "vndb-Red Cellar"]]]);
  expect(screen.getByText("Visual novels were searched on this computer.")).toBeTruthy();
});

// Each type asks every ready Source, one after the other, each in a row of its own.

test("each_type_asks_the_next_ready_source_and_shows_its_own_row", async () => {
  answer(() => here("imdb", found("movie", "imdb", "Hereditary")), () => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  const movies = await region("movie");
  await within(movies).findByText("TMDB · 1 result");
  expect(within(movies).getByText("IMDb, on this computer · 1 result")).toBeTruthy();
  expect(within(movies).getAllByRole("list").map((l) => l.getAttribute("aria-label"))).toEqual([t.found.here(t.types.movie.many, "IMDb"), t.found.section(t.types.movie.many, "TMDB")]);
  expect(vi.mocked(api.searchSources).mock.calls).toEqual([
    ["movie", "hereditary", []],
    ["movie", "hereditary", ["catalog:imdb"]],
    ["movie", "hereditary", ["catalog:imdb", "tmdb"]],
  ]);
  expect(screen.getByText("Movies were searched on this computer. For movies, the text was sent to TMDB.")).toBeTruthy();
});

test("every_ready_source_is_asked_in_turn_each_passing_over_all_the_ones_before", async () => {
  const order = ["myanimelist", "kitsu", "mangadex"];
  vi.mocked(api.searchSources).mockImplementation(async (_type, _text, skip = []) => {
    const next = order.find((s) => !skip.includes(s));
    return next ? reply(next, found("anime", next, `By ${next}`)) : NONE; // a live answer names only itself in `asked`
  });
  app.search.type = "anime";
  await typeText("frieren");
  await enter();
  for (const s of order) expect(await screen.findByText(`By ${s}`, { selector: "b" })).toBeTruthy();
  await vi.waitFor(() => expect(vi.mocked(api.searchSources).mock.calls.map(([, , skip]) => skip)).toEqual([[], ["myanimelist"], ["myanimelist", "kitsu"], order]));
  await vi.waitFor(() => expect(document.querySelectorAll(".found .row").length).toBe(3));
});

test("a_failed_first_source_asks_no_second", async () => {
  answer(
    () => {
      throw new Error("TMDB could not be searched online. The site did not answer.");
    },
    () => reply("tmdb", found("movie", "tmdb", "Hereditary")),
  );
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await screen.findByText("TMDB could not be searched online. The site did not answer.");
  await new Promise((r) => setTimeout(r, 10));
  expect(api.searchSources).toHaveBeenCalledTimes(1);
});

test("a_slow_or_failing_second_source_leaves_the_first_row_as_it_is", async () => {
  let fail!: (e: Error) => void;
  answer(() => here("imdb", found("movie", "imdb", "Hereditary")), () => new Promise((_, no) => (fail = no)));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  const movies = await region("movie");
  await within(movies).findByText("Hereditary", { selector: "b" });
  expect(within(movies).getByText(t.found.busy("movies"))).toBeTruthy(); // the next row waits for its answer
  await vi.waitFor(() => expect(fail).toBeTruthy());
  fail(new Error("TMDB could not be searched online. The site did not answer."));
  expect((await within(movies).findByText("TMDB could not be searched online. The site did not answer.")).closest("[role=status]")).toBeTruthy();
  expect(within(movies).getByText("IMDb, on this computer · 1 result")).toBeTruthy();
  expect(within(movies).getAllByText("Hereditary", { selector: "b" }).length).toBe(1);
  // Its own Try again asks only the next Source again, with the same skip.
  answer(() => here("imdb"), () => reply("tmdb", found("movie", "tmdb", "Midsommar")));
  await fireEvent.click(within(movies).getByRole("button", { name: t.found.retry }));
  await within(movies).findByText("Midsommar", { selector: "b" });
  await vi.waitFor(() => expect(vi.mocked(api.searchSources).mock.calls.slice(-2).map(([, , skip]) => skip)).toEqual([["catalog:imdb"], ["catalog:imdb", "tmdb"]]));
  expect(within(movies).getByText("Hereditary", { selector: "b" })).toBeTruthy();
  await vi.waitFor(() => expect(document.activeElement).toBe(document.getElementById("found-movie")));
});

test("a_second_reply_from_an_old_search_is_dropped", async () => {
  let late!: (r: SearchReply) => void;
  answer(() => reply("tmdb", found("movie", "tmdb", "Old")), () => new Promise((r) => (late = r)));
  app.search.type = "movie";
  await typeText("old");
  await enter();
  await screen.findByText("Old", { selector: "b" });
  await vi.waitFor(() => expect(late).toBeTruthy());
  answer(() => reply("tmdb", found("movie", "tmdb", "Fresh")));
  await typeText("new");
  await enter();
  expect(await screen.findByText("Fresh", { selector: "b" })).toBeTruthy();
  late(reply("imdb", found("movie", "imdb", "Stale")));
  await new Promise((r) => setTimeout(r, 10));
  expect(screen.queryByText("Stale", { selector: "b" })).toBeNull();
  expect(screen.queryByText("Old", { selector: "b" })).toBeNull();
});

test("no_next_source_is_asked_once_the_screen_is_gone", async () => {
  let first!: (r: SearchReply) => void;
  answer(() => new Promise((r) => (first = r)), () => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await vi.waitFor(() => expect(first).toBeTruthy());
  go({ screen: "library" });
  view.unmount();
  first(here("imdb", found("movie", "imdb", "Hereditary")));
  await new Promise((r) => setTimeout(r, 10));
  expect(api.searchSources).toHaveBeenCalledTimes(1);
});

test("no_next_source_is_asked_for_a_text_that_was_changed", async () => {
  let first!: (r: SearchReply) => void;
  answer(() => new Promise((r) => (first = r)), () => reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await vi.waitFor(() => expect(first).toBeTruthy());
  await typeText("hereditar"); // no Enter: nobody will see this search's rows
  first(here("imdb", found("movie", "imdb", "Hereditary")));
  await new Promise((r) => setTimeout(r, 10));
  expect(api.searchSources).toHaveBeenCalledTimes(1);
});

test("a_long_list_groups_its_thousands", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(Array.from({ length: 1001 }, (_, i) => card(`Dune ${i}`)));
  await start();
  app.search.type = "movie";
  await typeText("dune");
  expect(screen.getByRole("heading", { level: 2, name: "In your list 1,001" })).toBeTruthy();
  await vi.waitFor(() => expect(app.said).toBe("1,001 in your list."));
  await enter();
  expect(await screen.findByRole("button", { name: "See all 1,001 works" })).toBeTruthy();
});

// Bookmark and Add to list, on the covers of a row, with Undo.

const NEW = { id: 7, existing: false, missed: [] };
const act = (name: string) => screen.getByRole("button", { name });
const actions = (title: string) => ({ bookmark: () => act(t.found.bookmark(title)), add: () => act(t.found.addTo(title)), change: () => act(t.found.changeOf(title)) });
const hereditary = actions("Hereditary");
/** A search for movies whose answer is these results. */
async function results(...list: Found[]) {
  answer(() => reply("tmdb", ...list));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await open(list[0].title, `Movie, ${list[0].year}`);
}
/** What the list reads once the add is done. */
const listed = (...over: Parameters<typeof card>[1][]) => vi.mocked(api.listWorks).mockResolvedValue(over.map((o) => card("Hereditary", { year: 2018, ...o })));
/** As the notice's Undo button does: it has the focus and goes with the notice, then Undo runs. */
async function undo() {
  const run = app.toast!.undo!;
  (document.activeElement as HTMLElement | null)?.blur();
  app.toast = null;
  await run();
}
/** Opens the status menu of a cover from its button, which a click leaves with the focus, and picks a status in it. */
async function pick(button: HTMLElement, status: string) {
  await new Promise((r) => setTimeout(r)); // an add before it has read the list again: the menu does not open during one
  button.focus();
  await fireEvent.click(button);
  await fireEvent.click(within(screen.getByRole("menu")).getByRole("menuitemradio", { name: status }));
}

test("bookmark_adds_as_planned_with_undo_and_focus_goes_to_change_status", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  const bookmark = hereditary.bookmark();
  expect(bookmark.getAttribute("title")).toBe("Bookmark: add as Planned");
  expect(hereditary.add().getAttribute("title")).toBe("Add to list");
  bookmark.focus();
  await fireEvent.click(bookmark);
  await vi.waitFor(() => expect(app.toast?.text).toBe("Bookmarked: Hereditary is in Planned."));
  expect(app.toast?.undo).toBeTypeOf("function");
  expect(api.addFromSource).toHaveBeenCalledWith("movie", "tmdb", "tmdb-Hereditary");
  expect(api.setStatus).not.toHaveBeenCalled();
  await vi.waitFor(() => expect(document.activeElement).toBe(hereditary.change()));
  expect(hereditary.change().dataset.act).toBe("status");
  expect(hereditary.change().getAttribute("title")).toBe("Change status");
  expect(screen.queryByRole("button", { name: t.found.bookmark("Hereditary") })).toBeNull();
  expect(app.route).toEqual({ screen: "search" });
});

test("undo_deletes_only_the_work_just_added_and_focus_returns_to_bookmark", async () => {
  await results(found("movie", "tmdb", "Hereditary"), found("movie", "tmdb", "Midsommar", 2019), found("movie", "tmdb", "Talk to Me", 2023));
  const midsommar = actions("Midsommar");
  vi.mocked(api.addFromSource).mockResolvedValueOnce(NEW).mockResolvedValueOnce({ ...NEW, id: 8 });
  listed({ id: 7, status: "planned" });
  await fireEvent.click(hereditary.bookmark());
  await vi.waitFor(() => expect(hereditary.change()).toBeTruthy());
  vi.mocked(api.listWorks).mockResolvedValue([card("Hereditary", { id: 7, status: "planned", year: 2018 }), card("Midsommar", { id: 8, status: "planned", year: 2019 })]);
  await fireEvent.click(midsommar.bookmark());
  await vi.waitFor(() => expect(midsommar.change()).toBeTruthy());
  await new Promise((r) => setTimeout(r)); // the covers are done with the focus after their adds: an undo leaves alone a focus put somewhere
  vi.mocked(api.deleteWork).mockResolvedValue();
  listed({ id: 7, status: "planned" });
  await undo();
  expect(vi.mocked(api.deleteWork).mock.calls).toEqual([[8]]);
  expect(app.toast).toEqual({ kind: "notice", text: "Undone." });
  await vi.waitFor(() => expect(document.activeElement).toBe(midsommar.bookmark()));
  expect(hereditary.change()).toBeTruthy(); // the one added before stays
  // SQLite gives the id of the deleted work to the next one: the cover that was undone is a result again, not that work.
  vi.mocked(api.addFromSource).mockResolvedValueOnce({ ...NEW, id: 8 });
  vi.mocked(api.listWorks).mockResolvedValue([card("Hereditary", { id: 7, status: "planned", year: 2018 }), card("Talk to Me", { id: 8, status: "planned", year: 2023 })]);
  await fireEvent.click(actions("Talk to Me").bookmark());
  await vi.waitFor(() => expect(actions("Talk to Me").change()).toBeTruthy());
  expect(midsommar.bookmark()).toBeTruthy();
  expect(screen.queryByRole("button", { name: t.found.changeOf("Midsommar") })).toBeNull();
});

test("add_to_list_sets_the_chosen_status_after_adding", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  vi.mocked(api.setStatus).mockResolvedValue({} as Work);
  listed({ id: 7, status: "finished" });
  const add = hereditary.add();
  expect(add.dataset.act).toBe("status");
  expect(add.getAttribute("aria-haspopup")).toBe("menu");
  expect(add.getAttribute("aria-expanded")).toBe("false");
  add.focus();
  await fireEvent.click(add);
  const menu = screen.getByRole("menu", { name: "Add Hereditary as" });
  expect(add.getAttribute("aria-expanded")).toBe("true");
  expect(within(menu).getByText("Add as")).toBeTruthy();
  expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: "Planned" }));
  await fireEvent.click(within(menu).getByRole("menuitemradio", { name: statusName("finished", "movie") }));
  // P21: the menu closes and the focus is back on its button.
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(add);
  await vi.waitFor(() => expect(app.toast?.text).toBe("Hereditary added as Watched."));
  expect(app.toast?.undo).toBeTypeOf("function");
  expect(api.setStatus).toHaveBeenCalledWith(7, "finished");
  expect(vi.mocked(api.addFromSource).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(api.setStatus).mock.invocationCallOrder[0]);
  await vi.waitFor(() => expect(add.getAttribute("aria-label")).toBe(t.found.changeOf("Hereditary")));
  expect(document.activeElement).toBe(add);
});

test("a_work_that_was_already_there_says_so_with_no_undo", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 3, existing: true, missed: [] });
  await fireEvent.click(hereditary.bookmark());
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.already("Hereditary")));
  expect(app.toast?.undo).toBeUndefined();
  app.toast = null;
  await pick(hereditary.add(), statusName("finished", "movie"));
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "notice", text: t.found.already("Hereditary") })); // and no Undo
  expect(api.addFromSource).toHaveBeenCalledTimes(2);
  expect(api.setStatus).not.toHaveBeenCalled();
  expect(api.deleteWork).not.toHaveBeenCalled();
});

test("a_bookmarked_work_shows_once_with_its_status", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  await fireEvent.click(hereditary.bookmark());
  await vi.waitFor(() => expect(hereditary.change()).toBeTruthy());
  expect(screen.queryByRole("list", { name: t.search.inList })).toBeNull();
  const row = screen.getByRole("list", { name: t.found.section(t.types.movie.many, "TMDB") });
  const cover = covers(row)[0];
  expect(cover.dataset.work).toBe("7");
  expect(document.querySelectorAll("[data-work]").length).toBe(1);
  expect(cover.querySelector<HTMLElement>(".state")?.title).toBe("Planned");
  await fireEvent.click(cover);
  expect(app.route).toEqual({ screen: "work", id: 7 });
  expect(api.addFromSource).toHaveBeenCalledTimes(1);
});

test("a_failed_bookmark_says_why_and_keeps_the_focus_on_the_cover", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockRejectedValue(new Error("TMDB did not answer."));
  const bookmark = hereditary.bookmark();
  bookmark.focus();
  await fireEvent.click(bookmark);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "TMDB did not answer." }));
  expect(document.activeElement).toBe(bookmark);
  expect(bookmark.isConnected).toBe(true);
  // The same from the menu: the focus is on its button.
  app.toast = null;
  await pick(hereditary.add(), "Planned");
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "TMDB did not answer." }));
  expect(document.activeElement).toBe(hereditary.add());
  expect(api.setStatus).not.toHaveBeenCalled();
});

test("a_source_that_did_not_answer_is_named_and_undo_still_works", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue({ ...NEW, missed: ["mdblist"] });
  listed({ id: 7, status: "planned" });
  await fireEvent.click(hereditary.bookmark());
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.missed("MDBList")));
  vi.mocked(api.deleteWork).mockResolvedValue();
  listed();
  await undo();
  expect(api.deleteWork).toHaveBeenCalledWith(7);
  await vi.waitFor(() => expect(document.activeElement).toBe(hereditary.bookmark()));
});

test("change_status_of_a_work_in_the_list_has_no_undo", async () => {
  listed({ id: 5, status: "planned" });
  await start();
  await results(found("movie", "tmdb", "Midsommar", 2019));
  const row = screen.getByRole("list", { name: t.search.inList });
  expect(within(row).queryByRole("button", { name: t.found.bookmark("Hereditary") })).toBeNull();
  const change = within(row).getByRole("button", { name: t.found.changeOf("Hereditary") });
  vi.mocked(api.setStatus).mockResolvedValue({} as Work);
  change.focus();
  await fireEvent.click(change);
  const menu = screen.getByRole("menu", { name: "Status of Hereditary" });
  expect(within(menu).getByText("Change status")).toBeTruthy();
  expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: "Planned", checked: true }));
  listed({ id: 5, status: "finished" });
  await fireEvent.click(within(menu).getByRole("menuitemradio", { name: "Watched" }));
  await vi.waitFor(() => expect(app.toast?.text).toBe("Hereditary: Watched."));
  expect(app.toast?.undo).toBeUndefined();
  expect(api.setStatus).toHaveBeenCalledWith(5, "finished");
  expect(api.addFromSource).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(change);
  await vi.waitFor(() => expect(covers(row)[0].querySelector<HTMLElement>(".state")?.title).toBe("Watched"));
});

test("the_actions_follow_the_row_focus", async () => {
  await results(found("movie", "tmdb", "Hereditary"), found("movie", "tmdb", "Midsommar", 2019));
  const midsommar = actions("Midsommar");
  const [first, second] = covers(screen.getByRole("list", { name: t.found.section(t.types.movie.many, "TMDB") }));
  const tabs = () => [first, hereditary.bookmark(), hereditary.add(), second, midsommar.bookmark(), midsommar.add()].map((e) => e.tabIndex);
  expect(tabs()).toEqual([0, 0, 0, -1, -1, -1]);
  first.focus();
  await fireEvent.keyDown(first, { key: "ArrowRight" });
  expect(document.activeElement).toBe(second);
  expect(tabs()).toEqual([-1, -1, -1, 0, 0, 0]);
});

test("two clicks on Bookmark add it once, so the notice keeps its Undo", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  let done!: (a: typeof NEW) => void;
  vi.mocked(api.addFromSource).mockReturnValue(new Promise((r) => (done = r)));
  listed({ id: 7, status: "planned" });
  await fireEvent.click(hereditary.bookmark());
  await fireEvent.click(hereditary.bookmark());
  done(NEW);
  await vi.waitFor(() => expect(hereditary.change()).toBeTruthy());
  expect(api.addFromSource).toHaveBeenCalledTimes(1);
  expect(app.toast?.undo).toBeTypeOf("function");
});

// Fix round 1.

/** Bookmarks a cover from its button, which a click leaves with the focus, and waits for the focus on its Change status. */
async function bookmarkFrom(cover: ReturnType<typeof actions>) {
  cover.bookmark().focus();
  await fireEvent.click(cover.bookmark());
  await vi.waitFor(() => expect(document.activeElement).toBe(cover.change()));
}

test("a failed undo says why and puts the focus on the change status of the work still there", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  await bookmarkFrom(hereditary);
  vi.mocked(api.deleteWork).mockRejectedValue(new Error("The list could not be read or saved. Details: x."));
  await undo();
  expect(app.toast).toEqual({ kind: "error", text: "The list could not be read or saved. Details: x." });
  await vi.waitFor(() => expect(document.activeElement).toBe(hereditary.change()));
});

test("an undo after the cover went away puts the focus in the search field", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  await bookmarkFrom(hereditary);
  await typeText("hereditary 2"); // more text: the rows of the last search are gone
  vi.mocked(api.deleteWork).mockResolvedValue();
  listed();
  await undo();
  expect(api.deleteWork).toHaveBeenCalledWith(7);
  await vi.waitFor(() => expect(document.activeElement).toBe(field()));
});

test("while the list is read again after an undo, the work does not show in your list", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  await bookmarkFrom(hereditary);
  const said = app.said;
  let read!: (works: ReturnType<typeof card>[]) => void;
  vi.mocked(api.listWorks).mockImplementation(() => new Promise((r) => (read = r))); // `read` is set once the list is asked for
  vi.mocked(api.deleteWork).mockResolvedValue();
  const undone = undo();
  await vi.waitFor(() => expect(read).toBeTruthy());
  await tick();
  expect(screen.queryByRole("list", { name: t.search.inList })).toBeNull();
  expect(app.said).toBe(said);
  read([]);
  await undone;
  await vi.waitFor(() => expect(app.said).toBe(t.search.count(0)));
});

test("a status that could not be saved still shows the work that was added, as it is", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  vi.mocked(api.setStatus).mockRejectedValue(new Error("The list could not be read or saved. Details: x."));
  listed({ id: 7, status: "planned" });
  await pick(hereditary.add(), statusName("finished", "movie"));
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "The list could not be read or saved. Details: x." }));
  await vi.waitFor(() => expect(hereditary.change()).toBeTruthy());
  const row = screen.getByRole("list", { name: t.found.section(t.types.movie.many, "TMDB") });
  expect(covers(row)[0].querySelector<HTMLElement>(".state")?.title).toBe("Planned");
  expect(screen.queryByRole("button", { name: t.found.bookmark("Hereditary") })).toBeNull();
});

test("the menu does not open while an add is running", async () => {
  await results(found("movie", "tmdb", "Hereditary"));
  let done!: (a: typeof NEW) => void;
  vi.mocked(api.addFromSource).mockReturnValue(new Promise((r) => (done = r)));
  listed({ id: 7, status: "planned" });
  await fireEvent.click(hereditary.bookmark());
  await fireEvent.click(hereditary.add());
  expect(screen.queryByRole("menu")).toBeNull();
  expect(hereditary.add().getAttribute("aria-expanded")).toBe("false");
  done(NEW);
  await vi.waitFor(() => expect(hereditary.change()).toBeTruthy());
});

test("an undo leaves the focus where the person put it while the delete ran", async () => {
  await results(found("movie", "tmdb", "Hereditary"), found("movie", "tmdb", "Midsommar", 2019));
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  listed({ id: 7, status: "planned" });
  await bookmarkFrom(hereditary);
  let deleted!: () => void;
  vi.mocked(api.deleteWork).mockReturnValue(new Promise<void>((r) => (deleted = r)));
  listed();
  const undone = undo();
  const other = actions("Midsommar").bookmark();
  other.focus(); // a click on another cover while the work is deleted
  deleted();
  await undone;
  await tick();
  expect(api.deleteWork).toHaveBeenCalledWith(7);
  expect(document.activeElement).toBe(other);
});

// What a Source found that is already in the list: it shows in "In your list", also when only the Source knew the text as one of its titles.

const inList = () => screen.getByRole("list", { name: t.search.inList });
const names = (row: HTMLElement) => covers(row).map((c) => c.querySelector("b")?.textContent);
const heading = () => document.getElementById("in-list")?.textContent;
/** The list holds these works, and "Obsessão" is searched in movies: the first answer, then the next Source's. */
async function obsessao(works: ReturnType<typeof card>[], first: () => SearchReply | Promise<SearchReply>, next?: () => SearchReply | Promise<SearchReply>) {
  vi.mocked(api.listWorks).mockResolvedValue(works);
  await start();
  answer(first, next);
  app.search.type = "movie";
  await typeText("Obsessão");
  await enter();
}
/** An answer that comes when the test says so. */
function later() {
  let come!: (r: SearchReply) => void;
  const reply = new Promise<SearchReply>((r) => (come = r));
  return { reply: () => reply, come };
}

test("a_list_work_a_source_found_joins_in_your_list", async () => {
  const obsession = card("Obsession", { status: "in_progress" });
  const tmdb = later();
  await obsessao([card("Dune"), obsession], tmdb.reply);
  expect(await screen.findByText(t.search.none("Obsessão"))).toBeTruthy(); // the text alone finds nothing
  expect(screen.getByRole("region", { name: t.add.byHand })).toBeTruthy();
  tmdb.come(knows(reply("tmdb"), obsession.id));
  const row = await screen.findByRole("list", { name: t.search.inList });
  expect(names(row)).toEqual(["Obsession"]);
  expect(covers(row)[0].querySelector<HTMLElement>(".state")?.title).toBe(statusName("in_progress", "movie"));
  expect(heading()).toBe("In your list 1");
  expect(app.said).toBe("1 in your list.");
  expect(screen.queryByText(t.search.none("Obsessão"))).toBeNull();
  expect(screen.queryByRole("region", { name: t.add.byHand })).toBeNull(); // the form is open by itself only while the list has nothing
});

test("source_matches_come_after_text_matches_and_leave_with_a_new_text", async () => {
  const [compulsion, fatal, dune, obsession] = [card("Compulsion"), card("Obsessão Fatal"), card("Dune"), card("Obsession")];
  // Each Source knows two, one of them the same, and one that the text finds too.
  await obsessao([compulsion, fatal, dune, obsession], () => knows(here("imdb"), obsession.id, fatal.id), () => knows(reply("tmdb"), obsession.id, compulsion.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsessão Fatal", "Compulsion", "Obsession"])); // in the order of the list
  expect(heading()).toBe("In your list 3");
  await typeText("Obsessão f");
  expect([...document.querySelectorAll(".posters [data-work] b")].map((b) => b.textContent)).toEqual(["Obsessão Fatal"]);
  expect(heading()).toBe("In your list 1");
  // Nor do they come back with a new search that finds others.
  answer(() => reply("tmdb"));
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  expect(names(inList())).toEqual(["Obsessão Fatal"]);
});

test("a_work_added_here_is_not_repeated_in_your_list", async () => {
  const tmdb = later();
  await obsessao([], () => here("imdb", found("movie", "imdb", "Obsession")), tmdb.reply);
  const cover = actions("Obsession");
  await vi.waitFor(() => expect(cover.bookmark()).toBeTruthy());
  vi.mocked(api.addFromSource).mockResolvedValue(NEW);
  vi.mocked(api.listWorks).mockResolvedValue([card("Obsession", { id: 7, status: "planned" })]);
  await fireEvent.click(cover.bookmark());
  await vi.waitFor(() => expect(cover.change()).toBeTruthy());
  tmdb.come(knows(reply("tmdb"), 7)); // added before this Source answered
  await screen.findByText(t.found.onlyListed("TMDB"));
  expect(screen.queryByRole("list", { name: t.search.inList })).toBeNull();
  expect(heading()).toBe("In your list 1"); // it is in the list, and shown below
  expect(screen.getByText("Added from the results below.")).toBeTruthy();
  expect(document.querySelectorAll("[data-work]").length).toBe(1);
  expect(screen.getByRole("list", { name: t.found.here(t.types.movie.many, "IMDb") }).querySelector("[data-work='7']")).toBeTruthy();
});

test("a_listed_work_of_another_type_stays_out", async () => {
  const [anime, movie] = [card("Perfect Blue", { media_type: "anime" }), card("Obsession")];
  await obsessao([anime, movie], () => knows(reply("tmdb"), anime.id, movie.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsession"]));
  expect(heading()).toBe("In your list 1");
  app.search.type = "all";
  await enter();
  await vi.waitFor(() => expect(names(inList())).toEqual(["Perfect Blue", "Obsession"]));
  // Nor does one of a type that is turned off.
  app.settings = { ...app.settings, menu_types: app.settings.menu_types.map((x) => (x.key === "anime" ? { ...x, shown: false } : x)) };
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsession"]));
});

test("a_row_that_found_only_listed_works_says_so", async () => {
  const obsession = card("Obsession");
  await obsessao([obsession], () => knows(here("imdb"), obsession.id), () => knows(reply("tmdb"), obsession.id));
  const box = await screen.findByText("Everything found on TMDB was already in your list.");
  expect(box.closest("[role=status]")).toBeTruthy();
  expect(box.classList.contains("nothing")).toBe(true);
  expect(box.querySelector("path")?.getAttribute("d")).toBe(PATHS.live);
  const local = screen.getByText("Everything found on IMDb, on this computer, was already in your list.");
  expect(local.querySelector("path")?.getAttribute("d")).toBe(PATHS.here);
  expect(screen.queryByText(t.found.nothing("TMDB"))).toBeNull();
  expect(screen.queryByText(t.found.nothing("IMDb", true))).toBeNull();
});

test("a late answer to an older search brings no work into your list", async () => {
  const obsession = card("Obsession");
  const old = later();
  await obsessao([obsession], old.reply);
  await vi.waitFor(() => expect(api.searchSources).toHaveBeenCalledTimes(1));
  answer(() => reply("tmdb"));
  await typeText("Dune");
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  old.come(knows(reply("tmdb"), obsession.id));
  await new Promise((r) => setTimeout(r, 10));
  expect(api.searchSources).toHaveBeenCalledTimes(3); // the old ask, then the new one and its next Source
  expect(heading()).toBe("In your list 0");
  expect(screen.getByText(t.search.none("Dune"))).toBeTruthy();
});

test("a work that joins before the focused cover leaves it the focus and the tab stop", async () => {
  const [compulsion, obsession] = [card("Compulsion"), card("Obsession")];
  const tmdb = later();
  await obsessao([compulsion, obsession], () => knows(here("imdb"), obsession.id), tmdb.reply);
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsession"]));
  const [cover] = covers(inList());
  cover.focus();
  tmdb.come(knows(reply("tmdb"), compulsion.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Compulsion", "Obsession"]));
  expect(document.activeElement).toBe(cover);
  expect(covers(inList()).map((c) => c.tabIndex)).toEqual([-1, 0]);
  expect(within(inList()).getByRole("button", { name: t.found.changeOf("Obsession") }).tabIndex).toBe(0); // Tab goes on to its own buttons
  await fireEvent.keyDown(cover, { key: "ArrowLeft" });
  expect(document.activeElement).toBe(covers(inList())[0]);
  expect(covers(inList()).map((c) => c.tabIndex)).toEqual([0, -1]);
});

test("the works that the Sources found are always in the row, so one that joins pushes no focused cover out", async () => {
  const texts = (n: number) => Array.from({ length: n }, (_, i) => card(`Obsessão ${i}`));
  const [compulsion, obsession] = [card("Compulsion"), card("Obsession")];
  const tmdb = later();
  await obsessao([compulsion, obsession, ...texts(19)], () => knows(here("imdb"), obsession.id), tmdb.reply);
  await vi.waitFor(() => expect(covers(inList()).length).toBe(20));
  const last = covers(inList())[19];
  last.focus();
  tmdb.come(knows(reply("tmdb"), compulsion.id));
  await vi.waitFor(() => expect(names(inList()).slice(19)).toEqual(["Compulsion", "Obsession"]));
  expect(document.activeElement).toBe(last);
  expect(heading()).toBe("In your list 21");
  expect(screen.queryByRole("button", { name: "See all 21 works" })).toBeNull(); // all 21 are in the row
  // With more than a row that the text finds, See all counts and shows every one.
  await obsessao([compulsion, obsession, ...texts(21)], () => knows(reply("tmdb"), obsession.id));
  await vi.waitFor(() => expect(names(inList()).slice(19)).toEqual(["Obsessão 19", "Obsession"]));
  expect(heading()).toBe("In your list 22");
  await fireEvent.click(screen.getByRole("button", { name: "See all 22 works" }));
  const all = [...document.querySelectorAll(".posters [data-work] b")].map((b) => b.textContent);
  expect([all.length, all[0], all[21]]).toEqual([22, "Obsessão 0", "Obsession"]); // the same order as the row
});

test("a status change that moves its cover to the start of your list keeps the focus on its button", async () => {
  const [a, b, c] = [card("Compulsion"), card("Obsession"), card("Possession", { status: "planned" })];
  await obsessao([a, b, c], () => knows(reply("tmdb"), a.id, b.id, c.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Compulsion", "Obsession", "Possession"]));
  const { change } = actions("Possession");
  vi.mocked(api.setStatus).mockResolvedValue({} as Work);
  vi.mocked(api.listWorks).mockResolvedValue([{ ...c, status: "finished" }, a, b]); // Rust puts first what changed last
  await pick(change(), "Watched");
  await vi.waitFor(() => expect(names(inList())).toEqual(["Possession", "Compulsion", "Obsession"]));
  await vi.waitFor(() => expect(document.activeElement).toBe(change()));
  expect(app.toast?.text).toBe("Possession: Watched.");
});

test("a status change that ends on another screen leaves the focus there alone", async () => {
  const obsession = card("Obsession", { status: "planned" });
  await obsessao([obsession], () => knows(reply("tmdb"), obsession.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsession"]));
  let saved!: (w: Work) => void;
  vi.mocked(api.setStatus).mockReturnValue(new Promise((r) => (saved = r)));
  await pick(actions("Obsession").change(), "Watched");
  await vi.waitFor(() => expect(api.setStatus).toHaveBeenCalled());
  app.route = { screen: "progress" };
  (document.activeElement as HTMLElement).blur();
  saved({} as Work);
  await vi.waitFor(() => expect(api.listWorks).toHaveBeenCalledTimes(3)); // the two starts, then after the change
  await new Promise((r) => setTimeout(r, 10));
  expect(document.activeElement).toBe(document.body);
});

test("a work that joins late does not close the form the person is in", async () => {
  const obsession = card("Obsession");
  const tmdb = later();
  await obsessao([obsession], tmdb.reply);
  const title = document.querySelector<HTMLInputElement>("form [name=title]")!;
  title.focus();
  tmdb.come(knows(reply("tmdb"), obsession.id));
  await vi.waitFor(() => expect(names(inList())).toEqual(["Obsession"]));
  expect(title.isConnected).toBe(true);
  expect(document.activeElement).toBe(title);
});

// Show more: the next page of what a Source found.
const more = (r: SearchReply): SearchReply => ({ ...r, more: true });
const list = (...titles: string[]) => titles.map((x) => found("manga", "mangadex", x));
const moreButton = () => screen.queryByRole("button", { name: t.found.moreOf(t.types.manga.many, "MangaDex") });
/** Searches "one" in manga, where MangaDex answers these titles and has more. */
const searchManga = async (...titles: string[]) => {
  answer(() => more(reply("mangadex", ...list(...titles))));
  app.search.type = "manga";
  await typeText("one");
  await enter();
  await vi.waitFor(() => expect(moreButton()).toBeTruthy());
};
const titles = () => [...document.querySelectorAll(".found [data-i] b")].map((b) => b.textContent);

test("show_more_adds_the_next_page_without_repeats_and_focuses_the_first_new_cover", async () => {
  vi.mocked(api.listWorks).mockResolvedValue([card("Seventh", { id: 7, media_type: "manga" })]);
  await start();
  await searchManga("A", "B");
  expect(moreButton()!.textContent).toBe(t.found.more);
  let come!: (r: SearchReply) => void;
  vi.mocked(api.searchMore).mockReturnValueOnce(new Promise((r) => (come = r)));
  moreButton()!.focus();
  await fireEvent.click(moreButton()!);
  const busy = screen.getByRole("button", { name: t.found.adding });
  expect(busy.getAttribute("aria-disabled")).toBe("true");
  await fireEvent.click(busy); // a second press asks nothing
  expect(vi.mocked(api.searchMore).mock.calls).toEqual([["manga", "one", "mangadex", 2]]);
  come(more(knows(reply("mangadex", ...list("B", "C", "D")), 7)));
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B", "C", "D"]));
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("aria-label")).toMatch(/^C, /));
  expect(screen.getByText("MangaDex · 4 results")).toBeTruthy();
  expect(within(screen.getByRole("list", { name: t.search.inList })).getByText("Seventh", { selector: "b" })).toBeTruthy();
  // The last page: the button goes.
  vi.mocked(api.searchMore).mockResolvedValueOnce(reply("mangadex", ...list("E")));
  await fireEvent.click(moreButton()!);
  await vi.waitFor(() => expect(titles()).toHaveLength(5));
  expect(api.searchMore).toHaveBeenLastCalledWith("manga", "one", "mangadex", 3);
  expect(moreButton()).toBeNull();
  expect(app.toast).toBeNull();
});

test("a_page_with_nothing_new_says_so_and_the_focus_stays_in_the_row", async () => {
  await searchManga("A");
  vi.mocked(api.searchMore).mockResolvedValueOnce(more(reply("mangadex", ...list("A"))));
  moreButton()!.focus();
  await fireEvent.click(moreButton()!);
  expect((await screen.findByText(t.found.noNew("MangaDex"))).closest("[role=status]")).toBeTruthy();
  expect(document.activeElement).toBe(moreButton());
  vi.mocked(api.searchMore).mockResolvedValueOnce(reply("mangadex"));
  await fireEvent.click(moreButton()!);
  expect(screen.queryByText(t.found.noNew("MangaDex"))).toBeNull(); // each press starts over
  await screen.findByText(t.found.noMore("MangaDex"));
  expect(moreButton()).toBeNull();
  expect(document.activeElement?.id).toBe("found-manga");
  expect(titles()).toEqual(["A"]);
});

test("a_page_that_fails_keeps_the_row_and_says_why", async () => {
  await searchManga("A");
  app.toast = { kind: "notice", text: "Bookmarked", undo: () => {} };
  vi.mocked(api.searchMore).mockRejectedValueOnce("MangaDex did not answer in time.");
  moreButton()!.focus();
  await fireEvent.click(moreButton()!);
  expect((await screen.findByText("MangaDex did not answer in time.")).closest(".row")).toBeTruthy();
  expect(app.toast?.undo).toBeTruthy(); // the Undo of a Bookmark stays
  expect(titles()).toEqual(["A"]);
  expect(document.activeElement).toBe(moreButton());
  // The same page is asked again.
  vi.mocked(api.searchMore).mockResolvedValueOnce(reply("mangadex", ...list("B")));
  await fireEvent.click(moreButton()!);
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B"]));
  expect(vi.mocked(api.searchMore).mock.calls.map((c) => c[3])).toEqual([2, 2]);
  expect(screen.queryByText("MangaDex did not answer in time.")).toBeNull();
});

test("a_page_that_comes_after_the_person_left_is_dropped_and_back_finds_a_working_button", async () => {
  await searchManga("A");
  let come!: (r: SearchReply) => void;
  vi.mocked(api.searchMore).mockReturnValueOnce(new Promise((r) => (come = r)));
  await fireEvent.click(moreButton()!);
  go({ screen: "home" });
  view.unmount();
  come(more(reply("mangadex", ...list("B"))));
  await settled();
  back();
  render(Search);
  await vi.waitFor(() => expect(moreButton()).toBeTruthy());
  expect(moreButton()!.getAttribute("aria-disabled")).toBeNull();
  expect(titles()).toEqual(["A"]);
  vi.mocked(api.searchMore).mockResolvedValueOnce(reply("mangadex", ...list("B")));
  await fireEvent.click(moreButton()!);
  await vi.waitFor(() => expect(titles()).toEqual(["A", "B"]));
});

test("a_first_page_that_was_all_in_the_list_still_offers_the_next", async () => {
  answer(() => more(knows(reply("mangadex"), 3)));
  app.search.type = "manga";
  await typeText("one");
  await enter();
  expect(await screen.findByText(t.found.onlyListed("MangaDex"))).toBeTruthy();
  vi.mocked(api.searchMore).mockResolvedValueOnce(reply("mangadex", ...list("B")));
  await fireEvent.click(moreButton()!);
  await vi.waitFor(() => expect(titles()).toEqual(["B"]));
});

test("a_first_page_with_nothing_to_show_does_not_say_that_nothing_was_found", async () => {
  answer(() => more(reply("mangadex")));
  app.search.type = "manga";
  await typeText("one");
  await enter();
  expect(await screen.findByText(t.found.noneYet("MangaDex"))).toBeTruthy();
  expect(screen.queryByText(t.found.nothing("MangaDex"))).toBeNull();
});

/** TMDB as Rust tells it: it needs a key, and serves movies. */
const tmdb = (over: Partial<SourceState> = {}) => ({ ...live("tmdb", ["movie"]), needs_key: true, ...over });

test("a_movie_row_of_imdb_says_why_it_has_no_pictures_and_opens_the_key_of_tmdb", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([tmdb()]);
  answer(() => here("imdb", found("movie", "imdb", "Obsession")));
  app.search.type = "movie";
  await typeText("obsession");
  await enter();
  expect(await screen.findByText(t.found.noPictures)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.found.openSources }));
  expect(app.route).toEqual({ screen: "settings", tab: "sources", source: "tmdb" });
});

test.each<[string, Partial<SourceState>, MediaType, boolean]>([
  ["a refused key", { key_saved: true, auth_failed: true }, "movie", true],
  ["a saved key", { key_saved: true }, "movie", false],
  ["TMDB off", { on: false }, "movie", false],
  ["series, which TVmaze completes", {}, "series", false],
])("the_sentence_on_pictures_with_%s", async (_, over, type, shown) => {
  vi.mocked(api.sourcesState).mockResolvedValue([tmdb(over)]);
  answer(() => here("imdb", found(type, "imdb", "Obsession")));
  app.search.type = type;
  await typeText("obsession");
  await enter();
  expect(await screen.findByText("Obsession", { selector: "b" })).toBeTruthy();
  await settled();
  await tick();
  expect(!!screen.queryByText(t.found.noPictures)).toBe(shown);
});
