<script lang="ts">
  import { STATUSES } from "../../lib/library";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.pile;
  const p = $derived(stats.pile);
  const n = t.stats.numbers;
  const more = $derived([
    p.months_to_clear === null || !p.planned ? null : { name: n.clear, value: n.months(Math.max(1, Math.round(p.months_to_clear))), note: n.pace },
    p.drop_rate === null ? null : { name: n.drop, value: n.percent(Math.round(p.drop_rate * 100)), note: n.dropOf },
  ].filter((m) => m !== null));
  const rows = $derived(STATUSES.map((s) => ({ key: s, label: t.status[s], value: p[s], tip: x.tip(t.status[s], p[s]) })));
</script>

<Panel icon="collections" hue={7} title={x.title} hint={x.hint} summary={x.summary(p.planned, p.in_progress)}>
  <Bars {rows} />
  {#if more.length}
    <dl>{#each more as m (m.name)}<div><dt class="dim">{m.name}</dt><dd>{m.value} <span class="dim">{m.note}</span></dd></div>{/each}</dl>
  {/if}
</Panel>

<style>
  dl{display:grid;gap:10px;margin:16px 0 0;padding-top:14px;border-top:1px solid var(--line)}
  dl div{display:grid;grid-template-columns:minmax(90px,160px) minmax(0,1fr);gap:12px;align-items:baseline}
  dd{margin:0;font-weight:700;font-variant-numeric:tabular-nums}
  dd span{font-weight:400;font-size:.9em}
</style>
