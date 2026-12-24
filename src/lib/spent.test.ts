import { expect, test } from "vitest";
import { minutesOf, spentText, timeText } from "./spent";

const H = { duration: "hours" } as const, M = { duration: "minutes" } as const;

test("a time that is known is exact, in the format of the settings", () => {
  expect([45, 60, 90, 599, 725, 755, 18_720].map((n) => timeText(n, H))).toEqual(["45 min", "1h", "1h 30m", "9h 59m", "12h", "13h", "312h"]);
  expect([45, 90, 18_720].map((n) => timeText(n, M))).toEqual(["45 min", "90 min", "18,720 min"]);
  expect(spentText({ minutes: 135, estimated: 0 }, H)).toBe("2h 15m");
});

test("an estimate says about, from 80% to 120%", () => {
  const guess = (estimated: number, minutes = 0) => spentText({ minutes, estimated }, H);
  expect([6, 75, 120, 352].map((n) => guess(n))).toEqual(["about 5–7 min", "about 60–90 min", "about 95–145 min", "about 5–7h"]);
  expect(spentText({ minutes: 0, estimated: 352 }, M)).toBe("about 280–420 min");
  // The range is only of the part that is guessed.
  expect([guess(10, 18_720), guess(600, 6_000)]).toEqual(["about 312h", "about 108–112h"]);
});

test("a time is read as people write it, and written back in full", () => {
  expect(["45", "45 min", "1h 30m", "1h30", "2 hours", "1,200 min", "1,200,000", " "].map(minutesOf)).toEqual([45, 45, 90, 90, 120, 1200, 1_200_000, null]);
  expect(["soon", "1.5h", "1,5h", "1,5", "-3", "30m 1h"].map(minutesOf)).toEqual(Array(6).fill(undefined));
  expect(minutesOf(timeText(725, H, true))).toBe(725);
  expect(minutesOf(timeText(18_720, M, true))).toBe(18_720);
});
