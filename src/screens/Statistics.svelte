<script lang="ts">
  import * as api from "../lib/api";
  import { today } from "../lib/dates";
  import { onTypes } from "../lib/library";
  import { gridRange, periodOf } from "../lib/stats";
  import { app, fail, inOrder } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType, Stats } from "../lib/types";
  import ByType from "./stats/ByType.svelte";
  import Days from "./stats/Days.svelte";
  import Highlights from "./stats/Highlights.svelte";
  import Months from "./stats/Months.svelte";
  import Numbers from "./stats/Numbers.svelte";
  import Pile from "./stats/Pile.svelte";
  import ScoreGroups from "./stats/ScoreGroups.svelte";
  import Tiers from "./stats/Tiers.svelte";
  import TipBubble from "./stats/TipBubble.svelte";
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
</script>

<h1>{t.pages.statistics}</h1>

<div class="tools">
  <label>
    <span>{t.stats.period}</span>
    <select bind:value={choice}>
      <option value="this_year">{t.stats.periods.this_year}</option>
      <option value="last_12">{t.stats.periods.last_12}</option>
      {#each years as y (y)}<option value="y:{y}">{y}</option>{/each}
      <option value="all">{t.stats.periods.all}</option>
    </select>
  </label>
  <label>
    <span>{t.stats.type}</span>
    <select bind:value={() => chosen, (v) => (type = v)}>
      <option value="all">{t.types.all.many}</option>
      {#each types as x (x)}<option value={x}>{t.types[x].many}</option>{/each}
    </select>
  </label>
</div>

{#if !stats}
  <p class="dim" role="status">{failed ? t.stats.failed : t.stats.loading}</p>
{:else}
  <div class="blocks">
    {#if empty}
      <p class="empty-line">{t.stats.nothing}</p>
    {:else}
      {#if stats.finished_by_type.length}<p class="opening">{t.stats.opening(stats.finished_by_type, when, t.types)}</p>{/if}
      <Numbers {stats} {against} />
      {#if Object.values(stats.highlights).some(Boolean)}<Highlights {stats} />{/if}
      {#if stats.days.length}<Days {stats} range={gridRange(choice, day)} last365={choice === "all"} />{/if}
      {#if stats.months.some((b) => b.works.length)}<Months {stats} />{/if}
      {#if stats.when.flat().some(Boolean)}<When {stats} />{/if}
      {#if stats.scores.some(Boolean)}
        <Tiers {stats} />
        <ScoreGroups {stats} />
      {/if}
      {#if stats.finished_by_type.length}<ByType {stats} />{/if}
    {/if}
    {#if stats.pile.planned + stats.pile.in_progress + stats.pile.finished + stats.pile.dropped}<Pile {stats} />{/if}
  </div>
{/if}
<TipBubble />

<style>
  .tools{display:flex;gap:16px;flex-wrap:wrap;margin-bottom:16px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  .blocks{display:grid;gap:16px}
  .opening{margin:0;font-size:1.25em;font-weight:600}
  .empty-line{margin:0;color:var(--dim)}
</style>
