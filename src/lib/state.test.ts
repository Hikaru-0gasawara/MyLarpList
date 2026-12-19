import { beforeEach, expect, test, vi } from "vitest";
import * as api from "./api";
import { filterWorks, noFilters, searchWorks } from "./library";
import { app, back, blankAdd, changeSettings, dropWork, fail, go, inOrder, notify, openAdd, openAdded, openTag, openTier, openTopic, openType, PAGE, refreshWorks, setSearch, settled, shownWorks, start } from "./state.svelte";
import { DEFAULTS, LIBRARY } from "./test-settings";
import { DUNE, HEREDITARY, POKEMON, SHINING, WORKS } from "./test-works";
import type { Settings } from "./types";

vi.mock("./api");

beforeEach(async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.listWorks).mockReset().mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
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
