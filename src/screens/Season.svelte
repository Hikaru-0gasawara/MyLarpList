<script lang="ts">
  import { tick } from "svelte";
  import { nextOut, otherMonth, sayWhen, seasonOf, seasonsOf } from "../lib/calendar";
  import { formatDay } from "../lib/dates";
  import { fromCatalog, kindOf, visible } from "../lib/discover.svelte";
  import { collator, onTypes } from "../lib/library";
  import { turn as slide, when } from "../lib/motion";
  import AskedLine from "../lib/parts/AskedLine.svelte";
  import DiscoverPoster from "../lib/parts/DiscoverPoster.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PosterGrid from "../lib/parts/PosterGrid.svelte";
  import RowHead from "../lib/parts/RowHead.svelte";
  import { askSeason, nobody, seasonAnswer, SEASONAL } from "../lib/released.svelte";
  import { app, go, keyOf } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType, Out } from "../lib/types";

  // The view of the Calendar by season: what came out, or comes out, in one, of the types that work by them. The others are in its other views, by day.
  let { now }: { now: string } = $props();
  const x = t.season;
  const SORTS = Object.entries(x.sorts) as [typeof app.season.sort, string][];
  /** The groups, in order. A format that is not here goes with the OVAs and the specials. */
  const KINDS = ["tv", "continuing", "movie", "ona", "other", "manga", "manhwa", "manhua"];
  const WAIT_MS = 300; // the person may be going past this season

  let heading = $state<HTMLElement>();
  const types = $derived(SEASONAL.filter((key) => onTypes(app.settings).includes(key)));
  const type = $derived<MediaType | undefined>(types.includes(app.season.type) ? app.season.type : types[0]);
  const at = $derived(seasonOf(app.season.day ?? now));
  const nameOf = (s: ReturnType<typeof seasonOf>) => x.name(s.key, s.year);
  const name = $derived(nameOf(at));
  /** The seasons on both sides, by name, so that nobody has to know which one comes. */
  const [before, after] = $derived([-3, 3].map((months) => seasonOf(`${otherMonth(at.first.slice(0, 7), months)}-01`)));
  const years = $derived([1, 0, -1, -2].map((by) => String(Number(at.year) + by)));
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

  const turn = (first: string) => (app.season.day = first === seasonOf(now).first ? null : first);
  async function toNow() {
    app.season.day = null;
    await tick();
    heading?.focus(); // the button went away
  }

  /** What is ahead of it, for its countdown, and the day in words: of its next episode, or the one it begins or began. */
  function aheadOf(o: Out) {
    void now;
    const to = nextOut(o);
    if (!to) return { note: o.on ? formatDay(o.on, app.settings) : x.noDay };
    const say = (day: string) => (o.on && o.on < to.day ? x.next(day) : day);
    return { note: say(formatDay(to.day, app.settings)), next: { to, text: say(sayWhen(to, app.settings)) } };
  }
</script>

{#if !type}
  <div class="lack">
    <p>{x.typesOff}</p>
    <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
  </div>
{:else}
  <div class="near">
    <button aria-label="{x.before}: {nameOf(before)}" title={x.before} onclick={() => turn(before.first)}><Icon name="earlier" /><span>{nameOf(before)}</span></button>
    <div class="at" aria-live="polite" {@attach when(at.first, slide)}>
      <h2 tabindex="-1" bind:this={heading}>{name}</h2>
      <p class:now={!app.season.day}>{x.span(at.key, !app.season.day)}</p>
    </div>
    <button aria-label="{x.after}: {nameOf(after)}" title={x.after} onclick={() => turn(after.first)}><span>{nameOf(after)}</span><Icon name="right" /></button>
  </div>
  <div class="tools">
    {#if types.length > 1}
      <div class="seg" role="group" aria-label={x.type}>
        {#each types as key (key)}<button aria-pressed={key === type} onclick={() => (app.season.type = key)}>{t.types[key].many}</button>{/each}
      </div>
    {/if}
    <select aria-label={x.pick} bind:value={() => at.first, turn}>
      {#each years as year (year)}
        <optgroup label={year}>{#each seasonsOf(year) as { key, first } (key)}<option value={first}>{x.name(key, year)}</option>{/each}</optgroup>
      {/each}
    </select>
    <select aria-label={x.sort} bind:value={app.season.sort}>
      {#each SORTS as [key, text] (key)}<option value={key}>{text}</option>{/each}
    </select>
    {#if app.season.day}<button class="btn" onclick={toNow}>{x.back}</button>{/if}
    {#if !nobody(answer)}<div class="asked"><AskedLine answers={[answer]} onagain={() => askSeason(type, at.first, true)} /></div>{/if}
  </div>

  {#if nobody(answer)}
    <div class="lack">
      <p>{x.needs[type]}</p>
      <button class="btn solid" onclick={() => go({ screen: "settings", tab: "sources" })}>{t.found.openSources}</button>
    </div>
  {:else}
    {#each groups as group (group.kind)}
      <section aria-labelledby="season-{group.kind}">
        <div class="rowhead"><RowHead id="season-{group.kind}" name={x.kinds[group.kind]} count={group.works.length} /></div>
        <PosterGrid label={x.kinds[group.kind]} items={group.works} key={keyOf}>
          {#snippet item(o, i, tab)}<DiscoverPoster found={o} catalog={fromCatalog(o)} {i} {tab} {...aheadOf(o)} />{/snippet}
        </PosterGrid>
      </section>
    {:else}
      {#if !answer?.reply}<p class="dim">{x.loading}</p>{:else if !answer.reply.problem}<p class="dim">{x.none(kindOf(type), name)}</p>{/if}
    {/each}
  {/if}
{/if}

<style>
  /* The season on screen in the middle, and the ones before and after it at the sides: one click each. */
  .near{display:grid;grid-template-columns:1fr auto 1fr;align-items:center;gap:8px 16px;margin:0 0 14px;padding:10px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  .near button{display:flex;align-items:center;gap:8px;min-width:0;min-height:3em;padding:8px 12px;border:0;border-radius:calc(var(--r)*.7);background:none;color:var(--dim);font:500 1.14em/1.2 var(--num);text-align:left;transition:background .14s,color .14s}
  .near button:last-child{justify-content:flex-end;text-align:right}
  .near button:hover{background:var(--raise);color:var(--ink)}
  .at{text-align:center}
  h2{margin:0;font-size:2em;font-weight:700;line-height:1.1;color:var(--ink);outline-offset:6px}
  .at p{margin-top:4px;font-size:.93em;color:var(--dim)}
  .at p.now{color:var(--accent)}
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin:0 0 22px}
  .asked{margin-left:auto}
  .asked:has(:global(.problem)){flex-basis:100%;margin:0}
  section{margin-bottom:30px}
  @media (max-width:640px){
    .near{grid-template-columns:1fr 1fr}
    .near .at{grid-column:1/-1;grid-row:1}
  }
</style>
