<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { addDays, levelOf } from "../../lib/stats";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";
  import { tipOf } from "./tip.svelte";

  let { stats, range, last365 }: { stats: Stats; range: [string, string]; last365: boolean } = $props();
  const d = t.stats.days;
  const counts = $derived(new Map(stats.days));
  const days = $derived.by(() => {
    const out: string[] = [];
    for (let day = range[0]; day <= range[1] && out.length < 400; day = addDays(day, 1)) out.push(day);
    return out;
  });
  // The first day sits on the row of its weekday, so every column is a week that starts on `week_start`.
  const offset = $derived((new Date(`${range[0]}T00:00:00Z`).getUTCDay() - app.settings.week_start + 7) % 7);
</script>

<Panel title={d.title} hint={last365 ? d.hintAll : d.hint} summary={d.summary(counts.size, days.length)}>
  <div class="scroll">
    <div class="grid">
      {#each days as day, i (day)}
        {@const n = counts.get(day) ?? 0}
        {@const text = n ? d.tip(formatDay(day, app.settings), n) : d.none(formatDay(day, app.settings))}
        {@const place = i === 0 ? `${offset + 1}` : undefined}
        {#if n}
          <button class="day l{levelOf(n)}" style:grid-row={place} aria-label={text} onclick={() => go({ screen: "journal", day })} {...tipOf(text)}></button>
        {:else}
          <span class="day" style:grid-row={place}><Mark label={text} focusable={false} class="empty" /></span>
        {/if}
      {/each}
    </div>
  </div>
</Panel>

<style>
  .scroll{overflow-x:auto;padding-bottom:6px}
  .grid{display:grid;grid-template-rows:repeat(7,13px);grid-auto-flow:column;grid-auto-columns:13px;gap:3px;width:max-content;--a1:35%;--a2:55%;--a3:78%;--a4:100%}
  :global([data-theme=light]) .grid{--a1:50%;--a2:67%;--a3:83%}
  .day{display:block;width:13px;height:13px;border-radius:3px;padding:0;border:0;background:var(--raise)}
  .day :global(.empty){display:block;width:100%;height:100%}
  .l1{background:color-mix(in srgb,var(--accent) var(--a1),var(--panel))}
  .l2{background:color-mix(in srgb,var(--accent) var(--a2),var(--panel))}
  .l3{background:color-mix(in srgb,var(--accent) var(--a3),var(--panel))}
  .l4{background:color-mix(in srgb,var(--accent) var(--a4),var(--panel))}
</style>
