<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { drag } from "../drag";
  import { arrive, glide, leave, still } from "../motion";
  import { byStep, rove } from "../roving";
  import { sized } from "../sized";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // A row of covers that scrolls sideways, by its arrows or dragged with the mouse: one Tab stop, and the arrow keys between the covers.
  // `item` draws a cover whose control carries `data-i={i}` and `tabindex={tab}`.
  // `all`: how many there are in all, and what opens them. Its cover stands at the end of a row that does not fit the screen or does not hold them all.
  // `low`: a row of low cards (NowCard), wider than a cover.
  let { label, items, key, item, all, low = false }: { label: string; items: T[]; key: (item: T, i: number) => string | number; item: Snippet<[item: T, i: number, tab: 0 | -1]>; all?: { count: number | null; onopen: () => unknown }; low?: boolean } = $props();

  let list = $state<HTMLUListElement>();
  // Whether the row can scroll back toward its start, and on toward its end.
  let back = $state(false);
  let more = $state(false);
  const ends = $derived(!!all && (back || more || (all.count ?? 0) > items.length)); // whether the cover that opens them all is drawn
  let cur = $state<string | number>(); // the key of the cover with the tab stop, so that one that comes in before it does not take it
  const END = "end of the row"; // the key of the last cover, which is no item
  const at = $derived(cur === END && ends ? items.length : Math.max(0, items.findIndex((x, i) => key(x, i) === cur)));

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
    list.scrollBy({ left: dir * list.clientWidth * 0.9, behavior: still() ? "auto" : "smooth" });
  }
  // The arrows are for the mouse, as the arrow keys do the same: a press leaves the focus where it was.
  const keep = (e: MouseEvent) => e.preventDefault();
</script>

<svelte:window onresize={check} />

<div class="box">
  <ul class:low aria-label={label} bind:this={list} onscroll={check} {@attach sized(check)} use:drag use:rove={{ move: byStep(1, 0), set: (i) => (cur = i < items.length ? key(items[i], i) : END) }}>
    {#each items as x, i (key(x, i))}<li in:arrive out:leave animate:glide>{@render item(x, i, i === at ? 0 : -1)}</li>{/each}
    {#if all && ends}
      <li>
        <button class="poster all" data-i={items.length} tabindex={at === items.length ? 0 : -1} onclick={all.onopen}>
          <span class="art"><span class="ring"><Icon name="right" /></span>{t.home.seeAll}{#if all.count !== null}{" "}<small>{t.home.works(all.count)}</small>{/if}</span>
        </button>
      </li>
    {/if}
  </ul>
  {#if back}<button class="go prev" out:leave tabindex="-1" aria-hidden="true" onmousedown={keep} onclick={() => scroll(-1)}><Icon name="earlier" /></button>{/if}
  {#if more}<button class="go next" out:leave tabindex="-1" aria-hidden="true" onmousedown={keep} onclick={() => scroll(1)}><Icon name="right" /></button>{/if}
</div>

<style>
  .box{position:relative}
  /* No scroll bar: the fade and the arrow at an edge say that there is more past it. */
  ul{list-style:none;display:grid;grid-auto-flow:column;grid-auto-columns:var(--cover);gap:calc(16px*var(--space));align-items:start;overflow-x:auto;scrollbar-width:none;padding:6px;margin:-6px -6px 0;user-select:none}
  .low{display:flex;align-items:stretch;gap:12px}
  .low li{flex:0 0 min(88%,25em)} /* the next card shows at the edge of a narrow window */
  .low li:has(>.all){flex-basis:11em}
  li{position:relative;min-width:0} /* the box of what goes over a cover (PosterActions) */
  /* As high as the covers, over the one that the edge cuts, which fades into the page. */
  .go{position:absolute;top:-6px;height:calc(var(--cover)*1.5 + 12px);width:64px;display:grid;align-items:center;padding:0 2px;border:0;color:var(--ink);transition:opacity .2s var(--ease-out)}
  /* At the end of the title line above, not over the cards: there they would cover a +1. */
  .low~.go{top:calc(-2.3em - 2px);width:2.3em;height:2.3em;padding:0;justify-items:center;border-radius:calc(var(--r)*.6);background:none}
  .low~.go:hover{background:color-mix(in srgb,var(--ink) 10%,transparent)}
  .low~.go :global(svg.ic){width:1.4em;height:1.4em}
  .low~.next{right:0}
  .low~.prev{left:auto;right:2.5em}
  @starting-style{.go{opacity:0}}
  .go:active :global(svg.ic){scale:.8}
  .go :global(svg.ic){width:2em;height:2em;opacity:.75;transition:translate .3s var(--spring),scale .16s,opacity .16s}
  .go:hover :global(svg.ic){opacity:1}
  .prev{left:-6px;justify-items:start;background:linear-gradient(to left,transparent,var(--bg) 78%)}
  .next{right:-6px;justify-items:end;background:linear-gradient(to right,transparent,var(--bg) 78%)}
  @media (hover:hover) and (pointer:fine){
    :global([data-motion=on]) .prev:hover :global(svg.ic){translate:-3px}
    :global([data-motion=on]) .next:hover :global(svg.ic){translate:3px}
  }
  .all .art{display:grid;place-content:center;justify-items:center;gap:4px;background:color-mix(in srgb,var(--ink) 6%,transparent);box-shadow:none;font-weight:600;transition:transform .16s var(--ease-out),background .16s}
  .low .all,.low .all .art{height:100%;aspect-ratio:auto}
  .low .ring{width:2.2em;height:2.2em;margin-bottom:2px}
  .all:hover .art{background:color-mix(in srgb,var(--ink) 11%,transparent)}
  .all small{font-size:.86em;font-weight:400;color:var(--dim)}
  .ring{display:grid;place-items:center;width:2.8em;height:2.8em;margin-bottom:6px;border:1px solid color-mix(in srgb,var(--ink) 26%,transparent);border-radius:50%}
  /* With the keyboard in the row, the arrow keys do their work, and an arrow would cover the ring of the cover at the edge. */
  .box:has(:global(:focus-visible)) .go{display:none}
</style>
