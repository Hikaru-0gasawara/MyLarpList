<script lang="ts">
  import { dailyText, spentText } from "../../lib/spent";
  import { app } from "../../lib/state.svelte";
  import { hueOfType, timeBy, timeOf, type Entry, type InterestBy } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { MediaType, Spent } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import ByInterest from "./ByInterest.svelte";

  // The time of an average day, and where it goes. A work with no date is of no day, so it is told and not counted.
  let { list, days }: { list: Entry[]; days: number } = $props();
  const x = t.stats.daily;
  const n = t.stats.numbers;
  const dated = $derived(list.filter((e) => e.days));
  const left = $derived(list.filter((e) => !e.days && (e.minutes || e.estimated)).length);
  const all = $derived(timeOf(dated));
  const sum = (s: Spent) => s.minutes + s.estimated;
  const say = (s: Spent) => spentText(s, app.settings);
  const daily = (s: Spent) => dailyText(s, days, app.settings);
  const share = (s: Spent) => n.percent(Math.round((100 * sum(s)) / sum(all)));
  const types = $derived(
    timeBy(dated, "types").map((r) => {
      const label = t.types[r.name as MediaType].many;
      return { key: r.name, label, value: r.minutes, guess: r.estimated, color: hueOfType(r.name as MediaType), text: x.row(say(r), share(r)), tip: t.stats.time.tip(label, x.aDay(daily(r))), daily: daily(r) };
    }),
  );
  const rowsOf = (by: InterestBy) => {
    const rows = timeBy(dated, by);
    return rows.map((r) => ({ name: r.name, works: r.works, note: x.note(share(r), daily(r)), value: say(r), part: (100 * sum(r)) / sum(rows[0]) }));
  };
</script>

<p class="big">{x.aDay(daily(all))}</p>
<p>{x.total(say(all), n.days(days))}{#if types.length > 1}{" "}{x.lead(types[0].label, types[0].daily)}{/if}</p>
{#if left}<p class="dim">{x.left(left)}</p>{/if}
{#if types.length > 1}
  <h3>{x.types}</h3>
  <Bars rows={types} />
{/if}
<ByInterest title={x.where} kinds={["topics", "makers", "decades"]} {rowsOf} />
