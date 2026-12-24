<script lang="ts">
  import { MONTHS } from "../../lib/dates";
  import { TYPES } from "../../lib/library";
  import { hueOfType } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { MediaType, Stats, WorkCard } from "../../lib/types";
  import Columns from "./Columns.svelte";
  import Panel from "./Panel.svelte";

  // What was finished in each month, or year, by type. The names and the counts under it say the same without the colors.
  let { stats, works }: { stats: Stats; works: WorkCard[] } = $props();
  const x = t.stats.overview;
  const type = $derived(new Map(works.map((w) => [w.id, w.media_type])));
  const name = (start: string) => (stats.by_year ? start.slice(0, 4) : `${MONTHS[Number(start.slice(5, 7)) - 1]} ${start.slice(0, 4)}`);
  const cols = $derived(
    stats.months.map((m) => {
      const parts = TYPES.map((of) => ({ of, n: m.works.filter(([id]) => type.get(id) === of).length })).filter((p) => p.n);
      const said = parts.map((p): [MediaType, number] => [p.of, p.n]);
      return { key: m.start, label: stats.by_year ? m.start.slice(0, 4) : MONTHS[Number(m.start.slice(5, 7)) - 1], tip: x.tip(name(m.start), said, t.types), parts: parts.map((p) => ({ key: p.of, n: p.n, color: hueOfType(p.of) })) };
    }),
  );
  const legend = $derived([...stats.finished_by_type].sort((a, b) => TYPES.indexOf(a[0]) - TYPES.indexOf(b[0])));
</script>

<Panel icon="table" hue={1} title={x.title} hint={stats.by_year ? x.hintYears : x.hint}>
  <Columns label={x.title} {cols} />
  <ul>{#each legend as [of, n] (of)}<li><i style:background={hueOfType(of)}></i>{t.types[of].many} <b>{n}</b></li>{/each}</ul>
</Panel>

<style>
  ul{list-style:none;margin:8px 0 0;padding:0;display:flex;flex-wrap:wrap;gap:4px 16px;font-size:.92em}
  li{display:inline-flex;align-items:center;gap:7px}
  i{width:.8em;height:.8em;border-radius:3px}
  b{font-variant-numeric:tabular-nums}
</style>
