<script lang="ts">
  import { workMeta, workTopics } from "../library";
  import { app, go } from "../state.svelte";
  import { t } from "../strings";
  import { percentOf } from "../progress";
  import { scoreText } from "../tier";
  import type { WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Plate from "./Plate.svelte";

  // `wall`: only the cover, with the text on top of it on hover and focus. In a row, `tab` is its tabindex and `i` its place (see lib/roving.ts).
  let { work, wall = false, tab, i }: { work: WorkCard; wall?: boolean; tab?: 0 | -1; i?: number } = $props();
</script>

{#snippet text()}
  <b>{work.title}</b>
  <span>{workMeta(work)}</span>
  {#if app.settings.card_topics && work.topics.length}<span>{workTopics(work, app.settings.card_topics)}</span>{/if}
{/snippet}

<button
  class="poster"
  class:wall
  tabindex={tab}
  data-i={i}
  data-work={work.id}
  aria-label={t.card(work.title, workMeta(work), scoreText(work.score, app.settings))}
  onclick={() => go({ screen: "work", id: work.id })}>
  <span class="art">
    <Cover {work} />
    {#if wall}<span class="over">{@render text()}</span>{/if}
    {#if work.status === "in_progress" && work.total}<span class="bar" aria-hidden="true"><i style:width="{percentOf(work.done, work.total)}%"></i></span>{/if}
    {#if work.score !== null}<Plate score={work.score} settings={app.settings} />{/if}
  </span>
  {#if !wall}{@render text()}{/if}
</button>

<style>
  .poster{border:0;background:transparent;padding:0;text-align:left;display:block;min-width:0;width:100%;border-radius:var(--r)}
  .poster:focus-visible{outline-offset:4px}
  .poster.wall:focus-visible{outline-offset:1px}
  .art{position:relative;display:block;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);transition:transform .16s ease-out}
  .poster:hover .art{transform:translateY(-3px)}
  .art::after{content:"";position:absolute;inset:0;border-radius:inherit;box-shadow:inset 0 0 0 1px #ffffff1f;pointer-events:none}
  .art :global(.plate){position:absolute;right:8px;bottom:8px;height:28px;min-width:40px;font-size:16px;box-shadow:0 2px 8px #0009}
  .bar{position:absolute;inset:auto 0 0;height:4px;background:#0009}
  .bar i{display:block;height:100%;background:#ffffffd9} /* light in every theme: the art and the track under it are always dark */
  b,b~span{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;line-clamp:3;overflow:hidden;overflow-wrap:anywhere;flex:none}
  b{margin-top:9px;line-height:1.25}
  b~span{font-size:.86em;color:var(--dim)}
  .over{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:flex-end;overflow:hidden;padding:10px 10px 42px;background:linear-gradient(#0b0c10cc,#0b0c10f2);color:#fff;opacity:0;transition:opacity .12s}
  .over b{margin:0}
  .over b~span{color:#c9cfcf}
  .poster:is(:hover,:focus-visible) .over{opacity:1}
  /* A drawn cover already has the title: two of them, one behind the other, cannot be read. */
  .poster.wall:is(:hover,:focus-visible) :global(.drawn){color:transparent}
</style>
