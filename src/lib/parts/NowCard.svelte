<script lang="ts">
  import { coverUrl } from "../api";
  import { workMeta } from "../library";
  import { roll, when } from "../motion";
  import { amountOf, numbersOf } from "../progress";
  import { go } from "../state.svelte";
  import { t } from "../strings";
  import type { WorkCard } from "../types";
  import Cover, { hueOf } from "./Cover.svelte";

  // A low card of a work in progress, for the Home: how far it is, and how much is left. All of it opens the work; its +1 stands over it (see PlusOne).
  // In a row, `tab` is its tabindex and `i` its place (see lib/roving.ts).
  let { work, tab, i }: { work: WorkCard; tab?: 0 | -1; i?: number } = $props();
  const n = $derived(numbersOf(work));
  // With nothing to count, as in a movie, its type and year.
  const far = $derived(n.unit ? amountOf(n) : workMeta(work));
  // Of a game, the hours alone: it is not done at some number of them.
  const rest = $derived(!n.unit || work.media_type === "game" ? "" : n.caught ? t.progress.caughtUp : n.left === null ? t.home.noTotal : n.left ? t.progress.left(n.left.toLocaleString("en-US")) : t.home.allDone);
</script>

<button class="card" data-i={i} tabindex={tab} data-work={work.id} aria-label={[work.title, far, rest].filter(Boolean).join(". ")} onclick={() => go({ screen: "work", id: work.id })}>
  <span class="blurback" style:--h={hueOf(work.title)} style:--img={work.cover && `url(${JSON.stringify(coverUrl(work.cover))})`}></span>
  <span class="cv"><Cover {work} thumb /></span>
  <span class="tx">
    <b title={work.title}>{work.title}</b>
    <span class:dim={!n.unit} {@attach when(n.done, roll)}>{far}</span>
    {#if rest}
      <span class="dim meter">{#if !n.caught && n.left !== null}<span class="bar" aria-hidden="true"><i style:width="{n.percent}%"></i></span>{/if}<span>{rest}</span></span>
    {/if}
  </span>
</button>

<style>
  .card{position:relative;isolation:isolate;overflow:hidden;width:100%;height:100%;display:grid;grid-template-columns:54px minmax(0,1fr);gap:0 14px;align-items:center;text-align:left;background:var(--panel);border:1px solid var(--line);border-radius:var(--r);padding:10px 14px 10px 10px;scroll-margin-inline:6px;transition:border-color .12s}
  .card:hover{border-color:color-mix(in srgb,var(--ink) 45%,var(--line))}
  .card:active{border-color:var(--ink)}
  /* The blurred cover of app.css, under everything in the card. It does not move. */
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden;pointer-events:none}
  .cv{width:54px;height:81px;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .tx{min-width:0;display:grid;gap:3px;font-variant-numeric:tabular-nums}
  /* The +1 comes after the card, over its right side, which the text leaves free. */
  .card+:global(.plus){position:absolute;right:12px;top:0;bottom:0;margin-block:auto}
  .card:has(+:global(.plus)){padding-right:calc(3.5em + 24px)}
  .card:has(+:global(.plus.over)){padding-right:calc(4.9em + 24px)}
  b{font-weight:600;font-size:1.06em;line-height:1.3;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  /* Over the blurred cover the dim text is a little closer to the ink, as on the work page. */
  .dim{font-size:.86em;color:color-mix(in srgb,var(--ink) 55%,var(--dim))}
  .meter{display:flex;align-items:center;gap:10px;white-space:nowrap}
  .bar{flex:1;height:4px;border-radius:9px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;border-radius:9px;background:var(--dim)}
</style>
