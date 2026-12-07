import { expect, test } from "vitest";
import { sizeDown, sizeText, sizeUp } from "./sizes";

test("sizes_follow_the_rust_rule", () => {
  expect(sizeText(59_000_000)).toBe("59 MB");
  expect(sizeText(999_499_999)).toBe("999 MB");
  expect(sizeText(999_500_000)).toBe("1.0 GB");
  expect(sizeText(1_300_000_000)).toBe("1.3 GB");
  expect(sizeUp(1_450_000_001)).toBe("1.5 GB");
  expect(sizeDown(1_450_000_001)).toBe("1.4 GB");
  expect(sizeUp(59_000_001)).toBe("60 MB");
  expect(sizeText(0)).toBe("0 MB");
  expect(sizeText(999_400_000)).toBe("999 MB");
  expect(sizeText(1_000_000_000)).toBe("1.0 GB");
  expect(sizeUp(999_100_000)).toBe("1.0 GB");
  expect(sizeDown(999_900_000)).toBe("999 MB");
});
