import { formatDay } from "./dates";
import { AT_ONCE, KINDS } from "./library";
import { partUnits } from "./parts";
import { timeText } from "./spent";
import { t } from "./strings";
import type { MediaType, Settings, Work } from "./types";

/** The sections of the work page below the cover and the ticket, as `Settings.work_sections` names them. */
export type SectionKey = "scores" | "story" | "facts" | "watch" | "parts" | "people" | "links" | "mine";

// No name for a code Intl does not know, like TMDB's "xx" (No Language) or "cn".
const LANGUAGES = new Intl.DisplayNames(["en"], { type: "language", fallback: "none" });
const MONTH = new Intl.DateTimeFormat("en", { month: "short", year: "numeric", timeZone: "UTC" });

/** The types that come out whole, on one day. */
const WHOLE: MediaType[] = ["movie", "game", "music", "audiobook", "video", "board_game"];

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
  const whole = WHOLE.includes(type);
  const rows: [string, string | false | null | undefined][] = [
    [f.format, fact("format")],
    [f.genres, fact("genres")],
    // How long a movie runs is its Runtime, and nobody counts a game to an end.
    [unit ? f.units[unit](w.total ?? 0) : "", unit && type !== "game" && !AT_ONCE.includes(type) && w.total?.toLocaleString("en-US")],
    // A movie that is out says so in its release day, so "Released" is not said twice.
    [t.work.status, w.release && !(whole && w.release !== "upcoming" && fact("start")) && f.release[whole ? "whole" : airs ? "airs" : "other"][w.release]],
    [f.start[type] ?? f.start.other, fact("start")],
    [f.end[type] ?? f.end.other, fact("end")],
    [f.schedule, fact("schedule")],
    [f.network, fact("network")],
    [f.studio, fact("studio")],
    [f.developer, fact("developer")],
    [f.publisher, fact("publisher")],
    [f.label, fact("label")],
    [f.platforms, fact("platforms")],
    [f.players, fact("players")],
    [f.playtime, fact("playtime")],
    [f.time_to_beat, fact("time_to_beat")],
    [f.runtime, fact("runtime")?.replace(/^(\d+) min$/, (_, n) => timeText(Number(n), s, true))],
    [f.language, language && /^[a-z]{2}(-([a-z]{2}|419))?$/.test(language) ? LANGUAGES.of(language) : language],
    [f.based_on, fact("based_on")],
    [f.age_rating, fact("age_rating")],
    [f.original_title, w.original_title !== w.title && w.original_title],
    [t.topics.label, w.topics.length > 3 && w.topics.join(", ")],
    [f.also_known_as, fact("also_known_as")],
  ];
  return rows.flatMap(([label, value]) => (value ? [{ label, value }] : []));
}

/** The page of a photo on Wikimedia Commons, which names its author and license. `null`: the photo is not from there. */
export function photoPage(url: string | null): string | null {
  const file = url?.match(/^https:\/\/(?:thumb|upload)\.wikimedia\.org\/wikipedia\/commons\/(?:thumb\/)?[0-9a-f]\/[0-9a-f]{2}\/([^/?]+)/)?.[1];
  return file ? `https://commons.wikimedia.org/wiki/File:${file}` : null;
}

/** The page of a work at each site that has one, by its code there. Some of them ask for this link in exchange for their data. */
const PAGES: Record<string, (code: string, type: MediaType) => string> = {
  imdb: (c) => `https://www.imdb.com/title/${c}/`,
  tmdb: (c) => `https://www.themoviedb.org/${c}`,
  tvmaze: (c) => `https://www.tvmaze.com/shows/${c}`,
  myanimelist: (c) => `https://myanimelist.net/${c}`,
  kitsu: (c) => `https://kitsu.app/${c}`,
  mangadex: (c) => `https://mangadex.org/title/${c}`,
  // The site writes its numbers in base 36.
  mangaupdates: (c) => `https://www.mangaupdates.com/series/${Number(c).toString(36)}`,
  mangabaka: (c) => `https://mangabaka.org/${c}`,
  openlibrary: (c) => `https://openlibrary.org/works/${c}`,
  steam: (c) => `https://store.steampowered.com/app/${c}`,
  vndb: (c) => `https://vndb.org/${c}`,
  musicbrainz: (c) => `https://musicbrainz.org/release-group/${c}`,
  itunes: (c, type) => (type === "music" ? `https://music.apple.com/br/album/${c}` : type === "podcast" ? `https://podcasts.apple.com/podcast/id${c}` : `https://books.apple.com/us/audiobook/id${c}`),
  podcastindex: (c) => `https://podcastindex.org/podcast/${c}`,
  youtube: (c) => `https://www.youtube.com/watch?v=${c}`,
  comicvine: (c) => `https://comicvine.gamespot.com/volume/4050-${c}/`,
  gcd: (c) => `https://www.comics.org/series/${c}/`,
  boardgamegeek: (c) => `https://boardgamegeek.com/boardgame/${c}`,
  neodb: (c) => `https://neodb.social/${c}`,
};
export const pagesOf = (w: Pick<Work, "codes" | "media_type">) =>
  w.codes.flatMap(([source, code]) => (Object.hasOwn(PAGES, source) && /^[\w-]+(\/[\w-]+)?$/.test(code) ? [{ source, url: PAGES[source](code, w.media_type) }] : []));

/** What is read, or read aloud, has characters, and no one plays them. */
export const castTitle = (type: MediaType) => (["manga", "comic", "book", "audiobook"].includes(type) ? t.work.characters : t.work.cast);

/** A video is itself what opens. */
export const trailerTitle = (type: MediaType) => (type === "video" ? t.types.video.one : t.work.trailer);

/** Cards in rows that end together, with at most `most` places in each. `pair`: the first card is of two places. What the last row would leave empty goes to the first card, and what does not fit in its row to the last. */
export function gridOf(cards: number, pair: boolean, most: number) {
  const places = cards + (pair ? 1 : 0);
  const rows = Math.ceil(places / Math.max(1, most));
  const columns = Math.max(1, Math.ceil(places / Math.max(1, rows)));
  const first = (pair ? 2 : 1) + Math.max(0, rows * columns - places);
  return { columns, first: Math.min(first, columns), last: Math.min(1 + Math.max(0, first - columns), columns) };
}

/** Whether anyone else told what they think of the work. */
export const hasRatings = (w: Work) => w.ratings.length > 0 || !!w.popularity || (!!w.source && (w.media_type === "movie" || w.media_type === "series"));

// Whether a section has something to show. The review is in `scores`, so a work of the list always has it.
const HAS: Record<SectionKey, (w: Work, s: Settings) => boolean> = {
  scores: () => true,
  story: (w) => !!w.synopsis,
  facts: (w, s) => factRows(w, s).length > 0 || pagesOf(w).length > 0,
  watch: (w) => !!w.watch?.data.offers.length,
  parts: (w, s) => partUnits(w.media_type, s).length > 0,
  people: (w) => !!w.cast?.data.length || !!w.crew?.data.length || !!w.trailer || w.passes.length > 1,
  links: () => true,
  mine: () => true,
};

/** The sections that are on, in the saved order, that have something to show for this work. */
export const sectionsOf = (w: Work, s: Settings): SectionKey[] =>
  s.work_sections.filter((x) => x.shown && x.key in HAS && HAS[x.key as SectionKey](w, s)).map((x) => x.key as SectionKey);
