import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import TopBar from "../lib/parts/TopBar.svelte";
import { card } from "../lib/test-works";
import { app, settled, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import type { Found, MediaType, SearchReply, SourceState } from "../lib/types";
import Search from "./Search.svelte";

vi.mock("../lib/api");

const live = (id: string, types: MediaType[]): SourceState => ({ id, types, needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false });
const found = (media_type: MediaType, source: string, title: string, year: number | null = 2018): Found => ({ source, code: `${source}-${title}`, media_type, title, year, creator: "", thumb: null, adult: false, anime_like: false });
const reply = (source: string | null, ...list: Found[]): SearchReply => ({ source, catalog: false, found: list });

const field = () => screen.getByLabelText(t.search.label) as HTMLInputElement;
const typeText = (text: string) => fireEvent.input(field(), { target: { value: text } });
const enter = () => { field().focus(); return fireEvent.keyDown(field(), { key: "Enter" }); };
const calls = () => vi.mocked(api.searchSources).mock.calls.map(([type]) => type).sort();

beforeEach(async () => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie", "series"]), live("tvmaze", ["series"]), live("openlibrary", ["book"])]);
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb"));
  await start();
  render(TopBar);
  render(Search);
});

test("typing_alone_asks_no_source", async () => {
  await typeText("hereditary");
  expect(await screen.findByText(t.found.hint)).toBeTruthy();
  expect(screen.getByRole("button", { name: t.found.button })).toBeTruthy();
  expect(api.searchSources).not.toHaveBeenCalled();
});

test("enter_asks_each_turned_on_type_with_a_source_once", async () => {
  vi.mocked(api.searchSources).mockImplementation(async (type) => (type === "series" ? reply("tvmaze", found("series", "tvmaze", "Hereditary")) : reply("tmdb")));
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  expect(calls()).toEqual(["book", "movie", "series"]); // anime and manga: no Source serves them
  expect(api.searchSources).toHaveBeenCalledWith("series", "hereditary");
  expect(screen.getByText(t.found.section(t.types.series.many, "TVmaze"))).toBeTruthy();
  expect(document.activeElement).toBe(field());
});

test("a type that was chosen asks only that type", async () => {
  app.search.type = "book";
  await typeText("dune");
  await fireEvent.click(await screen.findByRole("button", { name: t.found.button }));
  await vi.waitFor(() => expect(calls()).toEqual(["book"]));
});

test("a_failing_source_shows_its_sentence_and_try_again_asks_only_that_type", async () => {
  const sentence = "TVmaze could not be searched. The site did not answer.";
  vi.mocked(api.searchSources).mockImplementation(async (type) => {
    if (type === "series") throw new Error(sentence);
    return reply("tmdb");
  });
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText(sentence)).toBeTruthy();
  vi.mocked(api.searchSources).mockClear();
  vi.mocked(api.searchSources).mockResolvedValue(reply("tvmaze", found("series", "tvmaze", "Hereditary")));
  await fireEvent.click(screen.getByRole("button", { name: t.found.retry }));
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  expect(calls()).toEqual(["series"]);
  expect(screen.queryByText(sentence)).toBeNull();
});

test("no_ready_source_offers_to_open_sources", async () => {
  vi.mocked(api.searchSources).mockResolvedValue(reply(null));
  app.search.type = "book";
  await typeText("dune");
  await enter();
  expect(await screen.findByText(t.found.noSource(t.types.book.many.toLowerCase()))).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.found.openSources }));
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
});

test("nothing found names the Source", async () => {
  app.search.type = "movie";
  await typeText("zzz");
  await enter();
  expect(await screen.findByText(t.found.nothing("TMDB"))).toBeTruthy();
});

test("changing_the_text_after_a_search_shows_the_hint_not_the_old_results", async () => {
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText("Hereditary", { selector: "b" })).toBeTruthy();
  await typeText("hereditar");
  expect(await screen.findByText(t.found.hint)).toBeTruthy();
  expect(screen.queryByText("Hereditary", { selector: "b" })).toBeNull();
  expect(api.searchSources).toHaveBeenCalledTimes(1);
});

test("answers_for_an_older_search_are_ignored", async () => {
  let late!: (r: SearchReply) => void;
  vi.mocked(api.searchSources).mockImplementationOnce(() => new Promise((r) => (late = r)));
  app.search.type = "movie";
  await typeText("old");
  await enter();
  await vi.waitFor(() => expect(api.searchSources).toHaveBeenCalledTimes(1));
  await typeText("new");
  vi.mocked(api.searchSources).mockResolvedValueOnce(reply("tmdb", found("movie", "tmdb", "Fresh")));
  await enter();
  expect(await screen.findByText("Fresh", { selector: "b" })).toBeTruthy();
  late(reply("tmdb", found("movie", "tmdb", "Stale")));
  await new Promise((r) => setTimeout(r, 10));
  expect(screen.queryByText("Stale", { selector: "b" })).toBeNull();
  expect(screen.getByText("Fresh", { selector: "b" })).toBeTruthy();
});

async function addHereditary(added: { id: number; existing: boolean; missed: string[] }) {
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  vi.mocked(api.addFromSource).mockResolvedValue(added);
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await fireEvent.click(await screen.findByRole("button", { name: t.found.addLabel("Hereditary", 2018) }));
  await vi.waitFor(() => expect(api.addFromSource).toHaveBeenCalledWith("movie", "tmdb", "tmdb-Hereditary"));
}

test("a pending add does not hold the write queue", async () => {
  vi.mocked(api.addFromSource).mockReturnValue(new Promise(() => {}));
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  app.search.type = "movie";
  await typeText("hereditary");
  await enter();
  await fireEvent.click(await screen.findByRole("button", { name: t.found.addLabel("Hereditary", 2018) }));
  await vi.waitFor(() => expect(api.addFromSource).toHaveBeenCalled());
  await expect(Promise.race([settled().then(() => "settled"), new Promise((r) => setTimeout(() => r("held"), 50))])).resolves.toBe("settled");
});

test("add_opens_the_new_work", async () => {
  await addHereditary({ id: 7, existing: false, missed: [] });
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  expect(api.listWorks).toHaveBeenCalledTimes(2); // start() and the refresh
});

test("an_existing_work_opens_with_a_notice", async () => {
  await addHereditary({ id: 3, existing: true, missed: [] });
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 3 }));
  expect(app.toast).toEqual({ kind: "notice", text: t.found.already("Hereditary") });
});

test("missed_sources_are_named_in_the_notice", async () => {
  await addHereditary({ id: 7, existing: false, missed: ["tvmaze", "mdblist"] });
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.missed("TVmaze, MDBList")));
});

test("each section tells how many results came, politely", async () => {
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "A"), found("movie", "tmdb", "B")));
  app.search.type = "movie";
  await typeText("x");
  await enter();
  const section = await screen.findByRole("region", { name: new RegExp(t.types.movie.many) });
  await vi.waitFor(() => expect(within(section).getByText(t.found.count(2, "TMDB")).closest("[role=status]")).toBeTruthy());
});

test("try again puts the focus on the heading of that section", async () => {
  vi.mocked(api.searchSources).mockRejectedValueOnce(new Error("TMDB could not be searched. The site did not answer."));
  app.search.type = "movie";
  await typeText("x");
  await enter();
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  await fireEvent.click(await screen.findByRole("button", { name: t.found.retry }));
  await screen.findByText("Hereditary", { selector: "b" });
  await vi.waitFor(() => expect(document.activeElement?.tagName).toBe("H3"));
  expect(document.activeElement?.textContent).toContain("TMDB");
});

test("the error and the no-source sentences are in a live region that was there before them", async () => {
  vi.mocked(api.searchSources).mockImplementation(async (type) => {
    if (type === "movie") throw new Error("TMDB could not be searched. The site did not answer.");
    return reply(null);
  });
  await typeText("x");
  await enter();
  expect((await screen.findByText("TMDB could not be searched. The site did not answer.")).closest("[role=status]")).toBeTruthy();
  expect(screen.getAllByText(t.found.noSource("books"))[0].closest("[role=status]")).toBeTruthy();
});

test("a failed add puts the focus back on its button", async () => {
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
  vi.mocked(api.addFromSource).mockRejectedValue(new Error("TMDB did not answer."));
  app.search.type = "movie";
  await typeText("h");
  await enter();
  const add = await screen.findByRole("button", { name: t.found.addLabel("Hereditary", 2018) });
  await fireEvent.click(add);
  await vi.waitFor(() => expect(document.activeElement).toBe(add));
  expect((add as HTMLButtonElement).disabled).toBe(false);
});

test("in All, the old results go away at once and nothing serving a type says so", async () => {
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Hereditary")));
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

test("while the Sources are asked, the list shows six works and Show all reveals the rest", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(Array.from({ length: 8 }, (_, i) => card(`Dune ${i}`)));
  await start();
  app.search.type = "movie";
  await typeText("dune");
  expect(document.querySelectorAll("[data-work]").length).toBe(8);
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  expect(document.querySelectorAll("[data-work]").length).toBe(6);
  await fireEvent.click(screen.getByRole("button", { name: t.found.showAll(8) }));
  expect(document.querySelectorAll("[data-work]").length).toBe(8);
});

test("Show all puts the focus on the list heading, not the body", async () => {
  vi.mocked(api.listWorks).mockResolvedValue(Array.from({ length: 8 }, (_, i) => card(`Dune ${i}`)));
  await start();
  app.search.type = "movie";
  await typeText("dune");
  await enter();
  await screen.findByText(t.found.nothing("TMDB"));
  await fireEvent.click(screen.getByRole("button", { name: t.found.showAll(8) }));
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
  vi.mocked(api.searchSources).mockResolvedValue(reply("tmdb", found("movie", "tmdb", "Twin"), found("movie", "tmdb", "Twin")));
  app.search.type = "movie";
  await typeText("twin");
  await enter();
  await vi.waitFor(() => expect(screen.getAllByText("Twin", { selector: "b" }).length).toBe(2));
});

test("a_catalog_answer_is_labelled_on_this_computer", async () => {
  vi.mocked(api.searchSources).mockImplementation(async (type) =>
    type === "movie" ? { source: "imdb", catalog: true, found: [found("movie", "imdb", "Hereditary")] } : type === "book" ? { source: "openlibrary", catalog: true, found: [] } : reply("tmdb"));
  await typeText("hereditary");
  await enter();
  expect(await screen.findByText(t.found.here(t.types.movie.many, "IMDb"))).toBeTruthy();
  expect(screen.getByText(t.found.count(1, "IMDb", true))).toBeTruthy();
  expect(screen.getByText(t.found.nothing("Open Library", true))).toBeTruthy();
});

test("a_catalog_result_asks_for_no_thumbnail", async () => {
  vi.mocked(api.searchSources).mockResolvedValue({ source: "imdb", catalog: true, found: [found("movie", "imdb", "Hereditary")] });
  await typeText("hereditary");
  await enter();
  await screen.findAllByText("Hereditary", { selector: "b" });
  expect(api.searchThumb).not.toHaveBeenCalled();
});
