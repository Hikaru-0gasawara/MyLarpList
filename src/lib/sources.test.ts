import { expect, test } from "vitest";
import { SOURCE_CATALOG, cardState, type SourceInfo } from "./sources";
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
  for (const id of used) {
    const s = SOURCE_CATALOG.find((c) => c.id === id);
    expect(s, id).toBeDefined();
    expect(s!.arrives, id).toBe("B");
    expect(s!.unavailable, id).toBeUndefined();
    for (const t of s!.types) expect(s!.gives?.[t]?.length, `${id} ${t}`).toBeGreaterThan(0);
  }
});

test("a_source_with_a_key_has_a_link_and_steps", () => {
  for (const id of ["tmdb", "myanimelist", "mdblist"]) {
    const s = SOURCE_CATALOG.find((c) => c.id === id)!;
    expect(s.connect).toBe("key");
    expect(s.keyLink).toMatch(/^https:\/\//);
    expect(s.keySteps!.length).toBeGreaterThan(1);
  }
});
