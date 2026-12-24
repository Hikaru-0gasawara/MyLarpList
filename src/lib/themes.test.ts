import { expect, test } from "vitest";
import { checks, derive, PRESETS, readThemeFile, resolve, uniqueName, writeThemeFile, type Palette, type ThemeFile } from "./themes";
import { DEFAULTS } from "./test-settings";
import { apart, contrast } from "./color";
import { t } from "./strings";
import css from "../app.css?raw";

const night: ThemeFile = { name: "Night", base: "dark", colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff", sidebar: "#050505" } };

test("every_preset_passes", () => {
  expect(Object.keys(PRESETS)).toEqual(["dark", "light", "catppuccin_mocha", "catppuccin_latte", "dracula", "nord", "gruvbox_dark"]);
  for (const [key, preset] of Object.entries(PRESETS)) expect(checks(derive(preset)), key).toEqual([]);
});

test("the third color of each theme reads on it, and is far from its text and its accent", () => {
  for (const [key, preset] of Object.entries(PRESETS)) {
    const { background, panel, text, accent, pop, textOnPop } = derive(preset);
    expect(Math.min(contrast(pop, background), contrast(pop, panel), contrast(textOnPop, pop)), key).toBeGreaterThanOrEqual(4.5);
    expect(Math.min(apart(pop, accent), apart(pop, text)), key).toBeGreaterThan(0.1);
  }
});

test("accent_text_is_checked_on_the_background", () => {
  // The panel is dark, so only the white background can fail the accent.
  const p = derive({ name: "W", base: "light", colors: { background: "#ffffff", panel: "#202020", text: "#000000", accent: "#8f8fff" } });
  expect(checks(p).filter((x) => x.pair === t.theme.pairs.accentOnBackground)).toEqual([{ pair: t.theme.pairs.accentOnBackground, ratio: contrast("#8f8fff", "#ffffff"), needed: 4.5 }]);
});

test("the_derived_colors_never_take_the_accent", () => {
  const derived = ({ sidebar, raised, border, textMuted }: Palette) => ({ sidebar, raised, border, textMuted });
  for (const base of ["dark", "light"] as const) {
    const colors = { background: "#101010", panel: "#202020", text: "#f0f0f0" };
    const red = derive({ name: "R", base, colors: { ...colors, accent: "#ff0000" } });
    const green = derive({ name: "G", base, colors: { ...colors, accent: "#00ff00" } });
    expect(derived(red), base).toEqual(derived(green));
  }
});

test("dark_light_and_latte_follow_the_rule", () => {
  expect(PRESETS.dark.colors).toEqual({ sidebar: "#0f0e0c", background: "#161512", panel: "#201e1a", raised: "#2c2a26", border: "#34312c", text: "#f2f0eb", textMuted: "#9c9890", accent: "#a7adff", textOnAccent: "#131428" });
  expect(PRESETS.light.colors).toEqual({ sidebar: "#fbfaf7", background: "#f4f2ee", panel: "#fffefd", raised: "#e9e7e1", border: "#dcd9d2", text: "#181611", textMuted: "#67635a", accent: "#4b48ce", textOnAccent: "#ffffff" });
  expect(PRESETS.catppuccin_latte.colors).toEqual({ background: "#eff1f5", panel: "#e6e9ef", sidebar: "#e6e9ef", raised: "#dce0e8", border: "#bcc0cc", text: "#4c4f69", textMuted: "#5c5f77", accent: "#8839ef" });
});

test("a_title_on_a_panel_or_dialog_is_in_the_text_color", () => {
  expect(css).toMatch(/(^|\})\s*h2\{[^}]*color:var\(--accent\)/m);
  expect(css).toMatch(/\.panel h2,\s*dialog h2\{color:var\(--ink\)\}/);
});

test("red words read on the page and on a panel, dark and light", () => {
  const [dark, light] = [...css.matchAll(/--bad:(#[0-9a-f]{6})/g)].map((m) => m[1]);
  for (const [bad, preset] of [[dark, PRESETS.dark], [light, PRESETS.light]] as const) {
    const { background, panel } = derive(preset);
    expect(Math.min(contrast(bad, background), contrast(bad, panel)), preset.name).toBeGreaterThanOrEqual(4.5);
  }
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

test("uniqueName cuts by characters, not by UTF-16 units", () => {
  const name = "a".repeat(37) + "😀😀";
  const cut = uniqueName(name, [name]);
  expect([...cut].length).toBeLessThanOrEqual(40);
  expect(cut).not.toMatch(/[\ud800-\udbff](?![\udc00-\udfff])/);
  expect(uniqueName(name, [])).toBe(name);
});

test("resolve follows the system between Dark and Light, and falls back from a theme that is gone", () => {
  expect(resolve(DEFAULTS, true).base).toBe("light");
  expect(resolve(DEFAULTS, false).palette.background).toBe("#161512");
  const mine = { ...DEFAULTS, theme: "my:Night", my_themes: [{ name: "Night", base: "dark" as const, colors: { background: "#101010", panel: "#202020", text: "#f0f0f0", accent: "#88aaff", sidebar: null, raised: null, border: null, text_muted: null, text_on_accent: null } }] };
  expect(resolve(mine, true).palette.background).toBe("#101010");
  expect(resolve({ ...mine, theme: "my:Gone" }, true).base).toBe("light");
});

test("derive steps the muted text down by 0.02 until it reads on the panel", () => {
  const p = derive({ name: "Grey", base: "dark", colors: { background: "#000000", panel: "#202020", text: "#a0a0a0", accent: "#9aa0ff" } });
  expect(p.textMuted).toBe("#8a8a8a"); // 0.32 gives #6d6d6d, 3.1 to 1; 0.14 is the first step that passes
  expect(contrast(p.textMuted, p.panel)).toBeGreaterThanOrEqual(4.5);
});

test("derive picks white or near-black text for the accent", () => {
  const colors = { background: "#15171c", panel: "#1d2027", text: "#eff1f5" };
  expect(derive({ name: "A", base: "dark", colors: { ...colors, accent: "#4a4fd0" } }).textOnAccent).toBe("#ffffff");
  expect(derive({ name: "A", base: "dark", colors: { ...colors, accent: "#9aa0ff" } }).textOnAccent).toBe("#171826");
});

test("checks fail a pair only under its limit", () => {
  const ok = derive({ name: "W", base: "light", colors: { background: "#ffffff", panel: "#ffffff", text: "#000000", accent: "#000000" } });
  expect(checks(ok)).toEqual([]);
  // 3.19 to 1: enough on the panel, not as text on the background
  expect(checks({ ...ok, accent: "#909090", textOnAccent: "#000000" }).map((x) => x.pair)).toEqual([t.theme.pairs.accentOnBackground]);
  const weakAccent = checks({ ...ok, accent: "#9b9b9b", textOnAccent: "#000000" }).find((x) => x.pair === t.theme.pairs.accentOnPanel); // 2.78 to 1
  expect(weakAccent).toMatchObject({ pair: t.theme.pairs.accentOnPanel, needed: 3 });
  expect(weakAccent?.ratio).toBeLessThan(3);
  const text = checks({ ...ok, text: "#787878" }).filter((x) => x.pair === t.theme.pairs.textOnPanel); // 4.4 to 1
  expect(text).toHaveLength(1);
  expect(text[0].needed).toBe(4.5);
});

test("a ratio under the limit never reads as the limit", () => {
  expect(t.theme.weak("Pair", 4.4999, 4.5)).toBe("Pair: 4.49 to 1, needs 4.5.");
  expect(t.theme.weak("Pair", 2.8, 3)).toBe("Pair: 2.80 to 1, needs 3.");
});

test("Base16 keys may be quoted", () => {
  const text = `"base00": "181818"
'base01': "282828"
"base05": "d8d8d8"
"base0D": "7cafc2"
`;
  expect(readThemeFile(text, "q.yaml")).toMatchObject({ colors: { background: "#181818", panel: "#282828", text: "#d8d8d8", accent: "#7cafc2" } });
});

test("a theme key that only the prototype has is not a preset", () => {
  expect(resolve({ ...DEFAULTS, theme: "constructor" }, false).palette.background).toBe("#161512");
  expect(resolve({ ...DEFAULTS, theme: "toString" }, true).base).toBe("light");
});
