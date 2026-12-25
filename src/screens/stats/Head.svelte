<script lang="ts">
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";

  // The top of a part of the statistics: a badge with a drawing and a color of its own, so that a part is found by eye, its name, and what it says. `hue`: one of the colors of the charts.
  let { id, icon, hue, title, hint }: { id: string; icon: IconName; hue: number; title: string; hint: string } = $props();
</script>

<div class="head" style:--h="var(--s{hue})">
  <span class="badge" aria-hidden="true"><Icon name={icon} /></span>
  <h2 {id}>{title}</h2>
  <p class="dim">{hint}</p>
</div>

<style>
  .head{display:grid;grid-template-columns:auto minmax(0,1fr);column-gap:12px;align-items:center}
  .badge{grid-row:1/3;align-self:start;display:grid;place-items:center;width:2.7em;height:2.7em;border-radius:50%;color:color-mix(in srgb,var(--h) 84%,var(--ink));background:color-mix(in srgb,var(--h) 24%,transparent)}
  .badge :global(svg.ic){width:1.3em;height:1.3em;stroke-width:2}
  h2{margin:0;align-self:end}
  p{margin:1px 0 0;font-size:.9em}
</style>
