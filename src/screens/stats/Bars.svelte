<script lang="ts">
  import Mark from "./Mark.svelte";

  // A row for each value: its name, a bar, and the number written out, or `text` in its place.
  let { rows }: { rows: { key: string; label: string; value: number; text?: string; tip: string }[] } = $props();
  const max = $derived(Math.max(1, ...rows.map((r) => r.value)));
</script>

<ul>
  {#each rows as r (r.key)}
    <li>
      <span class="name">{r.label}</span>
      <Mark label={r.tip} class="bar"><i style:width="{(r.value / max) * 100}%"></i></Mark>
      <b>{r.text ?? r.value}</b>
    </li>
  {/each}
</ul>

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  li{display:grid;grid-template-columns:minmax(90px,160px) minmax(0,1fr) minmax(4ch,auto);gap:12px;align-items:center}
  .name{overflow-wrap:anywhere}
  li :global(.bar){display:block;height:14px;border-radius:4px;background:var(--raise)}
  li :global(.bar i){display:block;height:100%;min-width:2px;border-radius:4px;background:var(--ramp-3)}
  b{text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums}
</style>
