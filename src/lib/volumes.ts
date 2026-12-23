import { today } from "./dates";
import { partsOf } from "./parts";
import type { Edition, Work } from "./types";

export const EDITIONS: Edition[] = ["original", "br", "pt", "en"];
const ENGLISH = ["US", "GB", "CA", "AU", "NZ", "IE"];

/** The edition that is shown: the one the person chose, or the one of their country when a list has its days. */
export function editionOf(w: Work, country: string): Edition {
  if (w.edition) return w.edition;
  const own: Edition | undefined = country === "BR" ? "br" : country === "PT" ? "pt" : ENGLISH.includes(country) ? "en" : undefined;
  return own && w.listed?.data.some((v) => v[own]) ? own : "original";
}

/** `last`: the last volume that is out. The lists miss a day here and there, so every volume before it is out too. `next`: the first one with a day still to come. */
export function outOf(w: Work, edition: Edition) {
  const now = today();
  const days = (w.listed?.data ?? []).flatMap((v) => (v[edition] ? [{ number: v.number, on: v[edition] }] : []));
  const lastOf = (e: Edition) =>
    Math.max(0, w.volumes_out.find(([of]) => of === e)?.[1] ?? 0, e === "original" ? (w.volumes ?? 0) : 0, ...(w.listed?.data ?? []).filter((v) => v[e] && v[e] <= now.slice(0, v[e].length)).map((v) => v.number));
  const last = lastOf(edition);
  return { last, next: days.filter((d) => d.number > last).sort((a, b) => a.number - b.number)[0] ?? null, original: lastOf("original") };
}

/** Every volume that is known, out or not, and whether the person has it. */
export function shelfOf(w: Work, edition: Edition) {
  const { last, original } = outOf(w, edition);
  const owned = new Set(partsOf(w, "volume").filter((v) => v.owned).map((v) => v.number));
  const on = new Map(w.listed?.data.map((v) => [v.number, v[edition]]));
  const most = Math.min(2000, Math.max(last, original, 0, ...on.keys(), ...owned));
  return Array.from({ length: most }, (_, i) => ({ number: i + 1, on: on.get(i + 1) ?? null, owned: owned.has(i + 1) }));
}
