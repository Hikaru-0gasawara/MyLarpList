import type { ScoreFormat } from "./types";

// `from` is the lowest score a letter covers; `value` is what the letter stores.
export const LETTERS: { label: string; from: number; value: number }[] = [
  { label: "S", from: 100, value: 100 },
  { label: "A+", from: 97, value: 98 },
  { label: "A", from: 93, value: 95 },
  { label: "A-", from: 90, value: 91 },
  { label: "B+", from: 87, value: 88 },
  { label: "B", from: 83, value: 85 },
  { label: "B-", from: 80, value: 81 },
  { label: "C+", from: 77, value: 78 },
  { label: "C", from: 73, value: 75 },
  { label: "C-", from: 70, value: 71 },
  { label: "D+", from: 67, value: 68 },
  { label: "D", from: 63, value: 65 },
  { label: "D-", from: 60, value: 61 },
  { label: "E+", from: 53, value: 56 },
  { label: "E", from: 47, value: 50 },
  { label: "E-", from: 40, value: 43 },
  { label: "F", from: 1, value: 20 },
  { label: "F-", from: 0, value: 0 },
];

export const letterOf = (v: number) => LETTERS.find((l) => v >= l.from)!.label;

/** Where each reading of a format that groups scores starts, the highest first. The other formats read every score on its own. */
export const stepsOf = (f: ScoreFormat): number[] | null =>
  f === "letters" ? LETTERS.map((l) => l.from) : f === "stars" ? Array.from({ length: 21 }, (_, i) => 100 - i * 5) : null;

/** Stars in quarters, rounded down, so that each reading is one block of five scores: 4.5 is 90 to 94, and only 100 is 5. */
export const starsOf = (v: number) => Math.floor(v / 5) / 4;

export function formatScore(v: number | null, f: ScoreFormat): string {
  if (v === null) return "–";
  switch (f) {
    case "ten": return v === 100 ? "10" : v === 0 ? "0" : (v / 10).toFixed(1);
    case "hundred": return `${v}`;
    case "percent": return `${v}%`;
    case "letters": return letterOf(v);
    case "stars": return `${starsOf(v)}★`;
  }
}

// Also what is on the way to a decimal, as "8." is, so that no score is refused while it is being typed.
const TYPED: Record<ScoreFormat, RegExp> = {
  ten: /^(10([.,]0?)?|\d([.,]\d?)?)$/,
  hundred: /^(100|\d{1,2})$/,
  percent: /^(100|\d{1,2})%?$/,
  letters: /./,
  stars: /^(5([.,]0{0,2})?|[0-4]([.,](00?|25?|50?|75?)?)?)★?$/,
};

export function parseTyped(text: string, f: ScoreFormat): number | null {
  const s = text.trim();
  if (!TYPED[f].test(s)) return null;
  if (f === "letters") return LETTERS.find((l) => l.label === s.toUpperCase())?.value ?? null;
  if (f === "stars") return Math.round(parseFloat(s.replace(",", ".")) * 4) * 5; // 4.2 is 4.25 still being typed
  // Rounding keeps 8.7 * 10 from landing on 86.99999.
  return f === "ten" ? Math.round(parseFloat(s.replace(",", ".")) * 10) : parseInt(s);
}
