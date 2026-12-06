import { expect, test } from "vitest";
import { formatDay, formatTime } from "./dates";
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
