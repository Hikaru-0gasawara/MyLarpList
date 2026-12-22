<script lang="ts">
  import { onMount, tick } from "svelte";
  import { unhide } from "../../lib/adding";
  import * as api from "../../lib/api";
  import { workMeta } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { app, fail, keyOf } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Found } from "../../lib/types";
  import { set } from "./set";

  const uid = $props.id();
  let hidden = $state.raw<Found[]>([]);
  let shelf = $state<HTMLElement>();
  let title: HTMLElement;

  onMount(async () => {
    try {
      hidden = await api.listHidden();
    } catch (error) {
      fail(error);
    }
  });

  async function showAgain(f: Found) {
    const at = hidden.indexOf(f);
    if (!(await unhide(f))) return;
    hidden = hidden.filter((x) => x !== f);
    await tick();
    const left = shelf?.querySelectorAll("button") ?? [];
    ((left[at] ?? left[left.length - 1]) ?? title)?.focus(); // the button went with its work
  }
</script>

<section class="panel">
  <label class="switch">
    <input type="checkbox" role="switch" checked={app.settings.suggestions} aria-describedby="{uid}-s" onchange={(e) => void set({ suggestions: e.currentTarget.checked })} />
    {t.settings.suggestions}
  </label>
  <p class="dim" id="{uid}-s">{t.settings.suggestionsHint}</p>
  <label class="switch">
    <input type="checkbox" role="switch" checked={app.settings.warned} disabled={!app.settings.suggestions} aria-describedby="{uid}-w" onchange={(e) => void set({ warned: e.currentTarget.checked })} />
    {t.settings.warned}
  </label>
  <p class="dim" id="{uid}-w">{t.settings.warnedHint}</p>
  <h3 tabindex="-1" bind:this={title}>{t.settings.hidden}</h3>
  {#if hidden.length}
    <ul aria-label={t.settings.hidden} bind:this={shelf}>
      {#each hidden as f (keyOf(f))}
        <li>
          <span class="cv"><Thumb source={f.source} url={f.thumb} cover><Cover work={f} thumb /></Thumb></span>
          <span class="tx"><b>{f.title}</b><span class="dim">{workMeta(f)}</span></span>
          <button class="btn" aria-label={t.settings.showAgainOf(f.title)} onclick={() => showAgain(f)}>{t.settings.showAgain}</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="dim">{t.settings.noneHidden}</p>
  {/if}
</section>

<style>
  p{max-width:62ch;margin:4px 0 14px;font-size:.86em}
  h3{margin:20px 0 8px;font-size:1em}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px;max-width:560px}
  li{display:flex;align-items:center;gap:12px}
  .cv{flex:none;width:36px;height:54px;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise)}
  .tx{flex:1;min-width:0;display:grid;overflow-wrap:anywhere}
</style>
