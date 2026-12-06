<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Panel from "./Panel.svelte";

  // `against` names the year before: "2025".
  let { stats, against }: { stats: Stats; against: string } = $props();
  const n = $derived(stats.numbers);
  const s = t.stats.numbers;
  const score = (v: number) => scoreText(Math.round(v), app.settings);
  const change = (now: number, before: number | null, amount = (d: number) => String(d)) => (before === null ? null : s.change(Math.sign(now - before), amount(Math.abs(now - before)), against));
  // The average moves in points of 100; in tens it is written with a decimal.
  const points = (d: number) => (app.settings.score_format === "ten" ? (d / 10).toFixed(1) : String(d));
  const tiles = $derived(
    [
      { name: s.finished, value: String(n.finished), before: change(n.finished, n.finished_before) },
      { name: s.average, value: n.average === null ? null : score(n.average), before: n.average === null ? null : change(Math.round(n.average), n.average_before === null ? null : Math.round(n.average_before), points) },
      { name: s.activeDays, value: String(n.active_days), before: null },
      { name: s.streak, value: s.days(n.streak), before: null },
      { name: s.bestStreak, value: s.days(n.best_streak), before: null },
      { name: s.busiest, value: n.busiest_weekday === null ? null : t.stats.when.weekdays[n.busiest_weekday], before: null },
    ].filter((x) => x.value !== null),
  );
</script>

<Panel title={s.title} hint={s.hint}>
  <dl>
    {#each tiles as x (x.name)}
      <div>
        <dt class="dim">{x.name}</dt>
        <dd>{x.value}</dd>
        {#if x.before}<small class="dim">{x.before}</small>{/if}
      </div>
    {/each}
  </dl>
</Panel>

<style>
  dl{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px;margin:0}
  @media (max-width:720px){dl{grid-template-columns:1fr}}
  div{display:grid;gap:2px;align-content:start}
  dt{font-size:.86em}
  dd{margin:0;font-size:1.5em;font-weight:700;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
</style>
