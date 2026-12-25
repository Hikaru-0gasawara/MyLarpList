import { expect, test } from "vitest";
import { comingOf, daysOf, entriesOf, icsOf, isPaused, nextOf, nextOut, otherMonth, sayRule, sayWhat, sayWho, seasonOf, seasonsOf, weeksOf } from "./calendar";
import { DEFAULTS } from "./test-settings";
import { card, comes } from "./test-works";
import type { CalendarDates, Out, PartDate, Rule, Schedule } from "./types";

const SP = "America/Sao_Paulo";
const NOW = Temporal.Instant.from("2026-12-22T15:00:00Z");
/** One Piece, every Sunday at midnight in Tokyo. */
const rule = (over: Partial<Rule> = {}): Rule => ({ work_id: null, title: "One Piece", repeat: "weekly", weekdays: [0], every_days: null, time: "00:00", zone: "Asia/Tokyo", starts_on: "2026-12-01", ends_on: null, paused_on: null, paused_until: null, ...over });
const schedule = (over: Partial<Rule> = {}): Schedule => ({ id: 1, ...rule(over) });
const dates = (over: Partial<CalendarDates>): CalendarDates => ({ schedules: [], parts: [], releases: [], airing: [], theaters: [], ...over });
const read = (c: Partial<CalendarDates>, works = [SHOW, ANIME], from = "2026-12-01", to = "2027-01-31", zone = SP) => entriesOf(dates(c), works, from, to, zone, NOW);
const shown = (c: Partial<CalendarDates>, ...more: [works?: (typeof SHOW)[], from?: string, to?: string, zone?: string]) => read(c, ...more).map((e) => `${e.day} ${e.time ?? "-"}`);

const SHOW = card("Severance", { media_type: "series" });
const ANIME = card("Frieren", { media_type: "anime" });
const part = (number: number, over: Partial<PartDate> = {}): PartDate => ({ work_id: SHOW.id, unit: "episode", season: 2, number, on: "2027-01-07", at: null, source: "tvmaze", ...over });

test("a weekly schedule of Tokyo falls on the day it is here", () => {
  // Midnight of Sunday in Tokyo is noon of Saturday in São Paulo.
  expect(shown({ schedules: [schedule()] }, [], "2026-12-01", "2026-12-31")).toEqual(["2026-12-05 12:00", "2026-12-12 12:00", "2026-12-19 12:00", "2026-12-26 12:00"]);
  // The one of 1 January there is still on 31 December here.
  expect(shown({ schedules: [schedule({ repeat: "once", starts_on: "2027-01-01" })] }, [], "2026-12-31", "2026-12-31")).toEqual(["2026-12-31 12:00"]);
  // Without an hour, a day is the same day everywhere.
  expect(shown({ schedules: [schedule({ time: null })] }, [], "2026-12-01", "2026-12-13")).toEqual(["2026-12-06 -", "2026-12-13 -"]);
});

test("daylight saving moves the hour here, on either side", () => {
  const march = (zone: string, here: string) => shown({ schedules: [schedule({ zone, time: "21:00", starts_on: "2027-03-01" })] }, [], "2027-03-01", "2027-03-22", here);
  // New York changes on 14 March 2027, São Paulo never.
  expect(march("America/New_York", SP)).toEqual(["2027-03-07 23:00", "2027-03-14 22:00", "2027-03-21 22:00"]);
  expect(march(SP, "America/New_York")).toEqual(["2027-03-07 19:00", "2027-03-14 20:00", "2027-03-21 20:00"]);
  // 02:30 does not exist there on that day.
  expect(shown({ schedules: [schedule({ repeat: "once", zone: "America/New_York", time: "02:30", starts_on: "2027-03-14" })] }, [], "2027-03-14", "2027-03-14", "America/New_York")).toEqual(["2027-03-14 03:30"]);
});

test("every so many days counts from the start, whatever part of it is asked for", () => {
  const r = rule({ repeat: "every", every_days: 10, starts_on: "2026-12-25" });
  expect(daysOf(r, "2026-12-01", "2027-01-20")).toEqual(["2026-12-25", "2027-01-04", "2027-01-14"]);
  expect(daysOf(r, "2027-01-05", "2027-01-20")).toEqual(["2027-01-14"]);
  expect(daysOf(r, "2026-01-01", "2026-12-24")).toEqual([]);
});

test("a schedule stops in a pause and at its end, and what came before the pause stays", () => {
  const all = (over: Partial<Rule>, zone: string) => shown({ schedules: [schedule(over)] }, [], "2026-12-01", "2027-01-31", zone);
  expect(all({}, "Asia/Tokyo")).toHaveLength(9);
  // The day it comes back counts, and so does the last one.
  expect(all({ paused_on: "2026-12-10", paused_until: "2027-01-10", ends_on: "2027-01-17" }, "Asia/Tokyo")).toEqual(["2026-12-06 00:00", "2027-01-10 00:00", "2027-01-17 00:00"]);
  // Paused here on Sunday, the 27th: the one of that day in Japan came out on Saturday, here.
  expect(all({ paused_on: "2026-12-27", paused_until: "2027-01-31" }, SP).slice(-2)).toEqual(["2026-12-26 12:00", "2027-01-30 12:00"]);
});

test("the next date skips what has passed and a pause, and there may be none", () => {
  const next = (over: Partial<Rule>) => nextOf(rule(over), SP, NOW);
  expect(next({})).toMatchObject({ day: "2026-12-26", time: "12:00" });
  expect(next({ paused_on: "2026-12-20", paused_until: "2028-06-01" })).toMatchObject({ day: "2028-06-03" });
  expect(next({ repeat: "once", starts_on: "2029-01-01", time: null })).toMatchObject({ day: "2029-01-01", time: null });
  expect(next({ ends_on: "2026-12-20" })).toBeNull();
  // It is 12:00 here: the one of an hour ago is gone, the one of the whole day is not.
  expect(next({ repeat: "once", zone: SP, starts_on: "2026-12-22", time: "11:00" })).toBeNull();
  expect(next({ repeat: "once", starts_on: "2026-12-22", time: null })).toMatchObject({ day: "2026-12-22" });
  expect([isPaused(rule({ paused_until: "2026-12-23" }), "2026-12-22"), isPaused(rule({ paused_until: "2026-12-22" }), "2026-12-22"), isPaused(rule(), "2026-12-22")]).toEqual([true, false, false]);
});

test("episodes come at their moment, and those of one moment together", () => {
  const out = read({ parts: [part(1, { at: "2027-01-08T02:00:00Z" }), part(2), part(3), part(4, { on: "2027-02-20" })] });
  expect(out.map((e) => [e.day, e.time, sayWhat(e)])).toEqual([["2027-01-07", null, "Season 2, episodes 2 to 3"], ["2027-01-07", "23:00", "Season 2, episode 1"]]);
  expect(out[0].id).toBe(`work-${SHOW.id}-episode-2-2`);
  // Of a type that is off, nothing shows; and only the day that has come is no longer expected.
  expect(read({ parts: [part(1)], schedules: [schedule({ work_id: SHOW.id })] }, [ANIME])).toEqual([]);
  expect([sayWho(out[0], "2027-01-07"), sayWho(out[0], "2027-01-08")]).toEqual(["expected, from TVmaze", "from TVmaze"]);
  // A podcast without seasons says only the number.
  expect(sayWhat(read({ parts: [part(9, { work_id: 77, season: 1 })] }, [card("NerdCast", { id: 77, media_type: "podcast" })])[0])).toBe("Episode 9");
});

test("an anime on the air is guessed by the week, from today on, in the time of here", () => {
  const airing = (airs: string, until: string | null) => ({ airing: [{ work_id: ANIME.id, airs, until, source: "kitsu" }] });
  expect(shown(airing("2026-10-04T00:30", "2027-01-10"))).toEqual(["2026-12-26 12:30", "2027-01-02 12:30", "2027-01-09 12:30"]);
  expect(shown(airing("2026-10-04", "2027-01-03"))).toEqual(["2026-12-27 -", "2027-01-03 -"]);
  // The next one is after an end that was counted without the week that was skipped.
  expect(shown(airing("2026-12-27T00:30", "2026-12-20"))).toEqual(["2026-12-26 12:30"]);
  // It never starts before its first day, and without an end it stops after 90 days.
  expect(shown(airing("2027-01-20", null))).toEqual(["2027-01-20 -", "2027-01-27 -"]);
  expect(read(airing("2026-10-04", null), [ANIME], "2027-03-01", "2027-06-30").at(-1)!.day).toBe("2027-03-21");
});

test("a release shows its day, unless the first episode already says it", () => {
  const releases = [{ work_id: SHOW.id, on: "2027-01-07", source: "tvmaze" }];
  expect(read({ releases }).map((e) => [e.kind, e.day, sayWhat(e)])).toEqual([["release", "2027-01-07", "Release"]]);
  expect(read({ releases, parts: [part(1, { at: "2027-01-07T01:00:00Z" })] }).map((e) => [e.kind, e.day])).toEqual([["part", "2027-01-06"]]);
});

test("the last day in theaters shows beside the release, also in a pause, and goes to the file", () => {
  const movie = card("Dune: Part Three", { media_type: "movie" });
  const theaters = [{ work_id: movie.id, on: "2026-12-19" }, { work_id: 999, on: "2026-12-19" }];
  const releases = [{ work_id: movie.id, on: "2026-12-18", source: "tmdb" }];
  const own = schedule({ work_id: movie.id, time: null, paused_on: "2026-12-01", paused_until: "2027-01-10" });
  const all = read({ theaters, releases }, [movie]);
  expect(all.map((e) => [e.kind, e.day, sayWhat(e), sayWho(e, "2026-12-01")])).toEqual([["release", "2026-12-18", "Release", "expected, from TMDB"], ["theaters", "2026-12-19", "Last day in theaters", null]]);
  expect(read({ theaters, schedules: [own] }, [movie], "2026-12-01", "2026-12-31").map((e) => e.kind)).toEqual(["theaters"]);
  expect(read({ theaters }, [movie], "2027-01-01", "2027-01-31")).toEqual([]);
  expect(icsOf(all, NOW)).toContain("SUMMARY:Dune: Part Three: Last day in theaters\r\n");
  // A movie shown for one or two days still says that it comes out.
  const out = comes(movie.title, { media_type: "movie", on: "2026-12-18" });
  expect(comingOf([[{ out, work: movie }]], read({ theaters }, [movie]), "2026-12-01", "2026-12-31", SP, NOW)).toHaveLength(1);
});

test("the day an anime starts is the one of here, also after it has passed", () => {
  const start = { releases: [{ work_id: ANIME.id, on: "2026-12-22", source: "kitsu" }], airing: [{ work_id: ANIME.id, airs: "2026-12-22T00:30", until: "2027-01-05", source: "kitsu" }] };
  // It is the 22nd here, and it came out on the 21st.
  expect(read(start).map((e) => `${e.kind} ${e.day} ${e.time}`)).toEqual(["release 2026-12-21 12:30", "airing 2026-12-28 12:30", "airing 2027-01-04 12:30"]);
});

test("the first and the last date of a schedule do not show twice next to those of a source", () => {
  const airing = [{ work_id: ANIME.id, airs: "2026-10-04T00:30", until: null, source: "kitsu" }];
  const own = schedule({ work_id: ANIME.id, time: "00:30", starts_on: "2026-12-27", ends_on: "2027-01-03" });
  expect(read({ airing, schedules: [own] }, [ANIME], "2026-12-22", "2027-01-12").map((e) => `${e.kind} ${e.day}`)).toEqual(["schedule 2026-12-26", "schedule 2027-01-02", "airing 2027-01-09"]);
});

test("the schedule of the person takes the place of the dates of the sources, also in its pause, but one date does not", () => {
  const parts = [part(1, { on: "2026-12-03" }), part(2, { on: "2026-12-31" }), part(3, { on: "2027-01-21" })];
  const own = { work_id: SHOW.id, starts_on: "2026-12-10", time: null, paused_on: "2026-12-20", paused_until: "2027-01-10", ends_on: "2027-01-17" };
  expect(read({ parts, schedules: [schedule(own)] }).map((e) => `${e.kind} ${e.day}`)).toEqual(["part 2026-12-03", "schedule 2026-12-13", "schedule 2027-01-10", "schedule 2027-01-17", "part 2027-01-21"]);
  expect(read({ parts, schedules: [schedule({ ...own, repeat: "once" })] })).toHaveLength(4);
});

test("a zone this computer does not know leaves the hour as it was typed", () => {
  expect(shown({ schedules: [schedule({ zone: "Mars/Olympus", repeat: "once", starts_on: "2026-12-24" })] }, [])).toEqual(["2026-12-24 00:00"]);
});

test("a rule reads as a sentence, with the zone when it is another", () => {
  const say = (over: Partial<Rule>, s = DEFAULTS) => sayRule(rule(over), s, SP);
  expect(say({})).toBe("Every Sunday at 00:00, Tokyo time");
  expect(say({ weekdays: [0, 1, 5], time: "21:30", zone: SP }, { ...DEFAULTS, week_start: 1, clock: "h12" })).toBe("Every Monday, Friday and Sunday at 9:30 PM");
  expect(say({ weekdays: [0, 1, 2, 3, 4, 5, 6], time: null })).toBe("Every day");
  expect(say({ repeat: "every", every_days: 14, zone: "America/Argentina/Buenos_Aires" })).toBe("Every 14 days at 00:00, Buenos Aires time");
  expect(say({ repeat: "once", time: null })).toBe("1 Dec 2026");
});

test("a month is drawn in whole weeks, from the first weekday of the settings", () => {
  const december = weeksOf("2026-12", 0);
  expect([december.length, december[0][0], december.at(-1)!.at(-1)]).toEqual([5, "2026-11-29", "2027-01-02"]);
  expect(weeksOf("2026-12", 1)[0][0]).toBe("2026-11-30");
  // February 2026 starts on a Sunday and has just four weeks.
  expect(weeksOf("2026-02", 0)).toHaveLength(4);
  expect([otherMonth("2026-12", 1), otherMonth("2026-01", -1)]).toEqual(["2027-01", "2025-12"]);
});

test("the file for other programs has one event for each date, and long or odd titles are written as the format asks", () => {
  const long = "Ação, reação; e o fim \\ " + "ã".repeat(60);
  const file = icsOf(read({ parts: [part(1)], schedules: [schedule({ title: long, repeat: "once", starts_on: "2026-12-27" })] }), NOW);
  const lines = file.split("\r\n");
  expect([lines[0], lines.at(-2), lines.at(-1)]).toEqual(["BEGIN:VCALENDAR", "END:VCALENDAR", ""]);
  expect(lines.every((l) => new TextEncoder().encode(l).length <= 75)).toBe(true);
  const whole = file.replaceAll("\r\n ", "").split("\r\n");
  expect(whole.filter((l) => /^(UID|DTSTART|DTEND|SUMMARY|DESCRIPTION)/.test(l))).toEqual([
    "UID:schedule-1-2026-12-27@mylarplist", "DTSTART:20261226T150000Z", "DTEND:20261226T153000Z", `SUMMARY:Ação\\, reação\\; e o fim \\\\ ${"ã".repeat(60)}`,
    `UID:work-${SHOW.id}-episode-2-1@mylarplist`, "DTSTART;VALUE=DATE:20270107", "DTEND;VALUE=DATE:20270108", "SUMMARY:Severance: Season 2\\, episode 1", "DESCRIPTION:expected\\, from TVmaze",
  ]);
  expect(whole).toContain("DTSTAMP:20261222T150000Z");
});

const coming = (lists: Out[][], from = "2026-12-01", to = "2027-02-28", mine = read({}, [])) => comingOf(lists.map((l) => l.map((out) => ({ out, work: null }))), mine, from, to, SP, NOW);
const told = (lists: Out[][], ...more: [string?, string?]) => coming(lists, ...more).map((e) => `${e.day} ${e.time ?? "-"} ${e.title}: ${sayWhat(e)}`);

test("what comes out falls on its day here, the best known of each type first", () => {
  const game = comes("Persona 4 Revival", { on: "2027-02-18", at: "2027-02-18T02:00:00Z" });
  const show = comes("The Pitt", { media_type: "series", source: "tvmaze", kind: "season", part: "3", on: "2027-01-08", at: "2027-01-08T02:00:00Z" });
  expect(told([[show], [game, comes("Fable", { on: "2027-02-23" })]])).toEqual([
    "2027-01-07 23:00 The Pitt: Season 3 premiere",
    // A game comes out in the middle of the night: the hour would say nothing.
    "2027-02-17 - Persona 4 Revival: Game release",
    "2027-02-23 - Fable: Game release",
  ]);
  expect(told([[comes("No day", { on: null }), comes("Fable", { on: "2027-02-23" })]], "2026-12-01", "2027-02-22")).toEqual([]);
});

test("the next episodes of an anime come after everything else, from today on and until its last one", () => {
  const anime = comes("Weekly", { media_type: "anime", source: "kitsu", kind: "tv", on: "2026-12-06", airs: "2026-12-06T00:30", until: "2027-01-03" });
  const other = comes("Fable", { on: "2027-01-12" });
  // Half past midnight of Sunday in Tokyo is Saturday here.
  expect(told([[anime], [other]])).toEqual(["2026-12-05 12:30 Weekly: Anime premiere", "2027-01-12 - Fable: Game release", "2026-12-26 12:30 Weekly: New episode", "2027-01-02 12:30 Weekly: New episode"]);
  expect(nextOut(anime, SP, NOW)).toMatchObject({ day: "2026-12-26", time: "12:30" });
  expect(nextOut({ ...anime, until: "2026-12-20" }, SP, NOW)).toBeNull();
});

test("what the list already has on that day, or on the one beside it, is not said again", () => {
  const mine = read({ parts: [part(1)] }); // 7 January
  const out = (on: string) => comes("Severance", { media_type: "series", kind: "season", part: "2", on, airs: "2027-01-07" });
  const days = (on: string) => comingOf([[{ out: out(on), work: SHOW }]], mine, "2026-12-01", "2027-01-31", SP, NOW).map((e) => [e.kind, e.day, e.work?.id]);
  expect(days("2027-01-08")).toEqual([]);
  expect(days("2027-01-20")).toEqual([["out", "2027-01-20", SHOW.id]]);
  // A Schedule for the chapters does not say that a volume comes out.
  const manga = card("Blue Lock", { media_type: "manga" });
  const weekly = read({ schedules: [schedule({ work_id: manga.id, repeat: "every", every_days: 1, starts_on: "2027-01-01" })] }, [manga]);
  const volume = comes("Blue Lock", { media_type: "manga", kind: "volume", part: "38", on: "2027-01-12" });
  expect(comingOf([[{ out: volume, work: manga }]], weekly, "2027-01-01", "2027-01-31", SP, NOW)).toHaveLength(1);
});

test("an anime that its Source renamed between two answers comes once", () => {
  const one = comes("Romaji", { media_type: "anime", source: "kitsu", code: "anime/1", kind: "tv", on: "2026-12-06", airs: "2026-12-06" });
  const ids = coming([[one, { ...one, title: "English", kind: "continuing" }]]).map((e) => e.id);
  expect(new Set(ids).size).toBe(ids.length);
});

test("each kind of release has its words", () => {
  const say = (over: Partial<Out>) => told([[comes("X", { on: "2027-01-12", ...over })]])[0].split(": ")[1];
  expect([say({ kind: "early" }), say({ media_type: "movie" }), say({ media_type: "movie", kind: "abroad" }), say({ media_type: "music" }), say({ media_type: "series" })]).toEqual(["Game in early access", "Movie in theaters", "Movie in theaters abroad", "New album", "Series premiere"]);
  const volume = (part: string) => say({ media_type: "manga", kind: "volume", part });
  expect([volume("40"), volume("6 (Omnibus Edition)"), volume("Complete Edition")]).toEqual(["Volume 40 in English", "Volume 6 (Omnibus Edition) in English", "Complete Edition in English"]);
});

test("what is ahead of a work is the day it begins, then each of its episodes, and never an hour that is gone", () => {
  const at = (time: string) => Temporal.Instant.from(`2026-12-26T${time}:00Z`);
  const weekly = comes("Weekly", { media_type: "anime", source: "kitsu", kind: "tv", on: "2026-12-27", airs: "2026-12-27T00:30" }); // 12:30 of the day before, here
  expect(nextOut(weekly, SP, NOW)).toMatchObject({ day: "2026-12-26", time: "12:30" }); // it has not begun
  expect(nextOut(weekly, SP, at("15:29"))?.day).toBe("2026-12-26");
  expect(nextOut(weekly, SP, at("15:31"))?.day).toBe("2027-01-02");
  // Without an hour, the whole day is still ahead.
  const film = comes("Movie", { media_type: "anime", on: "2026-12-22" });
  expect(nextOut(film, SP, NOW)?.day).toBe("2026-12-22");
  expect([nextOut({ ...film, on: "2026-12-21" }, SP, NOW), nextOut({ ...film, on: null }, SP, NOW)]).toEqual([null, null]);
});

test("the seasons are the quarters of the year", () => {
  expect([seasonOf("2026-12-23"), seasonOf("2027-01-01").key, seasonOf("2027-06-30").first]).toEqual([{ year: "2026", key: "fall", first: "2026-10-01" }, "winter", "2027-04-01"]);
  expect(seasonsOf("2027").map((s) => s.first)).toEqual(["2027-01-01", "2027-04-01", "2027-07-01", "2027-10-01"]);
});
