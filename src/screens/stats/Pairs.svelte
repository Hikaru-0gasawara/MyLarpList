<script lang="ts">
  import Cover from "../../lib/parts/Cover.svelte";
  import { formatScore } from "../../lib/score";
  import { app, go } from "../../lib/state.svelte";
  import { pairsOf } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { MediaType, Stats, WorkCard } from "../../lib/types";
  import Panel from "./Panel.svelte";

  // The same story in two types, such as a book and its movie, and which of them the person liked more.
  let { links, works, type }: { links: Stats["links"]; works: WorkCard[]; type: MediaType | "all" } = $props();
  const x = t.stats.pairs;
  const MOST = 6;
  const pairs = $derived(pairsOf(links, works, type));
  const kind = (w: WorkCard) => t.types[w.media_type].one.toLowerCase();
</script>

{#if pairs.length}
  <Panel icon="book" hue={7} title={x.title} hint={x.hint}>
    <ul>
      {#each pairs.slice(0, MOST) as [a, b] (`${a.id}-${b.id}`)}
        <li>
          {#each [a, b] as w (w.id)}
            <button onclick={() => go({ screen: "work", id: w.id })}>
              <span class="cv"><Cover work={w} thumb /></span>
              <span class="tx"><b>{w.title}</b><span class="dim">{t.types[w.media_type].one}</span><strong>{formatScore(w.score, app.settings.score_format)}</strong></span>
            </button>
          {/each}
          <p class="dim">{(a.score === b.score ? x.even : x.won)(kind(a), kind(b))}</p>
        </li>
      {/each}
    </ul>
    {#if pairs.length > MOST}<p class="dim">{t.stats.more(pairs.length - MOST)}</p>{/if}
  </Panel>
{/if}

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:18px}
  li{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px 12px}
  li p{grid-column:1/-1;font-size:.9em}
  button{display:grid;grid-template-columns:auto minmax(0,1fr);gap:12px;align-items:center;padding:6px;border:0;border-radius:calc(var(--r)*.6);background:none;text-align:left}
  button:hover{background:var(--raise)}
  .cv{width:3.2em;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .tx{display:grid;gap:2px;min-width:0}
  b{overflow-wrap:anywhere;line-height:1.3}
  .tx .dim{font-size:.86em}
  strong{font:700 1.15em/1.2 var(--num);font-variant-numeric:tabular-nums}
  ul+p{margin:12px 0 0;font-size:.86em}
</style>
