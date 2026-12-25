import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import App from "../../App.svelte";
import * as api from "../../lib/api";
import { SOURCE_CATALOG } from "../../lib/sources";
import { app, go, start } from "../../lib/state.svelte";
import { t } from "../../lib/strings";
import { LIBRARY } from "../../lib/test-settings";
import type { CatalogState, MediaType, Saved, Settings, SourceState } from "../../lib/types";
import SourcesTab from "./SourcesTab.svelte";

vi.mock("../../lib/api");

const REFUSED = "The site refused the key (status 401). Check it and paste it again.";

// A small Rust: the Sources it uses are the ones in the stored order, and their state follows the settings and the saved keys.
let stored: Settings;
let keys: Set<string>;
let failed: Set<string>;
const used = () => [...new Set(Object.values(stored.source_order).flat())];
const state = (): SourceState[] =>
  used().map((id) => ({
    id,
    types: (Object.keys(stored.source_order) as MediaType[]).filter((x) => stored.source_order[x].includes(id)),
    needs_key: ["tmdb", "mdblist", "myanimelist", "igdb"].includes(id),
    key_saved: keys.has(id),
    on: !stored.sources_off.includes(id),
    checked_at: null,
    problem: null,
    auth_failed: failed.has(id),
  }));

beforeEach(async () => {
  stored = structuredClone(LIBRARY);
  keys = new Set();
  failed = new Set();
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "1.2.3" });
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.getSettings).mockImplementation(async () => stored);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => (stored = structuredClone(s)));
  vi.mocked(api.sourcesState).mockImplementation(async () => state());
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  // jsdom does not open dialogs.
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  await start();
});

const open = async (source?: string) => {
  go(source ? { screen: "settings", tab: "sources", source } : { screen: "settings", tab: "sources" });
  const view = render(SourcesTab);
  await (source ? screen.findByRole("heading", { level: 2, name: SOURCE_CATALOG.find((x) => x.id === source)!.name }) : screen.findByRole("list", { name: t.sources.all }));
  return view;
};
const shown = () => [...document.querySelectorAll<HTMLElement>("[data-source]")].map((e) => e.dataset.source);
const card = (id: string) => document.querySelector<HTMLElement>(`[data-source="${id}"]`)!;
const badge = () => document.querySelector(".open .state")!.textContent!.trim();
/** "What it gives": the type of each column, and the mark of each item, in order. */
const columns = () => [...document.querySelectorAll(".gives h4")].map((h) => h.textContent);
const marks = () => [...document.querySelectorAll(".gives .mark")].map((m) => m.textContent);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const keyField = (name: string) => screen.getByLabelText(t.sources.keyLabel(name)) as HTMLInputElement;
const said = () => document.getElementById(keyField("TMDB").getAttribute("aria-describedby")!)!.textContent!.trim();
const choose = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const deferred = <T>() => {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((yes, no) => ((resolve = yes), (reject = no)));
  return { promise, resolve, reject };
};
const typeKey = async (text: string) => {
  keyField("TMDB").focus();
  await fireEvent.input(keyField("TMDB"), { target: { value: text } });
};

test("filters_by_type_and_role_and_searches_names", async () => {
  await open();
  // Every known Source, in alphabetical order, with no groups.
  const names = SOURCE_CATALOG.map((x) => x.name).sort((a, b) => a.localeCompare(b, "en", { sensitivity: "base" }));
  expect(shown().map((id) => SOURCE_CATALOG.find((x) => x.id === id)!.name)).toEqual(names);
  expect(screen.getByText(t.sources.count(SOURCE_CATALOG.length))).toBeTruthy();
  expect(within(card("tmdb")).getByText(t.sources.states.needs_key)).toBeTruthy();
  expect(within(card("tvmaze")).getByText(t.sources.states.no_key)).toBeTruthy();
  expect(within(card("anilist")).getByText(t.sources.states.unavailable)).toBeTruthy();
  expect(within(card("igdb")).getByText(t.sources.states.later)).toBeTruthy();

  await choose(t.sources.type, "comic");
  await choose(t.sources.role, "import");
  expect(shown()).toEqual(["clz", "kapowarr", "kavita", "komga", "mylar3"]);
  expect(screen.getByText(t.sources.count(5))).toBeTruthy();

  // TMDB serves only what Rust asks it for.
  await choose(t.sources.role, "all");
  await choose(t.sources.type, "anime");
  expect(shown()).not.toContain("tvmaze");
  await choose(t.sources.type, "all");
  // The search reads names and blurbs, whatever the case.
  await fireEvent.input(screen.getByLabelText(t.sources.search), { target: { value: "ANIDB" } });
  expect(shown()).toEqual(["anidb"]);
  await fireEvent.input(screen.getByLabelText(t.sources.search), { target: { value: "posters" } });
  expect(shown()).toEqual(["tmdb", "wikipedia"]);
  await fireEvent.input(screen.getByLabelText(t.sources.search), { target: { value: "nothing like it" } });
  expect(shown()).toEqual([]);
  expect(screen.getByText(t.sources.none)).toBeTruthy();
  await fireEvent.click(button(t.library.clear));
  expect(shown()).toHaveLength(SOURCE_CATALOG.length);
  expect(document.activeElement).toBe(screen.getByLabelText(t.sources.search)); // the button went away
});

test("the filters are as they were when the tab is opened again, and there is room for the scroll before Rust answers", async () => {
  const { unmount } = await open();
  expect(document.querySelector("div[style*=height]")).toBeNull();
  await fireEvent.click(screen.getByRole("checkbox", { name: t.sources.inUse }));
  await choose(t.sources.type, "book");
  expect(shown()).toEqual(["openlibrary"]);
  unmount();
  app.scroll = 900;
  render(SourcesTab);
  expect(parseInt(document.querySelector<HTMLElement>("div[style*=height]")!.style.height)).toBe(900 + innerHeight);
  await screen.findByRole("list", { name: t.sources.all });
  expect(document.querySelector("div[style*=height]")).toBeNull();
  expect(shown()).toEqual(["openlibrary"]);
  const box = screen.getByRole<HTMLInputElement>("checkbox", { name: t.sources.inUse });
  expect(box.checked).toBe(true);
  // The next test starts without filters.
  await fireEvent.click(box);
  await choose(t.sources.type, "all");
});

test("in_use_now_shows_the_sources_that_work_and_goes_with_the_other_filters", async () => {
  keys.add("tmdb");
  stored = { ...stored, sources_off: ["tvmaze"] };
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("imdb", { installed: { bytes: 1, built_at: "2026-12-01T10:00:00", cast: false } }), catalog("manami")]);
  await start();
  await open();
  const box = screen.getByRole("checkbox", { name: t.sources.inUse }) as HTMLInputElement;
  await fireEvent.click(box);
  await vi.waitFor(() => expect(shown()).toContain("imdb")); // its Catalog is installed
  expect(shown()).toContain("tmdb");
  // Off, without its Catalog, without its key, and one the app does not use.
  for (const id of ["tvmaze", "manami", "myanimelist", "igdb"]) expect(shown()).not.toContain(id);
  await choose(t.sources.type, "book");
  expect(shown()).toEqual(["openlibrary"]);
  await choose(t.sources.type, "comic");
  expect(shown()).toEqual([]);
  await fireEvent.click(button(t.library.clear));
  expect(box.checked).toBe(false);
  expect(shown()).toHaveLength(SOURCE_CATALOG.length);
});

test("a_refused_key_shows_the_reason_and_keeps_focus_and_text", async () => {
  vi.mocked(api.saveKey).mockRejectedValue(REFUSED);
  await open("tmdb");
  await typeKey("bad-key");
  await fireEvent.submit(keyField("TMDB").form!);
  await vi.waitFor(() => expect(said()).toBe(REFUSED));
  expect(vi.mocked(api.saveKey)).toHaveBeenCalledWith("tmdb", "bad-key");
  expect(keyField("TMDB").value).toBe("bad-key");
  expect(keyField("TMDB").getAttribute("aria-invalid")).toBe("true");
  expect(document.activeElement).toBe(keyField("TMDB"));
  expect(badge()).toBe(t.sources.states.needs_key);
});

test("a_key_for_a_source_that_is_off_shows_the_refusal_and_keeps_the_text", async () => {
  const OFF = "Turn this Source on to save its key.";
  stored.sources_off = ["tmdb"];
  vi.mocked(api.saveKey).mockRejectedValue(OFF);
  await open("tmdb");
  await typeKey("some-key");
  await fireEvent.submit(keyField("TMDB").form!);
  await vi.waitFor(() => expect(said()).toBe(OFF));
  expect(keyField("TMDB").value).toBe("some-key");
  expect(badge()).toBe(t.sources.states.off);
});

test("a_saved_key_turns_the_card_ready_and_clears_the_field", async () => {
  const answer = deferred<Saved>();
  vi.mocked(api.saveKey).mockReturnValueOnce(answer.promise);
  await open("tmdb");
  expect(keyField("TMDB").type).toBe("password");
  expect(keyField("TMDB").getAttribute("autocomplete")).toBe("off");
  expect(keyField("TMDB").getAttribute("spellcheck")).toBe("false");
  await typeKey("0123456789abcdef0123456789abcdef");
  await fireEvent.click(button(t.form.save));
  // The test call can take a while: Save waits, and the field says why.
  expect((button(t.form.save) as HTMLButtonElement).disabled).toBe(true);
  expect(said()).toBe(t.sources.testing("TMDB"));
  keys.add("tmdb");
  answer.resolve("Ok");
  await vi.waitFor(() => expect(said()).toBe(t.sources.saved));
  expect(keyField("TMDB").value).toBe("");
  expect(keyField("TMDB").placeholder).toBe(t.sources.keySaved);
  expect(badge()).toBe(t.sources.states.ready);
  expect((button(t.form.save) as HTMLButtonElement).disabled).toBe(false);

  // Saved without an answer: the key stays, with a warning.
  vi.mocked(api.saveKey).mockResolvedValueOnce("NoAnswer");
  await typeKey("another");
  await fireEvent.click(button(t.form.save));
  await vi.waitFor(() => expect(said()).toBe(t.sources.noAnswer("TMDB")));
});

test("a_key_with_two_halves_has_two_fields_and_is_saved_as_one", async () => {
  stored.source_order.game = ["igdb"];
  vi.mocked(api.saveKey).mockResolvedValue("Ok");
  await open("igdb");
  const [id, secret] = [t.sources.clientId, t.sources.clientSecret].map((x) => screen.getByLabelText(x) as HTMLInputElement);
  expect([id.type, secret.type]).toEqual(["password", "password"]);
  await fireEvent.input(id, { target: { value: "one " } });
  await fireEvent.submit(id.form!);
  // Half a key is never sent.
  expect(document.getElementById(id.getAttribute("aria-describedby")!)!.textContent!.trim()).toBe(t.sources.bothHalves);
  expect(vi.mocked(api.saveKey)).not.toHaveBeenCalled();
  await fireEvent.input(secret, { target: { value: "two" } });
  await fireEvent.submit(id.form!);
  await vi.waitFor(() => expect(vi.mocked(api.saveKey)).toHaveBeenCalledWith("igdb", "one:two"));
  await vi.waitFor(() => expect([id.value, secret.value]).toEqual(["", ""]));
});

test("a_failed_key_reads_key_failed_on_what_needs_it", async () => {
  keys.add("tmdb");
  failed.add("tmdb");
  await open("tmdb");
  expect(badge()).toBe(t.sources.states.attention);
  expect(screen.getByText("Movie, Series, Anime")).toBeTruthy();
  expect(columns()).toEqual([t.types.movie.one, t.types.series.one, t.types.anime.one]);
  const { failed: bad, none } = t.sources.marks;
  // Every item TMDB gives needs the key; it gives no score, and of an anime only what the others lack.
  expect(marks()).toEqual([bad, bad, bad, bad, bad, bad, none, bad, bad, bad, bad, bad, bad, bad, none, bad, none, bad, bad, none, none, bad, none, none]);
});

test("remove_asks_first", async () => {
  keys.add("tmdb");
  vi.mocked(api.removeKey).mockImplementation(async () => void keys.delete("tmdb"));
  await open("tmdb");
  expect(badge()).toBe(t.sources.states.ready);
  await fireEvent.click(button(t.sources.remove));
  const dialog = screen.getByRole("dialog", { name: t.sources.removeTitle("TMDB") }) as HTMLDialogElement;
  expect(dialog.open).toBe(true);
  await fireEvent.click(within(dialog).getByRole("button", { name: t.form.cancel }));
  expect(dialog.open).toBe(false);
  expect(api.removeKey).not.toHaveBeenCalled();

  await fireEvent.click(button(t.sources.remove));
  await fireEvent.click(within(dialog).getByRole("button", { name: t.sources.removeYes }));
  expect(api.removeKey).toHaveBeenCalledWith("tmdb");
  await vi.waitFor(() => expect(badge()).toBe(t.sources.states.needs_key));
  expect(screen.queryByRole("button", { name: t.sources.remove })).toBeNull();
  expect(said()).toBe(t.sources.removed);
  await vi.waitFor(() => expect(document.activeElement).toBe(keyField("TMDB")));
});

test("turning_a_source_off_saves_sources_off_and_shows_off", async () => {
  await open("tvmaze");
  const toggle = screen.getByRole("switch", { name: t.sources.use }) as HTMLInputElement;
  expect(toggle.checked).toBe(true);
  expect(badge()).toBe(t.sources.states.no_key);
  const { works, off, none } = t.sources.marks;
  // Search, details, cover, logo, backdrop, cast, score, releases: TVmaze gives no logo and no score.
  expect(marks()).toEqual([works, works, works, none, works, works, none, works]);
  await fireEvent.click(toggle);
  await vi.waitFor(() => expect(badge()).toBe(t.sources.states.off));
  expect(marks()).toEqual([off, off, off, none, off, off, none, off]);
  expect(vi.mocked(api.saveSettings).mock.lastCall![0].sources_off).toEqual(["tvmaze"]);
  expect(toggle.checked).toBe(false);
  // It stays in the order of its type, marked off.
  go({ screen: "settings", tab: "sources" });
  await vi.waitFor(() => expect(within(card("tvmaze")).getByText(t.sources.states.off)).toBeTruthy());
  expect(within(screen.getByRole("group", { name: t.types.series.many })).getByText(t.sources.states.off)).toBeTruthy();

  go({ screen: "settings", tab: "sources", source: "tvmaze" });
  await fireEvent.click(await screen.findByRole("switch", { name: t.sources.use }));
  await vi.waitFor(() => expect(badge()).toBe(t.sources.states.no_key));
  expect(stored.sources_off).toEqual([]);
});

test("reordering_saves_source_order", async () => {
  await open();
  expect(
    screen.getByText("For each type, a search asks the downloaded Catalog, then every ready Source in this order, each in a row of its own. When you add a work, the other ready Sources fill in what is missing."),
  ).toBeTruthy();
  // Only the types with two or more Sources get a list.
  for (const type of ["movie", "series", "anime", "manga"] as const) expect(screen.getByRole("group", { name: t.types[type].many })).toBeTruthy();
  expect(screen.queryByRole("group", { name: t.types.book.many })).toBeNull();
  const movies = within(screen.getByRole("group", { name: t.types.movie.many }));
  expect(movies.getAllByRole("listitem").map((x) => x.textContent!.trim())).toEqual(["TMDB", "IMDb", "MDBList"]);
  await fireEvent.click(movies.getByRole("button", { name: t.collections.moveDown("TMDB") }));
  await vi.waitFor(() => expect(stored.source_order.movie).toEqual(["imdb", "tmdb", "mdblist"]));
  expect(stored.source_order.series).toEqual(LIBRARY.source_order.series);
  expect(app.said).toBe(t.settings.moved("TMDB", 2, 3));
  await vi.waitFor(() => expect(movies.getAllByRole("listitem").map((x) => x.textContent!.trim())).toEqual(["IMDb", "TMDB", "MDBList"]));
});

test("back_from_an_open_card_returns_to_the_grid", async () => {
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  onTestFinished(() => void vi.unstubAllGlobals());
  app.ready = false;
  render(App);
  await vi.waitFor(() => expect(app.ready).toBe(true));
  go({ screen: "settings", tab: "sources" });
  await screen.findByRole("list", { name: t.sources.all });

  await fireEvent.click(card("tmdb"));
  expect(app.route).toEqual({ screen: "settings", tab: "sources", source: "tmdb" });
  expect(screen.getByRole("heading", { level: 2, name: "TMDB" })).toBeTruthy();
  expect(shown()).toEqual([]);
  await fireEvent.click(button(t.back));
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
  await vi.waitFor(() => expect(document.activeElement).toBe(card("tmdb")));

  // Alt+Left does the same, from inside the card.
  await fireEvent.click(card("kitsu"));
  screen.getByRole("switch", { name: t.sources.use }).focus();
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft", altKey: true });
  expect(app.route).toEqual({ screen: "settings", tab: "sources" });
  await vi.waitFor(() => expect(document.activeElement).toBe(card("kitsu")));
});

test("the_adult_switch_saves_show_adult", async () => {
  await open();
  const toggle = screen.getByRole("switch", { name: t.sources.adult }) as HTMLInputElement;
  expect(toggle.checked).toBe(false);
  expect(screen.getByText(t.sources.adultHint)).toBeTruthy();
  await fireEvent.click(toggle);
  await vi.waitFor(() => expect(stored.show_adult).toBe(true));
  expect(toggle.checked).toBe(true);
  await fireEvent.click(toggle);
  await vi.waitFor(() => expect(stored.show_adult).toBe(false));
});

const catalog = (id: string, extra: Partial<CatalogState> = {}): CatalogState => ({ id, installed: null, partial_bytes: 0, on_disk: false, download_bytes: 59_000_000, need_bytes: 100_000_000, job: null, problem: null, refresh_days: 7, ...extra });

test("the_refresh_switch_saves_catalog_refresh", async () => {
  await open();
  const box = screen.getByRole("switch", { name: t.sources.catalog.refresh }) as HTMLInputElement;
  expect(box.checked).toBe(stored.catalog_refresh);
  await fireEvent.click(box);
  await vi.waitFor(() => expect(stored.catalog_refresh).toBe(!LIBRARY.catalog_refresh));
});

test("the_check_at_open_switch_saves_the_setting", async () => {
  await open();
  const box = screen.getByRole("switch", { name: "Check for news when the app opens" }) as HTMLInputElement;
  expect(box.checked).toBe(true);
  expect(box.getAttribute("aria-describedby")).toBeTruthy();
  expect(document.getElementById(box.getAttribute("aria-describedby")!)!.textContent).toBe(
    "Works from a Source are checked in the background: shows and manga airing now every day, a series you finished every week, and what has ended every month.",
  );
  await fireEvent.click(box);
  await vi.waitFor(() => expect(stored.check_at_open).toBe(false));
  await fireEvent.click(box);
  await vi.waitFor(() => expect(stored.check_at_open).toBe(true));
});

test("the_country_for_where_to_watch_saves_the_setting", async () => {
  await open();
  const field = screen.getByRole("combobox", { name: "Country for where to watch" }) as HTMLSelectElement;
  expect(field.value).toBe("BR");
  expect([...field.options].map((o) => o.textContent).slice(0, 4)).toEqual(["Brazil", "United States", "Portugal", "United Kingdom"]);
  expect(field.options).toHaveLength(19);
  expect(document.getElementById(field.getAttribute("aria-describedby")!)!.textContent).toBe(
    "Where to watch lists what streams, rents and sells there. A work gets the new country at its next Sync.",
  );
  await fireEvent.change(field, { target: { value: "JP" } });
  await vi.waitFor(() => expect(stored.watch_country).toBe("JP"));
});

test("the_grid_card_shows_the_catalog_line", async () => {
  const { line } = t.sources.catalog;
  vi.mocked(api.catalogsState).mockResolvedValue([
    catalog("imdb", { installed: { bytes: 1, built_at: "2026-12-01T10:00:00", cast: false } }),
    catalog("openlibrary", { job: { step: "download", done: 45, total: 100 } }),
    catalog("manami", { job: { step: "waiting", done: 0, total: null } }),
    catalog("kitsu", { job: { step: "read", done: 0, total: null } }),
    catalog("tvmaze", { job: { step: "index", done: 0, total: null } }),
    catalog("tmdb", { job: { step: "stopping", done: 5, total: 9 } }),
  ]);
  await open();
  const lineOf = (id: string) => card(id).querySelector("[data-catalog-line]")!.textContent;
  await vi.waitFor(() => expect(lineOf("imdb")).toBe(line.on));
  expect(lineOf("openlibrary")).toBe(t.sources.catalog.percent(45));
  expect(lineOf("manami")).toBe(line.waiting);
  expect(lineOf("kitsu")).toBe(line.reading);
  expect(lineOf("tvmaze")).toBe(line.indexing);
  expect(lineOf("tmdb")).toBe(line.stopping);
  expect(lineOf("mangadex")).toBe("");
});

test("asking_stops_when_no_job_runs", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  onTestFinished(() => void vi.useRealTimers());
  const answers = [[catalog("manami", { job: { step: "download", done: 1, total: 10 } })], [catalog("manami", { job: { step: "download", done: 5, total: 10 } })], [catalog("manami")]];
  vi.mocked(api.catalogsState).mockImplementation(async () => answers.shift() ?? [catalog("manami")]);
  await open();
  await vi.waitFor(() => expect(api.catalogsState).toHaveBeenCalledTimes(1));
  await vi.advanceTimersByTimeAsync(1000);
  await vi.advanceTimersByTimeAsync(1000);
  expect(api.catalogsState).toHaveBeenCalledTimes(3);
  await vi.advanceTimersByTimeAsync(5000);
  expect(api.catalogsState).toHaveBeenCalledTimes(3);
});

test("leaving_the_screen_stops_the_poll", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  onTestFinished(() => void vi.useRealTimers());
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("manami", { job: { step: "download", done: 1, total: 10 } })]);
  const { unmount } = render(SourcesTab);
  await vi.waitFor(() => expect(api.catalogsState).toHaveBeenCalledTimes(1));
  await vi.advanceTimersByTimeAsync(1000);
  expect(api.catalogsState).toHaveBeenCalledTimes(2);
  unmount();
  await vi.advanceTimersByTimeAsync(5000);
  expect(api.catalogsState).toHaveBeenCalledTimes(2);
});

test("keys read from a file are saved and each Source says how it went", async () => {
  vi.mocked(api.importKeys).mockImplementation(async () => {
    keys.add("tmdb");
    return [{ source: "tmdb", saved: "Ok", problem: null }, { source: "mdblist", saved: null, problem: REFUSED }];
  });
  await open();
  expect(card("tmdb").textContent).toContain(t.sources.states.needs_key);
  const button = screen.getByRole("button", { name: t.sources.keys.read });
  await fireEvent.click(button);
  const lines = () => [...document.querySelectorAll(".keys li")].map((e) => e.textContent!.replace(/\s+/g, " ").trim());
  await vi.waitFor(() => expect(lines()).toEqual([`TMDB ${t.sources.saved}`, `MDBList ${REFUSED}`]));
  expect(card("tmdb").textContent).toContain(t.sources.states.ready);
  // Cancelled: what was said stays. A file with none says so.
  vi.mocked(api.importKeys).mockResolvedValue(null);
  await fireEvent.click(button);
  await vi.waitFor(() => expect(lines().length).toBe(2));
  vi.mocked(api.importKeys).mockResolvedValue([]);
  await fireEvent.click(button);
  expect(await screen.findByText(t.sources.keys.none)).toBeTruthy();
});
