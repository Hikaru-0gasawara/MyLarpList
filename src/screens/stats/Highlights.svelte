<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import { KINDS } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const h = t.stats.highlights;
  const items = $derived(
    ([["first", h.first], ["last", h.last], ["highest", h.highest], ["lowest", h.lowest], ["year_ago", h.yearAgo], ["most_times", h.mostTimes]] as const)
      .map(([key, name]) => ({ key, name, item: stats.highlights[key] }))
      .filter((x) => x.item),
  );
</script>

<Panel title={h.title} hint={h.hint} summary={h.summary(items.length)}>
  <ul>
    {#each items as { key, name, item } (key)}
      {#if item}
        <li>
          <button onclick={() => go({ screen: "work", id: item.work.id })}>
            <span class="art"><Cover work={item.work} thumb /></span>
            <span class="what dim">{name}</span>
            <b>{item.work.title}</b>
            <span class="when dim">{item.times ? t.verbs[KINDS[item.work.media_type].verb].times(item.times) : item.on ? formatDay(item.on, app.settings) : ""}</span>
            {#if key === "highest" || key === "lowest"}<span class="plate-wrap"><Plate score={item.work.score} settings={app.settings} /></span>{/if}
          </button>
        </li>
      {/if}
    {/each}
  </ul>
</Panel>

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(230px,1fr));gap:10px}
  button{display:grid;grid-template-columns:44px minmax(0,1fr) auto;grid-template-areas:"art what plate" "art title title" "art when when";gap:1px 12px;align-items:center;width:100%;text-align:left;padding:8px;border:1px solid var(--line);border-radius:var(--r);background:var(--bg);color:var(--ink)}
  button:hover{background:var(--raise)}
  .art{grid-area:art;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  .what{grid-area:what;font-size:.86em}
  b{grid-area:title;overflow-wrap:anywhere}
  .when{grid-area:when;font-size:.86em}
  .plate-wrap{grid-area:plate}
</style>
