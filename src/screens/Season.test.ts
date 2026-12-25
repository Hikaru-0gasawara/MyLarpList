import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card, comes } from "../lib/test-works";
import type { Out, Settings } from "../lib/types";
import Calendar from "./Calendar.svelte";

vi.mock("../lib/api");

const x = t.season;
const anime = (title: string, over: Partial<Out> = {}) => comes(title, { media_type: "anime", source: "kitsu", kind: "tv", ...over });
const MINE = card("In My List", { media_type: "anime", status: "planned" });

beforeEach(() => {
  vi.useFakeTimers({ now: new Date("2026-12-22T15:00:00"), toFake: ["Date"] });
  return () => vi.useRealTimers();
});

async function open(out: Out[] | null, settings: Settings = LIBRARY) {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(settings);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([MINE]);
  vi.mocked(api.listCodes).mockResolvedValue([["kitsu", "in my list", MINE.id]]);
  vi.mocked(api.listHidden).mockResolvedValue([anime("Hidden")]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.season).mockResolvedValue({ asked_at: out && "2026-12-22T14:00:00", out: out ?? [], problem: null });
  vi.mocked(api.getCalendar).mockResolvedValue({ schedules: [], parts: [], releases: [], airing: [], theaters: [] });
  vi.mocked(api.released).mockResolvedValue({ asked_at: "2026-12-22T14:00:00", out: [], problem: null });
  await start();
  app.released = {};
  app.season = { day: null, type: "anime", sort: "popular" };
  app.route = { screen: "calendar" };
  app.calendar = { ...app.calendar, view: "season" };
  render(Calendar);
}
const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const titles = (list: string) => within(screen.getByRole("list", { name: list })).getAllByRole("listitem").map((li) => li.querySelector("b")!.textContent);

test("the season of today has its anime by format, with the next episode of each", async () => {
  await open([
    anime("Weekly", { on: "2026-10-04", airs: "2026-10-04" }),
    anime("In My List"),
    anime("Hidden"),
    anime("Without a Day", { on: null }),
    anime("Old One", { kind: "continuing", on: "1999-10-20", airs: "1999-10-20" }),
    anime("Extra", { kind: "ova" }),
  ]);
  await screen.findAllByText("Weekly");
  expect(screen.getByRole("heading", { name: "Fall 2026" })).toBeTruthy(); // the season of today opens first, and says it is
  expect(vi.mocked(api.season).mock.calls).toEqual([["anime", "2026-10-01", false]]);
  await waitFor(() => expect(titles(x.kinds.tv)).toEqual(["Weekly", "In My List", "Without a Day"]));
  expect([...document.querySelectorAll("section h2")].map((h) => h.textContent)).toEqual([`${x.kinds.tv} 3`, `${x.kinds.continuing} 1`, `${x.kinds.other} 1`]);
  expect(screen.getByText("Next episode 27 Dec 2026")).toBeTruthy(); // a Sunday
  expect(screen.getByText(x.span("fall", true))).toBeTruthy();
  expect(screen.getByText(x.noDay)).toBeTruthy();
  await waitFor(() => expect(document.querySelector(`[data-work="${MINE.id}"]`)).toBeTruthy()); // its own cover
});

test("each cover counts down to what is ahead of it: to the second with an hour, in days without one", async () => {
  await open([
    anime("Soon", { on: "2026-10-04", airs: "2026-10-04T00:30" }),
    anime("New Year Film", { kind: "movie", on: "2026-12-31" }),
    anime("Tomorrow Film", { kind: "movie", on: "2026-12-23" }),
    anime("Over", { on: "2026-10-04", airs: "2026-10-04", until: "2026-12-20" }),
  ]);
  await screen.findAllByText("Soon");
  const clock = (title: string) => [...document.querySelectorAll("li")].find((li) => li.querySelector("b")?.textContent === title)!.querySelector<HTMLElement>(".clock");
  const said = (title: string) => clock(title)?.textContent!.replace(/\s+/g, " ").trim();
  const left = Date.parse("2026-12-26T15:30:00Z") - Date.now();
  const digits = () => clock("Soon")!.querySelectorAll("strong");
  expect(clock("Soon")!.textContent!.trim()).toMatch(/^\d+d\s*\d\dh\s*\d\dm\s*\d\ds$/);
  expect(digits()[0].textContent).toBe(String(Math.floor(left / 86_400_000)));
  expect([said("New Year Film"), said("Tomorrow Film"), said("Over")]).toEqual(["9 days", "Tomorrow", undefined]);
  // It ticks, and the last day has the color that calls.
  const before = digits()[3].textContent;
  vi.setSystemTime(Date.now() + 5000);
  await waitFor(() => expect(digits()[3].textContent).not.toBe(before), { timeout: 2500 });
  expect(clock("Soon")!.classList.contains("soon")).toBe(false);
  vi.setSystemTime(Date.parse("2026-12-26T15:30:00Z") - 3_661_000);
  await waitFor(() => expect(clock("Soon")!.classList.contains("soon")).toBe(true), { timeout: 2500 });
  expect(clock("Soon")!.textContent!.trim()).toMatch(/^01h\s*01m\s*0\ds$/);
});

test("the seasons before and after are one click away by name, any other is in the list, and one button comes back", async () => {
  await open([anime("One")]);
  await press(`${x.after}: Winter 2027`);
  expect(screen.getByRole("heading", { name: "Winter 2027" })).toBeTruthy();
  expect(screen.getByText("January to March")).toBeTruthy();
  await waitFor(() => expect(vi.mocked(api.season).mock.lastCall).toEqual(["anime", "2027-01-01", false]));
  await press(`${x.after}: Spring 2027`);
  await press(`${x.before}: Winter 2027`);
  await fireEvent.change(screen.getByLabelText(x.pick), { target: { value: "2025-07-01" } });
  expect(screen.getByRole("heading", { name: "Summer 2025" })).toBeTruthy();
  await press(x.back);
  expect(screen.getByRole("heading", { name: "Fall 2026" })).toBeTruthy();
  expect(document.activeElement?.tagName).toBe("H2");
  expect(app.season.day).toBeNull();
});

test("the order changes, and what has no day goes last", async () => {
  await open([anime("Zeta", { on: "2026-10-09" }), anime("Alpha", { on: null }), anime("Mid", { on: "2026-10-02" })]);
  await screen.findAllByText("Zeta");
  const sort = (value: string) => fireEvent.change(screen.getByLabelText(x.sort), { target: { value } });
  await sort("day");
  expect(titles(x.kinds.tv)).toEqual(["Mid", "Zeta", "Alpha"]);
  await sort("title");
  expect(titles(x.kinds.tv)).toEqual(["Alpha", "Mid", "Zeta"]);
});

test("the manga have a season too, and without a Source the page says what it needs", async () => {
  await open(null);
  await screen.findByText(x.needs.anime!);
  vi.mocked(api.season).mockResolvedValue({ asked_at: "2026-12-22T14:00:00", out: [comes("Fresh Manga", { media_type: "manga", source: "mangabaka", kind: "manga", on: "2026-11-05" }), comes("From Korea", { media_type: "manga", source: "mangabaka", kind: "manhwa", on: "2026-11-06" })], problem: null });
  await press(t.types.manga.many);
  await screen.findAllByText("Fresh Manga");
  expect(titles(x.kinds.manhwa)).toEqual(["From Korea"]);
  expect(vi.mocked(api.season).mock.lastCall).toEqual(["manga", "2026-10-01", false]);
});

test("with anime and manga turned off there is no season to show", async () => {
  await open([], { ...LIBRARY, menu_types: LIBRARY.menu_types.map((s) => ({ ...s, shown: s.shown && s.key !== "anime" && s.key !== "manga" })) });
  expect(screen.getByText(x.typesOff)).toBeTruthy();
  expect(api.season).not.toHaveBeenCalled();
});
