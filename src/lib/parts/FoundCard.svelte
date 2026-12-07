<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { sourceName } from "../sources";
  import { app, fail, notify, openAdded, refreshWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Found } from "../types";
  import Cover from "./Cover.svelte";

  let { found }: { found: Found } = $props();

  let card: HTMLElement;
  let url = $state<string | null>(null);
  let busy = $state(false);
  let button: HTMLButtonElement;

  // The thumbnail is downloaded only for a card that reaches the screen; until then, and if it fails, the cover is drawn.
  $effect(() => {
    if (!found.thumb) return;
    const load = () => api.searchThumb(found.source, found.thumb!).then((name) => (url = api.thumbUrl(name)), () => {});
    if (typeof IntersectionObserver === "undefined") return void load();
    const seen = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      seen.disconnect();
      load();
    });
    seen.observe(card);
    return () => seen.disconnect();
  });

  async function add() {
    busy = true;
    try {
      const { id, existing, missed } = await api.addFromSource(found.media_type, found.source, found.code); // not queued: it only creates a work, and Rust serialises it
      await refreshWorks();
      const here = app.route.screen === "search";
      if (here) openAdded(id);
      if (missed.length) notify(t.found.missed(missed.map(sourceName).join(", ")));
      else if (existing) notify(t.found.already(found.title));
      else if (!here) notify(t.add.added(found.title)); // the person did not wait, and is somewhere else now
    } catch (error) {
      fail(error);
      busy = false;
      await tick();
      button?.focus(); // the button was disabled, and the focus went away with it
      return;
    }
    busy = false;
  }
</script>

<li bind:this={card}>
  <span class="art">
    {#if url}
      <img src={url} alt="" decoding="async" onerror={() => (url = null)} />
    {:else}
      <Cover work={{ title: found.title, cover: null, media_type: found.media_type }} />
    {/if}
  </span>
  <span class="text">
    <b>{found.title}</b>
    {#if found.year !== null || found.creator}<span class="dim">{[found.year, found.creator].filter((x) => x !== null && x !== "").join(" · ")}</span>{/if}
  </span>
  <button bind:this={button} class="btn" disabled={busy} aria-label={t.found.addLabel(found.title, found.year)} onclick={add}>{t.found.add}</button>
</li>

<style>
  li{display:flex;align-items:center;gap:12px;padding:8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);min-width:0}
  .art{flex:none;width:44px;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  img{width:100%;height:100%;display:block;object-fit:cover}
  .text{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}
  b{overflow-wrap:anywhere;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-clamp:2;overflow:hidden}
  .text span{font-size:.88em;overflow-wrap:anywhere}
</style>
