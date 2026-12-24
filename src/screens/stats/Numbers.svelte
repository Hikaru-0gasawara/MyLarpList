<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";

  // One small card for each number. `against` names the year before: "2025". `empty`: nothing in the period, so only what the pile says today.
  let { stats, against, empty }: { stats: Stats; against: string; empty: boolean } = $props();
  const id = $props.id();
  const n = $derived(stats.numbers);
  const s = t.stats.numbers;
  const score = (v: number) => scoreText(Math.round(v), app.settings);
  const change = (now: number, before: number | null, amount = (d: number) => String(d)) => (before === null ? null : s.change(Math.sign(now - before), amount(Math.abs(now - before)), against));
  // The average moves in points of 100; in tens it is written with a decimal.
  const points = (d: number) => (app.settings.score_format === "ten" ? (d / 10).toFixed(1) : String(d));
  // `hue`: one of the colors of the charts, only to tell the cards apart at a glance.
  type Tile = { icon: IconName; hue: number; name: string; value: string | null; note: string | null };
  const p = $derived(stats.pile);
  const period = $derived<Tile[]>([
    { icon: "check", hue: 6, name: s.finished, value: String(n.finished), note: change(n.finished, n.finished_before) },
    { icon: "star", hue: 4, name: s.average, value: n.average === null ? null : score(n.average), note: n.average === null ? null : change(Math.round(n.average), n.average_before === null ? null : Math.round(n.average_before), points) },
    { icon: "calendar", hue: 3, name: s.activeDays, value: String(n.active_days), note: null },
    { icon: "flame", hue: 2, name: s.streak, value: s.days(n.streak), note: null },
    { icon: "trophy", hue: 5, name: s.bestStreak, value: s.days(n.best_streak), note: null },
    { icon: "statistics", hue: 1, name: s.busiest, value: n.busiest_weekday === null ? null : t.stats.when.weekdays[n.busiest_weekday], note: null },
  ]);
  const tiles = $derived(
    ([
      ...(empty ? [] : period),
      { icon: "clock", hue: 7, name: s.clear, value: p.months_to_clear === null || !p.planned ? null : s.months(Math.max(1, Math.round(p.months_to_clear))), note: s.pace },
      { icon: "ban", hue: 8, name: s.drop, value: p.drop_rate === null ? null : s.percent(Math.round(p.drop_rate * 100)), note: s.dropOf },
    ] as Tile[]).filter((x) => x.value !== null),
  );
</script>

{#if tiles.length}
  <section aria-labelledby={id}>
    <h2 {id} class="sr">{s.title}</h2>
    <dl>
      {#each tiles as x (x.name)}
        <div class="panel" style:--h="var(--s{x.hue})">
          <Icon name={x.icon} />
          <dt class="dim">{x.name}</dt>
          <dd>{x.value}{#if x.note}<small class="dim">{x.note}</small>{/if}</dd>
        </div>
      {/each}
    </dl>
  </section>
{/if}

<style>
  dl{display:grid;grid-template-columns:repeat(auto-fit,minmax(max(190px,(100% - 36px)/4),1fr));gap:12px;margin:0}
  .panel{display:grid;grid-template-columns:auto minmax(0,1fr);gap:2px 12px;align-content:start;padding:14px 16px}
  .panel>:global(svg.ic){grid-row:1/3;width:38px;height:38px;padding:9px;border-radius:50%;color:color-mix(in srgb,var(--h) 78%,var(--ink));background:color-mix(in srgb,var(--h) 20%,transparent)}
  dt{font-size:.86em;overflow-wrap:anywhere}
  dd{margin:0;font-size:1.35em;font-weight:700;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
  small{display:block;font-size:.6em;font-weight:400}
</style>
