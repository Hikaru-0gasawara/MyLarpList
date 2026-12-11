import { expect, test } from "vitest";
import { DEFAULTS } from "./test-settings";
import { work } from "./test-works";
import type { ExternalRating, Settings } from "./types";
import { sectionsOf, type SectionKey } from "./work";

const ALL: SectionKey[] = ["scores", "story", "facts", "watch", "parts", "people", "links", "mine"];
const order = (keys: SectionKey[], off: SectionKey[] = []): Settings => ({ ...DEFAULTS, work_sections: keys.map((key) => ({ key, shown: !off.includes(key) })) });
const shown = <T>(data: T) => ({ source: "tmdb", fetched_on: "2026-12-04", data });
const rating: ExternalRating = { origin: "imdb", value: 8.1, out_of: 10, shown: "8.1/10", votes: 2000, via: null, fetched_on: "2026-12-04" };
const pass = (id: number) => ({ id, started_on: null, finished_on: null, done: 0 });
const hand = work({ title: "Dune" });
// Every section that can have data has it.
const full = work({ ratings: [rating], passes: [pass(1), pass(2)], total: 10, watch: shown({ country: "BR", offers: [{ kind: "stream" as const, name: "Netflix", logo: null }] }) });

test("sections_follow_the_saved_order_and_leave_out_the_hidden", () => {
  expect(sectionsOf(full, order(["mine", "people", "story", "scores", "facts", "watch", "parts", "links"], ["story", "watch"]))).toEqual(["mine", "people", "scores", "facts"]);
  expect(sectionsOf(full, order(ALL))).toEqual(["scores", "story", "facts", "watch", "people", "mine"]);
});

test("a_section_without_data_is_left_out", () => {
  const s = order(ALL);
  expect(sectionsOf(hand, s)).toEqual(["story", "mine"]);
  expect(sectionsOf({ ...hand, passes: [pass(1), pass(2)] }, s)).toEqual(["story", "people", "mine"]);
  expect(sectionsOf({ ...hand, ratings: [rating] }, s)).toEqual(["scores", "story", "mine"]);
  expect(sectionsOf({ ...hand, popularity: shown({ rank: 3, members: null }) }, s)).toEqual(["scores", "story", "mine"]);
  // Details: facts, a release, a total, more than 3 topics, or an original title that is not the title.
  for (const more of [{ facts: shown([{ key: "studio", value: "A24" }]) }, { release: "ended" as const }, { total: 120 }, { topics: ["A", "B", "C", "D"] }, { original_title: "Dyuna" }]) {
    expect(sectionsOf({ ...hand, ...more }, s)).toEqual(["story", "facts", "mine"]);
  }
  for (const less of [{ topics: ["A", "B", "C"] }, { original_title: "Dune" }, { facts: shown([]) }]) expect(sectionsOf({ ...hand, ...less }, s)).toEqual(["story", "mine"]);
  expect(sectionsOf({ ...hand, watch: shown({ country: "BR", offers: [] }) }, s)).toEqual(["story", "mine"]);
  expect(sectionsOf({ ...hand, cast: shown([{ name: "Toni Collette", role: "Annie", photo: null }]) }, s)).toEqual(["story", "people", "mine"]);
  expect(sectionsOf({ ...hand, trailer: shown({ url: "https://www.youtube.com/watch?v=x", name: "Trailer" }) }, s)).toEqual(["story", "people", "mine"]);
});

test("parts_and_links_never_show_in_b5", () => {
  const sections = sectionsOf(full, order(["parts", "links", ...ALL.filter((k) => k !== "parts" && k !== "links")]));
  expect(sections).not.toContain("parts");
  expect(sections).not.toContain("links");
});
