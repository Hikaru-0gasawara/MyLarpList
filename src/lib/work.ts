import { formatDay } from "./dates";
import { KINDS } from "./library";
import { partUnit } from "./parts";
import { t } from "./strings";
import type { Settings, Work } from "./types";

/** The sections of the work page below the cover and the ticket, as `Settings.work_sections` names them. */
export type SectionKey = "scores" | "story" | "facts" | "watch" | "parts" | "people" | "links" | "mine";

// No name for a code Intl does not know, like TMDB's "xx" (No Language) or "cn".
const LANGUAGES = new Intl.DisplayNames(["en"], { type: "language", fallback: "none" });
const MONTH = new Intl.DateTimeFormat("en", { month: "short", year: "numeric", timeZone: "UTC" });

/** The rows of Details, in their order: the facts of its Sources (the keys of Rust's `FACT_KEYS`), and what the work itself holds. */
export function factRows(w: Work, s: Settings): { label: string; value: string }[] {
  const f = t.work.facts;
  const type = w.media_type;
  const unit = KINDS[type].unit;
  const fact = (key: string) => {
    const value = w.facts?.data.find((x) => x.key === key)?.value;
    if (value && /^\d{4}-\d{2}-\d{2}$/.test(value)) return formatDay(value, s);
    // A year and a month, as MyAnimeList gives some dates: "Oct 2017".
    return value && /^\d{4}-(0[1-9]|1[0-2])$/.test(value) ? MONTH.format(new Date(value)) : value;
  };
  // A code like "ja" or "zh-hk" is a name to be found; a word like TVmaze's "English" already is one.
  // MangaDex's "es-la" is Latin American Spanish, and its "-ro" is romanized, so "ja-ro" is Japanese.
  const language = fact("language")?.replace(/^es-la$/, "es-419").replace(/-ro$/, "");
  const airs = type === "series" || type === "anime";
  const rows: [string, string | false | null | undefined][] = [
    [f.format, fact("format")],
    [unit ? f.units[unit](w.total ?? 0) : "", unit && w.total?.toLocaleString("en-US")],
    // A movie that is out says so in its release day, so "Released" is not said twice.
    [t.work.status, w.release && !(type === "movie" && w.release !== "upcoming" && fact("start")) && f.release[type === "movie" ? "movie" : airs ? "airs" : "other"][w.release]],
    [f.start[type] ?? f.start.other, fact("start")],
    [f.end[type] ?? f.end.other, fact("end")],
    [f.schedule, fact("schedule")],
    [f.network, fact("network")],
    [f.studio, fact("studio")],
    [f.runtime, fact("runtime")],
    [f.language, language && /^[a-z]{2}(-([a-z]{2}|419))?$/.test(language) ? LANGUAGES.of(language) : language],
    [f.based_on, fact("based_on")],
    [f.age_rating, fact("age_rating")],
    [f.original_title, w.original_title !== w.title && w.original_title],
    [t.topics.label, w.topics.length > 3 && w.topics.join(", ")],
    [f.also_known_as, fact("also_known_as")],
  ];
  return rows.flatMap(([label, value]) => (value ? [{ label, value }] : []));
}

// Whether a section has something to show. `links` arrives in stage D.
const HAS: Record<SectionKey, (w: Work, s: Settings) => boolean> = {
  scores: (w) => w.ratings.length > 0 || !!w.popularity,
  story: () => true,
  facts: (w, s) => factRows(w, s).length > 0,
  watch: (w) => !!w.watch?.data.offers.length,
  parts: (w, s) => partUnit(w.media_type, s) !== null,
  people: (w) => !!w.cast?.data.length || !!w.crew?.data.length || !!w.trailer || w.passes.length > 1,
  links: () => false,
  mine: () => true,
};

/** The sections that are on, in the saved order, that have something to show for this work. */
export const sectionsOf = (w: Work, s: Settings): SectionKey[] =>
  s.work_sections.filter((x) => x.shown && x.key in HAS && HAS[x.key as SectionKey](w, s)).map((x) => x.key as SectionKey);
