<script lang="ts">
  import Cover from "../../lib/parts/Cover.svelte";
  import { topInterests, type Entry, type Interest, type InterestBy } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import Covers from "./Covers.svelte";
  import Panel from "./Panel.svelte";
  import Ranks from "./Ranks.svelte";
  import Seg from "./Seg.svelte";

  let { list }: { list: Entry[] } = $props();
  const x = t.stats.interests;
  // With one type chosen, all are of that type.
  const options = $derived((Object.entries(x.by) as [InterestBy, string][]).filter(([by]) => topInterests(list, by, 2).length > (by === "types" ? 1 : 0)));
  let choice = $state<InterestBy>("topics");
  const by = $derived(options.some(([key]) => key === choice) ? choice : options[0]?.[0] ?? "topics");
  let open = $state<string | null>(null);
  const ranks = $derived(topInterests(list, by).map((item) => ({ key: `${by}/${item.name}`, title: t.stats.interest(by, item.name), note: t.stats.works(item.works.length), value: t.stats.numbers.percent(Math.round(item.share)), part: item.share, item })));
</script>

{#snippet pic(item: Interest)}<Cover work={item.works[0]} thumb />{/snippet}
{#snippet more(item: Interest)}<Covers works={item.works} />{/snippet}

{#if options.length}
  <Panel icon="pulse" hue={7} title={x.title} hint={x.hint}>
    {#snippet tools()}{#if options.length > 1}<Seg label={x.order} {options} bind:value={() => by, (v) => (choice = v)} />{/if}{/snippet}
    <Ranks {ranks} {pic} {more} {open} onpick={(r) => (open = open === r.key ? null : r.key)} />
  </Panel>
{/if}
