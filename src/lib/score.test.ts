import { expect, test } from "vitest";
import { formatScore, letterOf, LETTERS, parseTyped, starsOf } from "./score";

test("formatScore writes a score in each format", () => {
  expect([100, 94, 90, 0, null].map((v) => formatScore(v, "ten"))).toEqual(["10", "9.4", "9.0", "0", "–"]);
  expect(formatScore(94, "hundred")).toBe("94");
  expect(formatScore(94, "percent")).toBe("94%");
  expect([100, 98, 94, 67, 0].map((v) => formatScore(v, "letters"))).toEqual(["S", "A+", "A", "D+", "F-"]);
  expect([100, 95, 45, 5, 0].map((v) => formatScore(v, "stars"))).toEqual(["5★", "4.75★", "2.25★", "0.25★", "0★"]);
});

test("stars go in quarters, each of five scores, and half stars read as they did", () => {
  expect([0, 4, 5, 89, 90, 94, 95, 99, 100].map(starsOf)).toEqual([0, 0, 0.25, 4.25, 4.5, 4.5, 4.75, 4.75, 5]);
  for (let v = 0; v <= 100; v += 10) expect(starsOf(v)).toBe(v / 20);
});

test("parseTyped accepts what the format allows and nothing else", () => {
  expect(["8.7", "8,7", " 8.7 ", "10", "10.0", "0", "7"].map((x) => parseTyped(x, "ten"))).toEqual([87, 87, 87, 100, 100, 0, 70]);
  expect(["8.", "8,", "10."].map((x) => parseTyped(x, "ten"))).toEqual([80, 80, 100]); // on the way to a decimal
  for (const x of ["", "11", "8.75", "abc", "-1", ".5", "10.1", "1e1"]) expect(parseTyped(x, "ten")).toBeNull();
  expect(["94", "100", "0"].map((x) => parseTyped(x, "hundred"))).toEqual([94, 100, 0]);
  for (const x of ["101", "9.4", "-1", ""]) expect(parseTyped(x, "hundred")).toBeNull();
  expect(parseTyped("94%", "percent")).toBe(94);
  expect(parseTyped("94", "percent")).toBe(94);
});

test("a letter and stars can be typed too, as they are written", () => {
  for (const l of LETTERS) expect(parseTyped(l.label, "letters")).toBe(l.value);
  expect([" a- ", "s", "f-"].map((x) => parseTyped(x, "letters"))).toEqual([91, 100, 0]);
  for (const x of ["", "G", "S+", "AB", "9"]) expect(parseTyped(x, "letters")).toBeNull();
  for (let v = 0; v <= 100; v += 5) expect(parseTyped(formatScore(v, "stars"), "stars")).toBe(v);
  expect(["4,5", "4.50", "5.0", "3"].map((x) => parseTyped(x, "stars"))).toEqual([90, 90, 100, 60]);
  expect(["4.", "4.2", "4.7", "5."].map((x) => parseTyped(x, "stars"))).toEqual([80, 85, 95, 100]); // the start of 4.25 and of 4.75
  for (const x of ["", "5.25", "6", "4.3", "-1", "★"]) expect(parseTyped(x, "stars")).toBeNull();
});

test("every letter maps back to itself and the cuts follow the table", () => {
  for (const l of LETTERS) expect(letterOf(l.value)).toBe(l.label);
  expect([72, 73, 66, 67, 59, 60, 40, 39, 1, 0].map(letterOf)).toEqual(["C-", "C", "D", "D+", "E+", "D-", "E-", "F", "F", "F-"]);
});
