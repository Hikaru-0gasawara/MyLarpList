<script lang="ts">
  import { dismiss } from "../adding";
  import { closeNews, fromCatalog } from "../discover.svelte";
  import { formatDay } from "../dates";
  import { app, go } from "../state.svelte";
  import { t } from "../strings";
  import type { News, WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Thumb from "./Thumb.svelte";

  // "New for you" in a row of covers (see PosterRow): what came of a finished work, or its sequel. It leaves when it is opened, or with the button in its corner.
  let { news, work, i, tab }: { news: News; work: WorkCard; i: number; tab: 0 | -1 } = $props();
  const title = $derived(news.found?.title ?? work.title);
  const said = $derived(news.found ? t.discover.sequelOf(work.title) : news.said);

  function open() {
    const { found } = $state.snapshot(news);
    go(found ? { screen: "found", found } : { screen: "work", id: work.id });
    void closeNews(news.id);
  }
</script>

<button class="poster" data-i={i} data-news={news.id} tabindex={tab} aria-label={t.discover.newsLabel(title, said)} onclick={open}>
  <span class="art">
    {#if news.found}
      <Thumb source={news.found.source} url={news.found.thumb} type={fromCatalog(news.found) ? news.found.media_type : undefined} code={news.found.code} cover><Cover work={news.found} /></Thumb>
    {:else}
      <Cover {work} />
    {/if}
  </span>
  <b>{title}</b>
  <span class="said">{said}</span>
  <span>{formatDay(news.found_on, app.settings)}</span>
</button>
<button class="away" tabindex={tab} aria-label={t.discover.dismiss(title)} title={t.discover.dismissTip} onclick={() => dismiss(news.id)}><Icon name="close" /></button>

<style>
  /* A drawn cover's title starts under the button, so that the button does not cover it. */
  .art :global(.drawn > span){top:26cqi}
  .poster .said{color:var(--ink)}
  /* Always there: without it the only way to be rid of the news would be to open it. */
  .away{position:absolute;top:8px;right:8px;display:grid;place-items:center;width:2.1em;height:2.1em;padding:0;border:1px solid var(--line);border-radius:50%;background:var(--panel);box-shadow:var(--shade);transition:background .12s,transform .16s var(--ease-out)}
  .away:hover{background:var(--raise)}
  @media (prefers-reduced-motion:no-preference){.away:active{transform:scale(.94)}}
  .away:focus-visible{outline-offset:-2px}
  .away :global(svg.ic){width:1em;height:1em}
</style>
