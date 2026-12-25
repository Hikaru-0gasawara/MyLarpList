import type { Font } from "./types";

/** The CSS of each font: `font` for the text, `num` for numbers and headings. The names on screen are in strings.ts. */
export const FONTS: Record<Font, { font: string; num: string }> = {
  segoe: { font: "'Segoe UI Variable Text','Segoe UI',sans-serif", num: "Bahnschrift,'Segoe UI',sans-serif" },
  bahn: { font: "Bahnschrift,sans-serif", num: "Bahnschrift,sans-serif" },
  sitka: { font: "'Sitka Text',Sitka,Georgia,serif", num: "'Sitka Heading',Sitka,Georgia,serif" },
  mono: { font: "Consolas,monospace", num: "Consolas,monospace" },
};
