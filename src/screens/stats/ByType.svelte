<script lang="ts">
  import { KINDS } from "../../lib/library";
  import type { Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";

  let { stats, list }: { stats: Stats; list: Entry[] } = $props();
  const x = t.stats.byType;
  const rows = $derived(stats.finished_by_type.map(([type, n]) => ({ key: type, label: t.types[type].many, value: n, tip: x.tip(t.types[type].many, n) })));
  // What was read is counted in what each type has, and never added together.
  const read = $derived((["page", "chapter", "issue"] as const).flatMap((unit) => {
    const n = list.reduce((sum, e) => sum + (KINDS[e.work.media_type].unit === unit ? e.done : 0), 0);
    return n ? [t.units[unit](n)] : [];
  }));
</script>

<Panel icon="all" hue={3} title={x.title} hint={x.hint} summary={x.summary(rows[0].label, rows[0].value)}>
  <Bars {rows} />
  {#if read.length}<p class="dim">{x.read(read)}</p>{/if}
</Panel>

<style>
  p{margin:14px 0 0}
</style>
