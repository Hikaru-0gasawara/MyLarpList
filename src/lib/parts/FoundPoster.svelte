<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { workMeta } from "../library";
  import { sourceName } from "../sources";
  import { app, fail, notify, openAdded, refreshWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Found } from "../types";
  import Cover from "./Cover.svelte";
  import Thumb from "./Thumb.svelte";

  // A search result of a Source, in a row of covers (see PosterRow): `tab` is its tabindex and `i` its place. A click adds it as Planned and opens it.
  let { found, i, tab }: { found: Found; i: number; tab: 0 | -1 } = $props();

  let busy = $state(false);
  let button: HTMLButtonElement;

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

<button bind:this={button} class="poster" data-i={i} tabindex={tab} disabled={busy} aria-label={t.found.openLabel(found.title, workMeta(found))} onclick={add}>
  <!-- Until the thumbnail is here, and if it fails, the cover is drawn. -->
  <span class="art">
    <Thumb source={found.source} url={found.thumb}><Cover work={{ title: found.title, cover: null, media_type: found.media_type }} /></Thumb>
  </span>
  <b>{found.title}</b>
  <span class="meta">{workMeta(found)}</span>
</button>

<style>
  .poster{border:0;background:transparent;padding:0;text-align:left;display:block;min-width:0;width:100%;border-radius:var(--r)}
  .poster:focus-visible{outline-offset:4px}
  .poster:disabled{opacity:.6}
  .art{position:relative;display:block;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);transition:transform .16s ease-out}
  .poster:not(:disabled):hover .art{transform:translateY(-3px)}
  .art::after{content:"";position:absolute;inset:0;border-radius:inherit;box-shadow:inset 0 0 0 1px #ffffff1f;pointer-events:none}
  b{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-clamp:2;overflow:hidden;overflow-wrap:anywhere;margin-top:9px;line-height:1.25}
  .meta{display:block;font-size:.86em;color:var(--dim);overflow-wrap:anywhere}
</style>
