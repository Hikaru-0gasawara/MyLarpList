<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { heat } from "../../lib/stats";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const w = t.stats.when;
  const order = $derived(Array.from({ length: 7 }, (_, i) => (app.settings.week_start + i) % 7));
  const max = $derived(Math.max(1, ...stats.when.flat()));
  const top = $derived.by(() => {
    let best = { day: 0, hour: 0, n: 0 };
    stats.when.forEach((row, day) => row.forEach((n, hour) => n > best.n && (best = { day, hour, n })));
    return best;
  });
</script>

<Panel title={w.title} hint={w.hint} summary={w.summary(w.weekdays[top.day], top.hour, top.n)}>
  <div class="scroll">
    <div class="grid">
      <span></span>
      {#each Array.from({ length: 24 }, (_, h) => h) as h (h)}<span class="h dim">{h % 6 === 0 ? h : ""}</span>{/each}
      {#each order as day (day)}
        <span class="d dim">{w.weekdays[day].slice(0, 3)}</span>
        {#each stats.when[day] as n, hour (hour)}
          <Mark label={w.tip(w.weekdays[day], hour, n)} focusable={n > 0} class={n ? `l${heat(n, max)}` : "z"} />
        {/each}
      {/each}
    </div>
  </div>
</Panel>

<style>
  .scroll{overflow-x:auto;padding-bottom:6px}
  .grid{display:grid;grid-template-columns:34px repeat(24,16px);gap:3px;width:max-content;align-items:center;--a1:35%;--a2:55%;--a3:78%;--a4:100%}
  :global([data-theme=light]) .grid{--a1:50%;--a2:67%;--a3:83%}
  .h,.d{font-size:.78em}
  .grid :global(.m){display:block;width:16px;height:16px;border-radius:3px;background:var(--raise)}
  .grid :global(.l1){background:color-mix(in srgb,var(--accent) var(--a1),var(--panel))}
  .grid :global(.l2){background:color-mix(in srgb,var(--accent) var(--a2),var(--panel))}
  .grid :global(.l3){background:color-mix(in srgb,var(--accent) var(--a3),var(--panel))}
  .grid :global(.l4){background:color-mix(in srgb,var(--accent) var(--a4),var(--panel))}
</style>
