<script lang="ts">
  import { byStep, rove } from "../../lib/roving";
  import type { Column } from "../../lib/stats";
  import Mark from "./Mark.svelte";

  // A column for each value, in one part or stacked in several. Only the highest one has its number written: the others say theirs on hover and focus.
  let { label, cols }: { label: string; cols: Column[] } = $props();
  const sum = (c: Column) => c.parts.reduce((a, p) => a + p.n, 0);
  const max = $derived(Math.max(1, ...cols.map(sum)));
  const top = $derived(cols.findIndex((c) => sum(c) === max));
  let cur = $state(0);
</script>

<div class="scroll">
  <div class="cols" role="group" aria-label={label} style:--n={cols.length} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
    {#each cols as c, i (c.key)}
      <Mark label={c.tip} tab={i === Math.min(cur, cols.length - 1) ? 0 : -1} {i} class="col">
        <span class="room">
          {#if i === top}<b>{max.toLocaleString("en-US")}</b>{/if}
          <span class="stack" style:height="{(sum(c) / max) * 100}%">
            {#each c.parts.filter((p) => p.n) as p (p.key)}<i style:flex-grow={p.n} style:background={p.color}></i>{/each}
          </span>
        </span>
        <span class="name dim">{c.label}</span>
      </Mark>
    {/each}
  </div>
</div>

<style>
  .scroll{overflow-x:auto;padding:3px 3px 6px}
  .cols{display:grid;grid-template-columns:repeat(var(--n),minmax(1.5em,1fr));gap:min(8px,1.2%)}
  .cols :global(.col){display:grid;grid-template-rows:13em auto;gap:6px;border-radius:6px;padding-top:1.5em}
  .cols :global(.col:hover){background:color-mix(in srgb,var(--ink) 5%,transparent)}
  .room{display:flex;flex-direction:column;justify-content:flex-end;align-items:center;min-height:0;border-bottom:1px solid var(--line)}
  .room b{font-size:max(12px,.82em);line-height:1.5;margin-top:-1.5em;font-variant-numeric:tabular-nums}
  .stack{display:flex;flex-direction:column-reverse;gap:2px;width:min(100%,2.6em);min-height:0;border-radius:4px 4px 0 0;overflow:hidden;transform-origin:50% 100%;animation:grow-tall .7s var(--ease-out) backwards;transition:height .5s var(--ease-out)}
  .stack i{display:block;flex:1 1 0;min-height:2px;background:var(--ramp-3)}
  .name{font-size:max(12px,.78em);text-align:center;white-space:nowrap;overflow:hidden}
</style>
