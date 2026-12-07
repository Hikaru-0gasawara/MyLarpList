import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import TopBar from "../lib/parts/TopBar.svelte";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import type { Found, MediaType, SearchReply, SourceState } from "../lib/types";
import Search from "./Search.svelte";

vi.mock("../lib/api");

const live = (id: string, types: MediaType[]): SourceState => ({ id, types, needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false });
const found = (media_type: MediaType, source: string, title: string, year: number | null = 2018): Found => ({ source, code: `${source}-${title}`, media_type, title, year, creator: "", thumb: null, adult: false, anime_like: false });
const reply = (source: string | null, ...list: Found[]): SearchReply => ({ source, found: list });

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
  await vi.waitFor(() => expect(within(section).getByText(t.found.count(2, "TMDB")).getAttribute("aria-live")).toBe("polite"));
});
