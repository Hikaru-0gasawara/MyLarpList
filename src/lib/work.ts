import type { Settings, Work } from "./types";

/** The sections of the work page below the cover and the ticket, as `Settings.work_sections` names them. */
export type SectionKey = "scores" | "story" | "facts" | "watch" | "parts" | "people" | "links" | "mine";

// Whether a section has something to show. `parts` arrives in stage C and `links` in stage D.
const HAS: Record<SectionKey, (w: Work) => boolean> = {
  scores: (w) => w.ratings.length > 0 || !!w.popularity,
  story: () => true,
  // A null original title is not a different one.
  facts: (w) => !!w.facts?.data.length || !!w.release || !!w.total || w.topics.length > 3 || (w.original_title !== null && w.original_title !== w.title),
  watch: (w) => !!w.watch?.data.offers.length,
  parts: () => false,
  people: (w) => !!w.cast?.data.length || !!w.trailer || w.passes.length > 1,
  links: () => false,
  mine: () => true,
};

/** The sections that are on, in the saved order, that have something to show for this work. */
export const sectionsOf = (w: Work, s: Settings): SectionKey[] =>
  s.work_sections.filter((x) => x.shown && x.key in HAS && HAS[x.key as SectionKey](w)).map((x) => x.key as SectionKey);
