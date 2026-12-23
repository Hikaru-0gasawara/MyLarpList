import type { Settings } from "./types";

/** The first day that can be accepted. While someone types a year, the field passes through 0002, 0020 and 0202. */
export const FIRST_DAY = "1900-01-01";

/** The local day, written the way Rust writes it. */
export const today = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60_000).toISOString().slice(0, 10);

export const isPastDay = (day: string) => day.length === 10 && day >= FIRST_DAY && day <= today();

// A fixed table, not the machine's locale: the same day reads the same on every computer.
export const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** The day before a day, as `YYYY-MM-DD`. */
export function dayBefore(day: string): string {
  const d = new Date(`${day}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() - 1);
  return d.toISOString().slice(0, 10);
}

/** A day (`YYYY-MM-DD`) in the format of the settings. A month or a year alone has only one way to be written. */
export function formatDay(day: string, s: Settings): string {
  const [y, m, d] = day.split("-");
  const month = MONTHS[Number(m) - 1];
  if (!d) return m ? `${month} ${y}` : y;
  switch (s.date_format) {
    case "long": return `${Number(d)} ${month} ${y}`;
    case "long_month_first": return `${month} ${Number(d)}, ${y}`;
    case "day_first": return `${d}/${m}/${y}`;
    case "month_first": return `${m}/${d}/${y}`;
    default: return day;
  }
}

export type DateOrder = "dmy" | "mdy" | "ymd";

/** The order in which the settings write a day, and so the order in which a day is typed. */
export const dateOrder = (s: Settings): DateOrder => (s.date_format === "iso" ? "ymd" : s.date_format === "long_month_first" || s.date_format === "month_first" ? "mdy" : "dmy");

/** A day typed in an order, as `YYYY-MM-DD`; null when it is not a real day. The year has four digits. */
export function parseTyped(text: string, order: DateOrder): string | null {
  const p = text.trim().split(/[/\-. ]+/);
  if (p.length !== 3 || !p.every((x) => /^\d+$/.test(x))) return null;
  const [y, m, d] = order === "ymd" ? p : order === "mdy" ? [p[2], p[0], p[1]] : [p[2], p[1], p[0]];
  if (y.length !== 4 || m.length > 2 || d.length > 2) return null;
  const date = new Date(0);
  date.setUTCFullYear(+y, +m - 1, +d); // a day that does not exist rolls over into the next month, and no longer matches
  const day = `${y}-${m.padStart(2, "0")}-${d.padStart(2, "0")}`;
  return date.toISOString().slice(0, 10) === day ? day : null;
}

/** A day (`YYYY-MM-DD`) in numbers, in an order. */
export function showTyped(day: string, order: DateOrder): string {
  const [y, m, d] = day.split("-");
  return order === "ymd" ? day : order === "mdy" ? `${m}/${d}/${y}` : `${d}/${m}/${y}`;
}

/** An hour typed with or without AM and PM, like "21:30", "9:30 pm" or "21", as `HH:MM`; null when it is not one. */
export function parseTime(text: string): string | null {
  const [, h, m = "00", half] = /^(\d{1,2})(?:[:.h](\d{2}))?\s*([ap]m)?$/i.exec(text.trim()) ?? [];
  if (!h || +m > 59 || (half ? +h < 1 || +h > 12 : +h > 23)) return null;
  const hour = half ? (+h % 12) + (half.toLowerCase() === "pm" ? 12 : 0) : +h;
  return `${String(hour).padStart(2, "0")}:${m}`;
}

/** A time (`HH:MM`) on the clock of the settings. */
export function formatTime(hhmm: string, s: Settings): string {
  if (s.clock === "h24") return hhmm;
  const [h, m] = hhmm.split(":").map(Number);
  return `${h % 12 || 12}:${String(m).padStart(2, "0")} ${h < 12 ? "AM" : "PM"}`;
}
