<script module lang="ts">
  /** A line of asks, with at most `most` on their way. Answers how to leave it before one's turn. */
  function line(most: number) {
    const waiting = new Set<() => Promise<unknown>>();
    let running = 0;
    function next() {
      for (const ask of waiting) {
        if (running === most) return;
        waiting.delete(ask);
        running++;
        void ask().finally(() => (running--, next()));
      }
    }
    return (ask: () => Promise<unknown>) => {
      waiting.add(ask);
      next();
      return () => void waiting.delete(ask);
    };
  }
  // Rust makes the calls to a site wait their turn, some of them one a second. Without a line here, the page of a work would wait there behind every cover that was scrolled past.
  const pictures = line(8);
  const byCode = line(3); // these ask the site that also gives the pages
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import * as api from "../api";
  import type { MediaType } from "../types";
  import Picture from "./Picture.svelte";

  // A small picture from a Source, which only Rust downloads. Fills its parent; `children` stands in for it until then, and if it fails.
  // `cover`: it is the cover of a work, never cut much, and not a photo, whose sides may go.
  // `type` and `code`: of a Catalog result, which has no `url`; a ready Source is asked for its picture by the code.
  // `onpicture`: told of the picture that is shown, for who draws it a second time.
  const { source, url, type, code, cover = false, onpicture, children }: { source: string; url: string | null; type?: MediaType; code?: string; cover?: boolean; onpicture?: (src: string | null) => void; children: Snippet } = $props();

  let box: HTMLElement;
  let file = $state<string | null>(null);
  $effect(() => onpicture?.(file));

  // Downloaded only when the box reaches the screen, and no more if it leaves before its turn. A new address drops the picture of the old one, even one still on its way:
  // a list keyed by place gives this box another person after a Sync.
  $effect(() => {
    file = null;
    if (!url && !(type && code)) return;
    const ask = url ? () => api.searchThumb(source, url) : () => api.catalogThumb(type!, source, code!);
    let on = true;
    let seen: IntersectionObserver | undefined;
    let leave: (() => void) | undefined;
    const load = async () => {
      seen?.disconnect();
      const name = await ask().catch(() => null);
      if (on && name) file = api.thumbUrl(name);
    };
    if (typeof IntersectionObserver === "undefined") load();
    else {
      seen = new IntersectionObserver((entries) => {
        leave?.();
        if (entries.at(-1)!.isIntersecting) leave = (url ? pictures : byCode)(load);
      });
      seen.observe(box);
    }
    return () => {
      on = false;
      leave?.();
      seen?.disconnect();
    };
  });
</script>

<span bind:this={box}>
  {#if file && cover}
    <Picture src={file} onerror={() => (file = null)} />
  {:else if file}
    <img src={file} alt="" decoding="async" onerror={() => (file = null)} />
  {:else}
    {@render children()}
  {/if}
</span>

<style>
  span,img{display:block;width:100%;height:100%}
  img{object-fit:cover}
</style>
