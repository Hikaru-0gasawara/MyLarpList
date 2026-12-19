import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import source from "../lib/parts/NowCard.svelte?raw";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { DEFAULTS } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Settings, WorkCard } from "../lib/types";
import Home from "./Home.svelte";

vi.mock("../lib/api");

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(DEFAULTS);
  vi.mocked(api.listTags).mockResolvedValue([]);
});

async function open(works: WorkCard[], settings: Partial<Settings> = {}) {
  vi.mocked(api.listWorks).mockResolvedValue(works);
  vi.mocked(api.getSettings).mockResolvedValue({ ...DEFAULTS, ...settings });
  await start();
  return render(Home);
}

const planned = (n: number) => Array.from({ length: n }, (_, i) => card(`P${i}`, { status: "planned" }));
const cardOf = (title: string) => screen.getByRole("button", { name: title }).closest("li") as HTMLElement;
const row = (name: string) => screen.getByRole("list", { name });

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
  const title = screen.getByRole("button", { name: long });
  expect(title.textContent).toBe(long);
  expect(title.getAttribute("title")).toBe(long);
  // One line, cut with an ellipsis: jsdom draws nothing, so the rule itself is read.
  const rule = source.match(/\.tt\{([^}]*)\}/)?.[1] ?? "";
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
  await open([...planned(25), card("Now", { media_type: "series", status: "in_progress", done: 1, total: 2 })]);
  expect(screen.getByRole("heading", { level: 2, name: "Planned 25" }).querySelector(".n")?.textContent).toBe("25");
  expect(screen.getByRole("heading", { level: 2, name: "In progress 1" })).toBeTruthy();
  expect(within(row(t.home.rows.planned)).getAllByRole("button")).toHaveLength(20);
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

test("see_all_on_in_progress_and_up_next_opens_everything_with_no_filter", async () => {
  for (const key of ["in_progress", "up_next"]) {
    await open([card("Now", { media_type: "series", status: "in_progress", done: 1, total: 2 })], { home_rows: [{ key, shown: true }] });
    app.filters = { ...app.filters, type: "movie", status: "planned", topics: ["Horror"], tags: ["DVD"], tier: "great" };
    await fireEvent.click(screen.getByRole("button", { name: t.home.seeEverything }));
    expect(app.route).toEqual({ screen: "library" });
    expect(app.filters).toMatchObject({ type: "all", status: "all", topics: [], tags: [], tier: null });
    cleanup();
  }
});

test("see_all_on_the_other_rows_opens_their_works", async () => {
  for (const [key, filters] of [["recently_finished", { status: "finished" }], ["planned", { status: "planned" }], ["highest", { status: "all", sort: "score" }]] as const) {
    await open([card("One", { status: key === "planned" ? "planned" : "finished", score: key === "planned" ? null : 90, finished_on: key === "planned" ? null : "2026-12-01" })], { home_rows: [{ key, shown: true }] });
    await fireEvent.click(screen.getByRole("button", { name: t.home.seeAll(t.home.rows[key]) }));
    expect(app.filters).toMatchObject({ type: "all", ...filters });
    cleanup();
  }
});
