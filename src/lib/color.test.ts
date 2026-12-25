import { expect, test } from "vitest";
import { contrast, mix, toHex } from "./color";

test("toHex accepts #rgb and #rrggbb with or without #, and answers lowercase", () => {
  expect(toHex("abc")).toBe("#aabbcc");
  expect(toHex("#ABCDEF")).toBe("#abcdef");
  expect(toHex("  #1D2027 ")).toBe("#1d2027");
  expect(toHex("red")).toBeNull();
  expect(toHex("#abcd")).toBeNull();
});

test("contrast and mix", () => {
  expect(contrast("#000000", "#ffffff")).toBeCloseTo(21, 5);
  expect(mix("#000000", "#ffffff", 0.5)).toBe("#808080");
  expect(mix("#102030", "#ffffff", 0)).toBe("#102030");
});
