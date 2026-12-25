<script lang="ts">
  import { formatDay, MONTHS } from "../../lib/dates";
  import { app, go } from "../../lib/state.svelte";
  import { monthlyMeans, spread } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Panel from "./Panel.svelte";
  import ScoreChart from "./ScoreChart.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.timeline;
  const all = $derived(stats.timeline);
  const at = $derived(spread(all[0].on, all[all.length - 1].on));
  const day = (d: string) => formatDay(d, app.settings);
  const dots = $derived(all.map((d) => ({ key: d.id, x: at.of(d.on), score: d.score, text: x.tip(d.title, scoreText(d.score, app.settings), day(d.on)) })));
  const line = $derived(monthlyMeans(all, stats.by_year).map(([on, mean]): [number, number] => [at.of(on), mean]));
  const ticks = $derived(at.ticks.map((d) => ({ x: at.of(d), text: `${MONTHS[Number(d.slice(5, 7)) - 1]} ${d.slice(2, 4)}` })).filter((k, i, list) => k.text !== list[i - 1]?.text));
</script>

<Panel icon="pulse" hue={1} title={x.title} hint={stats.by_year ? x.hintYears : x.hint} summary={x.summary(all.length, day(all[0].on), day(all[all.length - 1].on))}>
  <ScoreChart label={x.title} {dots} lines={line.length > 1 ? [line] : []} {ticks} onpick={(id) => go({ screen: "work", id: Number(id) })} />
</Panel>
