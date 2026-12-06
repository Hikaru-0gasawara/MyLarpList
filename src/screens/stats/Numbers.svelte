<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const n = $derived(stats.numbers);
  const s = t.stats.numbers;
  const score = (v: number) => scoreText(Math.round(v), app.settings);
  const tiles = $derived(
    [
      { name: s.finished, value: String(n.finished), before: n.finished_before === null ? null : s.before(String(n.finished_before)) },
      { name: s.average, value: n.average === null ? null : score(n.average), before: n.average_before === null ? null : s.before(score(n.average_before)) },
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
  dl{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:16px;margin:0}
  div{display:grid;gap:2px;align-content:start}
  dt{font-size:.86em}
  dd{margin:0;font-size:1.5em;font-weight:700;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
</style>
