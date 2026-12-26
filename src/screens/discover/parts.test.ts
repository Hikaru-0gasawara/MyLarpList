import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import App from "../../App.svelte";
import * as api from "../../lib/api";
import { anyWork, app, back, go, noPicks, refreshWorks } from "../../lib/state.svelte";
import { t } from "../../lib/strings";
import { modals } from "../../lib/test-dialog";
import { LIBRARY } from "../../lib/test-settings";
import { card, work } from "../../lib/test-works";
import type { Candidate, DiscoverReply, Found, MediaType, Narrow, News, Releases, SourceState, WorkCard } from "../../lib/types";

// What Discover has besides what is popular: suggestions, new releases, "New for you", the lists that are narrowed, and Hide from Discover.
vi.mock("../../lib/api");

const live = (id: string, types: MediaType[]): SourceState => ({ id, types, needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false });
const one = (title: string, media_type: MediaType = "movie", over: Partial<Found> = {}): Found => ({ source: "tmdb", code: title, media_type, title, year: 2020, creator: "", thumb: null, adult: false, anime_like: false, topics: [], on: null, ...over });
const maybe = (title: string, topics: string[], because: number[] = [], type: MediaType = "movie"): Candidate => ({ ...one(title, type, { topics }), because });
const reply = (list: Found[] = [], over: Partial<DiscoverReply> = {}): DiscoverReply => ({ source: "tmdb", catalog: false, found: list, more: false, titles: null, problem: null, topics: [], best: false, ...over });
/** Every type is on, and only Discover is in the menu, so that the app opens on it. */
const SETTINGS = { ...LIBRARY, menu_top: LIBRARY.menu_top.map((x) => ({ ...x, shown: x.key === "discover" })), menu_types: LIBRARY.menu_types.map((x) => ({ ...x, shown: true })) };
const AT = "2026-12-22T09:30:00";

let works: WorkCard[];
let candidates: Partial<Record<MediaType, Candidate[]>>;
let lists: Partial<Record<MediaType, Releases["lists"]>>;

const button = (name: string | RegExp, within_: HTMLElement = document.body) => within(within_).getByRole("button", { name });
const click = (e: HTMLElement) => (e.focus(), fireEvent.click(e));
const press = (name: string | RegExp) => click(button(name));
const row = (name: string) => screen.queryByRole("list", { name });
const titles = (name: string) => [...(row(name)?.querySelectorAll("[data-i] b") ?? [])].map((b) => b.textContent);
const cards = () => screen.getAllByRole("article").map((x) => x.getAttribute("aria-label"));
const settle = () => act(() => new Promise((r) => setTimeout(r, 5)));

beforeEach(() => {
  vi.resetAllMocks();
  modals();
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  app.ready = false;
  works = [];
  [candidates, lists] = [{}, {}];
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(SETTINGS);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockImplementation(async () => works);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue([]);
  vi.mocked(api.getQueue).mockResolvedValue(null);
  vi.mocked(api.keepQueue).mockResolvedValue(undefined);
  vi.mocked(api.collectionsOfWork).mockResolvedValue([]);
  vi.mocked(api.catalogThumb).mockResolvedValue(null);
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie", "series"]), live("openlibrary", ["book"]), live("musicbrainz", ["music"])]);
  vi.mocked(api.getWork).mockImplementation(async (id) => work({ id }));
  vi.mocked(api.previewFromSource).mockImplementation(async (_type, _source, code) => ({ work: work({ id: 0, title: code }), listed: null, cover: null, missed: [] }));
  vi.mocked(api.discover).mockImplementation(async (type) => reply([one(`Some ${type}`, type)]));
  vi.mocked(api.suggested).mockImplementation(async (type) => ({ asked_at: AT, found: candidates[type] ?? [], problem: null }));
  vi.mocked(api.releases).mockImplementation(async (type) => ({ asked_at: AT, lists: lists[type] ?? [], problem: null }));
});
afterEach(() => vi.unstubAllGlobals());

async function open(view?: "suggestions" | "new", type: MediaType | "all" = "all") {
  render(App);
  await vi.waitFor(() => expect(app.ready).toBe(true));
  if (view || type !== "all") await act(() => go({ screen: "discover", type, view }));
  await settle();
}
/** The window of the filters: what it offers under a name, and what is checked in it. */
const filters = () => within(screen.getByRole("dialog", { name: t.filter.title }));
const group = (name: string) => within(filters().getByRole("group", { name }));
const offered = (name: string) => group(name).getAllByRole("checkbox").map((b) => b.parentElement!.textContent!.trim());
const openFilters = async () => (await press(new RegExp(`^${t.filter.title}`)), await settle());
const check = (name: string) => fireEvent.click(filters().getByLabelText(name));
const apply = async () => (await fireEvent.click(filters().getByRole("button", { name: t.filter.apply })), await settle());

const wants = (over: Partial<Narrow>): Narrow => ({ ...anyWork(), ...over });
/** The narrowed lists that were asked of a type. */
const asked = (type: MediaType) => vi.mocked(api.discover).mock.calls.filter(([x, , , f]) => x === type && f && (f.topic || f.decade)).map(([, , , f]) => f);
/** Movies of the IMDb Catalog, which crosses everything; books without any list but one; and live Sources for the others. */
const narrowed: typeof api.discover = async (type, _source, _page, f) =>
  f?.topic === "Western" ? reply([], { catalog: true, source: "imdb" }) : reply([one(`${f?.best ? "Best" : "Some"} ${f?.topic ?? type} ${f?.decade ?? ""}`.trim(), type)], { titles: type === "movie" ? "imdb" : null, topics: type === "book" ? [] : ["Horror", "Western"], best: type !== "book" });
/** Three works with a score, all horror, the first a movie. */
const horror = () => [card("Hereditary", { topics: ["Horror"], score: 95 }), card("Dracula", { media_type: "book", topics: ["Horror"], score: 90 }), card("It", { media_type: "book", topics: ["Horror"], score: 85 })];
const many = (n: number, because: number[] = []) => Array.from({ length: n }, (_, i) => maybe(`Fright ${i}`, ["Horror"], because));

test("All opens on the best suggestion with its reason, then a row of the others and one for the work that led to them", async () => {
  works = horror();
  candidates = { movie: many(8, [works[0].id]) };
  await open();
  expect(vi.mocked(api.suggested).mock.calls.find(([x]) => x === "book")).toEqual(["book", [works[1].id, works[2].id], ["Horror"], false]);
  const first = screen.getByRole("article", { name: "Fright 0" });
  expect(within(first).getByText("You gave Hereditary 9.5 and Dracula 9.0.")).toBeTruthy();
  expect(titles(t.home.rows.suggested)).toEqual(many(8).slice(1).map((c) => c.title));
  expect(titles("Because you liked Hereditary")).toHaveLength(7);
  expect(titles("Because you like horror")).toHaveLength(8);
  expect(button(/^Fright 1, .* You gave Hereditary 9\.5\.$/)).toBeTruthy();
  await press(t.home.rows.suggested);
  expect(app.route).toEqual({ screen: "discover", type: "all", view: "suggestions" });
});

test("the queue shows one suggestion at a time: Next passes one over without hiding it, and another queue can be made at the end", async () => {
  works = horror();
  candidates = { movie: many(14, [works[0].id]) };
  vi.mocked(api.addFromSource).mockImplementation(async (_type, _source, code) => (works.push(card(code, { id: 77, status: "planned" })), { id: 77, existing: false, missed: [] }));
  await open();
  const x = t.discover.queue;
  const kept = () => vi.mocked(api.keepQueue).mock.lastCall![0];
  expect([cards(), kept().items.length, kept().at]).toEqual([["Fright 0"], 12, 0]);
  expect(screen.getByText("1 of 12")).toBeTruthy();
  expect(button(x.back).getAttribute("aria-disabled")).toBe("true");
  await press(x.next);
  expect([cards(), document.activeElement]).toEqual([["Fright 1"], button(x.next)]);
  expect(Object.keys(kept().skipped)).toEqual(["tmdb/Fright 0"]);
  expect(api.hideWork).not.toHaveBeenCalled();
  // One that went to the list stays until Next, and was not passed over.
  await click(button(t.found.bookmark("Fright 1"), screen.getByRole("article"))); // a row has it too
  await settle();
  expect(cards()).toEqual(["Fright 1"]);
  await press(x.next);
  expect(Object.keys(kept().skipped)).toEqual(["tmdb/Fright 0"]);
  // One that is hidden gives its place to the next.
  await click(button(t.discover.hide("Fright 2"), screen.getByRole("article")));
  await settle();
  expect(cards()).toEqual(["Fright 3"]);
  await press(x.back);
  expect(cards()).toEqual(["Fright 1"]);
  while (screen.queryByRole("button", { name: x.next })) await press(x.next);
  await settle();
  expect(screen.getByText(x.added(1))).toBeTruthy();
  expect(document.activeElement).toBe(button(x.another));
  await press(x.another);
  await settle();
  // First the two that were not seen, then the ones passed over.
  expect(cards()).toEqual(["Fright 12"]);
  expect(kept().items.map((f) => f.code).slice(0, 3)).toEqual(["Fright 12", "Fright 13", "Fright 0"]);
  expect(document.activeElement).toBe(button(x.next));
});

test("a queue from days ago ends when its last one is passed, and gives way only on the next day", async () => {
  vi.useFakeTimers({ now: new Date("2026-12-23T12:00:00"), toFake: ["Date"] });
  works = horror();
  candidates = { movie: many(4, [works[0].id]) };
  vi.mocked(api.getQueue).mockResolvedValue({ made_on: "2026-12-18", items: many(3, [works[0].id]), at: 2, skipped: {} });
  await open();
  await press(t.discover.queue.next);
  await settle();
  expect(screen.queryByRole("article")).toBeNull();
  expect(document.activeElement).toBe(button(t.discover.queue.another));
  expect(vi.mocked(api.keepQueue).mock.lastCall![0]).toMatchObject({ made_on: "2026-12-23", at: 3 });
  vi.useRealTimers();
});

test("an add that is still on its way does not hold the next one of the queue", async () => {
  works = horror();
  candidates = { movie: many(4, [works[0].id]) };
  vi.mocked(api.addFromSource).mockReturnValueOnce(new Promise(() => {}));
  await open();
  const shown = () => screen.getByRole("article");
  await click(button(t.found.bookmark("Fright 0"), shown()));
  await press(t.discover.queue.next);
  await click(button(t.discover.hide("Fright 1"), shown()));
  await settle();
  expect(cards()).toEqual(["Fright 2"]);
});

test("the queue passes by what entered the list another way since it was made", async () => {
  works = [...horror(), card("Fright 1", { year: 2020 })];
  candidates = { movie: many(4, [works[0].id]) };
  vi.mocked(api.getQueue).mockResolvedValue({ made_on: new Date().toISOString().slice(0, 10), items: many(3, [works[0].id]), at: 0, skipped: {} });
  await open();
  await press(t.discover.queue.next);
  expect(cards()).toEqual(["Fright 2"]);
});

test("the queue comes back where it was left, and one of more than a week ago is made again", async () => {
  vi.useFakeTimers({ now: new Date("2026-12-23T12:00:00"), toFake: ["Date"] });
  works = horror();
  candidates = { movie: many(4, [works[0].id]) };
  const old = { made_on: "2026-12-20", items: many(3, [works[0].id]), at: 2, skipped: {} };
  vi.mocked(api.getQueue).mockResolvedValue(old);
  await open();
  expect([cards(), screen.getByText("3 of 3") !== null]).toEqual([["Fright 2"], true]);
  expect(screen.getByText("Renews on 27 Dec 2026")).toBeTruthy();
  expect(api.keepQueue).not.toHaveBeenCalled();
  cleanup();
  app.ready = false;
  vi.mocked(api.getQueue).mockResolvedValue({ ...old, made_on: "2026-12-16" });
  await open();
  expect([cards(), screen.getByText("1 of 4") !== null]).toEqual([["Fright 0"], true]);
  vi.useRealTimers();
});

test("what is hidden leaves every row, with the focus on what takes its place, and Undo brings it back", async () => {
  works = horror();
  candidates = { movie: many(8, [works[0].id]) };
  await open();
  const list = row(t.home.rows.suggested)!;
  await click(button("Hide Fright 3 from Discover", list));
  await settle();
  expect(vi.mocked(api.hideWork).mock.calls[0][0].code).toBe("Fright 3");
  for (const name of [t.home.rows.suggested, "Because you liked Hereditary", "Because you like horror"]) expect(titles(name)).not.toContain("Fright 3");
  expect(document.activeElement?.getAttribute("data-found")).toBe("tmdb/Fright 4");
  await press(t.undo);
  await settle();
  expect(vi.mocked(api.unhideWork).mock.calls).toEqual([["tmdb", "Fright 3"]]);
  expect(titles(t.home.rows.suggested)).toContain("Fright 3");
});

test("a work that is in the list, by its code or by its name, is not suggested, and one added from its card stays there with its status", async () => {
  works = [...horror(), card("Known by name", { year: 2020 }), card("Known by code")];
  vi.mocked(api.listCodes).mockResolvedValue([["tmdb", "Another name", works[4].id]]);
  candidates = { movie: [maybe("Known by name", ["Horror"]), maybe("Another name", ["Horror"]), maybe("Unknown", ["Horror"])] };
  await open("suggestions");
  expect(cards()).toEqual(["Unknown"]);
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 900, existing: false, missed: [] });
  works = [...works, card("Unknown", { id: 900, status: "planned" })];
  await press(t.found.bookmark("Unknown"));
  await settle();
  expect(cards()).toEqual(["Unknown"]);
  expect(screen.getByText(t.discover.inList("Planned"))).toBeTruthy();
  expect(document.activeElement).toBe(button(t.found.changeOf("Unknown"))); // the button that was pressed went away
});

test("a work that entered the list from the search is not suggested, and one that got a score is not its own reason", async () => {
  works = [...horror(), card("Added in the search", { id: 901, status: "planned" })];
  candidates = { movie: [maybe("Added in the search", ["Horror"]), ...many(2)] };
  await open(); // the answer comes before the work is added
  app.added["tmdb/Added in the search"] = 901;
  await act(() => go({ screen: "discover", type: "all", view: "suggestions" }));
  await settle();
  expect(cards()).toEqual(["Fright 0", "Fright 1"]);
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 902, existing: false, missed: [] });
  works = [...works, card("Fright 0", { id: 902, status: "finished" })];
  await press(t.found.bookmark("Fright 0"));
  await settle();
  expect(cards()).toEqual(["Fright 0", "Fright 1"]);
  works = works.map((w) => (w.id === 902 ? { ...w, topics: ["Horror"], score: 100 } : w));
  await act(refreshWorks);
  expect(cards()).toEqual(["Fright 1"]);
});

test("a hidden work leaves Discover under the code of another Source too", async () => {
  works = horror();
  vi.mocked(api.listHidden).mockResolvedValue([one("Fright 1", "movie", { source: "imdb", code: "tt1" })]);
  candidates = { movie: many(3) };
  await open("suggestions");
  expect(cards()).toEqual(["Fright 0", "Fright 2"]);
  await click(button(t.discover.hide("Fright 2")));
  await settle();
  await press(t.undo);
  await settle();
  expect(cards()).toEqual(["Fright 0", "Fright 2"]);
});

test("many suggestions are drawn a page at a time, and only the types that have them are offered", async () => {
  works = horror();
  candidates = { movie: many(450) };
  await open("suggestions");
  expect(cards()).toHaveLength(200);
  // A window that is never full draws them all, and stops there.
  Object.defineProperties(document.querySelector("main")!, { clientHeight: { value: 9000, configurable: true }, scrollHeight: { value: 9000, configurable: true } });
  await fireEvent(window, new Event("resize"));
  await settle();
  expect([cards().length, app.limit]).toEqual([450, 600]);
  await openFilters();
  expect(offered(t.discover.type)).toEqual(["Movies", "Series", "Books"]);
});

test("Because you liked is only of works the person liked", async () => {
  works = [...horror(), card("Meh", { topics: ["Space"], score: 60 })];
  candidates = { movie: many(8, [works[3].id]) };
  await open();
  expect(titles(t.home.rows.suggested)).toHaveLength(7);
  expect(row("Because you liked Meh")).toBeNull();
});

test("a warning says which works it comes from, comes last, and can be turned off", async () => {
  works = [...horror(), card("Notting Hill", { topics: ["Romance"], score: 35 }), card("Titanic", { topics: ["Romance"], score: 50 })];
  candidates = { movie: [maybe("Warm Bodies", ["Romance", "Horror"]), ...many(4)] };
  await open("suggestions");
  expect(cards()).toEqual([...many(4).map((c) => c.title), "Warm Bodies"]);
  expect(within(screen.getByRole("article", { name: "Warm Bodies" })).getByText("Every romance work you scored was low: Titanic 5.0 and Notting Hill 3.5. You may not like it.", { exact: false })).toBeTruthy();
  await act(() => (app.settings = { ...app.settings, warned: false }));
  expect(cards()).not.toContain("Warm Bodies");
  await act(() => (app.settings = { ...app.settings, suggestions: false }));
  expect(screen.queryAllByRole("article")).toEqual([]);
  await press(t.library.turnOn);
  expect(app.route).toEqual({ screen: "settings", tab: "menu" });
});

test("suggestions need three scores, and nothing is asked before", async () => {
  works = [...horror().slice(1), card("No score")];
  await open("suggestions");
  expect(screen.getByText("Suggestions need at least 3 works with a score. You have 2.")).toBeTruthy();
  expect(api.suggested).not.toHaveBeenCalled();
});

test("the button asks the Sources again, and a failure keeps what was there and says why", async () => {
  works = horror();
  candidates = { movie: many(2) };
  await open("suggestions", "movie");
  expect(screen.getByText(/^Asked on .* at .*\.$/)).toBeTruthy();
  vi.mocked(api.suggested).mockClear().mockRejectedValue("TMDB did not answer.");
  await press(t.discover.refresh);
  await settle();
  expect(vi.mocked(api.suggested).mock.calls.map(([x, , , again]) => [x, again])).toEqual([["movie", true]]); // only the type that is open
  expect(cards()).toEqual(["Fright 0", "Fright 1"]);
  expect(screen.getByText("TMDB did not answer. Your list is not affected.")).toBeTruthy();
  expect(app.said).toContain("TMDB did not answer.");
  expect(document.activeElement).toBe(button(t.discover.refresh));
});

test("New releases has a list for each kind, with the day of each work, and a new season says so", async () => {
  lists = {
    movie: [{ kind: "new", source: "tmdb", found: [one("Out now", "movie", { on: "2026-12-18" })] }, { kind: "soon", source: "tmdb", found: [one("Out soon", "movie", { on: "2027-01-15" })] }],
    series: [{ kind: "soon", source: "tvmaze", found: [one("Old series", "series", { year: 2019, on: "2027-01-02" })] }],
    music: [{ kind: "new", source: "musicbrainz", found: [] }],
  };
  await open();
  expect(titles(t.discover.views.new)).toEqual(["Out now"]);
  await click(button(t.discover.views.new, screen.getByRole("group", { name: t.discover.view })));
  await settle();
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Movies in theaters", "Movies coming soon", "Series: premieres and new seasons", "New music from artists in your list"]);
  expect(within(row("Movies in theaters")!).getByText("18 Dec 2026")).toBeTruthy();
  expect(within(row("Series: premieres and new seasons")!).getByText("New season, 2 Jan 2027")).toBeTruthy();
  expect(screen.getByText(t.discover.noArtists)).toBeTruthy();
  expect(vi.mocked(api.releases).mock.calls.filter(([x]) => x === "movie")).toHaveLength(1); // the row of All had asked
  await openFilters();
  await check("Movies");
  await apply();
  expect(app.route).toEqual({ screen: "discover", type: "movie", view: "new" });
  expect(row("Movies coming soon")!.className).toContain("grid");
});

test("All keeps the room of the new releases while they are asked for, and only then", async () => {
  let come = () => {};
  vi.mocked(api.releases).mockImplementation((type) => new Promise((done) => {
    const before = come;
    come = () => (before(), done({ asked_at: AT, lists: type === "movie" ? [{ kind: "new", source: "tmdb", found: [one("Out now", "movie")] }] : [], problem: null }));
  }));
  await open();
  const room = () => screen.queryByText(t.discover.loading(t.discover.views.new));
  expect(room()).toBeTruthy();
  come();
  await settle();
  expect(room()).toBeNull();
  expect(titles(t.discover.views.new)).toEqual(["Out now"]);
});

test("the old series that TMDB says are on the air are no news in All, and its premieres are not called new seasons", async () => {
  lists = { series: [{ kind: "new", source: "tmdb", found: [one("On the air since 2005", "series", { year: 2005 })] }, { kind: "soon", source: "tmdb", found: [one("First day", "series", { on: "2027-01-02" })] }] };
  await open();
  expect(row(t.discover.views.new)).toBeNull();
  await act(() => go({ screen: "discover", type: "all", view: "new" }));
  expect(titles("Series on the air")).toEqual(["On the air since 2005"]);
  expect(titles("Series: premieres")).toEqual(["First day"]);
});

test("an artist who entered the list has their new album on the next visit", async () => {
  lists = { music: [{ kind: "new", source: "musicbrainz", found: [] }] };
  await open("new", "music");
  expect(screen.getByText(t.discover.noArtists)).toBeTruthy();
  lists = { music: [{ kind: "new", source: "musicbrainz", found: [one("New Album", "music", { source: "musicbrainz", on: "2026-12-18" })] }] };
  await act(() => go({ screen: "home" }));
  await act(() => go({ screen: "discover", type: "music", view: "new" }));
  await settle();
  expect(titles("New music from artists in your list")).toEqual(["New Album"]);
  expect(vi.mocked(api.releases).mock.calls.every(([, again]) => !again)).toBe(true); // Rust answers what it kept
});

test("releases that could not be read say why, and not that no Source has them", async () => {
  vi.mocked(api.releases).mockRejectedValue("TMDB did not answer.");
  await open("new", "movie");
  expect(screen.getByText("TMDB did not answer. Your list is not affected.")).toBeTruthy();
  expect(screen.queryByText(t.discover.noReleases)).toBeNull();
});

test("a type without a list of releases is left out of them, and leaving it opens every type", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie"]), live("boardgamegeek", ["board_game"])]);
  await open(undefined, "board_game");
  await press(t.discover.views.new);
  await settle();
  expect(app.route).toEqual({ screen: "discover", type: "all", view: "new" });
  expect(screen.getByText(t.discover.noReleases)).toBeTruthy();
  await openFilters();
  expect(offered(t.discover.type)).toEqual(["Movies"]);
});

test("New for you opens the work or its sequel, and each can be taken away without that", async () => {
  works = [card("Severance", { media_type: "series", status: "finished" }), card("Dune", { media_type: "book", status: "finished" })];
  const news: News[] = [
    { id: 1, work_id: works[0].id, said: "Season 3 is out", found_on: "2026-12-20", found: null },
    { id: 2, work_id: works[1].id, said: "The sequel is out", found_on: "2026-12-19", found: one("Dune Messiah", "book") },
    { id: 3, work_id: 999, said: "Of a work that is gone", found_on: "2026-12-19", found: null },
  ];
  vi.mocked(api.listNews).mockResolvedValue(news);
  await open();
  expect(titles(t.home.rows.news)).toEqual(["Severance", "Dune Messiah"]);
  expect(button("Dune Messiah. Sequel of Dune. Opens its page.")).toBeTruthy();
  await press(t.discover.dismiss("Severance"));
  await settle();
  expect(vi.mocked(api.closeNews).mock.calls).toEqual([[1]]);
  expect(document.activeElement?.getAttribute("data-news")).toBe("2");
  vi.mocked(api.listNews).mockResolvedValue([]);
  await press("Dune Messiah. Sequel of Dune. Opens its page.");
  expect(app.route).toMatchObject({ screen: "found", found: { title: "Dune Messiah" } });
  expect(vi.mocked(api.closeNews).mock.lastCall).toEqual([2]);
  await act(back);
  await settle();
  expect(row(t.home.rows.news)).toBeNull();
});

test("news of an adult sequel waits for the setting", async () => {
  works = [card("Finished", { media_type: "anime", status: "finished" })];
  vi.mocked(api.listNews).mockResolvedValue([{ id: 1, work_id: works[0].id, said: "The sequel is out", found_on: "2026-12-19", found: one("Sequel", "anime", { adult: true }) }]);
  await open();
  expect(row(t.home.rows.news)).toBeNull();
  await act(() => (app.settings = { ...app.settings, show_adult: true }));
  expect(titles(t.home.rows.news)).toEqual(["Sequel"]);
});

test("the next page keeps what the list may be narrowed to", async () => {
  vi.mocked(api.discover).mockImplementation(async (type, _source, page) => reply([one(`Page ${page} of ${type}`, type)], page === 1 ? { more: true, topics: ["Horror"], best: true } : {}));
  await open(undefined, "movie");
  await settle();
  await act(() => app.more!());
  await settle();
  expect(titles("Popular movies")).toEqual(["Page 1 of movie", "Page 2 of movie"]);
  await openFilters();
  expect(offered(t.discover.genre)).toEqual(["Horror"]);
  expect(filters().getByLabelText(t.discover.byRating)).toBeTruthy();
});

test("genres, decades and the order are checked in one window, and Back finds the choice", async () => {
  vi.mocked(api.discover).mockImplementation(narrowed);
  await open(undefined, "movie");
  await openFilters();
  for (const name of ["Horror", "1990s", t.discover.byRating]) await check(name);
  expect(asked("movie")).toEqual([]); // nothing is asked until it is applied
  await apply();
  expect(titles("Best rated horror movies from the 1990s")).toEqual(["Best Horror 1990"]);
  expect(asked("movie")).toEqual([wants({ best: true, topic: "Horror", decade: 1990 })]);
  expect(button(t.filter.on(4))).toBeTruthy(); // the button says how many are in use
  await press(/^Best Horror 1990, /);
  await act(back);
  await settle();
  expect(titles("Best rated horror movies from the 1990s")).toHaveLength(1);
  expect(asked("movie")).toHaveLength(1);
  // Each is in sight with its own way out, and the focus never falls off the page.
  await press(t.filter.remove("1990s"));
  expect(app.picks).toMatchObject({ topics: ["Horror"], decades: [], best: true });
  expect(document.activeElement).toBe(button(t.filter.remove(t.discover.byRating)));
  await press(t.library.clear);
  expect([app.route, app.picks]).toEqual([{ screen: "discover", type: "all" }, noPicks()]);
  expect(document.activeElement).toBe(button(t.filter.title));
  await openFilters();
  for (const name of ["Movies", "Western"]) await check(name);
  await apply();
  expect(screen.getAllByText(t.discover.noneNarrow)).toHaveLength(2); // on screen, and read out loud
});

test("several types, genres and decades show together, one of each in turn, and the window says who has no such list", async () => {
  vi.mocked(api.discover).mockImplementation(narrowed);
  await open();
  await openFilters();
  for (const name of ["Movies", "Series", "Books"]) await check(name);
  expect(offered(t.discover.genre)).toEqual(["Horror", "Western"]);
  const said = () => filters().getByRole("status").textContent;
  expect(said()).toBe("");
  await check("Horror");
  expect(said()).toBe("With these filters only movies and series show.");
  await check(t.discover.byRating); // a live Source answers for a genre or for the best rated, not for both
  expect(said()).toContain("By genre, series come by popularity");
  await check("1990s"); // the years are only known to a Catalog
  expect(said()).toBe("With these filters only movies show.");
  await check("1980s");
  await apply();
  expect(asked("movie")).toEqual([wants({ best: true, topic: "Horror", decade: 1990 }), wants({ best: true, topic: "Horror", decade: 1980 })]);
  expect(asked("series").filter((f) => f!.topic)).toEqual([]);
  expect(titles(t.discover.byRating)).toEqual(["Best Horror 1990", "Best Horror 1980"]);
  await press(t.filter.remove("1990s"));
  await press(t.filter.remove("1980s"));
  await settle();
  expect(titles(t.discover.byRating)).toEqual(["Best Horror", "Some Horror"]);
  // Only the types, and it is the rows again: of these.
  await press(t.filter.remove("Horror"));
  await press(t.filter.remove(t.discover.byRating));
  await settle();
  expect(screen.queryAllByRole("heading", { name: /^Popular / }).map((h) => h.textContent)).toEqual(["Popular movies", "Popular series", "Popular books"]);
  expect(row("Popular music")).toBeNull();
});

test("what was checked goes with the type that had it, and Cancel keeps everything as it was", async () => {
  vi.mocked(api.discover).mockImplementation(narrowed);
  await open(undefined, "movie");
  await openFilters();
  await check("1990s");
  await fireEvent.click(filters().getByRole("button", { name: t.form.cancel }));
  expect([app.picks, asked("movie")]).toEqual([noPicks(), []]);
  await openFilters();
  for (const name of ["1990s", "Movies", "Books"]) await check(name);
  expect(filters().queryByRole("group", { name: t.discover.decade })).toBeNull(); // no list of books by year here
  await apply();
  expect([app.route, app.picks]).toEqual([{ screen: "discover", type: "book" }, noPicks()]);
});

test("Best rated leaves out a type that has no such list, and the menu takes every filter off", async () => {
  vi.mocked(api.discover).mockImplementation(narrowed);
  await open();
  await openFilters();
  await check(t.discover.byRating);
  expect(filters().getByRole("status").textContent).toMatch(/^With these filters only .*movies.* show\.$/);
  expect(filters().getByRole("status").textContent).not.toContain("books");
  await apply();
  expect(titles(t.discover.byRating)).not.toContain("Some book");
  expect(titles(t.discover.byRating)).toContain("Best movie");
  // The same filters again are not another place, and neither is Discover without any.
  await openFilters();
  await apply();
  await press(t.pages.discover);
  expect([app.route, app.picks]).toEqual([{ screen: "discover", type: "all" }, noPicks()]);
  await press(t.pages.discover);
  await act(back);
  expect(app.picks.best).toBe(true);
  await act(back);
  expect(app.picks).toEqual(noPicks());
});

test("one filter taken off and checked again is still the same place", async () => {
  vi.mocked(api.discover).mockImplementation(narrowed);
  await open();
  await openFilters();
  for (const name of ["Movies", "Series"]) await check(name);
  await apply();
  const before = app.picks.types;
  await openFilters();
  for (const name of ["Movies", "Movies"]) await check(name);
  await apply();
  expect(app.picks.types).toEqual(before);
  await act(back);
  expect(app.picks).toEqual(noPicks());
});

test("among several lists, the one that failed says why and can be asked again, and the first page of each says it is so", async () => {
  let down = true;
  vi.mocked(api.discover).mockImplementation(async (type, source, page, f) => {
    if (type === "series" && f?.topic && down) return { ...reply(), problem: "TVmaze did not answer." };
    const base = await narrowed(type, source, page, f);
    return { ...base, more: true, ...(f?.topic ? { found: [one(`Horror ${type}`, type)] } : {}) };
  });
  await open();
  await openFilters();
  for (const name of ["Movies", "Series", "Horror"]) await check(name);
  await apply();
  expect(titles(t.discover.views.popular)).toEqual(["Horror movie"]);
  expect(screen.getByText("TVmaze did not answer.")).toBeTruthy();
  down = false;
  await press(t.found.retry);
  await settle();
  expect(titles(t.discover.views.popular)).toEqual(["Horror movie", "Horror series"]);
  expect(screen.getByText(t.discover.firsts)).toBeTruthy();
});

test("a decade still opens from the Catalog of this computer while the Source does not answer", async () => {
  vi.mocked(api.discover).mockImplementation(async (type, _source, _page, f) => (f?.decade ? reply([one("Old Movie", type)], { catalog: true, source: "imdb", titles: "imdb" }) : { ...reply([], { titles: "imdb" }), problem: "TMDB did not answer." }));
  await open(undefined, "movie");
  await openFilters();
  await check("1990s");
  await apply();
  expect(button(/^Old Movie/)).toBeTruthy();
});

test("a type that has no list opens the filters with nothing checked and no warning", async () => {
  await open(undefined, "comic");
  await openFilters();
  expect(group(t.discover.type).getAllByRole<HTMLInputElement>("checkbox").some((b) => b.checked)).toBe(false);
  expect(filters().getByRole("status").textContent).toBe("");
});

test("a type and a genre of the same name are two filters", async () => {
  vi.mocked(api.discover).mockImplementation(async (type) => reply([one(`Some ${type}`, type)], { topics: ["Music"] }));
  await open();
  await openFilters();
  await fireEvent.click(group(t.discover.type).getByLabelText("Music"));
  await fireEvent.click(group(t.discover.genre).getByLabelText("Music"));
  await apply();
  expect(screen.getAllByRole("button", { name: t.filter.remove("Music") })).toHaveLength(2);
});

test("the best rated of every type are asked for once what is popular came, and stand in one row", async () => {
  vi.mocked(api.discover).mockImplementation(async (type, _source, _page, f) => reply([one(`${f?.best ? "Best" : "Some"} ${type}`, type)], { best: type !== "music" }));
  works = [card("A")];
  await open();
  await settle();
  expect(titles(t.discover.byRating)).toEqual(["Best movie", "Best series", "Best book"]);
  const calls = vi.mocked(api.discover).mock.calls.map(([, , , f]) => !!f?.best);
  expect(calls.lastIndexOf(false)).toBeLessThan(calls.indexOf(true));
});

test("a new score changes the suggestions at once, without asking again", async () => {
  works = [...horror(), card("Alien", { topics: ["Space"] })];
  candidates = { movie: [maybe("Fright", ["Horror"]), maybe("Moon", ["Space"])] };
  await open("suggestions");
  expect(cards()).toEqual(["Fright"]);
  const calls = vi.mocked(api.suggested).mock.calls.length;
  works = works.map((w) => (w.title === "Alien" ? { ...w, score: 100 } : w));
  await act(refreshWorks);
  await settle();
  expect(cards()).toEqual(["Fright", "Moon"]);
  expect(vi.mocked(api.suggested).mock.calls).toHaveLength(calls);
});

test("an anime film is among the popular movies and among the popular anime, and once where both are shown together", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([live("tmdb", ["movie"]), live("kitsu", ["anime"])]);
  const film = one("Your Name.", "movie", { anime_like: true });
  vi.mocked(api.discover).mockImplementation(async (type, _source, _page, f) => reply(type === "movie" ? [film, one("Heat")] : [one("Kimi no Na wa.", "anime", { source: "kitsu" })], { best: true, topics: ["Drama"], titles: f ? "imdb" : null }));
  works = [card("A")];
  await open();
  await settle();
  expect(titles(t.discover.byRating)).toEqual(["Kimi no Na wa.", "Heat"]);
  await act(() => go({ screen: "discover", type: "movie" }));
  await settle();
  expect(screen.getByRole("button", { name: /^Your Name\./ })).toBeTruthy();
});

test("an anime film in the list is not suggested again, not even as the other type", async () => {
  works = [...horror(), card("Perfect Blue", { media_type: "anime", anime_film: true, year: 2020, topics: ["Horror"] })];
  candidates = { movie: [maybe("Perfect Blue", ["Horror"], [works[0].id]), maybe("Suspiria", ["Horror"], [works[0].id])] };
  await open("suggestions");
  expect(screen.queryByText("Perfect Blue")).toBeNull();
  expect(screen.getAllByText("Suspiria").length).toBeGreaterThan(0);
});
