<script lang="ts">
  import { MONTHS } from "../../lib/dates";
  import { app } from "../../lib/state.svelte";
  import { trendOf, type TrendBy } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Columns from "./Columns.svelte";
  import Panel from "./Panel.svelte";
  import Seg from "./Seg.svelte";

  // `last365`: the days that Rust gives end there, whatever the stretch.
  let { stats, last365 }: { stats: Stats; last365: boolean } = $props();
  const x = t.stats.trends;
  let choice = $state<TrendBy>("weekdays");
  const options = $derived((Object.entries(x.by) as [TrendBy, string][]).filter(([by]) => trendOf(stats, by).some(([, n]) => n)));
  const by = $derived(options.some(([key]) => key === choice) ? choice : options[0]?.[0] ?? "weekdays");
  const rows = $derived.by(() => {
    const all = trendOf(stats, by);
    const first = app.settings.week_start;
    return by === "weekdays" ? [...all.slice(first), ...all.slice(0, first)] : all;
  });
  const long = (key: string) => (by === "months" ? `${MONTHS[Number(key.slice(5)) - 1]} ${key.slice(0, 4)}` : by === "weekdays" ? t.stats.when.weekdays[Number(key)] : `${key.padStart(2, "0")}:00`);
  const short = (key: string) => (by === "months" ? MONTHS[Number(key.slice(5)) - 1] : by === "weekdays" ? long(key).slice(0, 3) : Number(key) % 6 ? "" : key);
  const best = $derived(rows.reduce((a, b) => (b[1] > a[1] ? b : a), rows[0]));
</script>

{#if options.length}
  <Panel icon="statistics" hue={3} title={x.title} hint={by === "hours" ? x.hintHours : last365 ? x.hint365 : x.hint} summary={x.summary(long(best[0]), best[1])}>
    {#snippet tools()}{#if options.length > 1}<Seg label={x.order} {options} bind:value={() => by, (v) => (choice = v)} />{/if}{/snippet}
    <Columns label={x.title} cols={rows.map(([key, n]) => ({ key, label: short(key), tip: x.tip(long(key), n), parts: [{ key, n }] }))} />
  </Panel>
{/if}
