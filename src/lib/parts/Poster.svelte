<script lang="ts">
  import { publicOf } from "../compare";
  import { statusName, workMeta, workTopics } from "../library";
  import { roll, when } from "../motion";
  import { app, go } from "../state.svelte";
  import { t } from "../strings";
  import { amountOf, numbersOf } from "../progress";
  import { scoreText } from "../tier";
  import type { WorkCard } from "../types";
  import Countdown, { type Ahead } from "./Countdown.svelte";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Plate from "./Plate.svelte";
  import StateMark from "./StateMark.svelte";

  // `wall`: only the cover, with the text on top of it on hover and focus. In a row, `tab` is its tabindex and `i` its place (see lib/roving.ts).
  // `badge`: the ribbon of the status on the cover, which changes it (see StateByHand).
  // `progress`: how far it is under the cover, in place of its type and year. `rated`: what most people think, for a work without a score of yours. `next`: how long until something of it comes out, on the cover.
  let { work, wall = false, tab, i, badge = false, progress = false, rated = false, next }: { work: WorkCard; wall?: boolean; tab?: 0 | -1; i?: number; badge?: boolean; progress?: boolean; rated?: boolean; next?: Ahead } = $props();
  const status = $derived(statusName(work.status, work.media_type));
  const n = $derived(numbersOf(work));
  const percent = $derived(n.caught ? 100 : n.percent);
  const far = $derived(progress && n.unit ? amountOf(n) : "");
  const most = $derived(rated && work.score === null ? publicOf(work, app.settings.ratings_off) : null);
</script>

{#snippet text()}
  <b>{work.title}</b>
  <span {@attach when(n.done, roll)}>{far || workMeta(work)}</span>
  {#if app.settings.card_topics && work.topics.length}<span>{workTopics(work, app.settings.card_topics)}</span>{/if}
{/snippet}

<button
  class="poster"
  class:wall
  tabindex={tab}
  data-i={i}
  data-work={work.id}
  aria-label={[t.card(work.title, workMeta(work), scoreText(work.score, app.settings)), far, most !== null && t.home.most(scoreText(most, app.settings)), badge && t.found.listed(status), next?.text].filter(Boolean).join(". ")}
  onclick={() => go({ screen: "work", id: work.id })}>
  <span class="art" class:badged={badge}>
    <Cover {work} />
    {#if badge}<StateMark status={work.status} type={work.media_type} ribbon />{/if}
    {#if wall}<span class="over">{@render text()}</span>{/if}
    {#if !far && work.status === "in_progress" && percent !== null}<span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>{/if}
    {#if work.score !== null}<Plate score={work.score} settings={app.settings} />{/if}
    {#if most !== null}<span class="most" aria-hidden="true"><Icon name="star" />{scoreText(most, app.settings)}</span>{/if}
    {#if next}<Countdown {...next} />{/if}
  </span>
  {#if far}<span class="meter" class:none={percent === null} aria-hidden="true"><i style:width="{percent}%"></i></span>{/if}
  {#if !wall}{@render text()}{/if}
</button>

<style>
  /* The cover itself, its focus, its lift and its text are in app.css, shared with FoundPoster. */
  .poster.wall:focus-visible{outline-offset:1px}
  .art :global(.plate){position:absolute;right:8px;bottom:8px;height:28px;min-width:40px;font-size:16px;box-shadow:0 2px 8px #0009}
  /* Over the text of a wall, and easier to hit than it looks. It comes down a little under the pointer. */
  .art :global(.ribbon){z-index:1;transform-origin:50% 0;transition:scale .3s var(--spring)}
  .art :global(.ribbon)::before{content:"";position:absolute;inset:0 -8px -8px}
  .art :global(.ribbon:hover){scale:1.16}
  /* A drawn cover's title starts under the ribbon, so that the ribbon does not cover it. */
  .badged :global(.drawn > span){top:29cqi}
  .bar{position:absolute;inset:auto 0 0;height:4px;background:#0009}
  .bar i{display:block;height:100%;background:#ffffffd9} /* light in every theme: the art and the track under it are always dark */
  /* Without a total it is not drawn, and keeps its room, so that the titles of a row line up. */
  .meter{display:block;height:5px;margin:9px 0 -2px;border-radius:9px;background:color-mix(in srgb,var(--ink) 14%,transparent);overflow:hidden}
  .meter i{display:block;height:100%;border-radius:9px;background:var(--accent)}
  .meter.none{visibility:hidden}
  .most{position:absolute;right:8px;bottom:8px;display:inline-flex;align-items:center;gap:4px;padding:3px 9px 3px 7px;border-radius:99px;background:#0b0c10c7;color:#fff;font:600 .92em/1.3 var(--num);font-variant-numeric:tabular-nums}
  .most :global(svg.ic){width:1em;height:1em;fill:currentColor;stroke:none}
  .over{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:flex-end;overflow:hidden;padding:10px 10px 42px;background:linear-gradient(#0b0c10cc,#0b0c10f2);color:#fff;opacity:0;transition:opacity .12s}
  .over b{margin:0}
  .over b~span{color:#c9cfcf}
  .poster:is(:hover,:focus-visible) .over{opacity:1}
  /* A drawn cover already has the title: two of them, one behind the other, cannot be read. */
  .poster.wall:is(:hover,:focus-visible) :global(.drawn){color:transparent}
</style>
