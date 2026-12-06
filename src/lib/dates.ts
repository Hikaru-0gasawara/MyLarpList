import type { Settings } from "./types";

/** The first day that can be chosen. While someone types a year, the field passes through 0002, 0020 and 0202. */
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

/** A day (`YYYY-MM-DD`) in the format of the settings. */
export function formatDay(day: string, s: Settings): string {
  const [y, m, d] = day.split("-");
  const month = MONTHS[Number(m) - 1];
  switch (s.date_format) {
    case "long": return `${Number(d)} ${month} ${y}`;
    case "long_month_first": return `${month} ${Number(d)}, ${y}`;
    case "day_first": return `${d}/${m}/${y}`;
    case "month_first": return `${m}/${d}/${y}`;
    default: return day;
  }
}

/** A time (`HH:MM`) on the clock of the settings. */
export function formatTime(hhmm: string, s: Settings): string {
  if (s.clock === "h24") return hhmm;
  const [h, m] = hhmm.split(":").map(Number);
  return `${h % 12 || 12}:${String(m).padStart(2, "0")} ${h < 12 ? "AM" : "PM"}`;
}
