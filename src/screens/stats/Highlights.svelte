<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import { KINDS } from "../../lib/library";
  import { coverUrl } from "../../lib/api";
  import Cover, { hueOf } from "../../lib/parts/Cover.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";

  let { stats }: { stats: Stats } = $props();
  const id = $props.id();
  const h = t.stats.highlights;
  const items = $derived(
    ([["first", h.first], ["last", h.last], ["highest", h.highest], ["lowest", h.lowest], ["year_ago", h.yearAgo], ["most_times", h.mostTimes]] as const)
      .map(([key, name]) => ({ key, name, item: stats.highlights[key] }))
      .filter((x) => x.item),
  );
</script>

<!-- One card for each, over its own cover, blurred as on the Home. -->
<section aria-labelledby={id}>
  <h2 {id} class="sr">{h.title}</h2>
  <p class="sr">{h.summary(items.length)}</p>
  <ul>
    {#each items as { key, name, item } (key)}
      {#if item}
        <li>
          <button onclick={() => go({ screen: "work", id: item.work.id })}>
            <span class="blurback" style:--h={hueOf(item.work.title)} style:--img={item.work.cover && `url(${JSON.stringify(coverUrl(item.work.cover))})`}></span>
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
</section>

<style>
  ul{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:12px}
  li{flex:1 1 230px;min-width:0}
  button{position:relative;isolation:isolate;overflow:hidden;display:grid;grid-template-columns:72px minmax(0,1fr);grid-template-rows:1fr auto auto 1fr;grid-template-areas:"art ." "art what" "art title" "art when";gap:2px 14px;align-items:start;width:100%;height:100%;text-align:left;padding:12px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);transition:border-color .12s}
  button:hover{border-color:color-mix(in srgb,var(--dim) 55%,var(--line))}
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden;pointer-events:none}
  .art{grid-area:art;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .dim{color:color-mix(in srgb,var(--ink) 55%,var(--dim))}
  .what{grid-area:what;font-size:.86em}
  b{grid-area:title;font-size:1.06em;line-height:1.25;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;line-clamp:3;overflow:hidden;overflow-wrap:anywhere}
  .when{grid-area:when;font-size:.86em}
  .plate-wrap{grid-area:art;align-self:end;justify-self:center;margin-bottom:6px;z-index:1}
</style>
