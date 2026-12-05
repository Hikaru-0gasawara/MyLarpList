<script lang="ts">
  import { workMeta, workTopics } from "../library";
  import { app, go } from "../state.svelte";
  import { t } from "../strings";
  import { scoreText } from "../tier";
  import type { WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Plate from "./Plate.svelte";

  // `wall`: only the cover, with the text on top of it on hover and focus.
  let { work, wall = false }: { work: WorkCard; wall?: boolean } = $props();
</script>

{#snippet text()}
  <b>{work.title}</b>
  <span>{workMeta(work)}</span>
  {#if work.topics.length}<span>{workTopics(work)}</span>{/if}
{/snippet}

<button
  class="poster"
  class:wall
  data-work={work.id}
  aria-label={t.card(work.title, workMeta(work), scoreText(work.score, app.settings))}
  onclick={() => go({ screen: "work", id: work.id })}>
  <span class="art">
    <Cover {work} />
    {#if wall}<span class="over">{@render text()}</span>{/if}
    {#if work.score !== null}<Plate score={work.score} settings={app.settings} />{/if}
  </span>
  {#if !wall}{@render text()}{/if}
</button>

<style>
  /* Skipped cards keep the size they had; the clip margin is for the lift, the shadow and the glow. */
  .poster{border:0;background:transparent;padding:0;text-align:left;display:block;min-width:0;width:100%;border-radius:var(--r);content-visibility:auto;contain-intrinsic-size:auto 148px auto 300px;overflow-clip-margin:12px}
  .poster:focus-visible{outline-offset:4px}
  .poster.wall:focus-visible{outline-offset:1px}
  .poster.wall{contain-intrinsic-size:auto 139px auto 209px}
  .art{position:relative;display:block;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);transition:transform .16s ease-out}
  .poster:hover .art{transform:translateY(-3px)}
  .art::after{content:"";position:absolute;inset:0;border-radius:inherit;box-shadow:inset 0 0 0 1px #ffffff1f;pointer-events:none}
  .art :global(.plate){position:absolute;right:8px;bottom:8px;height:28px;min-width:40px;font-size:16px;box-shadow:0 2px 8px #0009}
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
