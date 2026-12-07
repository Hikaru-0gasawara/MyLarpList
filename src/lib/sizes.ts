// Mirrors `size_text`, `size_up` and `size_down` in src-tauri/src/catalog/mod.rs: decimal units, whole MB under 1000, else GB with one decimal.
const MB = 1_000_000;
type Round = (bytes: number, unit: number) => number;

function sizeWith(bytes: number, round: Round): string {
  const mb = round(bytes, MB);
  return mb < 1000 ? `${mb} MB` : `${(round(bytes, MB * 100) / 10).toFixed(1)} GB`;
}

/** "59 MB" under a gigabyte, "1.3 GB" from 999.5 MB up. */
export const sizeText = (bytes: number) => sizeWith(bytes, (b, d) => Math.floor((b + Math.floor(d / 2)) / d));
/** For what is needed: never less than the truth. */
export const sizeUp = (bytes: number) => sizeWith(bytes, (b, d) => Math.ceil(b / d));
/** For what is there: never more than the truth. */
export const sizeDown = (bytes: number) => sizeWith(bytes, (b, d) => Math.floor(b / d));
