import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { localZone, plus } from "../lib/calendar";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { DEFAULTS, LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { CalendarDates, PartDate, Schedule, Settings } from "../lib/types";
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

async function open(dates: Partial<CalendarDates> = {}, settings: Settings = LIBRARY) {
  vi.resetAllMocks();
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event("close")); };
  stored = { schedules: [], parts: [], releases: [], airing: [], ...dates };
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(settings);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([MANGA, ANIME, SHOW, GAME]);
  vi.mocked(api.getCalendar).mockImplementation(async () => stored);
  await start();
  app.calendar = { month: null, view: "month", type: "all", whole: false };
  app.route = { screen: "calendar" };
  render(Calendar);
  await screen.findByRole("heading", { name: x.yours });
}

const cell = (day: number) => [...document.querySelectorAll("td:not(.out)")].find((c) => c.querySelector(".num")!.textContent === String(day)) as HTMLElement;
const dated = () => [...document.querySelectorAll<HTMLElement>("[data-date]")].map((e) => e.dataset.date);
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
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
  await press(x.views.list);
  const days = () => [...document.querySelectorAll("h3")].map((h) => h.textContent);
  expect(days()).toEqual(["Today, Tuesday, 22 Dec 2026", "Wednesday, 23 Dec 2026", "Wednesday, 30 Dec 2026"]);
  await press(x.earlier(3));
  expect(days()).toHaveLength(6);
  await waitFor(() => expect(document.activeElement?.textContent).toBe("Wednesday, 2 Dec 2026"));
  expect(app.calendar.whole).toBe(true); // Back from a work finds them open
  expect(screen.queryByRole("button", { name: /earlier/ })).toBeNull();
});

test("a type shows only its works, and one that is off never shows", async () => {
  await open({ schedules: [rule({ repeat: "once", starts_on: "2026-12-25" }), rule({ id: 2, title: "", work_id: ANIME.id, repeat: "once", starts_on: "2026-12-25" })], releases: [{ work_id: GAME.id, on: "2026-12-25", source: "igdb" }], parts: [part(1, "2026-12-26")] });
  expect(dated()).toEqual(["schedule-2-2026-12-25", "schedule-1-2026-12-25", `work-${SHOW.id}-episode-2-1`]);
  expect(within(screen.getByLabelText(x.type)).queryByRole("option", { name: t.types.game.many })).toBeNull();
  await fireEvent.change(screen.getByLabelText(x.type), { target: { value: "anime" } });
  expect(dated()).toEqual(["schedule-2-2026-12-25"]);
  expect(document.querySelectorAll(".own")).toHaveLength(1);
});

test("a new schedule is linked to a work picked from the suggestions, in the time of Tokyo for an anime", async () => {
  await open();
  vi.mocked(api.addSchedule).mockImplementation(async (r) => (stored = { ...stored, schedules: [{ ...r, id: 9 }] }, stored.schedules[0]));
  await press(x.new);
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
  await press(x.new);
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
  await press(x.new);
  await waitFor(() => expect(dialog().open).toBe(true));
  await fireEvent.input(field(x.form.title), { target: { value: "Radio show" } });
  await fireEvent.click(within(dialog()).getByRole("button", { name: x.form.add }));
  await waitFor(() => expect(within(dialog()).getByRole("alert").textContent).toBe("The end date is before the start date."));
  expect(dialog().open).toBe(true);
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
  await open({ schedules: [rule()] });
  vi.mocked(api.saveCalendar).mockResolvedValue("C:\\dates.ics");
  await press(x.export);
  await waitFor(() => expect(app.toast?.text).toBe(x.exported(53, "C:\\dates.ics")));
  expect(vi.mocked(api.getCalendar).mock.lastCall).toEqual(["2026-12-22", plus("2026-12-22", 365)]);
  const text = vi.mocked(api.saveCalendar).mock.lastCall![0];
  expect(text.match(/BEGIN:VEVENT/g)).toHaveLength(53);
  expect(text).toContain("DTSTART;VALUE=DATE:20261223");
  await fireEvent.change(screen.getByLabelText(x.type), { target: { value: "movie" } });
  await press(x.export);
  await waitFor(() => expect(app.toast?.text).toBe(x.nothingToExport));
  expect(api.saveCalendar).toHaveBeenCalledTimes(1);
});

test("the page is in the menu after Progress", () => {
  expect(DEFAULTS.menu_top.map((p) => t.pages[p.key])).toEqual(["Home", "Discover", "Progress", "Calendar", "Statistics", "Journal", "Collections"]);
});
