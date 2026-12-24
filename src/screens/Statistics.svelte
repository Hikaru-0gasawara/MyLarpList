<script lang="ts">
  import * as api from "../lib/api";
  import { today } from "../lib/dates";
  import { onTypes } from "../lib/library";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import { entriesOf, gridRange, periodOf } from "../lib/stats";
  import { app, fail, inOrder, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType, Stats } from "../lib/types";
  import ByType from "./stats/ByType.svelte";
  import Content from "./stats/Content.svelte";
  import Days from "./stats/Days.svelte";
  import Highlights from "./stats/Highlights.svelte";
  import Interests from "./stats/Interests.svelte";
  import Leaders from "./stats/Leaders.svelte";
  import Months from "./stats/Months.svelte";
  import Numbers from "./stats/Numbers.svelte";
  import Overview from "./stats/Overview.svelte";
  import Pile from "./stats/Pile.svelte";
  import ScoreGroups from "./stats/ScoreGroups.svelte";
  import Story from "./stats/Story.svelte";
  import Tiers from "./stats/Tiers.svelte";
  import Timeline from "./stats/Timeline.svelte";
  import TipBubble from "./stats/TipBubble.svelte";
  import Trends from "./stats/Trends.svelte";
  import When from "./stats/When.svelte";

  let choice = $state("this_year");
  let type = $state<MediaType | "all">("all");
  // Raw: replaced whole by each answer. The old one stays on screen until the next arrives.
  let stats = $state.raw<Stats | null>(null);
  let failed = $state(false);

  const types = $derived(onTypes(app.settings));
  // A type turned off while this page is open cannot stay chosen.
  const chosen = $derived(type === "all" || types.includes(type) ? type : "all");
  const day = today();
  let asked = 0;

  $effect(() => {
    const sent = chosen === "all" ? [...types] : [chosen];
    const period = periodOf(choice); // read now: the effect follows what it reads before the first await
    const mine = ++asked;
    inOrder(() => api.getStats(sent, period)).then(
      (s) => mine === asked && ((stats = s), (failed = false)),
      (e) => mine === asked && ((failed = true), fail(e)),
    );
  });

  // A chosen year stays in the list even when the type chosen has nothing in it.
  const years = $derived.by(() => {
    const list = stats?.years ?? [];
    const year = choice.startsWith("y:") ? Number(choice.slice(2)) : null;
    return year !== null && !list.includes(year) ? [year, ...list].sort((a, b) => b - a) : list;
  });
  const when = $derived(choice === "this_year" ? t.stats.whenIn(Number(day.slice(0, 4))) : choice === "last_12" ? t.stats.whenLast12 : choice === "all" ? t.stats.whenAll : t.stats.whenIn(Number(choice.slice(2))));

  // What the numbers are compared with: the year before the one shown.
  const against = $derived(choice === "this_year" ? String(Number(day.slice(0, 4)) - 1) : choice.startsWith("y:") ? String(Number(choice.slice(2)) - 1) : t.stats.numbers.yearBefore);
  const empty = $derived(!!stats && !stats.numbers.finished && !stats.numbers.active_days && !stats.scores.some(Boolean));

  const works = $derived(shownWorks());
  const list = $derived(stats ? entriesOf(stats.seen, works) : []);
  const timed = $derived(list.filter((e) => e.minutes));
  const hours = $derived(Math.round(timed.reduce((sum, e) => sum + e.minutes!, 0) / 60));
  const finished = $derived(!stats || empty || !stats.finished_by_type.length ? "" : t.stats.opening(stats.finished_by_type, when, t.types));
  // The time comes first: it is the number that says the most. The two numbers of it are in color, and the year at the end is not.
  const spent = $derived(hours ? t.stats.spent(hours, timed.length, chosen, t.types).split(/(\d[\d,]*)/) : []);
</script>

<PageTitle name={t.pages.statistics} />

<header>
  <div class="opening">
    {#if stats}
      {#if spent.length}
        <p class="big">{#each spent as part, i (i)}{#if i % 2}<em>{part}</em>{:else}{part}{/if}{/each} {when}.</p>
        {#if finished}<p class="then">{finished}</p>{/if}
        <p class="how">{t.stats.hoursHint}</p>
      {:else if finished}
        <p class="big">{finished}</p>
      {:else}
        <p class="big">{empty ? t.stats.nothing(when) : t.stats.unfinished(when)}</p>
      {/if}
    {:else}
      <p class="dim" role="status">{failed ? t.stats.failed : t.stats.loading}</p>
    {/if}
  </div>
  <div class="picks">
    <label class="pick" title={t.stats.range}>
      <span class="sr">{t.stats.range}</span><Icon name="calendar" />
      <select bind:value={choice}>
        <option value="this_year">{t.stats.periods.this_year}</option>
        <option value="last_12">{t.stats.periods.last_12}</option>
        {#each years as y (y)}<option value="y:{y}">{y}</option>{/each}
        <option value="all">{t.stats.periods.all}</option>
      </select>
    </label>
    <label class="pick" title={t.stats.type}>
      <span class="sr">{t.stats.type}</span><Icon name="filter" />
      <select bind:value={() => chosen, (v) => (type = v)}>
        <option value="all">{t.stats.allTypes}</option>
        {#each types as x (x)}<option value={x}>{t.types[x].many}</option>{/each}
      </select>
    </label>
  </div>
</header>

{#if stats}
  <div class="blocks">
    <Numbers {stats} {against} {empty} />
    {#if !empty}
      <Highlights {stats} {list} />
      {#if list.length}
        <div class="charts">
          <div><Content {list} /></div>
          <div><Interests {list} /></div>
        </div>
      {/if}
      <Story months={stats.months} {works} byYear={stats.by_year} />
      <Leaders people={stats.people} {list} />
      {#if stats.days.length || stats.when.flat().some(Boolean) || stats.months.some((b) => b.works.length)}
        <section aria-labelledby="stats-activity">
          <h2 id="stats-activity">{t.stats.activity}</h2>
          <div class="charts">
            <div><Trends {stats} last365={choice === "all"} /></div>
            {#if stats.finished_by_type.length > 1}<div><Overview {stats} {works} /></div>{/if}
            {#if stats.days.length}<div class="wide"><Days {stats} range={gridRange(choice, day)} last365={choice === "all"} /></div>{/if}
            {#if stats.months.some((b) => b.works.length)}<div><Months {stats} /></div>{/if}
            {#if stats.when.flat().some(Boolean)}<div><When {stats} /></div>{/if}
          </div>
        </section>
      {/if}
      {#if stats.scores.some(Boolean)}
        <section aria-labelledby="stats-scores">
          <h2 id="stats-scores">{t.stats.yourScores}</h2>
          <div class="charts">
            {#if stats.timeline.length}<div class="wide"><Timeline {stats} /></div>{/if}
            <div><Tiers {stats} /></div>
            <div><ScoreGroups {stats} /></div>
          </div>
        </section>
      {/if}
    {/if}
    {#if stats.finished_by_type.length || stats.pile.planned + stats.pile.in_progress + stats.pile.finished + stats.pile.dropped}
      <section aria-labelledby="stats-list">
        <h2 id="stats-list">{t.stats.yourList}</h2>
        <div class="charts">
          {#if !empty && stats.finished_by_type.length}<div><ByType {stats} {list} /></div>{/if}
          {#if stats.pile.planned + stats.pile.in_progress + stats.pile.finished + stats.pile.dropped}<div><Pile {stats} /></div>{/if}
        </div>
      </section>
    {/if}
  </div>
{/if}
<TipBubble />

<style>
  header{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:flex-start;gap:16px 28px;margin-bottom:24px}
  .opening{flex:1 1 20em;min-width:0;display:grid;gap:8px}
  .big{font:600 clamp(1.86em,3.6vw,3.43em)/1.1 var(--num);letter-spacing:-.02em;text-wrap:balance;max-width:26ch}
  .big em{font-style:normal;font-weight:700;color:var(--accent)}
  .then{font-size:1.14em;color:var(--dim)}
  .how{font-size:.86em;color:var(--dim)}
  .picks{display:flex;flex-wrap:wrap;gap:10px;margin-left:auto}
  /* Quantities wear the accent here: this page is about them, and nothing else on it asks for the first look. */
  .blocks{--ramp-1:color-mix(in srgb,var(--accent) 34%,var(--panel));--ramp-2:color-mix(in srgb,var(--accent) 56%,var(--panel));--ramp-3:color-mix(in srgb,var(--accent) 80%,var(--panel));--ramp-4:var(--accent);display:grid;grid-template-columns:minmax(0,1fr);gap:calc(32px*var(--space))}
  /* Two charts side by side while each has the room, and one with nobody beside it takes the whole row. */
  .charts{display:flex;flex-wrap:wrap;gap:12px}
  .charts>div{flex:1 1 460px;min-width:0;display:grid;grid-template-columns:minmax(0,1fr)}
  .charts>div:empty{display:none}
  .charts>.wide{flex-basis:100%}
</style>
