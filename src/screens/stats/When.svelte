<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { heat } from "../../lib/stats";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";
  import { byStep, rove } from "../../lib/roving";

  let { stats }: { stats: Stats } = $props();
  const w = t.stats.when;
  const order = $derived(Array.from({ length: 7 }, (_, i) => (app.settings.week_start + i) % 7));
  const max = $derived(Math.max(1, ...stats.when.flat()));
  const top = $derived.by(() => {
    let best = { day: 0, hour: 0, n: 0 };
    stats.when.forEach((row, day) => row.forEach((n, hour) => n > best.n && (best = { day, hour, n })));
    return best;
  });
  // Left and right are the hour before and after, up and down the same hour of the day before and after.
  let cur = $state(0);
</script>

<Panel icon="clock" hue={7} title={w.title} hint={w.hint} summary={w.summary(w.weekdays[top.day], top.hour, top.n)}>
  <div class="scroll">
    <div class="grid" role="group" aria-label={w.title} use:rove={{ move: byStep(1, 24), set: (i) => (cur = i) }}>
      <span></span>
      {#each Array.from({ length: 24 }, (_, h) => h) as h (h)}<span class="h dim">{h % 6 === 0 ? h : ""}</span>{/each}
      {#each order as day, row (day)}
        <span class="d dim">{w.weekdays[day].slice(0, 3)}</span>
        {#each stats.when[day] as n, hour (hour)}
          <Mark label={w.tip(w.weekdays[day], hour, n)} tab={row * 24 + hour === cur ? 0 : -1} i={row * 24 + hour} class={n ? `l${heat(n, max)}` : "z"} />
        {/each}
      {/each}
    </div>
  </div>
</Panel>

<style>
  .scroll{overflow-x:auto;padding:3px 3px 6px}
  .grid{display:grid;grid-template-columns:34px repeat(24,minmax(10px,20px));gap:3px;align-items:center}
  .h,.d{font-size:max(12px,.78em)}
  .grid :global(.m){display:block;aspect-ratio:1;border-radius:3px;background:var(--raise)}
  .grid :global(.l1){background:var(--ramp-1)}
  .grid :global(.l2){background:var(--ramp-2)}
  .grid :global(.l3){background:var(--ramp-3)}
  .grid :global(.l4){background:var(--ramp-4)}
</style>
