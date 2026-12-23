<script lang="ts">
  import { nextEpisode, otherMonth, seasonOf, seasonsOf } from "../lib/calendar";
  import { formatDay, today } from "../lib/dates";
  import { fromCatalog, kindOf, readCodes, readMarks, visible } from "../lib/discover.svelte";
  import { collator, onTypes } from "../lib/library";
  import AskedLine from "../lib/parts/AskedLine.svelte";
  import DiscoverPoster from "../lib/parts/DiscoverPoster.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PosterGrid from "../lib/parts/PosterGrid.svelte";
  import RowHead from "../lib/parts/RowHead.svelte";
  import { askSeason, nobody, seasonAnswer, SEASONAL } from "../lib/released.svelte";
  import { app, go, keyOf } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType, Out } from "../lib/types";

  // What came out, or comes out, in a season: only of the types that work by them. The others are on the Calendar, by day.
  const x = t.season;
  const SORTS = Object.entries(x.sorts) as [typeof app.season.sort, string][];
  /** The groups, in order. A format that is not here goes with the OVAs and the specials. */
  const KINDS = ["tv", "continuing", "movie", "ona", "other", "manga", "manhwa", "manhua"];
  const WAIT_MS = 300; // the person may be going past this season

  let now = $state(today());
  let heading = $state<HTMLElement>();
  const types = $derived(SEASONAL.filter((key) => onTypes(app.settings).includes(key)));
  const type = $derived<MediaType | undefined>(types.includes(app.season.type) ? app.season.type : types[0]);
  const at = $derived(seasonOf(app.season.day ?? now));
  const name = $derived(x.name(at.key, at.year));
  const answer = $derived(type && seasonAnswer(type, at.first));

  const byDay = (a: Out, b: Out) => (a.on ?? "9").localeCompare(b.on ?? "9");
  const works = $derived.by(() => {
    const all = visible(answer?.reply?.out ?? []); // the best known first
    return app.season.sort === "popular" ? all : [...all].sort(app.season.sort === "day" ? byDay : (a, b) => collator.compare(a.title, b.title));
  });
  const groups = $derived(KINDS.map((kind) => ({ kind, works: works.filter((o) => (KINDS.includes(o.kind) ? o.kind : "other") === kind) })).filter((g) => g.works.length));

  $effect(() => {
    const [mine, { first }] = [type, at];
    if (!mine) return;
    const wait = setTimeout(() => askSeason(mine, first), seasonAnswer(mine, first) ? 0 : WAIT_MS);
    return () => clearTimeout(wait);
  });
  // A work of the list has its own cover here, with its status.
  $effect(() => {
    void app.works;
    void readCodes();
  });
  $effect(() => {
    void app.checks;
    void readMarks();
  });

  const turn = (first: string) => (app.season.day = first === seasonOf(now).first ? null : first);

  /** When it is on: the next episode of what has one a week, or the day it began. */
  function whenOn(o: Out) {
    const next = o.on && o.on <= now ? nextEpisode(o) : null;
    return next ? x.next(formatDay(next.day, app.settings)) : o.on ? formatDay(o.on, app.settings) : x.noDay;
  }
</script>

<svelte:window onfocus={() => (now = today())} />
<h1 tabindex="-1" bind:this={heading}>{t.pages.season}</h1>

{#if !type}
  <p class="dim">{x.typesOff}</p>
  <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
{:else}
  <div class="tools">
    <div class="turn">
      <button class="btn round" aria-label={x.before} title={x.before} onclick={() => turn(`${otherMonth(at.first.slice(0, 7), -3)}-01`)}><Icon name="earlier" /></button>
      <button class="btn round" aria-label={x.after} title={x.after} onclick={() => turn(`${otherMonth(at.first.slice(0, 7), 3)}-01`)}><Icon name="right" /></button>
      <h2 aria-live="polite">{name}</h2>
      {#if app.season.day}<button class="btn" onclick={() => ((app.season.day = null), heading?.focus())}>{x.now}</button>{/if}
    </div>
    <div class="seg" role="group" aria-label={x.ofYear(at.year)}>
      {#each seasonsOf(at.year) as { key, first } (key)}<button aria-pressed={key === at.key} onclick={() => turn(first)}>{x.names[key]}</button>{/each}
    </div>
    {#if types.length > 1}
      <div class="seg" role="group" aria-label={x.type}>
        {#each types as key (key)}<button aria-pressed={key === type} onclick={() => (app.season.type = key)}>{t.types[key].many}</button>{/each}
      </div>
    {/if}
    <select aria-label={x.sort} bind:value={app.season.sort}>
      {#each SORTS as [key, text] (key)}<option value={key}>{text}</option>{/each}
    </select>
  </div>
  <p class="dim about">{x.about[type]?.(at.key, !app.season.day)}</p>

  {#if nobody(answer)}
    <p>{x.needs[type]}</p>
    <button class="btn" onclick={() => go({ screen: "settings", tab: "sources" })}>{t.found.openSources}</button>
  {:else}
    <div class="asked"><AskedLine answers={[answer]} onagain={() => askSeason(type, at.first, true)} /></div>
    {#each groups as group (group.kind)}
      <section aria-labelledby="season-{group.kind}">
        <div class="rowhead"><RowHead id="season-{group.kind}" name={x.kinds[group.kind]} count={group.works.length} /></div>
        <PosterGrid label={x.kinds[group.kind]} items={group.works} key={keyOf}>
          {#snippet item(o, i, tab)}<DiscoverPoster found={o} catalog={fromCatalog(o)} {i} {tab} note={whenOn(o)} />{/snippet}
        </PosterGrid>
      </section>
    {:else}
      {#if !answer?.reply}<p class="dim">{x.loading}</p>{:else if !answer.reply.problem}<p class="dim">{x.none(kindOf(type), name)}</p>{/if}
    {/each}
  {/if}
{/if}

<style>
  h1{outline:0}
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:10px;margin:16px 0 10px}
  .turn{display:flex;align-items:center;gap:6px;margin-right:auto}
  .turn h2{margin:0 8px 0 6px;min-width:7.4em}
  .round{padding:6px;border-radius:99px}
  .about{margin:0 0 8px;font-size:.93em}
  .asked{margin-bottom:18px}
  section{margin-bottom:30px}
</style>
