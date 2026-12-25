<script lang="ts">
  import { workMeta } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import { app, go } from "../../lib/state.svelte";
  import { topContent, type ContentBy, type Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import { formatScore } from "../../lib/score";
  import { spentText } from "../../lib/spent";
  import type { WorkCard } from "../../lib/types";
  import Panel from "./Panel.svelte";
  import Ranks from "./Ranks.svelte";
  import Seg from "./Seg.svelte";

  let { list }: { list: Entry[] } = $props();
  const x = t.stats.content;
  const options = $derived((Object.entries(x.by) as [ContentBy, string][]).filter(([by]) => topContent(list, by, 1).length));
  let choice = $state<ContentBy>("score");
  const by = $derived(options.some(([key]) => key === choice) ? choice : options[0]?.[0] ?? "days");
  const say = (v: number, e: Entry) => (by === "score" ? formatScore(v, app.settings.score_format) : by === "time" ? spentText({ minutes: e.minutes ?? 0, estimated: e.estimated }, app.settings) : t.stats.numbers.days(v));
  const ranks = $derived.by(() => {
    const top = topContent(list, by);
    return top.map(({ work, value }) => ({ key: String(work.id), title: work.title, note: workMeta(work), value: say(value, list.find((e) => e.work === work)!), part: by === "score" ? value : (100 * value) / top[0].value, item: work }));
  });
</script>

{#snippet pic(work: WorkCard)}<Cover {work} thumb />{/snippet}

{#if options.length}
  <Panel icon="trophy" hue={4} title={x.title} hint={x.hint[by]}>
    {#snippet tools()}{#if options.length > 1}<Seg label={x.order} {options} bind:value={() => by, (v) => (choice = v)} />{/if}{/snippet}
    <Ranks {ranks} {pic} onpick={(r) => go({ screen: "work", id: r.item.id })} />
  </Panel>
{/if}
