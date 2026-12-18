<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { byStep, rove } from "../roving";
  import Icon from "./Icon.svelte";

  // A row of covers that scrolls sideways: one Tab stop, and the arrow keys between the covers.
  // `item` draws a cover whose control carries `data-i={i}` and `tabindex={tab}`.
  let { label, items, key, item }: { label: string; items: T[]; key: (item: T, i: number) => string | number; item: Snippet<[item: T, i: number, tab: 0 | -1]> } = $props();

  let cur = $state<string | number>(); // the key of the cover with the tab stop, so that one that comes in before it does not take it
  const at = $derived(Math.max(0, items.findIndex((x, i) => key(x, i) === cur)));
  let list = $state<HTMLUListElement>();
  // Whether the row can scroll back toward its start, and on toward its end.
  let back = $state(false);
  let more = $state(false);

  function check() {
    if (!list) return;
    back = list.scrollLeft > 0;
    more = list.scrollLeft + list.clientWidth < list.scrollWidth - 1;
  }
  // On mount and when the covers change; scrolling and a new window size check again.
  $effect(() => {
    void items.length;
    check();
  });

  function scroll(dir: 1 | -1) {
    if (!list) return;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    list.scrollBy({ left: dir * list.clientWidth * 0.9, behavior: still ? "auto" : "smooth" });
  }
  // The arrows are for the mouse, as the arrow keys do the same: a press leaves the focus where it was.
  const keep = (e: MouseEvent) => e.preventDefault();
</script>

<svelte:window onresize={check} />

<div class="box">
  <ul aria-label={label} bind:this={list} onscroll={check} use:rove={{ move: byStep(1, 0), set: (i) => (cur = key(items[i], i)) }}>
    {#each items as x, i (key(x, i))}<li>{@render item(x, i, i === at ? 0 : -1)}</li>{/each}
  </ul>
  {#if back}<button class="go prev" tabindex="-1" aria-hidden="true" onmousedown={keep} onclick={() => scroll(-1)}><Icon name="earlier" /></button>{/if}
  {#if more}<button class="go next" tabindex="-1" aria-hidden="true" onmousedown={keep} onclick={() => scroll(1)}><Icon name="right" /></button>{/if}
</div>

<style>
  .box{position:relative}
  ul{list-style:none;display:grid;grid-auto-flow:column;grid-auto-columns:var(--cover);gap:calc(16px*var(--space));align-items:start;overflow-x:auto;padding:6px 6px 12px;margin:-6px -6px 0}
  li{position:relative;min-width:0} /* the box of what goes over a cover (PosterActions) */
  /* Halfway down the covers, over the first and the last one in view. */
  .go{position:absolute;top:calc(var(--cover)*.75);translate:0 -50%;display:grid;place-items:center;width:2.6em;height:2.6em;padding:0;border:1px solid var(--line);border-radius:50%;background:var(--panel);box-shadow:var(--shade);transition:background .12s}
  .go:hover{background:var(--raise)}
  .prev{left:6px}
  .next{right:6px}
  /* With the keyboard in the row, the arrow keys do their work, and an arrow would cover the ring of the cover at the edge. */
  .box:has(:focus-visible) .go{display:none}
</style>
