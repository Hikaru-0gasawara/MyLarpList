import { beforeEach, expect, test, vi } from "vitest";
import * as api from "./api";
import { filterWorks, noFilters, searchWorks } from "./library";
import { addResult, app, back, blankAdd, changeSettings, dropCollection, dropWork, fail, forward, go, inOrder, joinListed, notify, openAdd, openAdded, openTag, openTier, openTopic, openType, PAGE, refreshWorks, resetTiers, setSearch, setTab, settled, shownWorks, start } from "./state.svelte";
import { DEFAULTS, LIBRARY } from "./test-settings";
import { DUNE, HEREDITARY, POKEMON, SHINING, WORKS } from "./test-works";
import type { Found, Settings } from "./types";

vi.mock("./api");

beforeEach(async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.listWorks).mockReset().mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  await start();
});

const deferred = <T>() => {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((a, b) => ([resolve, reject] = [a, b]));
  return { promise, resolve, reject };
};
const work = (id: number) => ({ screen: "work", id }) as const;

test("the topics of the starting filters are never shared", async () => {
  expect(noFilters().topics).not.toBe(noFilters().topics);
  app.filters.topics.push("Horror");
  await start();
  expect(app.filters).toEqual({ type: "all", status: "all", topics: [], tags: [], tier: null, sort: "recent", view: "covers" });
});

test("a new start, such as a restore, draws the list from its first page", async () => {
  app.limit = 3 * PAGE;
  await start();
  expect(app.limit).toBe(PAGE);
});

test("Back restores type, status and topics, and keeps the order and the view of now", () => {
  app.filters = { type: "book", status: "planned", topics: ["Horror"], tags: ["DVD"], tier: null, sort: "recent", view: "covers" };
  openType("movie");
  app.filters.sort = "title";
  app.filters.view = "table";
  back();
  expect(app.filters).toEqual({ type: "book", status: "planned", topics: ["Horror"], tags: ["DVD"], tier: null, sort: "title", view: "table" });
});

test("an older list never replaces a newer one, even if it arrives later", async () => {
  const [first, second] = [deferred<typeof WORKS>(), deferred<typeof WORKS>()];
  vi.mocked(api.listWorks).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  const both = [refreshWorks(), refreshWorks()];
  second.resolve([DUNE]);
  await both[1];
  first.resolve([SHINING]);
  await both[0];
  expect(app.works).toEqual([DUNE]);
});

test("a list asked for before everything was read again does not replace it", async () => {
  const old = deferred<typeof WORKS>();
  vi.mocked(api.listWorks).mockReturnValueOnce(old.promise).mockResolvedValueOnce([DUNE]);
  const asked = refreshWorks();
  await start();
  old.resolve([SHINING]);
  await asked;
  expect(app.works).toEqual([DUNE]);
});

test("when the newest list fails, the one before it is still shown", async () => {
  const [first, second] = [deferred<typeof WORKS>(), deferred<typeof WORKS>()];
  vi.mocked(api.listWorks).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  const both = [refreshWorks(), refreshWorks()];
  second.reject("The list could not be read or saved. Details: x.");
  await both[1];
  first.resolve([SHINING]);
  await both[0];
  expect(app.works).toEqual([SHINING]);
  expect(app.toast?.kind).toBe("error");
});

test("a work that is gone leaves the history, and its page goes back", () => {
  app.filters.topics = ["Horror"];
  go(work(DUNE.id));
  setSearch("shining");
  go(work(SHINING.id));
  go(work(DUNE.id));
  dropWork(DUNE.id);
  expect(app.route).toEqual(work(SHINING.id));
  back();
  expect(app.route.screen).toBe("search");
  setSearch("");
  // The page of the work that is gone was here.
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
});

test("a work that is gone while another screen is open does not move the person", () => {
  go(work(DUNE.id));
  setSearch("x");
  dropWork(DUNE.id);
  expect(app.route.screen).toBe("search");
  expect(app.search.text).toBe("x");
});

test("a topic opens the library with only that topic, of every type and status", () => {
  app.filters = { type: "book", status: "planned", topics: ["Grief"], tags: [], tier: null, sort: "title", view: "wall" };
  go(work(HEREDITARY.id));
  openTopic("Horror");
  expect(app.route.screen).toBe("library");
  expect(app.filters).toEqual({ type: "all", status: "all", topics: ["Horror"], tags: [], tier: null, sort: "title", view: "wall" });
  back();
  expect(app.route).toEqual(work(HEREDITARY.id));
  back();
  expect(app.filters.topics).toEqual(["Grief"]);
});

test("a tag opens the library with only that tag, and Back brings the tag filter back", () => {
  app.filters = { type: "book", status: "planned", topics: ["Grief"], tags: ["Gift"], tier: null, sort: "title", view: "wall" };
  go(work(HEREDITARY.id));
  openTag("DVD");
  expect(app.route.screen).toBe("library");
  expect(app.filters).toEqual({ type: "all", status: "all", topics: [], tags: ["DVD"], tier: null, sort: "title", view: "wall" });
  back();
  expect(app.route).toEqual(work(HEREDITARY.id));
  back();
  expect(app.filters).toMatchObject({ topics: ["Grief"], tags: ["Gift"] });
});

test("a tier opens the library with only that tier, the others reset it, and Back brings it back", () => {
  app.filters = { type: "book", status: "planned", topics: [], tags: [], tier: null, sort: "title", view: "wall" };
  openTier("great");
  expect(app.filters).toMatchObject({ type: "all", status: "all", tier: "great", sort: "title" });
  openTag("DVD");
  expect(app.filters.tier).toBeNull();
  back();
  expect(app.filters.tier).toBe("great");
  openType("book");
  expect(app.filters.tier).toBeNull();
});

test("the library lets go of a tier that was removed, also when Back or Reset leads to it", async () => {
  const { tiers } = app.settings;
  const keep = (gone: string) => changeSettings((s) => ({ ...s, tiers: s.tiers.filter((x) => x.key !== gone) }));
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  openTier("great");
  await keep("bad");
  expect(app.filters.tier).toBe("great");
  go({ screen: "settings", tab: "scores" });
  await keep("great");
  expect(app.filters.tier).toBeNull();
  back();
  expect(app.filters.tier).toBeNull();
  app.settings = { ...app.settings, tiers: [{ ...tiers[0], key: "mine" }, ...tiers] };
  openTier("mine");
  vi.mocked(api.resetTiers).mockImplementation(async () => ({ ...app.settings, tiers }));
  await resetTiers();
  expect(app.filters.tier).toBeNull();
  expect(app.settings.tiers).toEqual(tiers);
});

test("Add opens the empty search with the form, and erasing there does not close it", () => {
  openAdd();
  expect(app.route.screen).toBe("search");
  expect(app.search).toMatchObject({ text: "", type: "all", adding: true });
  setSearch("dune");
  setSearch("");
  expect(app.route.screen).toBe("search");
  expect(app.search.adding).toBe(true);
  back();
  expect(app.route.screen).toBe("library");
  setSearch("dune");
  expect(app.search.adding).toBe(false);
});

test("Add from the page of a type opens the form on it, and the search still looks in every type", () => {
  openType("book");
  openAdd("book");
  expect(app.search).toMatchObject({ type: "all", adding: true, form: { type: "book" } });
  back();
  expect(app.filters.type).toBe("book");
  openAdd(); // from a page of no type, the form follows the search field
  expect(app.search.form.type).toBeUndefined();
});

test("Add from a result keeps the text, and adds nothing to the history", () => {
  setSearch("dune");
  openAdd();
  expect(app.search).toMatchObject({ text: "dune", type: "all", adding: true });
  back();
  expect(app.route.screen).toBe("library");
  back();
  expect(app.route.screen).toBe("library");
});

test("Back to the search brings the form back as it was, if it was open", () => {
  openAdd();
  Object.assign(app.search.form, { title: "Dune 2", year: "2024", topics: ["War"], status: "finished", when: "today" });
  go(work(DUNE.id));
  expect(app.search.adding).toBe(false);
  expect(app.search.form).toEqual(blankAdd());
  back();
  expect(app.search.adding).toBe(true);
  expect(app.search.form).toEqual({ ...blankAdd(), title: "Dune 2", year: "2024", topics: ["War"], status: "finished", when: "today" });
});

test("from the page of a work just added, Back goes to where the person was before the search", () => {
  app.filters.topics = ["Horror"];
  app.scroll = 340;
  setSearch("new one");
  openAdded(77);
  expect(app.route).toEqual(work(77));
  expect(app.search.text).toBe("");
  expect(app.scroll).toBe(0);
  back();
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
  expect(app.scroll).toBe(340);
});

test("changes are sent one at a time, and one that fails does not stop the next", async () => {
  const first = deferred<string>();
  const sent: string[] = [];
  const a = inOrder(() => (sent.push("a"), first.promise));
  const b = inOrder(async () => (sent.push("b"), "b"));
  let done = false;
  void settled().then(() => (done = true));
  await new Promise((r) => setTimeout(r));
  expect(sent).toEqual(["a"]);
  expect(done).toBe(false);
  first.reject("refused");
  await expect(a).rejects.toBe("refused");
  expect(await b).toBe("b");
  await vi.waitFor(() => expect(done).toBe(true));
});

test("two quick changes to the settings never undo each other, and nothing shows before Rust answers", async () => {
  const first = deferred<Settings>();
  vi.mocked(api.saveSettings).mockReset().mockReturnValueOnce(first.promise).mockImplementation(async (s) => s);
  const one = changeSettings((s) => ({ ...s, theme: "dark" }));
  const two = changeSettings((s) => ({ ...s, score_format: "letters" }));
  await new Promise((r) => setTimeout(r));
  expect(app.settings.theme).toBe("system");
  first.resolve({ ...DEFAULTS, theme: "dark" });
  await Promise.all([one, two]);
  expect(vi.mocked(api.saveSettings).mock.lastCall![0]).toMatchObject({ theme: "dark", score_format: "letters" });
  expect(app.settings).toMatchObject({ theme: "dark", score_format: "letters" });
});

// Turning a type off

const turn = (key: string, shown: boolean) => (s: Settings): Settings => ({ ...s, menu_types: s.menu_types.map((x) => (x.key === key ? { ...x, shown } : x)) });

test("turning a type off hides it everywhere and deletes nothing", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  const everything = () => filterWorks(shownWorks(), noFilters(), app.settings).map((w) => w.title);
  const found = () => searchWorks(shownWorks(), "pok", "all").map((w) => w.title);
  expect(shownWorks()).toContain(POKEMON);
  expect(found()).toEqual(["Pokémon"]);

  await changeSettings(turn("anime", false));
  expect(shownWorks()).not.toContain(POKEMON);
  expect(shownWorks()).toHaveLength(WORKS.length - 1);
  expect(everything()).not.toContain("Pokémon");
  expect(found()).toEqual([]);
  expect(app.works).toEqual(WORKS);
  expect(api.deleteWork).not.toHaveBeenCalled();

  await changeSettings(turn("anime", true));
  expect(shownWorks()).toEqual(WORKS);
  expect(found()).toEqual(["Pokémon"]);
});

test("the open type turned off shows everything", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  openType("anime");
  app.search.type = "anime";
  await changeSettings(turn("anime", false));
  expect(app.filters.type).toBe("all");
  expect(app.search.type).toBe("all");
});

test("Back skips the page of a work whose type was turned off", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  go(work(POKEMON.id));
  go({ screen: "progress" });
  await changeSettings(turn("anime", false));
  back();
  expect(app.route.screen).toBe("library");
});

// Forward. A place is told by its route here, and the library by its type.
const place = () => (app.route.screen === "library" ? app.filters.type : app.route.screen === "settings" ? app.route.tab : app.route.screen);
const hit: Found = { source: "tmdb", code: "1", media_type: "movie", title: "Alpha", year: 2020, creator: "", thumb: null, adult: false, anime_like: false };
/** An answer of the Sources in the open search, that knew these works of the list. */
const answered = (...in_list: number[]) => (app.search.answers = { ran: { text: app.search.text, type: "all" }, sections: [{ type: "movie", rows: [{ id: 1, state: "found", source: "tmdb", catalog: false, found: [hit], in_list, error: "", failed: false, skip: [], asked: ["tmdb"], page: 1, more: false, adding: false, said: "" }] }], showAll: false });

test("Forward returns to the place that Back left, with its filters, scroll and number of works", () => {
  openType("movie");
  Object.assign(app.filters, { status: "planned", topics: ["Horror"] });
  Object.assign(app, { scroll: 340, limit: 2 * PAGE });
  back();
  expect([place(), app.scroll, app.limit]).toEqual(["all", 0, PAGE]);
  forward();
  expect(app.filters).toMatchObject({ type: "movie", status: "planned", topics: ["Horror"] });
  expect([app.scroll, app.limit]).toEqual([340, 2 * PAGE]);
});

test("Back and Forward walk the same places both ways, and stop at each end", () => {
  openType("movie");
  go(work(DUNE.id));
  go({ screen: "progress" });
  const walk = (move: () => void) => [1, 2, 3, 4, 5].map(() => (move(), place()));
  for (let i = 0; i < 2; i++) {
    expect(walk(back)).toEqual(["work", "movie", "all", "all", "all"]);
    expect(walk(forward)).toEqual(["movie", "work", "progress", "progress", "progress"]);
  }
});

test("a new place leaves nothing to go forward to, and neither does a work just added or a new start", async () => {
  for (const move of [() => go({ screen: "journal", day: null }), () => openAdded(77), start]) {
    go({ screen: "progress" });
    back();
    await move();
    const { route } = app;
    forward();
    expect(app.route).toEqual(route);
  }
});

test("the tabs of the settings are places, and the one that is open is not another", () => {
  go({ screen: "settings", tab: "data" });
  setTab("scores");
  setTab("scores");
  back();
  expect(app.route).toEqual({ screen: "settings", tab: "data" });
  forward();
  expect(app.route).toEqual({ screen: "settings", tab: "scores" });
  // From the open card of a Source, its tab leads to the cards, and Back to the card.
  go({ screen: "settings", tab: "sources", source: "tmdb" });
  setTab("sources");
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
  back();
  expect(app.route).toEqual({ screen: "settings", tab: "sources", source: "tmdb" });
});

test("a search that was erased comes back with Forward, with what it found", () => {
  setSearch("dune");
  answered(DUNE.id);
  setSearch("");
  expect([app.route.screen, app.search.text]).toEqual(["library", ""]);
  forward();
  expect([app.route.screen, app.search.text]).toEqual(["search", "dune"]);
  expect(app.search.answers.sections[0].rows[0].in_list).toEqual([DUNE.id]);
});

test("a work that is gone is not ahead either, nor in what a search ahead had found", () => {
  setSearch("dune");
  answered(DUNE.id, SHINING.id);
  go(work(DUNE.id));
  back();
  back();
  dropWork(DUNE.id);
  forward();
  expect(app.search.answers.sections[0].rows[0].in_list).toEqual([0, SHINING.id]);
  forward();
  expect(app.route.screen).toBe("search");
});

test("what is deleted from its own page is not ahead after the page goes back", () => {
  for (const [route, remove] of [[work(DUNE.id), () => dropWork(DUNE.id)], [{ screen: "collection", id: 3 }, () => dropCollection(3)]] as const) {
    go(route);
    remove();
    expect(app.route.screen).toBe("library");
    forward();
    expect(app.route.screen).toBe("library");
  }
});

test("Forward skips the page of a work whose type was turned off, and of a result that is in the list by now", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 77, existing: false, missed: [] });
  go(work(POKEMON.id));
  go({ screen: "found", found: hit });
  go({ screen: "progress" });
  for (let i = 0; i < 3; i++) back();
  await changeSettings(turn("anime", false));
  await addResult(hit, "planned");
  forward();
  expect(app.route.screen).toBe("progress");
});

test("what a search ahead had found is forgotten in the settings, where the Sources may change", () => {
  go({ screen: "settings", tab: "sources" });
  setSearch("dune");
  answered(DUNE.id);
  back();
  forward();
  expect(app.search.text).toBe("dune");
  expect(app.search.answers.sections).toEqual([]);
});

test("a type of Discover is a place with its order, letter and number of works, and one that was turned off is gone", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  const at = () => [app.route.screen === "discover" && app.route.type, app.letter, app.limit];
  go({ screen: "discover", type: "all" });
  go({ screen: "discover", type: "anime" });
  go({ screen: "discover", type: "movie" });
  Object.assign(app, { letter: "M", limit: 2 * PAGE });
  go(work(DUNE.id));
  expect(app.letter).toBeNull();
  back();
  expect(at()).toEqual(["movie", "M", 2 * PAGE]);
  await changeSettings(turn("anime", false));
  back();
  expect(at()).toEqual(["all", null, PAGE]);
  forward();
  expect(at()).toEqual(["movie", "M", 2 * PAGE]);
});

test("a result found in the list under another code is remembered, until that work is deleted", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: DUNE.id, existing: true, missed: [] });
  await addResult(hit, "planned");
  expect([app.joined, app.added]).toEqual([{ "tmdb/1": DUNE.id }, {}]);
  joinListed({ ...hit, code: "2" }, SHINING.id);
  app.codes = { "imdb/3": DUNE.id, "imdb/4": SHINING.id };
  dropWork(DUNE.id);
  expect([app.joined, app.codes]).toEqual([{ "tmdb/2": SHINING.id }, { "imdb/4": SHINING.id }]);
});

// An Undo deletes the work just added: once the person has moved on, they may have opened it and changed it.
test("an_undo_is_dropped_when_the_person_goes_elsewhere", () => {
  const undo = vi.fn();
  go({ screen: "search" });
  notify("Bookmarked: Dune is in Planned.", undo);
  go(work(DUNE.id));
  expect(app.toast).toBeNull();
  notify("Bookmarked: Dune is in Planned.", undo);
  back();
  expect(app.route.screen).toBe("search");
  expect(app.toast).toBeNull();
  // A notice with nothing to undo stays where it is.
  notify("Saved.");
  go({ screen: "library" });
  expect(app.toast).toEqual({ kind: "notice", text: "Saved." });
  expect(undo).not.toHaveBeenCalled();
});

test("an_undo_notice_replaces_an_open_error", () => {
  const undo = vi.fn();
  fail("That work could not be found.");
  notify("Saved.");
  expect(app.toast).toEqual({ kind: "error", text: "That work could not be found." });
  notify("Bookmarked: Dune is in Planned.", undo);
  expect(app.toast).toEqual({ kind: "notice", text: "Bookmarked: Dune is in Planned.", undo });
});

test("an anime film stays while the anime or the movies are on", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  const film = { ...POKEMON, id: 99, anime_film: true };
  app.works = [...WORKS, film];
  await changeSettings(turn("anime", false));
  expect(shownWorks()).toContain(film);
  await changeSettings((s) => turn("movie", false)(turn("anime", false)(s)));
  expect(shownWorks()).not.toContain(film);
  await changeSettings(turn("anime", true));
  expect(shownWorks().filter((w) => w.id === 99)).toHaveLength(1);
});
