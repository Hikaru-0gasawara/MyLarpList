<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { toHex } from "../color";
  import { app, changeSettings, fail, notify, say, switchTheme, undoTheme } from "../state.svelte";
  import { t } from "../strings";
  import { checks, derive, fromStored, lookup, PRESETS, readThemeFile, resolve, toStored, uniqueName, writeThemeFile, type Palette } from "../themes";
  import Confirm from "./Confirm.svelte";

  // Rows of the grid of the Appearance tab: the themes, the person's own themes with their actions, and the colors.
  const uid = $props.id();
  const MAIN: (keyof Palette)[] = ["background", "panel", "text", "accent"];
  const MORE: (keyof Palette)[] = ["sidebar", "raised", "border", "textMuted", "textOnAccent"];
  const s = $derived(app.settings);
  const current = $derived(app.preview ?? lookup(s, app.prefersLight));
  const palette = $derived(derive(current));
  const weak = $derived(checks(palette));
  const own = $derived(s.theme.startsWith("my:"));
  const system = $derived(resolve({ ...s, theme: "system" }, app.prefersLight).palette);
  let box = $state<HTMLElement>();
  let bar = $state<HTMLElement>();
  let sure = $state<Confirm>();

  // A control that went away with its state would leave the keyboard at the top of the window.
  const refocus = (find: () => HTMLElement | null | undefined) => tick().then(() => find()?.focus());
  const onTheme = () => box?.querySelector<HTMLElement>("[aria-pressed=true]");
  const mineName = (theme: string) => theme.slice(3);
  /** The names a new theme must differ from: the person's own, and the ready-made ones the buttons already show. */
  const taken = (x: { my_themes: { name: string }[] }) => [...x.my_themes.map((m) => m.name), ...Object.values(PRESETS).map((p) => p.name)];
  const isMine = (name: string) => (m: { name: string }) => m.name.trim() === name;

  $effect(() => () => (app.preview = null)); // leaving the tab drops what was only shown

  const choose = (theme: string) => switchTheme((x) => ({ ...x, theme })).catch(fail);

  /** A color of one of the person's themes changes that theme. A color of any other theme makes a copy of it, which is chosen. */
  function edit(key: keyof Palette, hex: string) {
    return switchTheme((x) => {
      const now = lookup(x, app.prefersLight);
      const colors = { ...now.colors, [key]: hex };
      const name = mineName(x.theme);
      if (x.theme.startsWith("my:") && x.my_themes.some(isMine(name))) {
        return { ...x, my_themes: x.my_themes.map((m) => (isMine(name)(m) ? toStored({ ...now, name: m.name, colors }) : m)) };
      }
      const copy = uniqueName(now.name, taken(x));
      return { ...x, my_themes: [...x.my_themes, toStored({ ...now, name: copy, colors })], theme: `my:${copy}` };
    }).catch(fail);
  }

  function typed(key: keyof Palette, input: HTMLInputElement) {
    const hex = toHex(input.value);
    input.value = hex ?? palette[key]; // what was typed is not kept when it is not a color
    if (!hex) fail(t.theme.badColor);
    // Whatever the answer, the field shows what is stored.
    else if (hex !== palette[key]) edit(key, hex).finally(() => (input.value = palette[key]));
  }

  async function pickFile() {
    try {
      const picked = await api.readThemeFile();
      if (!picked) return;
      const file = readThemeFile(picked[1], picked[0]);
      if ("error" in file) return fail(file.error);
      app.preview = file;
      say(t.theme.previewing(file.name));
      refocus(() => bar?.querySelector<HTMLElement>("button"));
    } catch (e) {
      fail(e);
    }
  }

  function apply() {
    const file = app.preview;
    if (!file) return;
    let name = "";
    switchTheme((x) => {
      name = uniqueName(file.name, taken(x));
      return { ...x, my_themes: [...x.my_themes, toStored({ ...file, name })], theme: `my:${name}` };
    })
      .then(() => {
        app.preview = null;
        notify(t.theme.applied(name));
        return refocus(onTheme);
      })
      .catch(fail);
  }

  async function exportFile() {
    try {
      const where = await api.saveThemeFile(current.name, writeThemeFile(current));
      if (where) notify(t.theme.saved(where));
    } catch (e) {
      fail(e);
    }
  }

  /** The theme in use goes with its base's own preset, in the same save. */
  function remove() {
    const name = mineName(s.theme);
    changeSettings((x) => {
      const base = x.my_themes.find(isMine(name))?.base;
      return { ...x, my_themes: x.my_themes.filter((m) => !isMine(name)(m)), theme: x.theme === `my:${name}` ? (base === "light" ? "light" : "dark") : x.theme };
    })
      .then(() => {
        app.previousTheme = null;
        return refocus(onTheme);
      })
      .catch(fail)
      .finally(() => sure?.close());
  }

  const undo = () =>
    undoTheme()
      .then(() => refocus(onTheme))
      .catch(fail);
</script>

{#snippet swatch(p: Palette)}
  <span class="sw" aria-hidden="true"><span style:background={p.background}></span><span style:background={p.panel}></span><span style:background={p.text}></span><span style:background={p.accent}></span></span>
{/snippet}

{#snippet colorField(key: keyof Palette)}
  <span class="cf">
    <span>{t.theme.names[key]}</span>
    <input type="color" aria-label={t.theme.picker(t.theme.names[key])} value={palette[key]} onchange={(e) => typed(key, e.currentTarget)} />
    <input class="field hex" spellcheck="false" aria-label={t.theme.hex(t.theme.names[key])} value={palette[key]} onchange={(e) => typed(key, e.currentTarget)} />
  </span>
{/snippet}

<div class="rows" bind:this={box}>
<span id="{uid}-theme">{t.settings.theme}</span>
<div class="seg" role="group" aria-labelledby="{uid}-theme">
  <button aria-pressed={s.theme === "system"} onclick={() => choose("system")}>{@render swatch(system)}{t.settings.themes.system}</button>
  {#each Object.entries(PRESETS) as [key, preset] (key)}
    <button aria-pressed={s.theme === key} onclick={() => choose(key)}>{@render swatch(derive(preset))}{preset.name}</button>
  {/each}
</div>

<span id="{uid}-mine" class="top">{t.theme.mine}</span>
<div class="mine">
  {#if s.my_themes.length}
    <div class="seg" role="group" aria-labelledby="{uid}-mine">
      {#each s.my_themes as m (m.name)}
        <button aria-pressed={s.theme === `my:${m.name.trim()}`} onclick={() => choose(`my:${m.name.trim()}`)}>{@render swatch(derive(fromStored(m)))}{m.name}</button>
      {/each}
    </div>
  {:else}
    <p class="dim">{t.theme.none}</p>
  {/if}
  {#if app.preview}
    <div class="bar" bind:this={bar}>
      <p>{t.theme.previewing(app.preview.name)}</p>
      <button class="btn main" onclick={apply}>{t.theme.apply}</button>
      <button class="btn" onclick={() => { app.preview = null; refocus(onTheme); }}>{t.theme.undo}</button>
    </div>
  {:else}
    <div class="acts">
      <button class="btn" onclick={pickFile}>{t.theme.import}</button>
      <button class="btn" onclick={exportFile}>{t.theme.export}</button>
      {#if own}<button class="btn" onclick={() => sure?.show()}>{t.theme.delete}</button>{/if}
      {#if app.previousTheme !== null}<button class="btn" onclick={undo}>{t.theme.undo}</button>{/if}
    </div>
  {/if}
</div>
</div>

<span id="{uid}-colors" class="top">{t.theme.colors}</span>
<div class="colors">
  {#if !app.preview}
    <div class="grid" role="group" aria-labelledby="{uid}-colors">
      {#each MAIN as key (key)}{@render colorField(key)}{/each}
    </div>
    <details>
      <summary>{t.theme.advanced}</summary>
      <div class="grid">
        {#each MORE as key (key)}{@render colorField(key)}{/each}
      </div>
    </details>
  {/if}
  {#if weak.length}
    <div class="weak">
      <p class="dim">{t.theme.weakLead}</p>
      <ul>
        {#each weak as w (w.pair)}<li>{t.theme.weak(w.pair, w.ratio, w.needed)}</li>{/each}
      </ul>
    </div>
  {/if}
</div>

<Confirm bind:this={sure} title={t.theme.deleteTitle(mineName(s.theme))} text={t.theme.deleteText} yes={t.theme.deleteYes} onyes={remove} />

<style>
  .rows{display:contents}
  .sw{display:inline-flex;width:34px;height:14px;border-radius:4px;overflow:hidden;margin-right:8px;vertical-align:-2px;box-shadow:0 0 0 1px color-mix(in srgb,var(--ink) 30%,transparent)}
  .sw>span{flex:1}
  .mine,.colors{display:grid;gap:12px;justify-items:start;min-width:0}
  .acts,.bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px}
  .bar p{flex-basis:100%}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:10px 18px;margin-top:6px}
  .cf{display:flex;align-items:center;gap:8px}
  .cf>span{flex:1;min-width:0;color:var(--dim)}
  input[type=color]{width:38px;height:30px;padding:2px;border:1px solid var(--line);border-radius:calc(var(--r)*.5);background:var(--panel)}
  .hex{width:96px;font-family:var(--num)}
  summary{cursor:pointer;color:var(--dim)}
  ul{margin:4px 0 0;padding-left:20px}
</style>
