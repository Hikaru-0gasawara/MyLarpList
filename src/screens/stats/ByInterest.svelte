<script lang="ts">
  import Cover from "../../lib/parts/Cover.svelte";
  import type { InterestBy } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { WorkCard } from "../../lib/types";
  import Covers from "./Covers.svelte";
  import Ranks from "./Ranks.svelte";
  import Seg from "./Seg.svelte";

  // What leads among the topics, the makers, the types or the decades, inside a window. A line opens to show its works.
  type Row = { name: string; works: WorkCard[]; note: string; value: string; part: number };
  let { title, kinds, rowsOf }: { title: string; kinds: InterestBy[]; rowsOf: (by: InterestBy) => Row[] } = $props();
  const x = t.stats.interests;
  // With one type chosen, all are of that type.
  const options = $derived(kinds.filter((by) => rowsOf(by).length > (by === "types" ? 1 : 0)).map((by): [InterestBy, string] => [by, x.by[by]]));
  let choice = $state<InterestBy>("topics");
  const by = $derived(options.some(([key]) => key === choice) ? choice : options[0]?.[0] ?? "topics");
  let open = $state<string | null>(null);
  const ranks = $derived(rowsOf(by).map((item) => ({ ...item, key: `${by}/${item.name}`, title: t.stats.interest(by, item.name), item })));
</script>

{#snippet pic(item: Row)}<Cover work={item.works[0]} thumb />{/snippet}
{#snippet more(item: Row)}<Covers works={item.works} />{/snippet}

{#if options.length}
  <div class="row">
    <h3>{title}</h3>
    {#if options.length > 1}<Seg label={x.order} {options} bind:value={() => by, (v) => (choice = v)} />{/if}
  </div>
  <Ranks {ranks} {pic} {more} {open} onpick={(r) => (open = open === r.key ? null : r.key)} />
{/if}

<style>
  .row{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px 16px;margin:26px 0 8px}
  .row h3{margin:0}
</style>
