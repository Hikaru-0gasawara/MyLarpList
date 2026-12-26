<script lang="ts">
  import * as api from "../lib/api";
  import { today } from "../lib/dates";
  import { ofType, onTypes } from "../lib/library";
  import { deal, roll, when as follow } from "../lib/motion";
  import FilterDialog, { type Group } from "../lib/parts/FilterDialog.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import { entriesOf, gridRange, periodOf } from "../lib/stats";
  import { app, fail, inOrder, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType, Stats } from "../lib/types";
  import Beside from "./stats/Beside.svelte";
  import ByType from "./stats/ByType.svelte";
  import Content from "./stats/Content.svelte";
  import Days from "./stats/Days.svelte";
  import Highlights from "./stats/Highlights.svelte";
  import Interests from "./stats/Interests.svelte";
  import Leaders from "./stats/Leaders.svelte";
  import Months from "./stats/Months.svelte";
  import Numbers from "./stats/Numbers.svelte";
  import Overview from "./stats/Overview.svelte";
  import Pairs from "./stats/Pairs.svelte";
  import Pile from "./stats/Pile.svelte";
  import ScoreGroups from "./stats/ScoreGroups.svelte";
  import Seasons from "./stats/Seasons.svelte";
  import Story from "./stats/Story.svelte";
  import Tiers from "./stats/Tiers.svelte";
  import Time from "./stats/Time.svelte";
  import Timeline from "./stats/Timeline.svelte";
  import TipBubble from "./stats/TipBubble.svelte";
  import Trends from "./stats/Trends.svelte";
  import When from "./stats/When.svelte";

  const FIRST = { choice: "this_year", type: "all" as MediaType | "all" };
  let choice = $state(FIRST.choice);
  let type = $state(FIRST.type);
  // What is checked in the window of filters, until "Show".
  let draft = $state.raw(FIRST);
  // Raw: replaced whole by each answer. The old one stays on screen until the next arrives.
  let stats = $state.raw<Stats | null>(null);
  let failed = $state(false);
  // Every year an answer had: the ones of a single type must not take the others out of the window of filters.
  let years = $state.raw<number[]>([]);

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
      (s) => mine === asked && ((stats = s), (failed = false), (years = [...new Set([...years, ...s.years])].sort((a, b) => b - a))),
      (e) => mine === asked && ((stats = null), (failed = true), fail(e)), // the numbers of another time range must not stay under the name of this one
    );
  });

  const ranges = $derived([
    { key: "this_year", name: t.stats.periods.this_year },
    { key: "last_12", name: t.stats.periods.last_12 },
    ...years.map((y) => ({ key: `y:${y}`, name: String(y) })),
    { key: "all", name: t.stats.periods.all },
  ]);
  const rangeName = $derived(ranges.find((r) => r.key === choice)?.name ?? "");
  const groups = $derived<Group[]>([
    { name: t.stats.range, one: true, items: ranges, picked: [draft.choice], pick: (key) => (draft = { ...draft, choice: key }) },
    { name: t.stats.type, one: true, items: [{ key: "all", name: t.stats.allTypes }, ...types.map((key) => ({ key, name: t.types[key].many, icon: key }))], picked: [draft.type], pick: (key) => (draft = { ...draft, type: key as MediaType | "all" }) },
  ]);
  const when = $derived(choice === "this_year" ? t.stats.whenIn(Number(day.slice(0, 4))) : choice === "last_12" ? t.stats.whenLast12 : choice === "all" ? t.stats.whenAll : t.stats.whenIn(Number(choice.slice(2))));

  // What the numbers are compared with: the year before the one shown.
  const against = $derived(choice === "this_year" ? String(Number(day.slice(0, 4)) - 1) : choice.startsWith("y:") ? String(Number(choice.slice(2)) - 1) : t.stats.numbers.yearBefore);
  const empty = $derived(!!stats && !stats.numbers.finished && !stats.numbers.active_days && !stats.scores.some(Boolean));

  const works = $derived(shownWorks());
  const list = $derived(stats ? entriesOf(stats.seen, works) : []);
  const timed = $derived(list.filter((e) => e.minutes));
  const hours = $derived(Math.round(timed.reduce((sum, e) => sum + e.minutes!, 0) / 60));
  const done = $derived(!stats || empty || !stats.finished_by_type.length ? null : stats.finished_by_type);
  // The time comes first: it is the number that says the most. The numbers have the third color of the theme.
  const said = $derived(hours ? `${t.stats.spent(hours, timed.length, chosen, t.types)}.` : done ? t.stats.finished(done, t.types) : "");
  const opening = $derived(said ? said.split(/(\d[\d,]*)/) : [empty ? t.stats.nothing(when) : t.stats.unfinished(when)]);
</script>

<PageTitle name={t.pages.statistics} />

<header>
  <div class="opening">
    {#if stats}
      <p class="big" {@attach follow(opening.join(""), roll)} style:--n={opening.join("").length}>{#each opening as part, i (i)}{#if i % 2}<em>{part}</em>{:else}{part}{/if}{/each}</p>
      <!-- The time range is only in the window of filters, so one of the two lines says it. -->
      {#if said}
        <p class="then">{#if hours && done}<Icon name="sparkle" />{t.stats.finished(done, t.types, when)}{:else}<Icon name="calendar" />{rangeName}{/if}</p>
      {/if}
    {:else}
      <p class="dim" role="status">{failed ? t.stats.failed : t.stats.loading}</p>
    {/if}
  </div>
  <FilterDialog
    on={Number(choice !== FIRST.choice) + Number(chosen !== FIRST.type)}
    {groups}
    onopen={() => (draft = { choice, type: chosen })}
    onclear={draft.choice !== FIRST.choice || draft.type !== FIRST.type ? () => (draft = FIRST) : undefined}
    onapply={() => ({ choice, type } = draft)}
  />
</header>

{#if stats}
  <div class="blocks" {@attach follow(stats, deal)}>
    {#if !empty}
      <Numbers {stats} {list} works={ofType(works, chosen)} type={chosen} range={rangeName} {when} {against} />
      {#if stats.days.length}<Days {stats} range={gridRange(choice, day)} last365={choice === "all"} />{/if}
      <Highlights {stats} {list} />
      {#if list.length}
        <div class="charts">
          <div><Content {list} /></div>
          <div><Interests {list} /></div>
        </div>
      {/if}
      <Time {list} />
      <Story months={stats.months} {works} byYear={stats.by_year} />
      <Leaders people={stats.people} {list} />
      {#if stats.days.length || stats.when.flat().some(Boolean) || stats.months.some((b) => b.works.length)}
        <section aria-labelledby="stats-activity">
          <h2 id="stats-activity">{t.stats.activity}</h2>
          <div class="charts">
            <div><Trends {stats} last365={choice === "all"} /></div>
            {#if stats.finished_by_type.length > 1}<div><Overview {stats} {works} /></div>{/if}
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
            <div><Beside {list} /></div>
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
          <!-- Of the whole list, whatever the time range. -->
          <div><Seasons seasons={stats.seasons} {works} /></div>
          <div><Pairs links={stats.links} {works} type={chosen} /></div>
        </div>
      </section>
    {/if}
  </div>
{/if}
<TipBubble />

<style>
  header{display:flex;align-items:flex-start;gap:20px;margin-bottom:24px}
  .opening{flex:1;min-width:0;display:grid;gap:8px;container-type:inline-size}
  /* One line: as large as its number of letters (--n) lets it be. Only a very narrow window breaks it. */
  .big{font:600 clamp(1.3em,calc(185cqi/var(--n)),3.43em)/1.1 var(--num);letter-spacing:-.02em;text-wrap:balance}
  .big em{font-style:normal;font-weight:800;color:var(--pop)}
  .then{display:flex;gap:9px;align-items:center;color:var(--dim)}
  .then :global(svg.ic){flex:none;width:1.2em;height:1.2em;color:var(--pop)}
  /* The charts wear the accent; the third color is left for the hours, the works and the days. */
  .blocks{--ramp-1:color-mix(in srgb,var(--accent) 34%,var(--panel));--ramp-2:color-mix(in srgb,var(--accent) 56%,var(--panel));--ramp-3:color-mix(in srgb,var(--accent) 80%,var(--panel));--ramp-4:var(--accent);display:grid;grid-template-columns:minmax(0,1fr);gap:calc(32px*var(--space))}
  /* Two charts side by side while each has the room, and one with nobody beside it takes the whole row. */
  .charts{display:flex;flex-wrap:wrap;gap:12px}
  .charts>div{flex:1 1 460px;min-width:0;display:grid;grid-template-columns:minmax(0,1fr)}
  .charts>div:empty{display:none}
  .charts>.wide{flex-basis:100%}
  /* What is an Estimate, in every chart of time. */
  .blocks :global(i.guess){background:repeating-linear-gradient(-45deg,var(--c,var(--ramp-3)) 0 2px,color-mix(in srgb,var(--c,var(--accent)) 34%,var(--panel)) 2px 5px)}
</style>
