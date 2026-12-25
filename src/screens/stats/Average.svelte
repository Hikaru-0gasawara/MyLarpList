<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { scoreBy, scoreSteps, type InterestBy } from "../../lib/stats";
  import { formatScore } from "../../lib/score";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { Stats, WorkCard } from "../../lib/types";
  import ByInterest from "./ByInterest.svelte";
  import Columns from "./Columns.svelte";

  let { stats, works, against }: { stats: Stats; works: WorkCard[]; against: string } = $props();
  const x = t.stats.average;
  const f = $derived(app.settings.score_format);
  const average = $derived(Math.round(stats.numbers.average ?? 0));
  const before = $derived(stats.numbers.average_before);
  // The average moves in points of 100; in tens it is written with a decimal.
  const change = $derived.by(() => {
    if (before === null) return "";
    const by = average - Math.round(before);
    return t.stats.numbers.change(Math.sign(by), f === "ten" ? (Math.abs(by) / 10).toFixed(1) : String(Math.abs(by)), against);
  });
  const scored = $derived(new Set(stats.scored));
  const mine = $derived(works.filter((w) => scored.has(w.id) && w.score !== null));
  const cols = $derived(scoreSteps(stats.scores, f).map((c) => ({ key: String(c.from), label: c.label, tip: x.tip(c.name, c.n), parts: [{ key: "n", n: c.n }] })));
  const rowsOf = (by: InterestBy) => scoreBy(mine, by).map((r) => ({ name: r.name, works: r.works, note: t.stats.works(r.works.length), value: formatScore(Math.round(r.mean), f), part: r.mean }));
</script>

<p class="big">{scoreText(average, app.settings)}</p>
<p>{x.of(stats.scored.length)}{#if change}{" "}<span class="dim">{change}</span>{/if}</p>
<h3>{x.spread}</h3>
<Columns label={x.spread} {cols} />
<ByInterest title={x.what} kinds={["topics", "types", "makers", "decades"]} {rowsOf} />
<p class="dim least">{x.least}</p>

<style>
  .least{margin-top:12px;font-size:.86em}
</style>
