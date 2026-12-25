import { collator } from "./library";
import type { Found } from "./types";

export const LETTERS = [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"];

/** What a title is ordered by: without the signs it starts with, nor one "The", "A" or "An" before another word. */
const keyOfTitle = (title: string) => title.replace(/^[^\p{L}\p{N}]*(?:(?:the|an?)\s+[^\p{L}\p{N}]*(?=[\p{L}\p{N}]))?/iu, "") || title;

// By the same order as the works, so that each letter is one piece of the list: "Æon Flux" is among the A's. "#" is a number, or another script.
const letterOf = (key: string) => (/^\p{Script=Latin}/u.test(key) && LETTERS.filter((l) => collator.compare(l, key) <= 0).at(-1)) || "#";

/** The works from A to Z, "#" first, and where each letter that has works starts. */
export function fromAToZ(works: Found[]): { found: Found[]; starts: Record<string, number> } {
  const rows = works.map((found) => {
    const key = keyOfTitle(found.title);
    return { found, key, letter: letterOf(key) };
  });
  rows.sort((a, b) => Number(b.letter === "#") - Number(a.letter === "#") || collator.compare(a.key, b.key));
  const starts: Record<string, number> = {};
  rows.forEach(({ letter }, i) => (starts[letter] ??= i));
  return { found: rows.map((r) => r.found), starts };
}
