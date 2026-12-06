<script lang="ts">
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.byType;
  const rows = $derived(stats.finished_by_type.map(([type, n]) => ({ key: type, label: t.types[type].many, value: n, tip: x.tip(t.types[type].many, n) })));
</script>

<Panel title={x.title} hint={x.hint} summary={x.summary(rows[0].label, rows[0].value)}>
  <Bars {rows} />
</Panel>
