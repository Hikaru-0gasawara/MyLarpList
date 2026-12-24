<script lang="ts">
  import { app, openTier } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { tierCounts } from "../../lib/stats";
  import { tipOf } from "./tip.svelte";
  import type { Stats } from "../../lib/types";
  import { colorOf } from "../../lib/library";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.tiers;
  const rows = $derived(tierCounts(stats.scores, app.settings));
  const max = $derived(Math.max(1, ...rows.map((r) => r.n)));
  const biggest = $derived(rows.reduce((a, b) => (b.n > a.n ? b : a), rows[0]));
</script>

<Panel icon="trophy" hue={5} title={x.title} hint={x.hint} summary={x.summary(rows.reduce((a, r) => a + r.n, 0), biggest.tier.name)}>
  <ul>
    {#each rows as { tier, n } (tier.key)}
      {@const text = x.tip(tier.name, n)}
      <li>
        <button aria-label={text} onclick={() => openTier(tier.key)} {...tipOf(text)}>
          <span class="name">{tier.name}</span>
          <span class="bar"><i style:width="{(n / max) * 100}%" style:background={colorOf(tier.color)}></i></span>
          <b>{n}</b>
        </button>
      </li>
    {/each}
  </ul>
</Panel>

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  button{display:grid;grid-template-columns:minmax(90px,170px) minmax(0,1fr) 4ch;gap:12px;align-items:center;width:100%;padding:3px 6px;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--ink);text-align:left}
  button:hover{background:var(--raise)}
  .bar{height:14px;border-radius:4px;background:var(--raise)}
  .bar i{display:block;height:100%;min-width:2px;border-radius:4px}
  b{text-align:right;font-variant-numeric:tabular-nums}
</style>
