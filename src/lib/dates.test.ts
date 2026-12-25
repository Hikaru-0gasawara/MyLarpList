import { expect, test } from "vitest";
import { dateOrder, formatDay, formatTime, parseTime, parseTyped, showTyped } from "./dates";
import { DEFAULTS } from "./test-settings";
import type { DateFormat } from "./types";

const DAY = "2026-12-05";

test("each date format writes the same day its own way", () => {
  const out = (date_format: DateFormat) => formatDay(DAY, { ...DEFAULTS, date_format });
  expect(out("long")).toBe("5 Dec 2026");
  expect(out("long_month_first")).toBe("Dec 5, 2026");
  expect(out("iso")).toBe("2026-12-05");
  expect(out("day_first")).toBe("05/12/2026");
  expect(out("month_first")).toBe("12/05/2026");
});

test("the clock writes 24 hours or 12 with AM and PM", () => {
  expect(formatTime("21:07", { ...DEFAULTS, clock: "h24" })).toBe("21:07");
  expect(formatTime("21:07", { ...DEFAULTS, clock: "h12" })).toBe("9:07 PM");
  expect(formatTime("00:05", { ...DEFAULTS, clock: "h12" })).toBe("12:05 AM");
  expect(formatTime("12:30", { ...DEFAULTS, clock: "h12" })).toBe("12:30 PM");
});

test("an hour is read the way people type it, or refused", () => {
  expect(["21:30", "9:05", "0:00", "21", "9:30 pm", "12am", "12:15 PM", " 7.45 "].map(parseTime)).toEqual(["21:30", "09:05", "00:00", "21:00", "21:30", "00:00", "12:15", "07:45"]);
  for (const text of ["", "24:00", "9:60", "13 pm", "0 am", "9:5", "noon"]) expect(parseTime(text)).toBeNull();
});

test("each date format has an order", () => {
  const order = (date_format: DateFormat) => dateOrder({ ...DEFAULTS, date_format });
  expect([order("long"), order("day_first"), order("long_month_first"), order("month_first"), order("iso")]).toEqual(["dmy", "dmy", "mdy", "mdy", "ymd"]);
});

test("a day typed in an order is read, or refused when it is not a real day", () => {
  expect(parseTyped("6/12/2026", "dmy")).toBe("2026-12-06");
  expect(parseTyped("12/6/2026", "mdy")).toBe("2026-12-06");
  expect(parseTyped("2026-12-06", "ymd")).toBe("2026-12-06");
  expect(parseTyped(" 6 12 2026 ", "dmy")).toBe("2026-12-06");
  expect(parseTyped("06.12.2026", "dmy")).toBe("2026-12-06");
  expect(parseTyped("31/02/2026", "dmy")).toBeNull();
  expect(parseTyped("2026", "dmy")).toBeNull();
  expect(parseTyped("6/12/26", "dmy")).toBeNull();
  expect(parseTyped("0/12/2026", "dmy")).toBeNull();
  expect(parseTyped("a/b/c", "dmy")).toBeNull();
});

test("a stored day is shown in numbers, in the order", () => {
  expect(showTyped("2026-12-06", "dmy")).toBe("06/12/2026");
  expect(showTyped("2026-12-06", "mdy")).toBe("12/06/2026");
  expect(showTyped("2026-12-06", "ymd")).toBe("2026-12-06");
});
