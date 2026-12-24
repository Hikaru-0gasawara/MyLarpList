<script lang="ts">
  import { TYPES } from "../../lib/library";
  import type { Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { Stats } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";
  import Seg from "./Seg.svelte";

  let { stats, list }: { stats: Stats; list: Entry[] } = $props();
  const x = t.stats.byType;
  let choice = $state<"works" | "time">("works");
  const times = $derived(TYPES.map((type) => ({ type, n: list.reduce((sum, e) => sum + (e.work.media_type === type ? (e.minutes ?? 0) : 0), 0) })).filter((r) => r.n).sort((a, b) => b.n - a.n));
  const by = $derived(times.length ? choice : "works");
  const rows = $derived(
    by === "time"
      ? times.map(({ type, n }) => ({ key: type, label: t.types[type].many, value: n, text: t.stats.time(n), tip: x.tipTime(t.types[type].many, t.stats.time(n)) }))
      : stats.finished_by_type.map(([type, n]) => ({ key: type, label: t.types[type].many, value: n, text: String(n), tip: x.tip(t.types[type].many, n) })),
  );
</script>

<Panel icon="all" hue={3} title={x.title} hint={by === "time" ? x.hintTime : x.hint} summary={by === "time" ? undefined : x.summary(rows[0].label, rows[0].value)}>
  {#snippet tools()}{#if times.length}<Seg label={x.order} options={Object.entries(x.by) as ["works" | "time", string][]} bind:value={() => by, (v) => (choice = v)} />{/if}{/snippet}
  <Bars {rows} />
</Panel>
