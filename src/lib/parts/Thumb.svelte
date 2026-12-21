<script lang="ts">
  import type { Snippet } from "svelte";
  import * as api from "../api";
  import type { MediaType } from "../types";

  // A small picture from a Source, which only Rust downloads. Fills its parent; `children` stands in for it until then, and if it fails.
  // `type` and `code`: of a Catalog result, which has no `url`; a ready Source is asked for its picture by the code.
  const { source, url, type, code, children }: { source: string; url: string | null; type?: MediaType; code?: string; children: Snippet } = $props();

  let box: HTMLElement;
  let file = $state<string | null>(null);

  // Downloaded only when the box reaches the screen. A new address drops the picture of the old one, even one still on its way:
  // a list keyed by place gives this box another person after a Sync.
  $effect(() => {
    file = null;
    if (!url && !(type && code)) return;
    const ask = url ? () => api.searchThumb(source, url) : () => api.catalogThumb(type!, source, code!);
    let on = true;
    const load = async () => {
      const name = await ask().catch(() => null);
      if (on && name) file = api.thumbUrl(name);
    };
    let seen: IntersectionObserver | undefined;
    if (typeof IntersectionObserver === "undefined") load();
    else {
      seen = new IntersectionObserver((entries, self) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        self.disconnect();
        load();
      });
      seen.observe(box);
    }
    return () => {
      on = false;
      seen?.disconnect();
    };
  });
</script>

<span bind:this={box}>
  {#if file}
    <img src={file} alt="" decoding="async" onerror={() => (file = null)} />
  {:else}
    {@render children()}
  {/if}
</span>

<style>
  span,img{display:block;width:100%;height:100%}
  img{object-fit:cover}
</style>
