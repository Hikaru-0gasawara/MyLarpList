<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import Icon from "../../lib/parts/Icon.svelte";
  import { app } from "../../lib/state.svelte";
  import { hueOfType, streakDays } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { Stats, Streak } from "../../lib/types";

  // Days in a row, of everything and of each type. The one that goes on is of now, whatever the time range; the longest is of it.
  let { stats, range }: { stats: Stats; range: string } = $props();
  const x = t.stats.streaks;
  const n = t.stats.numbers;
  const all = $derived(stats.numbers.streak);
  const latest = $derived(stats.days.at(-1)?.[0]);
  const days = (run: Streak["best"]) => n.days(streakDays(run));
  const span = (run: Streak["best"]) => (run ? x.span(formatDay(run[0], app.settings), formatDay(run[1], app.settings)) : "");
</script>

<dl class="two">
  <div><dt class="dim">{x.current}</dt><dd class="big">{days(all.current)}</dd><dd class="dim">{span(all.current) || x.none}</dd></div>
  {#if all.best}<div><dt class="dim">{x.longest} · {range}</dt><dd class="big">{days(all.best)}</dd><dd class="dim">{span(all.best)}</dd></div>{/if}
</dl>
{#if stats.numbers.active_days}
  <dl class="facts">
    <div><dt class="dim">{x.active}</dt><dd>{x.activeOf(stats.numbers.active_days, n.days(stats.numbers.days))}</dd></div>
    {#if latest}<div><dt class="dim">{x.latest}</dt><dd>{formatDay(latest, app.settings)}</dd></div>{/if}
  </dl>
{/if}
{#if stats.streaks.length > 1}
  <h3>{x.types}</h3>
  <ul>
    {#each stats.streaks as [type, s] (type)}
      <li style:--h={hueOfType(type)}>
        <Icon name={type} /><b>{t.types[type].many}</b>
        <span class:dim={!s.current}>{x.now(days(s.current))}</span>
        <span class="dim" title={span(s.best)}>{s.best ? x.best(days(s.best)) : ""}</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  dl{margin:0}
  dd{margin:0}
  .two{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:18px 24px}
  .two .big{margin:4px 0 6px}
  .facts{display:grid;gap:8px;margin-top:20px;padding-top:16px;border-top:1px solid var(--line)}
  .facts div{display:flex;justify-content:space-between;gap:16px}
  .facts dd{font-weight:600;font-variant-numeric:tabular-nums}
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:auto minmax(0,1fr) auto auto;gap:0 14px}
  li{grid-column:1/-1;display:grid;grid-template-columns:subgrid;align-items:center;padding:9px 0;border-top:1px solid var(--line);font-variant-numeric:tabular-nums}
  li:first-child{border-top:0}
  li :global(svg.ic){width:1.5em;height:1.5em;color:color-mix(in srgb,var(--h) 84%,var(--ink))}
  li span{text-align:right}
</style>
