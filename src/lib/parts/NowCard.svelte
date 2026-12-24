<script lang="ts">
  import { coverUrl } from "../api";
  import { workMeta } from "../library";
  import { amountOf, numbersOf } from "../progress";
  import { go } from "../state.svelte";
  import { t } from "../strings";
  import type { WorkCard } from "../types";
  import Cover, { hueOf } from "./Cover.svelte";
  import PlusOne from "./PlusOne.svelte";

  // A low card of a work in progress, for the Home: how far it is, and how much is left.
  let { work }: { work: WorkCard } = $props();
  const n = $derived(numbersOf(work));
</script>

<div class="card">
  <div class="blurback" style:--h={hueOf(work.title)} style:--img={work.cover && `url(${JSON.stringify(coverUrl(work.cover))})`}></div>
  <span class="cv"><Cover {work} thumb /></span>
  <div class="tx">
    <button class="tt" data-work={work.id} title={work.title} onclick={() => go({ screen: "work", id: work.id })}>{work.title}</button>
    {#if n.unit}
      <p>{amountOf(n)}</p>
      {#if work.media_type === "game"}<!-- The hours alone: a game is not done at some number of them. -->
      {:else if n.caught}
        <p class="dim">{t.progress.caughtUp}</p>
      {:else if n.left === null}
        <p class="dim">{t.home.noTotal}</p>
      {:else}
        <p class="dim meter"><span class="bar" aria-hidden="true"><i style:width="{n.percent}%"></i></span>{n.left ? t.progress.left(n.left.toLocaleString("en-US")) : t.home.allDone}</p>
      {/if}
    {:else}
      <!-- Nothing to count, as in a movie. -->
      <p class="dim">{workMeta(work)}</p>
    {/if}
  </div>
  <PlusOne {work} />
</div>

<style>
  .card{position:relative;isolation:isolate;overflow:hidden;height:100%;display:grid;grid-template-columns:54px minmax(0,1fr);gap:0 14px;align-items:center;background:var(--panel);border:1px solid var(--line);border-radius:var(--r);padding:10px 12px 10px 10px;transition:border-color .12s}
  .card:hover{border-color:color-mix(in srgb,var(--dim) 55%,var(--line))}
  /* The blurred cover of app.css, under everything in the card. It does not move. */
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden;pointer-events:none}
  .cv{width:54px;height:81px;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .tx{min-width:0;display:grid;gap:3px}
  /* In the corner, beside the title, which leaves it the room: the bar below keeps the whole width. */
  .card>:global(.plus){position:absolute;top:10px;right:10px}
  .tt{justify-self:start;max-width:100%;border:0;background:none;padding:0;text-align:left;font-weight:600;font-size:1.06em;line-height:1.3;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;border-radius:4px}
  .card:has(>:global(.plus)) .tt{max-width:calc(100% - 2.6em)}
  .tt:hover{text-decoration:underline;text-underline-offset:3px}
  p{font-variant-numeric:tabular-nums}
  /* Over the blurred cover the dim text is a little closer to the ink, as on the work page. */
  .dim{font-size:.86em;color:color-mix(in srgb,var(--ink) 55%,var(--dim))}
  .meter{display:flex;align-items:center;gap:10px;white-space:nowrap}
  .bar{flex:1;height:4px;border-radius:9px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;border-radius:9px;background:var(--dim)}
</style>
