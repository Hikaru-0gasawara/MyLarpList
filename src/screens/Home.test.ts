import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import source from "../lib/parts/NowCard.svelte?raw";
import { app, go, refreshWorks, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { DEFAULTS } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Found, Settings, WorkCard } from "../lib/types";
import Home from "./Home.svelte";

vi.mock("../lib/api");

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  app.added = {};
});

async function open(works: WorkCard[], settings: Partial<Settings> = {}) {
  vi.mocked(api.listWorks).mockResolvedValue(works);
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, ...settings });
  await start();
  return render(Home);
}

const planned = (n: number) => Array.from({ length: n }, (_, i) => card(`P${i}`, { status: "planned" }));
const cardOf = (title: string) => screen.getByRole("button", { name: new RegExp(`^${title}\\.`) }).closest("li") as HTMLElement;
const row = (name: string) => screen.getByRole("list", { name });

test("New for you and the suggestions have rows at home, in their place, and the settings turn them off", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", types: ["movie"], needs_key: false, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false }]);
  vi.mocked(api.discover).mockResolvedValue({ source: "tmdb", catalog: false, found: [], more: false, titles: null, problem: null });
  const works = [90, 80, 85].map((score, i) => card(`Horror ${i}`, { topics: ["Horror"], score, status: "finished", finished_on: "2026-01-02" }));
  const found = (title: string): Found => ({ source: "tmdb", code: title, media_type: "movie", title, year: 2024, creator: "", thumb: null, adult: false, anime_like: false, topics: ["Horror"] });
  vi.mocked(api.listNews).mockResolvedValue([{ id: 1, work_id: works[0].id, said: "The sequel is out", found_on: "2026-12-20", found: found("Horror 0, part 2") }]);
  vi.mocked(api.suggested).mockResolvedValue({ asked_at: "2026-12-22T09:00:00", found: [{ ...found("Smile"), because: [] }], problem: null });
  await open(works);
  await vi.waitFor(() => expect(row(t.home.rows.suggested)).toBeTruthy());
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([t.home.rows.continue, t.home.rows.suggested, t.home.rows.news, "Recently finished 3"]);
  expect(within(row(t.home.rows.news)).getByText("Sequel of Horror 0")).toBeTruthy();
  expect(within(row(t.home.rows.suggested)).getByText("You gave Horror 0 9.0.")).toBeTruthy();
  expect(vi.mocked(api.suggested).mock.calls).toEqual([["movie", works.map((w) => w.id).filter((_, i) => i !== 1).concat(works[1].id), ["Horror"], false]]);
  await act(() => (app.settings = { ...app.settings, suggestions: false }));
  expect(screen.queryByRole("list", { name: t.home.rows.suggested })).toBeNull();
});

test("a home without works, or with these rows hidden, asks for nothing", async () => {
  const hide = (...keys: string[]) => ({ home_rows: DEFAULTS.home_rows.map((x) => ({ ...x, shown: !keys.includes(x.key) })) });
  await open([]);
  cleanup();
  await open([card("A", { score: 90 }), card("B", { score: 90 }), card("C", { score: 90 })], hide("news", "suggested", "popular"));
  for (const ask of [api.sourcesState, api.listNews, api.suggested, api.discover]) expect(ask).not.toHaveBeenCalled();
});

test("in_progress_cards_say_how_far_and_how_much_is_left", async () => {
  await open([
    card("Saltmarsh Exchange", { media_type: "series", status: "in_progress", done: 40, total: 44 }),
    card("Lamplighter Garden", { media_type: "anime", status: "in_progress", done: 13, total: 13 }),
    card("Glass Winter", { media_type: "manga", status: "in_progress", done: 12 }),
    card("Vinland", { media_type: "manga", status: "in_progress", done: 12, latest: "1131" }),
    card("Salt Harbor", { media_type: "movie", status: "in_progress", year: 2023 }),
  ]);
  const saltmarsh = within(cardOf("Saltmarsh Exchange"));
  expect(saltmarsh.getByText("40 of 44 episodes")).toBeTruthy();
  expect(saltmarsh.getByText("4 left")).toBeTruthy();
  expect(cardOf("Saltmarsh Exchange").querySelector(".bar")?.getAttribute("aria-hidden")).toBe("true");
  const done = within(cardOf("Lamplighter Garden"));
  expect(done.getByText("13 of 13 episodes")).toBeTruthy();
  expect(done.getByText("All done")).toBeTruthy();
  expect(cardOf("Lamplighter Garden").textContent).not.toContain("0 left");
  const none = within(cardOf("Glass Winter"));
  expect(none.getByText("12 chapters")).toBeTruthy();
  expect(none.getByText("No total yet")).toBeTruthy();
  expect(within(cardOf("Vinland")).getByText("12 of 1,131 so far")).toBeTruthy();
  // A movie has no progress to count: its type and year stand in.
  expect(within(cardOf("Salt Harbor")).getByText("Movie, 2023")).toBeTruthy();
  expect(cardOf("Salt Harbor").textContent).not.toContain("No total yet");
});

test("thousands_are_grouped_alike_on_both_lines", async () => {
  await open([
    card("Long Book", { media_type: "book", status: "in_progress", done: 300, total: 1500 }),
    card("Longer Book", { media_type: "book", status: "in_progress", done: 1200, total: 1500 }),
  ]);
  const long = within(cardOf("Long Book"));
  expect(long.getByText("300 of 1,500 pages")).toBeTruthy();
  expect(long.getByText("1,200 left")).toBeTruthy();
  expect(within(cardOf("Longer Book")).getByText("1,200 of 1,500 pages")).toBeTruthy();
});

test("a_long_title_is_cut_and_kept_whole_in_its_title", async () => {
  const long = "The Extraordinarily Long and Winding Chronicle of the Lighthouse Keepers of the Northern Archipelago";
  const work = card(long, { media_type: "series", status: "in_progress", done: 3, total: 10 });
  await open([work]);
  const title = within(row(t.home.rows.continue)).getByText(long, { selector: "b" });
  expect(title.getAttribute("title")).toBe(long);
  // One line, cut with an ellipsis: jsdom draws nothing, so the rule itself is read.
  const rule = source.match(/\n {2}b\{([^}]*)\}/)?.[1] ?? "";
  for (const part of ["white-space:nowrap", "overflow:hidden", "text-overflow:ellipsis"]) expect(rule).toContain(part);
  await fireEvent.click(title);
  expect(app.route).toEqual({ screen: "work", id: work.id });
});

test("a_poster_row_is_one_tab_stop_and_the_arrows_walk_it", async () => {
  await open(planned(4));
  const posters = within(row(t.home.rows.planned)).getAllByRole("button");
  const stops = () => posters.map((p) => p.getAttribute("tabindex"));
  expect(stops()).toEqual(["0", "-1", "-1", "-1"]);
  posters[0].focus();
  for (const [key, at] of [["ArrowRight", 1], ["ArrowRight", 2], ["ArrowLeft", 1], ["End", 3], ["Home", 0]] as const) {
    await fireEvent.keyDown(document.activeElement as HTMLElement, { key });
    expect(document.activeElement).toBe(posters[at]);
    expect(stops()).toEqual(posters.map((_, i) => (i === at ? "0" : "-1")));
  }
});

test("the_row_arrows_are_not_in_the_tab_order", async () => {
  const wide = vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(1000);
  const seen = vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(300);
  try {
    await open(planned(12));
    const list = row(t.home.rows.planned);
    const arrows = () => [...(list.closest("section") as HTMLElement).querySelectorAll("button[aria-hidden=true]")];
    // At the start only the arrow to the right shows.
    expect(arrows()).toHaveLength(1);
    list.scrollLeft = 200;
    await fireEvent.scroll(list);
    expect(arrows()).toHaveLength(2);
    for (const arrow of arrows()) expect(arrow.getAttribute("tabindex")).toBe("-1");
    // A window wide enough for the whole row: nothing to scroll, no arrows.
    wide.mockReturnValue(300);
    list.scrollLeft = 0;
    await fireEvent(window, new Event("resize"));
    expect(arrows()).toHaveLength(0);
  } finally {
    wide.mockRestore();
    seen.mockRestore();
  }
});

test("a_row_arrow_scrolls_nine_tenths_of_its_width_smoothly_unless_motion_is_reduced", async () => {
  const wide = vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(1000);
  const seen = vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(300);
  const scrollBy = vi.fn();
  Element.prototype.scrollBy = scrollBy; // jsdom has none
  let reduce = true;
  vi.stubGlobal("matchMedia", (query: string) => ({ matches: reduce && query === "(prefers-reduced-motion: reduce)" }));
  try {
    await open(planned(12));
    const next = (row(t.home.rows.planned).closest("section") as HTMLElement).querySelector("button[aria-hidden=true]") as HTMLElement;
    await fireEvent.click(next);
    expect(scrollBy).toHaveBeenLastCalledWith({ left: 270, behavior: "auto" });
    reduce = false;
    await fireEvent.click(next);
    expect(scrollBy).toHaveBeenLastCalledWith({ left: 270, behavior: "smooth" });
  } finally {
    wide.mockRestore();
    seen.mockRestore();
    delete (Element.prototype as Partial<Element>).scrollBy;
    vi.unstubAllGlobals();
  }
});

test("row_titles_show_how_many_there_are", async () => {
  await open([...planned(35), card("Now", { media_type: "series", status: "in_progress", done: 1, total: 2 })]);
  expect(screen.getByRole("heading", { level: 2, name: "Planned 35" }).querySelector(".n")?.textContent).toBe("35");
  expect(screen.getByRole("heading", { level: 2, name: "Continue 1" })).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2, name: "Series in progress 1" })).toBeTruthy();
  expect(within(row(t.home.rows.planned)).getAllByRole("button")).toHaveLength(31); // 30 covers and See all
});

test("what_is_in_progress_has_a_row_for_each_type_with_how_far_and_the_plus_one", async () => {
  const anime = card("Frieren", { media_type: "anime", status: "in_progress", done: 7, total: 28 });
  await open([card("Heat", { media_type: "movie", status: "in_progress", year: 1995 }), anime, card("Berserk", { media_type: "manga", status: "in_progress", done: 12 })]);
  await vi.waitFor(() => expect(app.popular.types).toEqual([])); // nobody to say what is popular
  expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Continue 3", "Movies in progress 1", "Anime in progress 1", "Manga in progress 1"]);
  const list = within(row("Anime in progress"));
  expect(list.getByText("7 of 28 episodes")).toBeTruthy();
  expect(list.getByRole("button", { name: /^Frieren,.*7 of 28 episodes/ }).querySelector<HTMLElement>(".meter i")!.style.width).toBe("25%");
  expect(row("Anime in progress").querySelector<HTMLElement>(`[data-plus="${anime.id}"]`)!.tabIndex).toBe(0);
  // Caught up with one that goes on has the whole bar, as on its page.
  app.works = app.works.map((w) => (w.id === anime.id ? { ...w, done: 28, release: "running" } : w));
  await vi.waitFor(() => expect(row("Anime in progress").querySelector<HTMLElement>(".meter:not(.none) i")!.style.width).toBe("100%"));
  // A movie has nothing to count: its type and year stay.
  expect(within(row("Movies in progress")).getByText("Movie, 1995")).toBeTruthy();
  expect(row("Movies in progress").querySelector("[data-plus]")).toBeNull();
  await fireEvent.click(screen.getByRole("button", { name: "Manga in progress 1" }));
  expect(app.route).toEqual({ screen: "library" });
  expect(app.filters).toMatchObject({ type: "manga", status: "in_progress" });
});

test("undo_gives_the_focus_back_to_the_plus_one_that_was_pressed", async () => {
  await open([card("Frieren", { media_type: "anime", status: "in_progress", done: 7, total: 28 })]);
  vi.mocked(api.setProgress).mockResolvedValue({} as never);
  const plus = row("Anime in progress").querySelector<HTMLElement>("[data-plus]")!;
  plus.focus();
  await fireEvent.click(plus);
  await vi.waitFor(() => expect(app.toast?.undo).toBeTruthy());
  plus.blur();
  await app.toast!.undo!();
  expect(document.activeElement).toBe(plus);
});

test("planned_shows_what_most_people_think_until_you_give_a_score", async () => {
  await open([card("Heat", { media_type: "movie", status: "planned", rated: [["imdb", 83]] }), card("Alien", { media_type: "movie", status: "planned", score: 90, rated: [["imdb", 85]] })]);
  const [alien, heat] = within(row(t.home.rows.planned)).getAllByRole("button");
  expect(heat.getAttribute("aria-label")).toContain("Public score 8.3");
  expect(heat.querySelector(".most")?.textContent).toContain("8.3");
  expect(alien.getAttribute("aria-label")).not.toContain("Public score");
  expect(alien.querySelector(".most")).toBeNull();
});

test("popular_now_mixes_the_types_without_what_is_in_the_list_and_is_gone_when_nobody_answers", async () => {
  const found = (media_type: Found["media_type"], title: string) => ({ source: "tmdb", code: title, media_type, title, year: 2020, creator: "", cover: null, original_title: null }) as unknown as Found;
  const reply = (...list: Found[]) => ({ source: "tmdb", catalog: false, found: list, more: false, titles: null, problem: null });
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", on: true, types: ["movie", "series"] }] as never);
  vi.mocked(api.listCodes).mockResolvedValue([["tmdb", "Heat", 1]]);
  vi.mocked(api.discover).mockImplementation(async (type) => (type === "movie" ? reply(found("movie", "Heat"), found("movie", "Alien"), found("movie", "Jaws")) : reply(found("series", "Dark"))));
  await open(planned(1));
  await vi.waitFor(() => expect([...row(t.home.rows.popular).querySelectorAll("[data-found] b")].map((b) => b.textContent)).toEqual(["Alien", "Dark", "Jaws"]));
  // One that the list turns out to have, by another code, stays in its place as that work.
  const heat = app.works[0];
  vi.mocked(api.addFromSource).mockResolvedValue({ id: heat.id, existing: true, missed: [] });
  vi.mocked(api.listCodes).mockResolvedValue([["tmdb", "Heat", 1], ["tmdb", "Alien", heat.id]]);
  const alien = () => row(t.home.rows.popular).querySelector("[data-act]")!.closest("li")!;
  await fireEvent.click(alien().querySelector("[data-act=bookmark]")!);
  await vi.waitFor(() => expect(alien().querySelector("[data-act=status]")).toBeTruthy());
  expect(alien().querySelector("b")!.textContent).toBe(heat.title);
  await fireEvent.click(screen.getByRole("button", { name: t.home.rows.popular }));
  expect(app.route).toEqual({ screen: "discover", type: "all", view: "popular" });
  cleanup();
  vi.mocked(api.discover).mockRejectedValue("No connection.");
  await open(planned(1));
  await vi.waitFor(() => expect(app.popular.of.series?.reply.problem).toBe("No connection."));
  expect(screen.queryByRole("heading", { name: t.home.rows.popular })).toBeNull();
});

test("the_rows_that_come_from_discover_keep_their_place_until_every_type_answered", async () => {
  const found = (title: string): Found => ({ source: "tmdb", code: title, media_type: "movie", title, year: 2020, creator: "", thumb: null, adult: false, anime_like: false, topics: ["Horror"] });
  const reply = (...list: Found[]) => ({ source: "tmdb", catalog: false, found: list, more: false, titles: null, problem: null });
  let series!: (r: ReturnType<typeof reply>) => void;
  let maybe!: () => void;
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", on: true, types: ["movie", "series"] }] as never);
  vi.mocked(api.discover).mockImplementation((type) => (type === "movie" ? Promise.resolve(reply(found("Alien"))) : new Promise((r) => (series = r))));
  vi.mocked(api.suggested).mockImplementation((type) => new Promise((r) => (maybe = () => r({ asked_at: "2026-12-22T09:00:00", found: type === "movie" ? [{ ...found("Smile"), because: [] }] : [], problem: null }))));
  const rows = () => screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  await open([90, 80, 85].map((score, i) => card(`Horror ${i}`, { topics: ["Horror"], score, status: "finished", finished_on: "2026-01-02" })));
  await vi.waitFor(() => expect(app.popular.of.movie?.reply.found).toHaveLength(1));
  const before = rows();
  expect(before).toEqual([t.home.rows.continue, t.home.rows.popular, t.home.rows.suggested, "Recently finished 3"]);
  expect(screen.queryByRole("list", { name: t.home.rows.popular })).toBeNull();
  await act(() => series(reply()));
  await act(() => maybe());
  await vi.waitFor(() => expect(row(t.home.rows.popular)).toBeTruthy());
  expect(rows()).toEqual(before);
});

test("see_all_stands_at_the_end_of_a_row_that_is_cut_and_the_arrows_reach_it", async () => {
  await open(planned(35));
  const end = within(row(t.home.rows.planned)).getByRole("button", { name: "See all 35 works" });
  const covers = within(row(t.home.rows.planned)).getAllByRole("button");
  covers[0].focus();
  await fireEvent.keyDown(covers[0], { key: "End" });
  expect(document.activeElement).toBe(end);
  expect(covers.filter((c) => c.tabIndex === 0)).toEqual([end]);
  // A window where the whole row fits takes that button away, and the row keeps a Tab stop.
  vi.mocked(api.listWorks).mockResolvedValue(planned(4));
  await act(() => refreshWorks());
  expect(within(row(t.home.rows.planned)).getAllByRole("button").map((b) => b.tabIndex)).toEqual([0, -1, -1, -1]);
  vi.mocked(api.listWorks).mockResolvedValue(planned(35));
  await act(() => refreshWorks());
  await fireEvent.click(within(row(t.home.rows.planned)).getByRole("button", { name: "See all 35 works" }));
  expect(app.filters).toMatchObject({ type: "all", status: "planned" });
  cleanup();
  await open(planned(4)); // all of them, and they fit
  expect(within(row(t.home.rows.planned)).queryByRole("button", { name: /^See all/ })).toBeNull();
});

test("a_row_count_groups_its_thousands", async () => {
  await open(planned(1001));
  expect(screen.getByRole("heading", { level: 2, name: "Planned 1,001" })).toBeTruthy();
});

test("alt_and_ctrl_arrows_on_a_cover_leave_the_focus_where_it_is", async () => {
  await open(planned(4));
  const posters = within(row(t.home.rows.planned)).getAllByRole("button");
  posters[1].focus();
  for (const mod of ["altKey", "ctrlKey", "metaKey"]) {
    expect(await fireEvent.keyDown(posters[1], { key: "ArrowLeft", [mod]: true })).toBe(true); // not taken: Alt+Left goes back
    expect(document.activeElement).toBe(posters[1]);
  }
});

test("the_title_of_the_first_row_opens_progress", async () => {
  await open([card("Now", { media_type: "series", status: "in_progress", done: 1, total: 2 })]);
  await fireEvent.click(screen.getByRole("button", { name: "Continue 1" }));
  expect(app.route).toEqual({ screen: "progress" });
  cleanup();
  await open([card("Later", { status: "planned" })]);
  expect(screen.getByText(t.home.nothingInProgress)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Continue/ })).toBeNull(); // nothing to open
});

test("the_title_of_a_row_opens_its_works_without_the_filters_of_before", async () => {
  for (const [key, filters] of [["recently_finished", { status: "finished" }], ["planned", { status: "planned" }], ["highest", { status: "all", sort: "score" }]] as const) {
    await open([card("One", { status: key === "planned" ? "planned" : "finished", score: key === "planned" ? null : 90, finished_on: key === "planned" ? null : "2026-12-01" })], { home_rows: [{ key, shown: true }] });
    app.filters = { ...app.filters, type: "movie", topics: ["Horror"], tags: ["DVD"], tier: "great" };
    await fireEvent.click(screen.getByRole("button", { name: `${t.home.rows[key]} 1` }));
    expect(app.filters).toMatchObject({ type: "all", topics: [], tags: [], tier: null, ...filters });
    cleanup();
  }
});

test("all of a card of Continue opens its work, and the plus one over it does not", async () => {
  const andor = card("Andor", { media_type: "series", status: "in_progress", done: 3, total: 12 });
  vi.mocked(api.setProgress).mockResolvedValue({} as never);
  await open([andor, card("Heat", { status: "in_progress" })]);
  const list = row(t.home.rows.continue);
  await fireEvent.click(list.querySelector("[data-plus]")!);
  expect(app.route.screen).toBe("home");
  await fireEvent.click(within(list).getByText("4 of 12 episodes"));
  expect(app.route).toEqual({ screen: "work", id: andor.id });
  // One Tab stop, as in the rows of covers.
  expect([...list.querySelectorAll<HTMLElement>("[data-i]")].map((x) => x.tabIndex)).toEqual([0, -1]);
});

test("the mouse drags a row, and what it lets go over is not clicked", async () => {
  const wide = vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(1000);
  const seen = vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(300);
  Element.prototype.setPointerCapture = vi.fn(); // jsdom has none
  vi.stubGlobal("matchMedia", () => ({ matches: true })); // reduced motion: it stops where it is let go
  try {
    await open([card("Heat", { status: "in_progress" })]);
    const list = row(t.home.rows.continue);
    const heat = within(list).getByRole("button", { name: /^Heat/ });
    const at = (name: string, clientX: number, more = {}) => heat.dispatchEvent(new PointerEvent(name, { bubbles: true, pointerType: "mouse", buttons: 1, clientX, ...more }));
    at("pointerdown", 200);
    at("pointermove", 197); // a hand that shakes
    expect(list.scrollLeft).toBe(0);
    at("pointermove", 120);
    expect(list.scrollLeft).toBe(80);
    at("pointerup", 120, { buttons: 0 });
    await fireEvent.click(heat, { detail: 1 });
    expect(app.route.screen).toBe("home");
    at("pointermove", 20, { buttons: 0 }); // the button is up
    expect(list.scrollLeft).toBe(80);
    expect(list.style.cursor).toBe("");
    // Let go outside the row: a press that begins there is not of this one.
    at("pointerdown", 200);
    document.body.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerType: "mouse" }));
    at("pointermove", 100);
    expect(list.scrollLeft).toBe(80);
    await fireEvent.click(heat, { detail: 0 }); // Enter
    expect(app.route.screen).toBe("work");
    go({ screen: "home" });
    at("pointerdown", 100, { pointerType: "touch" }); // a finger scrolls it by itself
    at("pointermove", 20, { pointerType: "touch" });
    expect(list.scrollLeft).toBe(80);
    await fireEvent.click(heat, { detail: 1 });
    expect(app.route.screen).toBe("work");
  } finally {
    wide.mockRestore();
    seen.mockRestore();
    delete (Element.prototype as Partial<Element>).setPointerCapture;
    vi.unstubAllGlobals();
  }
});
