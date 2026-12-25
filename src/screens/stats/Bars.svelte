<script lang="ts">
  import Mark from "./Mark.svelte";

  // A row for each value: its name, a bar, and the number written out, or `text` in its place. `guess`: more of the same that is an estimate, striped after what is known. `color`: of its own, in place of the one of the charts.
  let { rows }: { rows: { key: string; label: string; value: number; guess?: number; text?: string; tip: string; color?: string }[] } = $props();
  const max = $derived(Math.max(1, ...rows.map((r) => r.value + (r.guess ?? 0))));
</script>

<ul>
  {#each rows as r (r.key)}
    <li style:--c={r.color}>
      <span class="name">{r.label}</span>
      <Mark label={r.tip} class="bar">{#if r.value}<i style:width="{(r.value / max) * 100}%"></i>{/if}{#if r.guess}<i class="guess" style:width="{(r.guess / max) * 100}%"></i>{/if}</Mark>
      <b>{r.text ?? r.value}</b>
    </li>
  {/each}
</ul>

<style>
  /* The rows share their columns: with a longer number in one, its bar would be drawn to another scale. */
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:fit-content(160px) minmax(0,1fr) minmax(4ch,auto);gap:8px 12px}
  li{grid-column:1/-1;display:grid;grid-template-columns:subgrid;align-items:center}
  .name{overflow-wrap:anywhere}
  li :global(.bar){display:flex;gap:2px;height:14px;border-radius:4px;background:var(--raise)}
  li :global(.bar i){height:100%;min-width:2px;border-radius:4px;transform-origin:0 50%;animation:grow-wide .7s var(--ease-out) backwards}
  li :global(.bar i:not(.guess)){background:var(--c,var(--ramp-3))}
  b{text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums}
</style>
