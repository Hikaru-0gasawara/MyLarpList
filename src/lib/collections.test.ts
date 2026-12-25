import { expect, test } from "vitest";
import { dropIndex, moveIndex } from "./collections";

/** What Rust's `move_to` does with the index. */
const apply = (full: number[], id: number, index: number) => {
  const rest = full.filter((x) => x !== id);
  rest.splice(index, 0, id);
  return rest;
};

test("moving past a work of a type that is off swaps with the next visible one", () => {
  const full = [1, 2, 3]; // 2 is hidden
  const shown = [1, 3];
  expect(apply(full, 3, moveIndex(full, shown, 3, -1)!)).toEqual([3, 1, 2]);
  expect(apply(full, 1, moveIndex(full, shown, 1, 1)!)).toEqual([2, 3, 1]);
});

test("moving plain neighbours, and at the ends", () => {
  const full = [1, 2, 3];
  expect(apply(full, 2, moveIndex(full, full, 2, -1)!)).toEqual([2, 1, 3]);
  expect(apply(full, 2, moveIndex(full, full, 2, 1)!)).toEqual([1, 3, 2]);
  expect(moveIndex(full, full, 1, -1)).toBeNull();
  expect(moveIndex(full, full, 3, 1)).toBeNull();
});

test("dropping on a work takes its place, hidden works staying where they are", () => {
  const full = [1, 2, 3, 4]; // 2 is hidden
  const shown = [1, 3, 4];
  expect(apply(full, 1, dropIndex(full, shown, 1, 4))).toEqual([2, 3, 4, 1]);
  expect(apply(full, 4, dropIndex(full, shown, 4, 1))).toEqual([4, 1, 2, 3]);
});
