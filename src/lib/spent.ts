import { t } from "./strings";
import type { Settings, Spent } from "./types";

type Format = Pick<Settings, "duration">;

/** "45 min", "1h 30m" and "312h", or "90 min" for whoever wants only minutes. `whole`: the minutes are told however long it is. */
export function timeText(minutes: number, s: Format, whole = false): string {
  if (s.duration === "minutes" || minutes < 60) return t.time.minutes(minutes);
  // From 10 hours on the minutes only add noise: the nearest hour, as in the sentence that opens Statistics.
  return whole || minutes < 600 ? t.time.hours(Math.floor(minutes / 60), minutes % 60) : t.time.hours(Math.round(minutes / 60), 0);
}

/** "45", "45 min", "1h 30m" and "2h" in minutes; null for nothing written, undefined for what is not a time. A comma is only of thousands: "1,5h" would be 15 hours. */
export function minutesOf(text: string): number | null | undefined {
  const s = text.replace(/,(?=\d{3}(?!\d))/g, "").trim().toLowerCase();
  if (!s) return null;
  const m = /^(?:(\d+)\s*h(?:ours?|rs?)?)?\s*(?:(\d+)\s*(?:m(?:in(?:utes?)?)?)?)?$/.exec(s);
  return m ? Number(m[1] ?? 0) * 60 + Number(m[2] ?? 0) : undefined;
}

/** The time of an average day, of as many as went by. */
export function dailyText(all: Spent, days: number, s: Format): string {
  const [minutes, estimated] = [all.minutes, all.estimated].map((n) => Math.round(n / Math.max(1, days)));
  return minutes + estimated ? spentText({ minutes, estimated }, s) : t.time.little;
}

/** The time as it is, when nothing of it is guessed. Else "about 5–7h": 80% to 120% of the part that is an Estimate, and of nothing else. */
export function spentText({ minutes, estimated }: Spent, s: Format): string {
  if (!estimated) return timeText(minutes, s);
  const [low, high] = [0.8, 1.2].map((x) => minutes + x * estimated);
  const inHours = low >= 120 && s.duration === "hours";
  const step = inHours ? 60 : low < 20 ? 1 : 5; // a guess to the minute would look like a measure
  const [from, to] = [low, high].map((x) => Math.max(1, Math.round(x / step)) * (inHours ? 1 : step));
  return t.time.about(from === to ? null : from, to, inHours);
}
