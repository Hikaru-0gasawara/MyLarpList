import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { localZone, plus } from "../lib/calendar";
import { app, go, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { DEFAULTS, LIBRARY } from "../lib/test-settings";
import { card, comes } from "../lib/test-works";
import type { CalendarDates, MediaType, Out, PartDate, Schedule, Settings } from "../lib/types";
import Calendar from "./Calendar.svelte";

vi.mock("../lib/api");

const x = t.calendar;
const MANGA = card("One Piece", { media_type: "manga", status: "in_progress" });
const ANIME = card("One Piece", { media_type: "anime", status: "in_progress", year: 1999 });
const SHOW = card("Severance", { media_type: "series", status: "in_progress" });
const GAME = card("Hollow Knight", { media_type: "game", status: "planned" }); // its type is off
const rule = (over: Partial<Schedule> = {}): Schedule => ({ id: 1, work_id: null, title: "Radio show", repeat: "weekly", weekdays: [3], every_days: null, time: null, zone: localZone(), starts_on: "2026-12-01", ends_on: null, paused_on: null, paused_until: null, ...over });
const part = (number: number, on: string): PartDate => ({ work_id: SHOW.id, unit: "episode", season: 2, number, on, at: null, source: "tvmaze" });

let stored: CalendarDates;

beforeEach(() => {
  vi.useFakeTimers({ now: new Date("2026-12-22T15:00:00"), toFake: ["Date"] });
  return () => vi.useRealTimers();
});

/** With the movies and the games on, and the releases too. */
const WITH: Settings = { ...LIBRARY, menu_types: LIBRARY.menu_types.map((x) => ({ ...x, shown: x.shown || x.key === "game" })) };
/** What Rust answers of each type. A type that is not here has no Source ready. */
let out: Partial<Record<MediaType, Out[]>> = {};

async function open(dates: Partial<CalendarDates> = {}, settings: Settings = { ...LIBRARY, releases: false }) {
  vi.resetAllMocks();
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event("close")); };
  stored = { schedules: [], parts: [], releases: [], airing: [], theaters: [], ...dates };
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(settings);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([MANGA, ANIME, SHOW, GAME]);
  vi.mocked(api.getCalendar).mockImplementation(async () => stored);
  vi.mocked(api.released).mockImplementation(async (type) => ({ asked_at: out[type] ? "2026-12-22T14:00:00" : null, out: out[type] ?? [], problem: null }));
  vi.mocked(api.listCodes).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  await start();
  app.released = {};
  app.calendar = { month: null, view: "month", whole: false, open: [], find: "" };
  app.route = { screen: "calendar" };
  render(Calendar);
  await screen.findByRole("heading", { name: x.yours });
}

const cell = (day: number) => [...document.querySelectorAll("td:not(.out)")].find((c) => c.querySelector(".num")!.textContent === String(day)) as HTMLElement;
const dated = () => [...document.querySelectorAll<HTMLElement>("[data-date]")].map((e) => e.dataset.date);
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
/** One of the choices behind Options. The panel stays open after a choice, and closes after a command. */
async function option(role: string, name: string) {
  if (!screen.queryByRole("group", { name: /^Options/ })) await press(/^Options/);
  await fireEvent.click(within(screen.getByRole("group", { name: /^Options/ })).getByRole(role, { name }));
}
const dialog = () => document.querySelector("dialog")!;
const field = (name: string) => within(dialog()).getByLabelText(new RegExp(`^${name}( \\(|$)`)) as HTMLInputElement;

test("the month shows today, the schedules and what the sources expect, and a click opens the work", async () => {
  await open({ schedules: [rule({ work_id: MANGA.id, title: "", weekdays: [0], time: "21:30" })], parts: [part(5, "2026-12-24"), part(6, "2026-12-24")] });
  expect(screen.getByRole("heading", { name: "December 2026" })).toBeTruthy();
  expect(document.querySelector("[aria-current=date] .num")!.textContent).toBe("22");
  expect([...document.querySelectorAll("th")].map((h) => h.textContent)).toEqual(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]);
  const [sunday, thursday] = [within(cell(27)).getByRole("button"), within(cell(24)).getByRole("button")];
  expect(sunday.textContent).toContain("One Piece21:30");
  expect(sunday.classList.contains("told")).toBe(false);
  expect(thursday.title).toBe("Severance: Season 2, episodes 5 to 6, expected, from TVmaze");
  expect(thursday.classList.contains("told")).toBe(true);
  expect(screen.getByText(x.legend)).toBeTruthy();
  await fireEvent.click(thursday);
  expect(app.route).toEqual({ screen: "work", id: SHOW.id });
});

test("the arrows change the month, ask for its days, and Today comes back", async () => {
  await open({ schedules: [rule()] });
  expect(vi.mocked(api.getCalendar).mock.lastCall).toEqual(["2026-11-29", "2027-01-02"]);
  expect(screen.queryByRole("button", { name: x.today })).toBeNull();
  await press(x.after);
  expect(screen.getByRole("heading", { name: "January 2027" })).toBeTruthy();
  await waitFor(() => expect(vi.mocked(api.getCalendar).mock.lastCall).toEqual(["2026-12-27", "2027-02-06"]));
  await press(x.today);
  expect(screen.getByRole("heading", { name: "December 2026" })).toBeTruthy();
  expect(document.activeElement?.tagName).toBe("H1"); // the button that had the focus is gone
  await press(x.before);
  expect(screen.getByText(x.emptyMonth("November 2026"))).toBeTruthy();
});

test("a day with more than three dates leads to that day in the list", async () => {
  await open({ schedules: [1, 2, 3, 4, 5].map((id) => rule({ id, title: `Show ${id}`, repeat: "once", starts_on: "2026-12-10" })) });
  expect(within(cell(10)).getAllByRole("button")).toHaveLength(4);
  await fireEvent.click(within(cell(10)).getByText(x.more(2)));
  // The day has passed, and it still shows.
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Thursday, 10 Dec 2026"));
  expect(dated()).toHaveLength(5);
});

test("the list of this month starts today, and the days before it are one click away", async () => {
  await open({ schedules: [rule()], parts: [part(5, "2026-12-22")] });
  await option("button", x.views.list);
  const days = () => [...document.querySelectorAll("h3")].map((h) => h.textContent);
  expect(days()).toEqual(["Today, Tuesday, 22 Dec 2026", "Tomorrow, Wednesday, 23 Dec 2026", "Wednesday, 30 Dec 2026"]);
  await press(x.earlier(3));
  expect(days()).toHaveLength(6);
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Wednesday, 2 Dec 2026"));
  expect(app.calendar.whole).toBe(true); // Back from a work finds them open
  expect(screen.queryByRole("button", { name: /earlier/ })).toBeNull();
});

test("a type that is turned off hides its dates, and one that is off in the settings is not even there", async () => {
  await open({ schedules: [rule({ repeat: "once", starts_on: "2026-12-25" }), rule({ id: 2, title: "", work_id: ANIME.id, repeat: "once", starts_on: "2026-12-25" })], releases: [{ work_id: GAME.id, on: "2026-12-25", source: "igdb" }], parts: [part(1, "2026-12-26")] });
  expect(dated()).toEqual(["schedule-2-2026-12-25", "schedule-1-2026-12-25", `work-${SHOW.id}-episode-2-1`]);
  await press(/^Options/);
  const types = within(screen.getByRole("group", { name: x.types }));
  expect(types.getByRole("button", { name: t.types.anime.many }).getAttribute("aria-pressed")).toBe("true");
  await option("button", t.types.series.many);
  // A schedule that is of no work has no type to turn off.
  await waitFor(() => expect(dated()).toEqual(["schedule-2-2026-12-25", "schedule-1-2026-12-25"]));
  expect(app.settings.releases_off).toEqual(["series"]);
  expect(screen.getByRole("button", { name: x.optionsOff(2) }).textContent).toBe("Options2"); // the releases are off too: closed, the button still says that something is hidden
  await option("button", t.types.anime.many);
  await waitFor(() => expect(dated()).toEqual(["schedule-1-2026-12-25"]));
  expect(document.querySelectorAll(".own")).toHaveLength(1);
});

test("a new schedule is linked to a work picked from the suggestions, in the time of Tokyo for an anime", async () => {
  await open();
  vi.mocked(api.addSchedule).mockImplementation(async (r) => (stored = { ...stored, schedules: [{ ...r, id: 9 }] }, stored.schedules[0]));
  await option("button", x.new);
  await waitFor(() => expect(dialog().open).toBe(true));
  // Two works have this title: only the suggestion tells which.
  await fireEvent.input(field(x.form.title), { target: { value: "One Piece" } });
  expect(within(dialog()).getByText(x.form.loose)).toBeTruthy();
  await fireEvent.input(field(x.form.title), { target: { value: x.form.option("One Piece", `${t.types.anime.one}, 1999`) } });
  expect(within(dialog()).getByText(x.form.linked)).toBeTruthy();
  await fireEvent.click(within(dialog()).getByRole("button", { name: "Tuesday" })); // today's was chosen
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  expect(within(dialog()).getByRole("alert").textContent).toBe(x.form.noWeekday);
  await fireEvent.click(within(dialog()).getByRole("button", { name: "Sunday" }));
  await fireEvent.input(field(x.form.time), { target: { value: "25:00" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  expect(within(dialog()).getByRole("alert").textContent).toBe(x.form.badTime);
  expect(document.activeElement).toBe(field(x.form.time));
  expect(api.addSchedule).not.toHaveBeenCalled();
  await fireEvent.input(field(x.form.time), { target: { value: "0:00" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  await waitFor(() => expect(dialog().open).toBe(false));
  expect(api.addSchedule).toHaveBeenCalledWith({ work_id: ANIME.id, title: "", repeat: "weekly", weekdays: [0], every_days: null, time: "00:00", zone: "Asia/Tokyo", starts_on: "2026-12-22", ends_on: null, paused_on: null, paused_until: null });
  await screen.findByText(/^Every Sunday at 00:00/);
});

test("a schedule is changed with what it had, and a pause keeps the day it began", async () => {
  const paused = rule({ paused_on: "2026-12-20", paused_until: "2027-01-31", time: "21:30" });
  await open({ schedules: [paused] });
  expect(document.querySelector(".own")!.textContent).toContain("Paused · Next: 3 Feb 2027, 21:30");
  await press(x.edit("Radio show"));
  await waitFor(() => expect(dialog().open).toBe(true));
  expect([field(x.form.title).value, field(x.form.time).value, field(x.form.pause).value, field(x.form.starts).value]).toEqual(["Radio show", "21:30", "31/01/2027", "01/12/2026"]);
  await fireEvent.input(field(x.form.pause), { target: { value: "15/02/2027" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.save }));
  await waitFor(() => expect(api.saveSchedule).toHaveBeenCalled());
  const [id, sent] = vi.mocked(api.saveSchedule).mock.lastCall!;
  expect([id, sent.paused_on, sent.paused_until, sent.weekdays, sent.zone]).toEqual([1, "2026-12-20", "2027-02-15", [3], localZone()]);
});

test("a schedule of one date says it once, and an ended one says so", async () => {
  await open({ schedules: [rule({ repeat: "once", starts_on: "2026-12-25" }), rule({ id: 2, title: "Zine", repeat: "once", starts_on: "2026-12-01" })] });
  expect([...document.querySelectorAll(".own .text")].map((e) => e.textContent!.replace(/\s+/g, " ").trim())).toEqual(["Radio show 25 Dec 2026", `Zine 1 Dec 2026 ${x.ended}`]);
});

test("a new pause starts at the next date, so that what came out today stays", async () => {
  // It is 15:00 of a Tuesday.
  const sent = async (time: string | null) => {
    await open({ schedules: [rule({ weekdays: [2], time })] });
    await press(x.edit("Radio show"));
    await waitFor(() => expect(dialog().open).toBe(true));
    await fireEvent.input(field(x.form.pause), { target: { value: "31/01/2027" } });
    await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.save }));
    await waitFor(() => expect(api.saveSchedule).toHaveBeenCalled());
    cleanup();
    return vi.mocked(api.saveSchedule).mock.lastCall![1].paused_on;
  };
  expect([await sent("09:00"), await sent("21:00"), await sent(null)]).toEqual(["2026-12-29", "2026-12-22", "2026-12-22"]);
});

test("a field that is not on the screen does not stop a schedule, and an unread date that was given up is none", async () => {
  await open();
  await option("button", x.new);
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.input(field(x.form.title), { target: { value: "Radio show" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.repeat.every }));
  await fireEvent.input(field(x.form.everyDays), { target: { value: "2.5" } });
  await fireEvent.input(field(x.form.ends), { target: { value: "31/1" } });
  await fireEvent.keyDown(field(x.form.ends), { key: "Escape" });
  await fireEvent.input(field(x.form.pause), { target: { value: "abc" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.repeat.once }));
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.repeat.weekly }));
  // A whole date stays after Escape, on the screen and in what is saved.
  await fireEvent.input(field(x.form.ends), { target: { value: "31/01/2027" } });
  await fireEvent.keyDown(field(x.form.ends), { key: "Escape" });
  expect(field(x.form.ends).value).toBe("31/01/2027");
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  await waitFor(() => expect(api.addSchedule).toHaveBeenCalled());
  expect(vi.mocked(api.addSchedule).mock.lastCall![0]).toMatchObject({ every_days: null, ends_on: "2027-01-31", paused_until: null });
  expect(new Set([...dialog().querySelectorAll("button[aria-label^=Choose]")].map((b) => b.ariaLabel)).size).toBe(dialog().querySelectorAll("button[aria-label^=Choose]").length);
});

test("of two works that read the same, a schedule stays with its own, and the notice of a delete names it", async () => {
  const [one, two] = [0, 1].map(() => card("Berserk", { media_type: "manga", status: "in_progress", year: null }));
  await open({ schedules: [rule({ work_id: two.id, title: "" })] });
  app.works = [one, two];
  await fireEvent.click(await screen.findByRole("button", { name: x.edit("Berserk") }));
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.input(field(x.form.time), { target: { value: "10:00" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.save }));
  await waitFor(() => expect(api.saveSchedule).toHaveBeenCalled());
  expect(vi.mocked(api.saveSchedule).mock.lastCall![1].work_id).toBe(two.id);
  await press(x.edit("Berserk"));
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.input(field(x.form.title), { target: { value: "" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.remove }));
  await waitFor(() => expect(app.toast?.text).toBe(x.deleted("Berserk")));
});

test("a dropped work gives no date, but its schedule can still be changed", async () => {
  const dropped = card("Bleach", { media_type: "manga", status: "dropped" });
  await open({ schedules: [rule({ work_id: dropped.id, title: "" })] });
  app.works = [dropped];
  await screen.findByRole("button", { name: x.edit("Bleach") });
  expect(dated()).toEqual([]);
});

test("the page that stayed open past midnight finds the new day when the person comes back", async () => {
  await open();
  vi.setSystemTime(new Date("2026-12-23T08:00:00"));
  await fireEvent(window, new Event("focus"));
  expect(document.querySelector("[aria-current=date] .num")!.textContent).toBe("23");
});

test("a refused schedule keeps the form open and says why", async () => {
  await open();
  vi.mocked(api.addSchedule).mockRejectedValue("The end date is before the start date.");
  await option("button", x.new);
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.input(field(x.form.title), { target: { value: "Radio show" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  await waitFor(() => expect(within(dialog()).getByRole("alert").textContent).toBe("The end date is before the start date."));
  expect(dialog().open).toBe(true);
  expect(screen.queryByRole("group", { name: x.options }), "the panel made way for the form").toBeNull();
});

test("a deleted schedule can come back, and the focus does not fall off the page", async () => {
  await open({ schedules: [rule()] });
  const gone = stored.schedules[0];
  vi.mocked(api.deleteSchedule).mockImplementation(async () => void (stored = { ...stored, schedules: [] }));
  await fireEvent.click(within(cell(23)).getByRole("button")); // without a work, its date opens the schedule itself
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.remove }));
  await screen.findByText(x.none);
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: t.pages.calendar })));
  expect(app.toast).toMatchObject({ kind: "notice", text: x.deleted("Radio show") });
  await app.toast!.undo!();
  expect(api.addSchedule).toHaveBeenCalledWith(gone);
});

test("Export saves the next 12 months of what shows, or says there is nothing", async () => {
  await open({ schedules: [rule({ title: "", work_id: ANIME.id })] });
  vi.mocked(api.saveCalendar).mockResolvedValue("C:\\dates.ics");
  await option("button", x.export);
  await waitFor(() => expect(app.toast?.text).toBe(x.exported(53, "C:\\dates.ics")));
  expect(vi.mocked(api.getCalendar).mock.lastCall).toEqual(["2026-12-22", plus("2026-12-22", 365)]);
  const text = vi.mocked(api.saveCalendar).mock.lastCall![0];
  expect(text.match(/BEGIN:VEVENT/g)).toHaveLength(53);
  expect(text).toContain("DTSTART;VALUE=DATE:20261223");
  await option("button", t.types.anime.many);
  await waitFor(() => expect(dated()).toEqual([]));
  await option("button", x.export);
  await waitFor(() => expect(app.toast?.text).toBe(x.nothingToExport));
  expect(api.saveCalendar).toHaveBeenCalledTimes(1);
});

test("the page is in the menu after Canvas", () => {
  expect(DEFAULTS.menu_top.map((p) => t.pages[p.key])).toEqual(["Home", "Discover", "Progress", "Canvas", "Calendar", "Statistics", "Journal", "Collections"]);
});

const news = () => [...document.querySelectorAll<HTMLElement>(".new b")].map((e) => e.textContent);

test("what comes out shows after the dates of the list, opens its page, and says so when nobody can tell it", async () => {
  out = { game: [comes("Persona 4 Revival", { on: "2026-12-24" }), comes("Fable", { on: "2026-12-24" }), comes("Far", { on: "2027-03-01" })], anime: [], series: [], manga: [] };
  await open({ parts: [part(5, "2026-12-24")] }, WITH);
  await waitFor(() => expect(news()).toEqual(["Persona 4 Revival", "Fable"]));
  // The days on screen, and only of the types that a Source tells.
  expect(vi.mocked(api.released).mock.calls.map((c) => c[0]).sort()).toEqual(["anime", "game", "manga", "movie", "music", "series"]); // also a type that is off in the menu
  expect(vi.mocked(api.released).mock.calls[0].slice(1)).toEqual(["2026-11-29", "2027-01-02", false]);
  expect(within(cell(24)).getAllByRole("button").map((b) => b.title.split(":")[0])).toEqual(["Severance", "Persona 4 Revival", "Fable"]);
  expect(within(cell(24)).getAllByRole("button")[1].title).toBe("Persona 4 Revival: Game release, expected, from Steam");
  expect(screen.getByText(x.needs.movie!)).toBeTruthy();
  expect(screen.queryByText(x.needs.game!)).toBeNull();
  await fireEvent.click(within(cell(24)).getAllByRole("button")[1]);
  expect(app.route).toMatchObject({ screen: "found", found: { source: "steam", title: "Persona 4 Revival" } });
});

test("the word that the Sources are being asked has its room before and after", async () => {
  await open({}, WITH);
  const word = () => screen.getByText(t.discover.asking, { selector: ".tools [aria-hidden]" });
  await waitFor(() => expect(word().classList.contains("still")).toBe(true));
  vi.mocked(api.released).mockReturnValue(new Promise(() => {}));
  await press(x.after);
  await waitFor(() => expect(word().classList.contains("still")).toBe(false));
  expect(document.querySelector(".tools [role=status]")!.textContent).toBe(t.discover.asking);
});

test("the releases are turned off, all of them or of one type, and then nobody is asked", async () => {
  out = { game: [comes("Fable", { on: "2026-12-24" })], series: [comes("The Pitt", { media_type: "series", source: "tvmaze", on: "2026-12-25" })] };
  await open({}, WITH);
  await waitFor(() => expect(news()).toEqual(["Fable", "The Pitt"]));
  await option("button", t.types.game.many);
  await waitFor(() => expect(news()).toEqual(["The Pitt"]));
  expect(app.settings.releases_off).toEqual(["game"]);
  await press(x.after);
  await waitFor(() => expect(vi.mocked(api.released).mock.lastCall![1]).toBe("2026-12-27"));
  expect(vi.mocked(api.released).mock.calls.filter((c) => c[1] === "2026-12-27").map((c) => c[0])).not.toContain("game");
  await option("switch", x.releases);
  await waitFor(() => expect(news()).toEqual([]));
  expect(app.settings.releases).toBe(false);
  vi.mocked(api.released).mockClear();
  await press(x.after);
  await new Promise((r) => setTimeout(r, 400));
  expect(api.released).not.toHaveBeenCalled();
});

test("one that is in the list has its page and its status, and one that was dropped or hidden does not show", async () => {
  out = { game: [comes("Hollow Knight", { on: "2026-12-24" }), comes("Bad Game", { on: "2026-12-24" }), comes("Fable", { on: "2026-12-24", year: 2026 })] };
  await open({}, WITH);
  vi.mocked(api.listHidden).mockResolvedValue([comes("Bad Game")]);
  app.works = [...app.works, card("Fable", { media_type: "game", year: 2004, status: "finished" })];
  app.checks++;
  await waitFor(() => expect(news()).toEqual(["Hollow Knight", "Fable"]));
  const [known, renewed] = within(cell(24)).getAllByRole("button");
  await fireEvent.click(renewed);
  expect(app.route.screen).toBe("found"); // the one of 2004 is another game
  await fireEvent.click(known);
  expect(app.route).toEqual({ screen: "work", id: GAME.id });
});

test("one that is back in the theaters is known by its code, whatever its year", async () => {
  const old = card("Titanic", { media_type: "movie", year: 1997, status: "dropped" });
  out = { movie: [comes("Titanic", { media_type: "movie", source: "tmdb", code: "movie/597", on: "2026-12-24", year: 2026 }), comes("Dune", { media_type: "movie", source: "tmdb", on: "2026-12-24" })] };
  await open({}, WITH);
  vi.mocked(api.listCodes).mockResolvedValue([["tmdb", "movie/597", old.id]]);
  app.works = [...app.works, old];
  await waitFor(() => expect(news()).toEqual(["Dune"]));
});

test("one of a type that is off in the menu stands as any other release", async () => {
  out = { movie: [comes("Dune", { media_type: "movie", source: "tmdb", on: "2026-12-24", year: 2026 })] };
  await open({}, { ...WITH, menu_types: WITH.menu_types.map((x) => ({ ...x, shown: x.shown && x.key !== "movie" })) });
  app.works = [...app.works, card("Dune", { media_type: "movie", year: 2026 })];
  await waitFor(() => expect(news()).toEqual(["Dune"]));
  await fireEvent.click(within(cell(24)).getAllByRole("button")[0]);
  expect(app.route.screen).toBe("found");
});

test("what is planned is turned off, its dates and its release, and the rest stays", async () => {
  const plan = card("Dune: Part Three", { media_type: "movie", status: "planned" });
  out = { movie: [comes("Dune: Part Three", { media_type: "movie", source: "tmdb", on: "2026-12-15", year: plan.year }), comes("Coward", { media_type: "movie", source: "tmdb", on: "2026-12-17" })] };
  await open({ releases: [{ work_id: plan.id, on: "2026-12-15", source: "tmdb" }], parts: [part(5, "2026-12-24")] }, WITH);
  app.works = [...app.works, plan];
  await waitFor(() => expect(news()).toEqual(["Coward"]));
  expect(within(cell(15)).getByRole("button").title).toBe("Dune: Part Three: Release, from TMDB");
  await option("switch", x.planned);
  await waitFor(() => expect(within(cell(15)).queryByRole("button")).toBeNull());
  expect(app.settings.calendar_planned).toBe(false);
  expect(news()).toEqual(["Coward"]);
  expect(within(cell(24)).getByRole("button").title).toContain("Severance");
});

test("a title is found among the dates of the list and the releases, and the text stays for the next month", async () => {
  out = { game: [comes("Pokémon Snap", { on: "2026-12-10" }), comes("Fable", { on: "2026-12-10" })] };
  await open({ parts: [part(5, "2026-12-24")] }, WITH);
  await waitFor(() => expect(dated()).toHaveLength(3));
  const box = screen.getByRole("searchbox", { name: x.find });
  await fireEvent.input(box, { target: { value: " pokemon" } });
  expect(news()).toEqual(["Pokémon Snap"]);
  expect(dated()).toHaveLength(1);
  await fireEvent.input(box, { target: { value: "sever" } });
  expect(within(cell(24)).getByRole("button").title).toContain("Severance");
  expect(dated()).toHaveLength(1);
  await fireEvent.input(box, { target: { value: "Dune" } });
  await screen.findByText(x.emptyFind("Dune", "December 2026"));
  await press(x.after);
  expect((box as HTMLInputElement).value).toBe("Dune");
});

test("an album of the same name by another artist is another album", async () => {
  const mine = card("Home", { media_type: "music", creator: "Harbor Radio", status: "dropped" });
  const album = (creator: string) => comes("Home", { media_type: "music", source: "musicbrainz", code: creator, creator, on: "2026-12-24" });
  out = { music: [album("Harbor Radio"), album("Tin Whale")] };
  await open({}, { ...WITH, menu_types: WITH.menu_types.map((x) => ({ ...x, shown: x.shown || x.key === "music" })) });
  app.works = [...app.works, mine];
  await waitFor(() => expect(news()).toEqual(["Home"]));
  await fireEvent.click(within(cell(24)).getByRole("button"));
  expect(app.route).toMatchObject({ screen: "found", found: { creator: "Tin Whale" } });
});

test("the settings may change what comes out, so it is read again after them", async () => {
  out = { game: [comes("Fable", { on: "2026-12-24" })] };
  await open({}, WITH);
  await waitFor(() => expect(news()).toEqual(["Fable"]));
  go({ screen: "settings", tab: "sources" });
  expect(app.released).toEqual({});
});

test("a day of the next month opens in the list when its releases arrive, unless the person went on", async () => {
  const far = Array.from({ length: 9 }, (_, i) => comes(`Game ${i}`, { on: "2027-01-01" }));
  const scrolled = vi.fn();
  const visit = async (dates: Partial<CalendarDates> = {}, fit = 3) => {
    out = { game: far };
    await open(dates, WITH);
    HTMLElement.prototype.scrollIntoView = scrolled;
    await waitFor(() => expect(news()).toHaveLength(fit));
    let answer = () => {};
    vi.mocked(api.released).mockImplementation((type) => new Promise((done) => { const before = answer; answer = () => (before(), done({ asked_at: "2026-12-22T14:00:00", out: out[type] ?? [], problem: null })); }));
    await press(x.moreOn(9 - fit, "1 Jan 2027"));
    await waitFor(() => expect(vi.mocked(api.released).mock.lastCall![2]).toBe("2027-02-06"));
    return () => answer();
  };
  const first = await visit();
  expect(document.activeElement?.tagName).toBe("H1");
  first();
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Friday, 1 Jan 2027"));
  expect(scrolled).toHaveBeenCalled();
  expect(news()).toHaveLength(9);
  cleanup();
  const answer = await visit();
  await fireEvent.keyDown(document.activeElement!, { key: "Tab" });
  screen.getByRole("button", { name: x.options }).focus();
  answer();
  await waitFor(() => expect(news()).toHaveLength(9));
  expect(document.activeElement?.textContent).toContain(x.options);
  cleanup();
  // A date of the list is there at once, and what arrives later must not push the day away.
  scrolled.mockClear();
  const late = await visit({ schedules: [rule({ repeat: "once", weekdays: [], starts_on: "2027-01-01" })] }, 2);
  const before = scrolled.mock.calls.length;
  expect(before).toBeGreaterThan(0);
  late();
  await waitFor(() => expect(news()).toHaveLength(9));
  expect(scrolled.mock.calls.length).toBeGreaterThan(before);
  delete (HTMLElement.prototype as Partial<HTMLElement>).scrollIntoView;
});

test("the last day in theaters says so, without the dashed line of a date from a source", async () => {
  await open({ theaters: [{ work_id: SHOW.id, on: "2026-12-24" }] });
  const date = within(cell(24)).getByRole("button");
  expect([date.title, date.querySelector("i")!.textContent, date.classList.contains("told")]).toEqual([`Severance: ${x.lastDay}`, x.lastDayShort, false]);
  expect(screen.queryByText(x.legend)).toBeNull();
  await option("button", x.views.list);
  expect(document.querySelector(".line .dim")!.textContent).toBe(x.lastDay);
  expect(document.querySelector(".line")!.classList.contains("told")).toBe(false);
});

test("the list says tomorrow, and a long day opens with a click", async () => {
  out = { game: Array.from({ length: 12 }, (_, i) => comes(`Game ${i}`, { on: "2026-12-23" })) };
  await open({}, WITH);
  await option("button", x.views.list);
  await waitFor(() => expect(news()).toHaveLength(8));
  expect(document.querySelector("h3")!.textContent).toBe("Tomorrow, Wednesday, 23 Dec 2026");
  await press(x.moreOn(4, "23 Dec 2026"));
  expect(news()).toHaveLength(12);
  await waitFor(() => expect(document.activeElement?.textContent).toContain("Game 8"));
});

test("Options is there in every view, and Esc closes it with the focus back on its button", async () => {
  await open();
  await option("button", x.views.season);
  expect(screen.queryByRole("searchbox")).toBeNull();
  expect(screen.queryByRole("switch"), "the season has what it needs inside").toBeNull();
  await press(x.toDays);
  expect(document.activeElement?.textContent, "the button went away with the season").toBe(t.pages.calendar);
  expect(screen.getByRole("switch", { name: x.releases })).toBeTruthy();
  await fireEvent.keyDown(screen.getByRole("switch", { name: x.releases }), { key: "Escape" });
  expect(screen.queryByRole("group", { name: /^Options/ })).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: /^Options/ }));
});

test("an anime film comes out once, and its work of the list is known under both types", async () => {
  const settings = { ...WITH, menu_types: WITH.menu_types.map((x) => ({ ...x, shown: x.shown || x.key === "movie" })) };
  out = { movie: [comes("Your Name.", { source: "tmdb", media_type: "movie", anime_like: true, on: "2026-12-24" }), comes("The Movie", { source: "tmdb", media_type: "movie", anime_like: true, on: "2026-12-24" })], anime: [comes("Kimi no Na wa.", { source: "kitsu", media_type: "anime", on: "2026-12-24" })] };
  await open({}, settings);
  await waitFor(() => expect(news()).toEqual(["Kimi no Na wa."]));
  // With the anime off, the movies tell it, and the one that is in the list as an anime opens its page.
  const film = card("The Movie", { media_type: "anime", anime_film: true, year: null });
  app.works = [...app.works, film];
  app.checks++;
  await option("button", t.types.anime.many);
  await waitFor(() => expect(news()).toEqual(["Your Name.", "The Movie"]));
  await fireEvent.click(within(cell(24)).getByRole("button", { name: /The Movie/ }));
  expect(app.route).toEqual({ screen: "work", id: film.id });
});
