import { expect, test } from "vitest";
import { DEFAULTS } from "./test-settings";
import { work } from "./test-works";
import type { ExternalRating, Settings, Work } from "./types";
import { factRows, gridOf, hasRatings, pagesOf, photoPage, sectionsOf, type SectionKey } from "./work";

const ALL: SectionKey[] = ["scores", "story", "facts", "watch", "parts", "people", "links", "mine"];
const order = (keys: SectionKey[], off: SectionKey[] = []): Settings => ({ ...DEFAULTS, work_sections: keys.map((key) => ({ key, shown: !off.includes(key) })) });
const shown = <T>(data: T) => ({ source: "tmdb", fetched_on: "2026-12-04", data });
const rating: ExternalRating = { origin: "imdb", value: 8.1, out_of: 10, shown: "8.1/10", votes: 2000, via: null, fetched_on: "2026-12-04" };
const pass = (id: number) => ({ id, started_on: null, finished_on: null, done: 0, minutes: null });
const hand = work({ title: "Dune", synopsis: "Sand." });
// Every section that can have data has it.
const full = work({ media_type: "series", synopsis: "A test.", ratings: [rating], passes: [pass(1), pass(2)], total: 10, watch: shown({ country: "BR", offers: [{ kind: "stream" as const, name: "Netflix", logo: null }] }) });

test("sections_follow_the_saved_order_and_leave_out_the_hidden", () => {
  expect(sectionsOf(full, order(["mine", "people", "story", "scores", "facts", "watch", "parts", "links"], ["story", "watch"]))).toEqual(["mine", "people", "scores", "facts", "parts", "links"]);
  expect(sectionsOf(full, order(ALL))).toEqual(["scores", "story", "facts", "watch", "parts", "people", "links", "mine"]);
});

test("a_photo_of_wikimedia_commons_leads_to_the_page_that_names_its_author", () => {
  const page = "https://commons.wikimedia.org/wiki/File:Avery_Sample_%28crop%29.jpg";
  expect(photoPage("https://thumb.wikimedia.org/wikipedia/commons/thumb/1/1a/Avery_Sample_%28crop%29.jpg/330px-Avery_Sample_%28crop%29.jpg")).toBe(page);
  expect(photoPage("https://upload.wikimedia.org/wikipedia/commons/1/1a/Avery_Sample_%28crop%29.jpg")).toBe(page);
  for (const other of [null, "https://image.tmdb.org/t/p/w185/ana.jpg", "https://upload.wikimedia.org/wikipedia/en/2/2e/The_Tide.jpg"]) expect(photoPage(other)).toBeNull();
});

test("a_work_leads_to_its_page_at_each_site_that_knows_it", () => {
  const pages = (media_type: Work["media_type"], ...codes: [string, string][]) => pagesOf({ media_type, codes }).map((x) => x.url);
  expect(pages("manga", ["mangaupdates", "55099564912"], ["myanimelist", "manga/13"])).toEqual(["https://www.mangaupdates.com/series/pb8uwds", "https://myanimelist.net/manga/13"]);
  expect(pages("book", ["neodb", "book/4NiRUWu5WvDdgJvZgZKzRX"])).toEqual(["https://neodb.social/book/4NiRUWu5WvDdgJvZgZKzRX"]);
  expect([...pages("podcast", ["itunes", "1200361736"]), ...pages("audiobook", ["itunes", "7"]), ...pages("music", ["itunes", "8"])]).toEqual(["https://podcasts.apple.com/podcast/id1200361736", "https://books.apple.com/us/audiobook/id7", "https://music.apple.com/br/album/8"]);
  // A site the app has no address of, and a code that is none.
  expect(pages("game", ["igdb", "1"], ["steam", "../x"], ["steam", "1?a=b"], ["toString", "1"])).toEqual([]);
  expect(sectionsOf({ ...hand, codes: [["imdb", "tt1"]] }, order(ALL))).toContain("facts");
});

test("a_section_without_data_is_left_out", () => {
  const s = order(ALL);
  expect(sectionsOf(hand, s)).toEqual(["scores", "story", "links", "mine"]);
  expect(sectionsOf({ ...hand, passes: [pass(1), pass(2)] }, s)).toEqual(["scores", "story", "people", "links", "mine"]);
  // The review is in `scores`, with or without ratings.
  expect(sectionsOf({ ...hand, synopsis: "" }, s)).toEqual(["scores", "links", "mine"]);
  expect([hand, { ...hand, ratings: [rating] }, { ...hand, popularity: shown({ rank: 3, members: null }) }].map(hasRatings)).toEqual([false, true, true]);
  // Details: any row of `factRows`.
  for (const more of [{ facts: shown([{ key: "studio", value: "A24" }]) }, { release: "ended" as const }, { topics: ["A", "B", "C", "D"] }, { original_title: "Dyuna" }]) {
    expect(sectionsOf({ ...hand, ...more }, s)).toEqual(["scores", "story", "facts", "links", "mine"]);
  }
  // A movie has no unit to count a total in, and a key Rust does not give is not a row.
  for (const less of [{ topics: ["A", "B", "C"] }, { original_title: "Dune" }, { facts: shown([]) }, { total: 120 }, { facts: shown([{ key: "budget", value: "x" }]) }]) {
    expect(sectionsOf({ ...hand, ...less }, s)).toEqual(["scores", "story", "links", "mine"]);
  }
  expect(sectionsOf({ ...hand, watch: shown({ country: "BR", offers: [] }) }, s)).toEqual(["scores", "story", "links", "mine"]);
  expect(sectionsOf({ ...hand, cast: shown([{ name: "Toni Collette", role: "Annie", photo: null }]) }, s)).toEqual(["scores", "story", "people", "links", "mine"]);
  expect(sectionsOf({ ...hand, trailer: shown({ url: "https://www.youtube.com/watch?v=x", name: "Trailer" }) }, s)).toEqual(["scores", "story", "people", "links", "mine"]);
});

test("parts_show_for_a_type_that_has_them_and_links_always", () => {
  expect(sectionsOf(hand, order(ALL))).toContain("links");
  expect(sectionsOf({ ...hand, media_type: "book", total: 120 }, order(ALL))).toEqual(["scores", "story", "facts", "parts", "links", "mine"]);
  expect(sectionsOf({ ...hand, media_type: "game" }, order(ALL))).not.toContain("parts");
});

const facts = (...pairs: [string, string][]) => shown(pairs.map(([key, value]) => ({ key, value })));
const rows = (w: Work, s: Settings = DEFAULTS) => factRows(w, s).map(({ label, value }) => `${label}: ${value}`);

test("fact_rows_are_labelled_by_type_and_dates_follow_the_settings", () => {
  // The keys in their order, whatever the order they came in; a key that is not one of Rust's is left out.
  const series = work({
    media_type: "series", total: 44, release: "ended",
    facts: facts(["language", "English"], ["age_rating", "TV-MA"], ["budget", "3M"], ["end", "2013-09-29"], ["network", "AMC"], ["based_on", "Original"], ["runtime", "47 min"], ["studio", "Sony"], ["schedule", "Sundays at 21:00"], ["start", "2008-01-20"], ["format", "Scripted"]),
  });
  expect(rows(series, { ...DEFAULTS, date_format: "day_first" })).toEqual([
    "Format: Scripted", "Episodes: 44", "Status: Finished airing", "Premiered: 20/01/2008", "Ended: 29/09/2013", "Schedule: Sundays at 21:00",
    "Network: AMC", "Studio: Sony", "Runtime: 47 min", "Language: English", "Based on: Original", "Age rating: TV-MA",
  ]);
  const game = work({ media_type: "game", release: "ended", facts: facts(["players", "1–4"], ["platforms", "PlayStation 5, Windows"], ["publisher", "Low Water"], ["start", "2024-02-20"], ["developer", "Low Water"]) });
  expect(rows(game)).toEqual(["Released: 20 Feb 2024", "Developer: Low Water", "Publisher: Low Water", "Platforms: PlayStation 5, Windows", "Players: 1–4"]);
  const board = work({ media_type: "board_game", facts: facts(["playtime", "1 h 15 min"], ["start", "1995"], ["players", "3–4"]) });
  expect(rows(board)).toEqual(["First published: 1995", "Players: 3–4", "Playing time: 1 h 15 min"]);
  expect(rows(work({ media_type: "music", facts: facts(["genres", "Alternative rock, art rock"], ["format", "Album"]) }))).toEqual(["Format: Album", "Genres: Alternative rock, art rock"]);
  // A code of two letters is a language name; a word is already one.
  // A movie out with its release day does not say "Released" twice; one with no day keeps its status.
  expect(rows(work({ release: "ended", facts: facts(["start", "1999-03-30"], ["language", "ja"]) }))).toEqual(["Released: 30 Mar 1999", "Language: Japanese"]);
  expect(rows(work({ release: "running", facts: facts(["start", "1999-03-30"]) }))).toEqual(["Released: 30 Mar 1999"]);
  expect(rows(work({ release: "ended" }))).toEqual(["Status: Released"]);
  expect(rows(work({ release: "upcoming", facts: facts(["start", "2027-05-01"]) }))).toEqual(["Status: Not out yet", "Released: 1 May 2027"]);
  expect(rows(work({ release: "upcoming" }))).toEqual(["Status: Not out yet"]);
  // A regional code, as MangaDex gives some, is named with its region.
  expect(rows(work({ facts: facts(["language", "zh-hk"]) }))).toEqual([expect.stringMatching(/^Language: Chinese \(Hong Kong/)]);
  // MangaDex's own codes: "es-la" is Latin American Spanish, and "-ro" is romanized, not Romania.
  expect(rows(work({ facts: facts(["language", "es-la"]) }))).toEqual([expect.stringMatching(/^Language: (Latin American Spanish|Spanish \(Latin America\))$/)]);
  expect(["ja-ro", "ko-ro", "zh-ro"].map((code) => rows(work({ facts: facts(["language", code]) })))).toEqual([["Language: Japanese"], ["Language: Korean"], ["Language: Chinese"]]);
  // A code Intl cannot name, like TMDB's "xx" (No Language) or "cn", is no language at all.
  expect(rows(work({ facts: facts(["language", "xx"]) }))).toEqual([]);
  expect(rows(work({ facts: facts(["language", "cn"]) }))).toEqual([]);
  // A year and a month read as a month; a total of one is singular.
  expect(rows(work({ media_type: "anime", total: 1, facts: facts(["start", "2017-10"]) }))).toEqual(["Episode: 1", "Premiered: Oct 2017"]);
  // A date that is only a year stays as it is.
  expect(rows(work({ media_type: "book", total: 1200, release: "ended", facts: facts(["start", "1965"], ["end", "1966"]) }))).toEqual(["Pages: 1,200", "Status: Finished", "First published: 1965", "Finished: 1966"]);
  expect(rows(work({ media_type: "manga", release: "running", facts: facts(["start", "1997-07-22"]) }))).toEqual(["Status: Publishing", "Published: 22 Jul 1997"]);
  expect(rows(work({ media_type: "anime", release: "running" }))).toEqual(["Status: Airing"]);
  // Made by hand: only what the person gave.
  expect(rows(work({ media_type: "audiobook", total: 40 }))).toEqual(["Minutes: 40"]);
  // The hours of a game are of each person, so it has no total to show.
  expect(rows(work({ media_type: "game", total: 40 }))).toEqual([]);
  expect(rows(work({ total: 40 }))).toEqual([]);
});

test("topics_past_three_go_to_details", () => {
  expect(rows(work({ topics: ["Horror", "Grief", "Family"] }))).toEqual([]);
  expect(rows(work({ title: "Dune", original_title: "Dyuna", topics: ["Sci-fi", "War", "Desert", "Religion"], facts: facts(["also_known_as", "Duna; Dyuna"]) }))).toEqual([
    "Original title: Dyuna", "Topics: Sci-fi, War, Desert, Religion", "Also known as: Duna; Dyuna",
  ]);
});

test("cards of the same width go in rows that end together", () => {
  expect(gridOf(5, false, 6)).toEqual({ columns: 5, first: 1, last: 1 });
  expect(gridOf(7, false, 6)).toEqual({ columns: 4, first: 2, last: 1 }); // four and four places, not six and one
  expect(gridOf(6, true, 3)).toEqual({ columns: 3, first: 3, last: 2 });
  expect(gridOf(3, false, 0)).toEqual({ columns: 1, first: 1, last: 1 }); // before its size is known
  for (const pair of [false, true])
    for (let cards = 2; cards <= 9; cards++)
      for (let most = 0; most <= 10; most++) {
        const { columns, first, last } = gridOf(cards, pair, most);
        let at = 0; // the places taken in the row that is being filled
        for (const wide of [first, ...Array<number>(cards - 2).fill(1), last]) {
          expect(at + wide, `${cards} cards, ${pair}, ${most}`).toBeLessThanOrEqual(columns); // it fits in what is left of the row
          at = (at + wide) % columns;
        }
        expect(at, `${cards} cards, ${pair}, ${most}`).toBe(0);
      }
});

test("the runtime follows the format of the settings, and what is no number of minutes stays as it came", () => {
  const movie = (runtime: string) => work({ facts: facts(["runtime", runtime]) });
  expect(rows(movie("117 min"))).toContain("Runtime: 1h 57m");
  expect(rows(movie("117 min"), { ...DEFAULTS, duration: "minutes" })).toContain("Runtime: 117 min");
  expect(rows(movie("60 to 90 min"))).toContain("Runtime: 60 to 90 min");
});
