<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { arrive, glide, leave } from "../motion";
  import { byStep, rove } from "../roving";

  // Covers in lines that fill the page: one Tab stop, and the arrow keys between them. `item` is as in PosterRow.
  // `under`: how high is what stays at the top of the page over them. `grid`: its box, for who moves the focus into it.
  let { label, items, key, item, under = 0, grid = $bindable() }: { label: string; items: T[]; key: (item: T) => string; item: Snippet<[item: T, i: number, tab: 0 | -1]>; under?: number; grid?: HTMLElement } = $props();

  let cur = $state(""); // the key of the cover with the tab stop
  const at = $derived(Math.max(0, items.findIndex((x) => key(x) === cur)));
  const columns = () => getComputedStyle(grid!).gridTemplateColumns.split(" ").length;
</script>

<ul class="grid" style:--under="{under}px" aria-label={label} bind:this={grid} use:rove={{ move: (k, i, n) => byStep(1, columns())(k, i, n), set: (i) => (cur = key(items[i])) }}>
  {#each items as x, i (key(x))}<li in:arrive out:leave animate:glide>{@render item(x, i, i === at ? 0 : -1)}</li>{/each}
</ul>

<style>
  /* Columns as wide as a cover: an item is the box of the buttons over its cover (PosterActions). */
  .grid{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,var(--cover));justify-content:space-between;align-items:start;gap:calc(22px*var(--space)) calc(16px*var(--space))}
  li{position:relative;min-width:0}
  .grid :global(button){scroll-margin-top:calc(var(--under) + 14px)} /* what gets the focus stays out from under what is at the top */
</style>
