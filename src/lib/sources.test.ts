import { expect, test } from "vitest";
import { IMPORTERS, SOURCE_CATALOG, cardState, giveMark, inUse, type SourceInfo } from "./sources";
import type { SourceState } from "./types";

const info = (extra: Partial<SourceInfo> = {}): SourceInfo => ({
  id: "x", name: "X", blurb: "", types: ["movie"], roles: ["data"], connect: "key", ...extra,
});
const live = (extra: Partial<SourceState> = {}): SourceState => ({
  id: "x", types: ["movie"], needs_key: true, key_saved: true, on: true, checked_at: null, problem: null, auth_failed: false, ...extra,
});

test("every_state_from_the_live_list", () => {
  expect(cardState(info(), undefined)).toBe("later");
  expect(cardState(info({ unavailable: "No public API." }), undefined)).toBe("unavailable");
  expect(cardState(info(), live({ on: false }))).toBe("off");
  expect(cardState(info(), live({ key_saved: false }))).toBe("needs_key");
  expect(cardState(info(), live({ auth_failed: true }))).toBe("attention");
  expect(cardState(info(), live())).toBe("ready");
  expect(cardState(info(), live({ needs_key: false, key_saved: false }))).toBe("no_key");
});

test("a_source_is_in_use_when_it_works_for_the_person_now", () => {
  const is = (source: Partial<SourceState> | undefined, extra: Partial<SourceInfo> = {}, installed: string[] = []) => inUse(info(extra), source && live(source), ["movie"], installed);
  expect(is({})).toBe(true);
  expect(is({ needs_key: false, key_saved: false })).toBe(true);
  expect(is({ auth_failed: true })).toBe(true); // hidden, its problem would be hidden too
  expect(is(undefined)).toBe(false); // the app does not use it
  expect(is({ on: false })).toBe(false);
  expect(is({ key_saved: false })).toBe(false);
  expect(is({ types: ["book"] })).toBe(false);
  expect(is({ types: ["book", "movie"] })).toBe(true);
  expect(is({}, { catalogOnly: true })).toBe(false);
  expect(is({}, { catalogOnly: true }, ["x"])).toBe(true);
  expect(SOURCE_CATALOG.filter((x) => x.catalogOnly).map((x) => x.id)).toEqual(["imdb", "manami", "podcastindex"]);
});

test("a_mark_follows_the_card_state", () => {
  const free = { what: "search", key: false } as const;
  const keyed = { what: "cover", key: true } as const;
  expect(giveMark(undefined, "ready")).toBe("none");
  for (const give of [free, keyed]) expect(giveMark(give, "off")).toBe("off");
  expect(giveMark(free, "attention")).toBe("works");
  expect(giveMark(keyed, "attention")).toBe("failed");
  expect(giveMark(keyed, "ready")).toBe("works");
  expect(giveMark(keyed, "needs_key")).toBe("key");
  expect(giveMark(free, "no_key")).toBe("works");
  // A Source the app does not use reads from the catalog alone.
  expect(giveMark(keyed, "later")).toBe("key");
  expect(giveMark(free, "later")).toBe("works");
});

test("tmdb_serves_what_rust_serves", () => {
  const tmdb = SOURCE_CATALOG.find((c) => c.id === "tmdb")!;
  expect(tmdb.types).toEqual(["movie", "series", "anime"]);
  expect(Object.keys(tmdb.gives!)).toEqual(["movie", "series", "anime"]);
  expect(tmdb.gives!.anime!.some((x) => x.what === "search"), "it only fills gaps of an anime").toBe(false);
});

test("ids_are_unique_and_types_are_real", () => {
  const real = ["movie", "series", "anime", "manga", "book", "comic", "music", "game", "podcast", "audiobook", "board_game", "video"];
  const ids = SOURCE_CATALOG.map((s) => s.id);
  expect(new Set(ids).size).toBe(ids.length);
  expect(ids.every((id) => /^[a-z0-9-]+$/.test(id))).toBe(true);
  expect(SOURCE_CATALOG.length).toBeGreaterThanOrEqual(60);
  for (const s of SOURCE_CATALOG) {
    expect(s.types.length).toBeGreaterThan(0);
    expect(s.types.every((t) => real.includes(t))).toBe(true);
    expect(Object.keys(s.gives ?? {}).every((t) => s.types.includes(t as never))).toBe(true);
  }
});

test("every_source_the_app_uses_is_in_the_catalog", () => {
  const used = ["tmdb", "tvmaze", "imdb", "mdblist", "myanimelist", "kitsu", "manami", "mangadex", "mangaupdates", "openlibrary"];
  const since = ["wikipedia", "igdb", "steam", "vndb", "musicbrainz", "itunes", "librivox", "youtube", "comicvine", "gcd", "boardgamegeek", "neodb", "mangabaka"];
  for (const id of [...used, ...since, "podcastindex"]) {
    const s = SOURCE_CATALOG.find((c) => c.id === id);
    expect(s, id).toBeDefined();
    expect(s!.arrives, id).toBe(used.includes(id) ? "B" : id === "podcastindex" ? "F" : "C");
    expect(s!.credit, id).toBeDefined();
    expect(s!.unavailable, id).toBeUndefined();
    for (const t of s!.types) expect(s!.gives?.[t]?.length, `${id} ${t}`).toBeGreaterThan(0);
  }
});

test("a_source_with_a_key_has_a_link_and_steps", () => {
  for (const id of ["tmdb", "myanimelist", "mdblist", "igdb", "comicvine", "boardgamegeek"]) {
    const s = SOURCE_CATALOG.find((c) => c.id === id)!;
    expect(s.connect).toBe("key");
    expect(s.keyLink).toMatch(/^https:\/\//);
    expect(s.keySteps!.length).toBeGreaterThan(1);
  }
});

test("what_can_be_imported_says_how", () => {
  expect(IMPORTERS.map((x) => x.id)).toEqual(["audiobookshelf", "boardgamegeek", "goodreads", "hardcover", "howlongtobeat", "imdb", "kitsu", "letterboxd", "myanimelist", "opml", "simkl", "storygraph", "trakt"]);
  for (const s of IMPORTERS) {
    expect(s.roles, s.id).toContain("import");
    expect(s.file!.steps.length, s.id).toBeGreaterThan(1);
    if (s.file!.link) expect(s.file!.link).toMatch(/^https:\/\//);
    if (s.roles.length === 1) expect(cardState(s, undefined), s.id).toBe("ready");
  }
  // One that also gives data only has the role of what it does today.
  for (const s of SOURCE_CATALOG) if (s.roles.includes("data") && s.roles.includes("import")) expect(s.file, s.id).toBeDefined();
});

test("arrives_follows_one_rule", () => {
  const arrives = (id: string) => SOURCE_CATALOG.find((c) => c.id === id)!.arrives;
  for (const id of ["plex", "kodi", "xbox", "kavita", "jellyfin", "wetrakr", "nuvio", "navidrome"]) expect(arrives(id), id).toBeNull();
  for (const id of ["steamgriddb", "discogs", "fanart", "shikimori", "thetvdb", "omdb", "google-books", "hardcover", "clz"]) expect(arrives(id), id).toBeNull();
  for (const s of SOURCE_CATALOG) if (s.arrives) expect(s.gives, `${s.id}: every stage up to F is here`).toBeDefined();
  expect(SOURCE_CATALOG.some((c) => /verified|first version/.test(c.blurb))).toBe(false);
});
