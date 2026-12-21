<script lang="ts">
  import { STATUSES } from "../../lib/library";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.pile;
  const p = $derived(stats.pile);
  const rows = $derived(STATUSES.map((s) => ({ key: s, label: t.status[s], value: p[s], tip: x.tip(t.status[s], p[s]) })));
</script>

<Panel title={x.title} hint={x.hint} summary={x.summary(p.planned, p.in_progress)}>
  <Bars {rows} />
</Panel>
