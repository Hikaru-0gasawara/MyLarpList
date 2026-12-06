<script lang="ts">
  import { FONTS } from "../../lib/fonts";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Density, Font, Settings } from "../../lib/types";
  import { set } from "./set";

  const uid = $props.id();
  const THEMES = Object.entries(t.settings.themes) as [string, string][];
  const FONT_KEYS = Object.keys(FONTS) as Font[];
  const DENSITIES = Object.entries(t.settings.densities) as [Density, string][];
  const s = $derived(app.settings);

  type Size = "text_size" | "corners" | "cover_size";
  /** The slider goes back to what Rust stored when the change was refused. */
  const setNumber = (key: Size, input: HTMLInputElement) => set({ [key]: Number(input.value) }).then(() => (input.value = String(app.settings[key])));
</script>

{#snippet slider(key: Size, label: string, min: number, max: number, step = 1)}
  <span id="{uid}-{key}">{label}</span>
  <div class="slide">
    <input type="range" {min} {max} {step} value={s[key]} aria-labelledby="{uid}-{key}" onchange={(e) => setNumber(key, e.currentTarget)} />
    <output>{t.settings.pixels(s[key])}</output>
  </div>
{/snippet}

<section class="panel">
  <div class="set">
    <span id="{uid}-theme">{t.settings.theme}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-theme">
      {#each THEMES as [theme, name] (theme)}
        <button aria-pressed={s.theme === theme} onclick={() => set({ theme })}>{name}</button>
      {/each}
    </div>

    <span id="{uid}-font">{t.settings.font}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-font">
      {#each FONT_KEYS as font (font)}
        <button style:font-family={FONTS[font].font} aria-pressed={s.font === font} onclick={() => set({ font })}>{t.settings.fonts[font]}</button>
      {/each}
    </div>

    {@render slider("text_size", t.settings.textSize, 12, 18)}

    <span id="{uid}-density">{t.settings.density}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-density">
      {#each DENSITIES as [density, name] (density)}
        <button aria-pressed={s.density === density} onclick={() => set({ density })}>{name}</button>
      {/each}
    </div>

    {@render slider("corners", t.settings.corners, 0, 18)}
    {@render slider("cover_size", t.settings.coverSize, 90, 200, 2)}

    <span id="{uid}-topics">{t.settings.cardTopics}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-topics">
      {#each [0, 1, 2, 3] as n (n)}
        <button aria-pressed={s.card_topics === n} onclick={() => set({ card_topics: n })}>{n}</button>
      {/each}
    </div>
  </div>
</section>

<style>
  .slide{display:flex;align-items:center;gap:12px}
  input{accent-color:var(--accent);width:220px;max-width:100%}
  output{min-width:52px;color:var(--dim);font-variant-numeric:tabular-nums}
</style>
