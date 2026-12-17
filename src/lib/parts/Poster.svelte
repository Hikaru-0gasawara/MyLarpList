<script lang="ts">
  import { statusName, workMeta, workTopics } from "../library";
  import { app, go } from "../state.svelte";
  import { t } from "../strings";
  import { percentOf } from "../progress";
  import { scoreText } from "../tier";
  import type { WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Plate from "./Plate.svelte";

  // `wall`: only the cover, with the text on top of it on hover and focus. In a row, `tab` is its tabindex and `i` its place (see lib/roving.ts).
  // `badge`: the status on the cover, where search results are shown next to it.
  let { work, wall = false, tab, i, badge = false }: { work: WorkCard; wall?: boolean; tab?: 0 | -1; i?: number; badge?: boolean } = $props();
  const status = $derived(statusName(work.status, work.media_type));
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
  aria-label={[t.card(work.title, workMeta(work), scoreText(work.score, app.settings)), badge && t.found.listed(status)].filter(Boolean).join(". ")}
  onclick={() => go({ screen: "work", id: work.id })}>
  <span class="art" class:badged={badge}>
    <Cover {work} />
    {#if badge}<span class="badge" aria-hidden="true"><Icon name="check" />{status}</span>{/if}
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
  .badge{position:absolute;left:8px;top:8px;max-width:calc(100% - 16px);display:inline-flex;gap:4px;align-items:center;padding:2px 9px 2px 6px;border-radius:99px;background:var(--panel);color:var(--ink);font-size:.82em;font-weight:600;box-shadow:var(--shade);white-space:nowrap;overflow:hidden}
  .badge :global(svg.ic){width:1.1em;height:1.1em;stroke-width:2.3}
  /* A drawn cover's title starts under the badge, so that the badge does not cover it. */
  .badged :global(.drawn > span){top:26cqi}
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
