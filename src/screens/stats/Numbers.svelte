<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";

  // Four cards of the same shape, each with its number and a line about it. `against` names the year before: "2025".
  let { stats, against }: { stats: Stats; against: string } = $props();
  const id = $props.id();
  const n = $derived(stats.numbers);
  const s = t.stats.numbers;
  const score = (v: number) => scoreText(Math.round(v), app.settings);
  const change = (now: number, before: number | null, amount = (d: number) => String(d)) => (before === null ? "" : s.change(Math.sign(now - before), amount(Math.abs(now - before)), against));
  // The average moves in points of 100; in tens it is written with a decimal.
  const points = (d: number) => (app.settings.score_format === "ten" ? (d / 10).toFixed(1) : String(d));
  // `hue`: one of the colors of the charts, only to tell the cards apart at a glance.
  type Tile = { icon: IconName; hue: number; name: string; value: string; note: string };
  const tiles = $derived<Tile[]>([
    { icon: "check", hue: 6, name: s.finished, value: n.finished.toLocaleString("en-US"), note: change(n.finished, n.finished_before) },
    { icon: "star", hue: 4, name: s.average, value: n.average === null ? "–" : score(n.average), note: n.average === null ? t.score.none : change(Math.round(n.average), n.average_before === null ? null : Math.round(n.average_before), points) },
    { icon: "calendar", hue: 1, name: s.activeDays, value: n.active_days.toLocaleString("en-US"), note: n.busiest_weekday === null ? "" : s.mostOn(t.stats.when.weekdays[n.busiest_weekday]) },
    { icon: "flame", hue: 2, name: s.streak, value: s.days(n.streak), note: s.best(s.days(n.best_streak)) },
  ]);
</script>

<section aria-labelledby={id}>
  <h2 {id} class="sr">{s.title}</h2>
  <dl>
    {#each tiles as x (x.name)}
      <div class="panel" style:--h="var(--s{x.hue})">
        <span class="badge" aria-hidden="true"><Icon name={x.icon} /></span>
        <dt class="dim">{x.name}</dt>
        <dd>{x.value}<small class="dim">{x.note}</small></dd>
      </div>
    {/each}
  </dl>
</section>

<style>
  section{container-type:inline-size}
  /* All in one line, or two and two: never three and one. */
  dl{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px;margin:0}
  @container (max-width:52em){dl{grid-template-columns:repeat(2,minmax(0,1fr))}}
  .panel{display:grid;grid-template-columns:auto minmax(0,1fr);gap:3px 14px;align-content:center;align-items:start;padding:16px}
  .badge{grid-row:1/3;align-self:center;display:grid;place-items:center;width:3em;height:3em;border-radius:50%;color:color-mix(in srgb,var(--h) 84%,var(--ink));background:color-mix(in srgb,var(--h) 24%,transparent)}
  .badge :global(svg.ic){width:1.45em;height:1.45em;stroke-width:2}
  dt{font-size:.9em;overflow-wrap:anywhere}
  dd{margin:0;font:700 1.72em/1.1 var(--num);font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
  small{display:block;min-height:1.4em;margin-top:4px;font:400 .5em/1.4 var(--font)} /* its line stays when it has nothing to say: the four numbers are level */
</style>
