<script lang="ts">
  import { spentText } from "../../lib/spent";
  import { app } from "../../lib/state.svelte";
  import { timeBy, timeOf, type Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { MediaType, Spent } from "../../lib/types";
  import Bars from "./Bars.svelte";
  import Panel from "./Panel.svelte";
  import Seg from "./Seg.svelte";

  // Where the time went. What is known and what is an Estimate are never one number without saying so.
  let { list }: { list: Entry[] } = $props();
  const x = t.stats.time;
  const say = (s: Spent) => spentText(s, app.settings);
  const all = $derived(timeOf(list));
  const options = $derived((Object.entries(x.by) as [keyof typeof x.by, string][]).filter(([by]) => timeBy(list, by, 1).length));
  let choice = $state<keyof typeof x.by>("types");
  const by = $derived(options.some(([key]) => key === choice) ? choice : "types");
  const rows = $derived(
    timeBy(list, by).map((r) => {
      const label = by === "types" ? t.types[r.name as MediaType].many : r.name;
      return { key: r.name, label, value: r.minutes, guess: r.estimated, text: say(r), tip: x.tip(label, say(r)) };
    }),
  );
</script>

{#if rows.length}
  <Panel icon="clock" hue={6} title={x.title} hint={x.hint} summary={x.summary(rows[0].label, rows[0].text)}>
    {#snippet tools()}{#if options.length > 1}<Seg label={x.order} {options} bind:value={() => by, (v) => (choice = v)} />{/if}{/snippet}
    <div class="body">
      <div class="total">
        <p class="sum">{say(all)}</p>
        {#if all.minutes && all.estimated}
          <p class="dim"><i></i>{x.known(say({ ...all, estimated: 0 }))}</p>
          <p class="dim"><i class="guess"></i>{x.guessed(say({ ...all, minutes: 0 }))}</p>
        {/if}
      </div>
      <div class="rows">
        <Bars {rows} />
        {#if by === "topics"}<p class="dim">{x.topics}</p>{/if}
      </div>
    </div>
  </Panel>
{/if}

<style>
  .body{display:flex;flex-wrap:wrap;gap:16px 32px;align-items:center}
  .total{flex:0 1 13em;display:grid;gap:4px}
  .total p:not(.sum){display:flex;gap:8px;align-items:center;font-size:.9em}
  .sum{font:700 2em/1.15 var(--num);letter-spacing:-.02em;margin-bottom:4px;text-wrap:balance}
  i{flex:none;width:.9em;height:.9em;border-radius:3px}
  i:not(.guess){background:var(--ramp-3)}
  .rows{flex:1 1 24em;min-width:0;display:grid;gap:12px}
  .rows p{font-size:.86em}
</style>
