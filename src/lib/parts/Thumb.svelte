<script lang="ts">
  import type { Snippet } from "svelte";
  import * as api from "../api";

  // A small picture from a Source, which only Rust downloads. Fills its parent; `children` stands in for it until then, and if it fails.
  const { source, url, children }: { source: string; url: string | null; children: Snippet } = $props();

  let box: HTMLElement;
  let file = $state<string | null>(null);

  // Downloaded only when the box reaches the screen.
  $effect(() => {
    if (!url) return;
    const load = () => api.searchThumb(source, url).then((name) => (file = api.thumbUrl(name)), () => {});
    if (typeof IntersectionObserver === "undefined") return void load();
    const seen = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      seen.disconnect();
      load();
    });
    seen.observe(box);
    return () => seen.disconnect();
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
