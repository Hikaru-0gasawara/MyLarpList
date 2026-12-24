import { apart, contrast, luminance, mix, toHex } from "./color";
import { t } from "./strings";
import type { Base, Colors, MyTheme, Settings } from "./types";

export type Palette = { background: string; panel: string; text: string; accent: string; sidebar: string; raised: string; border: string; textMuted: string; textOnAccent: string };
/** The nine colors of a theme and the third one, which no theme brings: it is found here, so that it stands out in every theme. */
export type Look = Palette & { pop: string; textOnPop: string };
const REQUIRED = ["background", "panel", "text", "accent"] as const;
const KEYS = [...REQUIRED, "sidebar", "raised", "border", "textMuted", "textOnAccent"] as const;
export type ThemeFile = { name: string; base: Base; colors: Partial<Palette> & Pick<Palette, (typeof REQUIRED)[number]> };

const preset = (key: keyof typeof t.settings.themes, base: Base, colors: ThemeFile["colors"]) => [key, { name: t.settings.themes[key], base, colors }] as const;

// Dark and Light are the two palettes of app.css. The others are the official ones (only their colors are used).
export const PRESETS: Record<string, { name: string; base: Base; colors: ThemeFile["colors"] }> = Object.fromEntries([
  preset("dark", "dark", { background: "#161512", panel: "#201e1a", text: "#f2f0eb", accent: "#a7adff", sidebar: "#0f0e0c", raised: "#2c2a26", border: "#34312c", textMuted: "#9c9890", textOnAccent: "#131428" }),
  preset("light", "light", { background: "#f4f2ee", panel: "#fffefd", text: "#181611", accent: "#4b48ce", sidebar: "#fbfaf7", raised: "#e9e7e1", border: "#dcd9d2", textMuted: "#67635a", textOnAccent: "#ffffff" }),
  preset("catppuccin_mocha", "dark", { background: "#181825", panel: "#1e1e2e", text: "#cdd6f4", accent: "#cba6f7", sidebar: "#11111b", raised: "#313244", border: "#45475a", textMuted: "#a6adc8" }),
  preset("catppuccin_latte", "light", { background: "#eff1f5", panel: "#e6e9ef", text: "#4c4f69", accent: "#8839ef", sidebar: "#e6e9ef", raised: "#dce0e8", border: "#bcc0cc", textMuted: "#5c5f77" }),
  preset("dracula", "dark", { background: "#21222c", panel: "#282a36", text: "#f8f8f2", accent: "#bd93f9", sidebar: "#191a21", raised: "#343746", border: "#424450" }),
  preset("nord", "dark", { background: "#2e3440", panel: "#3b4252", text: "#eceff4", accent: "#88c0d0", raised: "#434c5e", border: "#4c566a" }),
  preset("gruvbox_dark", "dark", { background: "#282828", panel: "#3c3836", text: "#ebdbb2", accent: "#83a598", sidebar: "#1d2021", raised: "#504945", border: "#665c54", textMuted: "#bdae93" }),
]);

/** What may stand out, the warm ones first: most themes are blue or violet, and orange is across from them. */
const POPS: Record<Base, string[]> = { dark: ["#ffb020", "#ff8a3d", "#ff6b8b", "#3fe0a0", "#35d6f5"], light: ["#c2410c", "#c01565", "#0b7a75", "#15803d", "#1f5fe0"] };

/** Two colors that go together, the text and the accent, are for what is calm. The third is far from both, for the few things that have to be seen first: the numbers of the statistics, a countdown, and the button of what a screen is for. */
function popOf(base: Base, { background, panel, text, accent }: ThemeFile["colors"]): string {
  const away = (x: string) => apart(x, accent) + apart(x, text);
  const most = Math.max(...POPS[base].map(away));
  // The first that is nearly as far as the farthest, so that the warm ones win.
  const from = POPS[base].find((x) => away(x) >= most * 0.85)!;
  let pop = from;
  for (let k = 1; k <= 25 && Math.min(contrast(pop, background), contrast(pop, panel)) < 4.5; k++) pop = mix(from, base === "dark" ? "#ffffff" : "#000000", k / 25);
  return pop;
}

const over = (color: string) => (contrast("#ffffff", color) >= 4.5 ? "#ffffff" : mix(color, "#000000", 0.85));

/** The colors of a theme: the ones it brings, and the rest derived from them. */
export function derive({ base, colors: c }: ThemeFile): Look {
  const dark = base === "dark";
  const { background, panel, text, accent } = c;
  let amount = 0.32;
  let textMuted = mix(text, background, amount);
  while (amount > 0 && contrast(textMuted, panel) < 4.5) textMuted = mix(text, background, (amount = Math.max(0, +(amount - 0.02).toFixed(2))));
  const pop = popOf(base, c);
  return {
    background, panel, text, accent, pop,
    sidebar: c.sidebar ?? (dark ? mix(background, "#000000", 0.25) : mix(background, "#ffffff", 0.6)),
    raised: c.raised ?? mix(panel, text, dark ? 0.07 : 0.09),
    border: c.border ?? mix(panel, text, dark ? 0.1 : 0.15),
    textMuted: c.textMuted ?? textMuted,
    textOnAccent: c.textOnAccent ?? over(accent),
    textOnPop: over(pop),
  };
}

/** The pairs that do not read well, with their ratio. Only a warning: nothing is refused. */
export function checks(p: Palette): { pair: string; ratio: number; needed: number }[] {
  const pairs: [string, string, string, number][] = [
    [t.theme.pairs.textOnBackground, p.text, p.background, 4.5],
    [t.theme.pairs.textOnPanel, p.text, p.panel, 4.5],
    [t.theme.pairs.mutedOnPanel, p.textMuted, p.panel, 4.5],
    [t.theme.pairs.onAccent, p.textOnAccent, p.accent, 4.5],
    [t.theme.pairs.accentOnPanel, p.accent, p.panel, 3],
    [t.theme.pairs.accentOnBackground, p.accent, p.background, 4.5],
  ];
  return pairs.map(([pair, a, b, needed]) => ({ pair, ratio: contrast(a, b), needed })).filter((x) => x.ratio < x.needed);
}

// The stored form (snake_case, null for what is derived) and the file form (camelCase, absent) of the same colors.
const STORED: Record<(typeof KEYS)[number], keyof Colors> = { background: "background", panel: "panel", text: "text", accent: "accent", sidebar: "sidebar", raised: "raised", border: "border", textMuted: "text_muted", textOnAccent: "text_on_accent" };

export const fromStored = (m: MyTheme): ThemeFile => ({
  name: m.name,
  base: m.base,
  colors: Object.fromEntries(KEYS.flatMap((k) => (m.colors[STORED[k]] ? [[k, m.colors[STORED[k]]]] : []))) as ThemeFile["colors"],
});

export const toStored = (f: ThemeFile): MyTheme => ({
  name: f.name.trim(),
  base: f.base,
  colors: Object.fromEntries(KEYS.map((k) => [STORED[k], f.colors[k] ?? null])) as unknown as Colors,
});

/** The theme the settings point at. A my theme that is gone, or an unknown key, becomes Dark or Light. */
export function lookup(s: Settings, prefersLight: boolean): ThemeFile {
  const own = s.theme?.startsWith("my:") ? s.my_themes?.find((m) => m.name.trim() === s.theme.slice(3)) : undefined;
  if (own) return fromStored(own);
  const key = Object.hasOwn(PRESETS, s.theme) ? s.theme : prefersLight ? "light" : "dark";
  return PRESETS[key];
}

export function resolve(s: Settings, prefersLight: boolean): { base: Base; palette: Look } {
  const theme = lookup(s, prefersLight);
  return { base: theme.base, palette: derive(theme) };
}

/** `name`, or `name 2`, `name 3` ... when another theme already has it (case aside). Never longer than 40. */
export function uniqueName(name: string, taken: string[]): string {
  const used = taken.map((n) => n.trim().toLowerCase());
  const base = name.trim();
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? "" : ` ${n}`;
    const candidate = [...base].slice(0, 40 - suffix.length).join("").trimEnd() + suffix;
    if (!used.includes(candidate.toLowerCase())) return candidate;
  }
}

export const writeThemeFile = ({ name, base, colors }: ThemeFile) => JSON.stringify({ name, base, colors }, null, 2);

type Refused = { error: string };

/** The colors of a file, each one through `toHex`. A color that is there and is not a color refuses the file. */
function readColors(raw: Record<string, unknown>): ThemeFile["colors"] | Refused {
  const out: Partial<Palette> = {};
  for (const k of KEYS) {
    if (raw[k] === undefined || raw[k] === null) {
      if ((REQUIRED as readonly string[]).includes(k)) return { error: t.theme.missingColor(t.theme.names[k].toLowerCase()) };
      continue;
    }
    const hex = typeof raw[k] === "string" ? toHex(raw[k]) : null;
    if (!hex) return { error: t.theme.invalidColor(t.theme.names[k].toLowerCase()) };
    out[k] = hex;
  }
  return out as ThemeFile["colors"];
}

const stem = (fileName: string) => fileName.replace(/\.[^.]*$/, "");
const nameOf = (name: unknown, fileName: string) => ([...(typeof name === "string" ? name.trim() : "")].slice(0, 40).join("") || stem(fileName).trim() || t.theme.imported);
const baseOf = (variant: unknown, background: string): Base => (variant === "dark" || variant === "light" ? variant : luminance(background) < 0.5 ? "dark" : "light");

// Base16 and Base24 as the spec maps them. Read line by line: `key: value`, quotes and comments aside, flat or under `palette:`.
const BASE_KEYS = { base00: "background", base01: "panel", base02: "raised", base04: "textMuted", base05: "text", base0d: "accent", base10: "sidebar" } as const;

function readBase(text: string, fileName: string): ThemeFile | Refused {
  const lines: Record<string, string> = {};
  for (const line of text.split(/\r?\n/)) {
    const m = /^\s*["']?([\w-]+)["']?\s*:\s*(.*)$/.exec(line);
    if (!m) continue;
    const value = /^(["'])(.*?)\1/.exec(m[2])?.[2] ?? m[2].replace(/\s+#.*$/, "").trim();
    lines[m[1].toLowerCase()] ??= value;
  }
  const raw = Object.fromEntries(Object.entries(BASE_KEYS).flatMap(([from, to]) => (lines[from] ? [[to, lines[from]]] : [])));
  const colors = readColors(raw);
  if ("error" in colors) return colors;
  return { name: nameOf(lines.name ?? lines.scheme, fileName), base: baseOf(lines.variant, colors.background), colors };
}

export function readThemeFile(text: string, fileName: string): ThemeFile | Refused {
  const body = text.replace(/^\uFEFF/, "").trim();
  if (body.startsWith("{")) {
    let json: Record<string, unknown>;
    try {
      json = JSON.parse(body);
    } catch {
      return { error: t.theme.notThemeFile };
    }
    const colors = readColors(typeof json.colors === "object" && json.colors ? (json.colors as Record<string, unknown>) : {});
    if ("error" in colors) return colors;
    return { name: nameOf(json.name, fileName), base: baseOf(json.base, colors.background), colors };
  }
  if (/^\s*["']?base00["']?\s*:/im.test(body)) return readBase(body, fileName);
  return { error: t.theme.notThemeFile };
}
