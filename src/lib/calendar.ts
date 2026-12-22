import { formatDay, formatTime } from "./dates";
import { sourceName } from "./sources";
import { t } from "./strings";
import type { CalendarDates, PartDate, Rule, Schedule, Settings, WorkCard } from "./types";

// shortcut: `Temporal` needs WebView2 144, from January 2026, which updates by itself. Without it only the Calendar stays closed, so nothing here may read it while the module loads.
export const canCount = () => typeof Temporal !== "undefined";

const TOKYO = "Asia/Tokyo";
/** How far a guess goes for an anime when nobody says when it ends. */
const GUESS_DAYS = 90;
const cmpTitle = new Intl.Collator("en", { sensitivity: "base", numeric: true }).compare;

const rightNow = () => Temporal.Instant.fromEpochMilliseconds(Date.now());
export const localZone = () => Temporal.Now.timeZoneId();
export const plus = (day: string, days: number) => Temporal.PlainDate.from(day).add({ days }).toString();
/** "Buenos Aires" of "America/Argentina/Buenos_Aires". */
export const zoneName = (zone: string) => zone.split("/").at(-1)!.replaceAll("_", " ");

type Known = Pick<WorkCard, "id" | "media_type" | "title" | "cover">;

/** One date on the Calendar, in the zone and on the clock of this computer. */
export interface Entry {
  /** The same each time for the same date, so that a file imported again repeats nothing. */
  id: string;
  kind: "schedule" | "part" | "release" | "airing";
  title: string;
  work: Known | null;
  schedule: Schedule | null;
  day: string;
  /** HH:MM; null is the whole day. */
  time: string | null;
  /** The moment in UTC, when there is an hour. */
  at: string | null;
  source: string | null;
  /** The episodes that come out together. */
  parts: PartDate[];
}

type When = Pick<Entry, "day" | "time" | "at">;

function here(moment: Temporal.Instant, zone: string): When {
  const local = moment.toZonedDateTimeISO(zone);
  return { day: local.toPlainDate().toString(), time: local.toPlainTime().toString({ smallestUnit: "minute" }), at: moment.toString() };
}

/** A day of another zone, here. Without an hour it is the same day everywhere. */
function when(day: string, time: string | null, from: string, zone: string): When {
  if (!time) return { day, time: null, at: null };
  const plainTime = time;
  try {
    // An hour that daylight saving skips is the one after it.
    return here(Temporal.PlainDate.from(day).toZonedDateTime({ timeZone: from, plainTime }).toInstant(), zone);
  } catch {
    return { day, time, at: Temporal.PlainDate.from(day).toZonedDateTime({ timeZone: zone, plainTime }).toInstant().toString() }; // a zone this computer does not know, from the copy of another
  }
}

/** The days of a Schedule, in its own zone, from one day to another, with no regard to a pause. */
export function daysOf(r: Rule, from: string, to: string): string[] {
  if (r.repeat === "once") return r.starts_on >= from && r.starts_on <= to ? [r.starts_on] : [];
  const step = r.repeat === "every" ? (r.every_days ?? 1) : 1;
  const last = r.ends_on && r.ends_on < to ? r.ends_on : to;
  const start = Temporal.PlainDate.from(r.starts_on);
  const gap = Math.max(0, start.until(from, { largestUnit: "days" }).days);
  const out: string[] = [];
  for (let d = start.add({ days: Math.ceil(gap / step) * step }); ; d = d.add({ days: step })) {
    const day = d.toString();
    if (day > last) return out;
    if (r.repeat === "weekly" && !r.weekdays.includes(d.dayOfWeek % 7)) continue;
    out.push(day);
  }
}

/** The dates of a Schedule, here, from one day to another. A pause starts on a day of here, so that what already came out stays, and ends on a day of the rule, as its start and its end are. */
const datesOf = (r: Rule, from: string, to: string, zone: string) =>
  daysOf(r, plus(from, -2), plus(to, 2))
    .map((day) => ({ day, when: when(day, r.time, r.zone, zone) }))
    .filter((x) => x.when.day >= from && x.when.day <= to && !(r.paused_on && r.paused_until && x.when.day >= r.paused_on && x.day < r.paused_until));

/** Everything on the Calendar from one day to another. `works`: those that show; what is of another is left out. */
export function entriesOf(c: CalendarDates, works: Known[], from: string, to: string, zone = localZone(), now = rightNow()): Entry[] {
  const byId = new Map(works.map((w) => [w.id, w]));
  const today = here(now, zone).day;
  const inside = (w: When) => w.day >= from && w.day <= to;
  // The rule of the person, when it repeats, stands in the place of what the Sources say, also in a pause.
  const ruled = (id: number, day: string) => c.schedules.some((s) => s.work_id === id && s.repeat !== "once" && day >= when(s.starts_on, s.time, s.zone, zone).day && (!s.ends_on || day <= when(s.ends_on, s.time, s.zone, zone).day));

  const mine = c.schedules.flatMap((schedule): Entry[] => {
    const work = byId.get(schedule.work_id ?? -1) ?? null;
    if (schedule.work_id !== null && !work) return [];
    return datesOf(schedule, from, to, zone).map((x) => ({ id: `schedule-${schedule.id}-${x.day}`, kind: "schedule", title: work?.title ?? schedule.title, work, schedule, ...x.when, source: null, parts: [] }));
  });

  const told = new Map<string, Entry>();
  for (const part of c.parts) {
    const work = byId.get(part.work_id);
    const at = part.at ? here(Temporal.Instant.from(part.at), zone) : when(part.on, null, zone, zone);
    if (!work || !inside(at) || ruled(work.id, at.day)) continue;
    const key = [work.id, part.unit, at.day, at.time].join();
    const same = told.get(key);
    if (same) same.parts.push(part);
    else told.set(key, { id: `work-${work.id}-${part.unit}-${part.season}-${part.number}`, kind: "part", title: work.title, work, schedule: null, ...at, source: part.source, parts: [part] });
  }

  // A guess only looks ahead: what already aired may have skipped a week.
  for (const { work_id, airs, until, source } of c.airing) {
    const work = byId.get(work_id);
    if (!work) continue;
    const [starts_on, time = null] = airs.split("T");
    // The end may have been counted without a week that was skipped: the date that is known still shows.
    const ends_on = until ? (until > starts_on ? until : starts_on) : plus(today, GUESS_DAYS);
    const rule: Rule = { work_id, title: "", repeat: "every", weekdays: [], every_days: 7, time, zone: TOKYO, starts_on, ends_on, paused_on: null, paused_until: null };
    for (const x of datesOf(rule, from > today ? from : today, to, zone)) {
      const id = `work-${work_id}-${x.day}`;
      if (!ruled(work_id, x.when.day)) told.set(id, { id, kind: "airing", title: work.title, work, schedule: null, ...x.when, source, parts: [] });
    }
  }

  const known = [...told.values()];
  for (const { work_id, on, source } of c.releases) {
    const work = byId.get(work_id);
    // The hour of the first episode of an anime, in Japan, may put it on the day before here.
    const at = when(on, c.airing.find((a) => a.work_id === work_id && a.airs.startsWith(`${on}T`))?.airs.slice(11) ?? null, TOKYO, zone);
    // The first episode already says it.
    if (!work || !inside(at) || ruled(work_id, at.day) || known.some((e) => e.work === work && e.day >= plus(at.day, -1) && e.day <= plus(at.day, 1))) continue;
    told.set(`release-${work_id}`, { id: `work-${work_id}-release`, kind: "release", title: work.title, work, schedule: null, ...at, source, parts: [] });
  }
  return [...mine, ...told.values()].sort((a, b) => (a.day + (a.time ?? "")).localeCompare(b.day + (b.time ?? "")) || cmpTitle(a.title, b.title));
}

/** The next date of a Schedule, or null when it has none left. */
export function nextOf(r: Rule, zone = localZone(), now = rightNow()): When | null {
  const today = here(now, zone).day;
  const far = [today, r.starts_on, r.paused_until ?? ""].sort().at(-1)!;
  const left = datesOf(r, today, plus(far, 366), zone).map((x) => x.when);
  return left.find((w) => !w.at || Temporal.Instant.compare(Temporal.Instant.from(w.at), now) >= 0) ?? null;
}

export const isPaused = (r: Rule, today: string) => !!r.paused_until && today < r.paused_until;

/** A date in words: "26 Dec 2026, 12:00". */
export const sayWhen = (w: Pick<When, "day" | "time">, s: Settings) => (w.time ? t.calendar.at(formatDay(w.day, s), formatTime(w.time, s)) : formatDay(w.day, s));

/** The rule in one sentence: "Every Sunday at 00:00, Tokyo time". */
export function sayRule(r: Rule, s: Settings, zone = localZone()): string {
  const x = t.calendar;
  const weekdays = Array.from({ length: 7 }, (_, i) => (s.week_start + i) % 7).filter((d) => r.weekdays.includes(d));
  const daily = r.repeat === "weekly" ? weekdays.length === 7 : r.every_days === 1;
  const days = r.repeat === "once" ? formatDay(r.starts_on, s) : daily ? x.everyDay : r.repeat === "every" ? x.everyDays(r.every_days!) : x.every(weekdays.map((d) => t.stats.when.weekdays[d]));
  return x.rule(days, r.time && formatTime(r.time, s), r.zone === zone ? null : zoneName(r.zone));
}

/** What comes out: "Season 2, episodes 5 to 8". */
export function sayWhat(e: Entry): string {
  const x = t.calendar;
  if (!e.parts.length) return { schedule: x.mine, release: x.release, airing: x.episode, part: "" }[e.kind];
  const [first, last] = [e.parts[0], e.parts.at(-1)!];
  const words = t.work.part;
  const seasons = e.work?.media_type === "series" || first.season > 1;
  return x.range(seasons ? words.season(first.season) : null, words.one[first.unit], first.number, first.season === last.season ? last.number : first.number);
}

/** Who says so, for a date of a Source: "expected, from TVmaze" until its day comes. */
export const sayWho = (e: Entry, today: string) => e.source && (e.day >= today ? t.calendar.expectedVia : t.calendar.via)(sourceName(e.source));

/** The weeks that show a month (`YYYY-MM`), each from the first weekday of the settings on. */
export function weeksOf(month: string, weekStart: number): string[][] {
  const first = Temporal.PlainDate.from(`${month}-01`);
  const lead = ((first.dayOfWeek % 7) - weekStart + 7) % 7;
  return Array.from({ length: Math.ceil((lead + first.daysInMonth) / 7) }, (_, week) => Array.from({ length: 7 }, (_, i) => first.add({ days: week * 7 + i - lead }).toString()));
}

export const otherMonth = (month: string, by: number) => Temporal.PlainDate.from(`${month}-01`).add({ months: by }).toString().slice(0, 7);
export const weekdayOf = (day: string) => Temporal.PlainDate.from(day).dayOfWeek % 7;

const BYTES = new TextEncoder();
/** A line of the file has 75 bytes at most; the rest goes on in the next one, after a space. */
function fold(line: string): string {
  let [out, size] = ["", 0];
  for (const letter of line) {
    const bytes = BYTES.encode(letter).length;
    if (size + bytes > 75) [out, size] = [`${out}\r\n `, 1];
    out += letter;
    size += bytes;
  }
  return out;
}

/** The dates as an iCalendar file (RFC 5545), for Google Calendar and Outlook. Each is an event of its own, so pauses and daylight saving are already in it. */
export function icsOf(entries: Entry[], now = rightNow()): string {
  const text = (s: string) => s.replace(/[\\;,]/g, "\\$&").replace(/\r?\n/g, "\\n");
  const stamp = (moment: Temporal.Instant) => moment.toString({ smallestUnit: "second" }).replace(/[-:]/g, "");
  const today = here(now, localZone()).day;
  const lines = entries.flatMap((e) => {
    const start = e.at && Temporal.Instant.from(e.at);
    return [
      "BEGIN:VEVENT",
      `UID:${e.id}@mylarplist`,
      `DTSTAMP:${stamp(now)}`,
      // Nobody told how long it takes: half an hour, to be seen on the day.
      ...(start ? [`DTSTART:${stamp(start)}`, `DTEND:${stamp(start.add({ minutes: 30 }))}`] : [`DTSTART;VALUE=DATE:${e.day.replaceAll("-", "")}`, `DTEND;VALUE=DATE:${plus(e.day, 1).replaceAll("-", "")}`]),
      `SUMMARY:${text(e.kind === "schedule" ? e.title : `${e.title}: ${sayWhat(e)}`)}`,
      ...(e.source ? [`DESCRIPTION:${text(sayWho(e, today)!)}`] : []),
      "TRANSP:TRANSPARENT",
      "END:VEVENT",
    ];
  });
  return ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//MyLarpList//Calendar//EN", ...lines, "END:VCALENDAR", ""].map(fold).join("\r\n");
}
