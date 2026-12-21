import { expect, test } from "vitest";
import { DEFAULTS } from "./test-settings";
import { work } from "./test-works";
import type { ExternalRating, Settings, Work } from "./types";
import { factRows, sectionsOf, type SectionKey } from "./work";

const ALL: SectionKey[] = ["scores", "story", "facts", "watch", "parts", "people", "links", "mine"];
const order = (keys: SectionKey[], off: SectionKey[] = []): Settings => ({ ...DEFAULTS, work_sections: keys.map((key) => ({ key, shown: !off.includes(key) })) });
const shown = <T>(data: T) => ({ source: "tmdb", fetched_on: "2026-12-04", data });
const rating: ExternalRating = { origin: "imdb", value: 8.1, out_of: 10, shown: "8.1/10", votes: 2000, via: null, fetched_on: "2026-12-04" };
const pass = (id: number) => ({ id, started_on: null, finished_on: null, done: 0 });
const hand = work({ title: "Dune" });
// Every section that can have data has it.
const full = work({ media_type: "series", ratings: [rating], passes: [pass(1), pass(2)], total: 10, watch: shown({ country: "BR", offers: [{ kind: "stream" as const, name: "Netflix", logo: null }] }) });

test("sections_follow_the_saved_order_and_leave_out_the_hidden", () => {
  expect(sectionsOf(full, order(["mine", "people", "story", "scores", "facts", "watch", "parts", "links"], ["story", "watch"]))).toEqual(["mine", "people", "scores", "facts", "parts"]);
  expect(sectionsOf(full, order(ALL))).toEqual(["scores", "story", "facts", "watch", "parts", "people", "mine"]);
});

test("a_section_without_data_is_left_out", () => {
  const s = order(ALL);
  expect(sectionsOf(hand, s)).toEqual(["story", "mine"]);
  expect(sectionsOf({ ...hand, passes: [pass(1), pass(2)] }, s)).toEqual(["story", "people", "mine"]);
  expect(sectionsOf({ ...hand, ratings: [rating] }, s)).toEqual(["scores", "story", "mine"]);
  expect(sectionsOf({ ...hand, popularity: shown({ rank: 3, members: null }) }, s)).toEqual(["scores", "story", "mine"]);
  // Details: any row of `factRows`.
  for (const more of [{ facts: shown([{ key: "studio", value: "A24" }]) }, { release: "ended" as const }, { topics: ["A", "B", "C", "D"] }, { original_title: "Dyuna" }]) {
    expect(sectionsOf({ ...hand, ...more }, s)).toEqual(["story", "facts", "mine"]);
  }
  // A movie has no unit to count a total in, and a key Rust does not give is not a row.
  for (const less of [{ topics: ["A", "B", "C"] }, { original_title: "Dune" }, { facts: shown([]) }, { total: 120 }, { facts: shown([{ key: "budget", value: "x" }]) }]) {
    expect(sectionsOf({ ...hand, ...less }, s)).toEqual(["story", "mine"]);
  }
  expect(sectionsOf({ ...hand, watch: shown({ country: "BR", offers: [] }) }, s)).toEqual(["story", "mine"]);
  expect(sectionsOf({ ...hand, cast: shown([{ name: "Toni Collette", role: "Annie", photo: null }]) }, s)).toEqual(["story", "people", "mine"]);
  expect(sectionsOf({ ...hand, trailer: shown({ url: "https://www.youtube.com/watch?v=x", name: "Trailer" }) }, s)).toEqual(["story", "people", "mine"]);
});

test("parts_show_for_a_type_that_has_them_and_links_never_yet", () => {
  expect(sectionsOf(full, order(ALL))).not.toContain("links");
  expect(sectionsOf({ ...hand, media_type: "book", total: 120 }, order(ALL))).toEqual(["story", "facts", "parts", "mine"]);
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
  expect(rows(work({ media_type: "game", total: 40 }))).toEqual(["Hours: 40"]);
  expect(rows(work({ total: 40 }))).toEqual([]);
});

test("topics_past_three_go_to_details", () => {
  expect(rows(work({ topics: ["Horror", "Grief", "Family"] }))).toEqual([]);
  expect(rows(work({ title: "Dune", original_title: "Dyuna", topics: ["Sci-fi", "War", "Desert", "Religion"], facts: facts(["also_known_as", "Duna; Dyuna"]) }))).toEqual([
    "Original title: Dyuna", "Topics: Sci-fi, War, Desert, Religion", "Also known as: Duna; Dyuna",
  ]);
});
