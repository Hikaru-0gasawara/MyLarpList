<script lang="ts">
  import type { Snippet } from "svelte";
  import * as api from "../api";

  // A small picture from a Source, which only Rust downloads. Fills its parent; `children` stands in for it until then, and if it fails.
  const { source, url, children }: { source: string; url: string | null; children: Snippet } = $props();

  let box: HTMLElement;
  let file = $state<string | null>(null);

  // Downloaded only when the box reaches the screen. A new address drops the picture of the old one, even one still on its way:
  // a list keyed by place gives this box another person after a Sync.
  $effect(() => {
    file = null;
    if (!url) return;
    let on = true;
    const load = () =>
      api.searchThumb(source, url).then(
        (name) => {
          if (on) file = api.thumbUrl(name);
        },
        () => {},
      );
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
