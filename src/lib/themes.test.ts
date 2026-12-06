import { expect, test } from "vitest";
import { checks, derive, PRESETS, readThemeFile, resolve, uniqueName, writeThemeFile, type ThemeFile } from "./themes";
import { DEFAULTS } from "./test-settings";

const night: ThemeFile = { name: "Night", base: "dark", colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff", sidebar: "#050505" } };

test("every_preset_passes", () => {
  expect(Object.keys(PRESETS)).toEqual(["dark", "light", "catppuccin_mocha", "catppuccin_latte", "dracula", "nord", "gruvbox_dark"]);
  for (const [key, preset] of Object.entries(PRESETS)) expect(checks(derive(preset)), key).toEqual([]);
});

test("derive_fills_only_what_is_missing", () => {
  const p = derive(night);
  expect(p.sidebar).toBe("#050505");
  expect(p.raised).toMatch(/^#[0-9a-f]{6}$/);
  expect(p.textOnAccent).not.toBe("#ffffff"); // white is too faint on this accent
  expect(derive({ ...night, colors: { ...night.colors, sidebar: undefined } }).sidebar).not.toBe("#050505");
});

test("base16_flat_and_nested", () => {
  const flat = `# a comment\nscheme: "Tiny Dark"\nbase00: "181818" # background\nbase01: "#282828"\nbase02: "383838"\nbase04: "b8b8b8"\nbase05: 'd8d8d8'\nbase0D: "7cafc2"\n`;
  const nested = `name: Tiny\nvariant: light\npalette:\n  base00: "f8f8f8"\n  base01: "e8e8e8"\n  base05: "282828"\n  base0D: "7cafc2"\n`;
  expect(readThemeFile(flat, "tiny.yaml")).toEqual({
    name: "Tiny Dark",
    base: "dark",
    colors: { background: "#181818", panel: "#282828", raised: "#383838", textMuted: "#b8b8b8", text: "#d8d8d8", accent: "#7cafc2" },
  });
  expect(readThemeFile(nested, "tiny.yml")).toEqual({ name: "Tiny", base: "light", colors: { background: "#f8f8f8", panel: "#e8e8e8", text: "#282828", accent: "#7cafc2" } });
});

test("base24_sidebar", () => {
  const text = `name: "Tiny 24"\nbase00: "181818"\nbase01: "282828"\nbase05: "d8d8d8"\nbase0D: "7cafc2"\nbase10: "101010"\n`;
  expect(readThemeFile(text, "x.yaml")).toMatchObject({ colors: { sidebar: "#101010" } });
  expect(readThemeFile(text.replace('name: "Tiny 24"\n', ""), "My File.yaml")).toMatchObject({ name: "My File" });
});

test("own_json_round_trip", () => {
  expect(readThemeFile(writeThemeFile(night), "night.json")).toEqual(night);
});

test("refuses", () => {
  const colors = { background: "#101010", panel: "#202020", text: "#f0f0f0" };
  for (const text of [
    "body { background: red }",
    JSON.stringify({ name: "x", base: "dark", colors }),
    JSON.stringify({ name: "x", base: "dark", colors: { ...colors, accent: "blue" } }),
    "base00: 181818\nbase01: 282828\nbase05: d8d8d8\n",
  ]) expect(readThemeFile(text, "x"), text).toHaveProperty("error");
});

test("uniqueName", () => {
  expect(uniqueName("night", ["Night"])).toBe("night 2");
  expect(uniqueName("Night", ["Night", "night 2"])).toBe("Night 3");
  expect(uniqueName(" Fresh ", ["Night"])).toBe("Fresh");
});

test("resolve follows the system between Dark and Light, and falls back from a theme that is gone", () => {
  expect(resolve(DEFAULTS, true).base).toBe("light");
  expect(resolve(DEFAULTS, false).palette.background).toBe("#15171c");
  const mine = { ...DEFAULTS, theme: "my:Night", my_themes: [{ name: "Night", base: "dark" as const, colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff", sidebar: null, raised: null, border: null, text_muted: null, text_on_accent: null } }] };
  expect(resolve(mine, true).palette.background).toBe("#101010");
  expect(resolve({ ...mine, theme: "my:Gone" }, true).base).toBe("light");
});
