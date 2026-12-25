<script lang="ts">
  import { formatDay, MONTHS } from "../../lib/dates";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { sized } from "../../lib/sized";
  import { addDays, levelOf } from "../../lib/stats";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { tipOf } from "./tip.svelte";

  let { stats, range, last365 }: { stats: Stats; range: [string, string]; last365: boolean } = $props();
  const d = t.stats.days;
  const counts = $derived(new Map(stats.days));
  const between = (from: string, to: string) => {
    const out: string[] = [];
    for (let day = from; day <= to && out.length < 400; day = addDays(day, 1)) out.push(day);
    return out;
  };
  const days = $derived(between(...range));
  // A year that is not over shows the days to come too, empty, so that the grid has the same width all year.
  const later = $derived(range[0].endsWith("-01-01") ? between(addDays(range[1], 1), `${range[0].slice(0, 4)}-12-31`) : []);
  // The first day sits on the row of its weekday, so every column is a week that starts on `week_start`. The names of the months have the row above.
  const offset = $derived((new Date(`${range[0]}T00:00:00Z`).getUTCDay() - app.settings.week_start + 7) % 7);
  const column = (i: number) => Math.floor((offset + i) / 7) + 1;
  const place = (i: number) => `${((offset + i) % 7) + 2} / ${column(i)}`;
  // A month is named over its first whole week, when there is room for the name before the end.
  const months = $derived([...days, ...later].flatMap((day, i, all) => (day.endsWith("-01") && column(all.length - 1) - column(i) > 1 ? [{ name: MONTHS[Number(day.slice(5, 7)) - 1], at: column(i) + ((offset + i) % 7 ? 1 : 0) }] : [])));
  /** Where the year does not fit, it opens on today. */
  let put = 0;
  const atToday = (el: HTMLElement) => {
    el.scrollLeft = (el.scrollWidth * column(days.length)) / column(days.length + later.length) - el.clientWidth;
    put = el.scrollLeft;
  };
  /** In a window of another size too, unless the person went to another month. */
  const stay = (el: HTMLElement) => void (Math.abs(el.scrollLeft - Math.min(put, el.scrollWidth - el.clientWidth)) < 2 && atToday(el));
  // The arrows follow the grid: up and down are the day before and after, left and right a week.
  let cur = $state(0);
  const stop = (i: number) => (i === Math.min(cur, days.length - 1) ? 0 : -1);
</script>

<Panel icon="flame" hue={2} title={d.title} hint={last365 ? d.hintAll : d.hint} summary={d.summary(counts.size, days.length)}>
  <div class="scroll" {@attach atToday} {@attach sized(stay)}>
    <div class="grid" role="group" aria-label={d.title} use:rove={{ move: byStep(7, 1), set: (i) => (cur = i) }}>
      {#each months as m (m.at)}<span class="month dim" aria-hidden="true" style:grid-area="1 / {m.at}">{m.name}</span>{/each}
      {#each days as day, i (day)}
        {@const n = counts.get(day) ?? 0}
        {@const text = n ? d.tip(formatDay(day, app.settings), n) : d.none(formatDay(day, app.settings))}
        {#if n}
          <button class="day l{levelOf(n)}" style:grid-area={place(i)} tabindex={stop(i)} data-i={i} aria-label={text} onclick={() => go({ screen: "journal", day })} {...tipOf(text)}></button>
        {:else}
          <span class="day" style:grid-area={place(i)}><Mark label={text} tab={stop(i)} {i} class="zero" /></span>
        {/if}
      {/each}
      {#each later as day, i (day)}<span class="day later" style:grid-area={place(days.length + i)}></span>{/each}
    </div>
  </div>
  <p class="key dim" aria-hidden="true">{d.less}<i class="day"></i><i class="day l1"></i><i class="day l2"></i><i class="day l3"></i><i class="day l4"></i>{d.more}</p>
</Panel>

<style>
  /* The days wear the third color of the theme: they are what the page is opened for. */
  .scroll,.key{--ramp-1:color-mix(in srgb,var(--pop) 34%,var(--panel));--ramp-2:color-mix(in srgb,var(--pop) 56%,var(--panel));--ramp-3:color-mix(in srgb,var(--pop) 78%,var(--panel));--ramp-4:var(--pop)}
  .scroll{overflow-x:auto;padding:3px 3px 6px}
  .grid{display:grid;grid-template-rows:auto;grid-auto-rows:auto;grid-auto-columns:minmax(12px,1fr);gap:3px;max-width:88em}
  .month{height:1.5em;font-size:.86em;white-space:nowrap;width:0} /* it stands over the weeks after its own, and makes none of them wider */
  .day{display:block;aspect-ratio:1;border-radius:3px;padding:0;border:0;background:var(--raise)}
  .day :global(.zero){display:block;width:100%;height:100%;border-radius:3px}
  .later{background:color-mix(in srgb,var(--raise) 45%,transparent)}
  .l1{background:var(--ramp-1)}
  .l2{background:var(--ramp-2)}
  .l3{background:var(--ramp-3)}
  .l4{background:var(--ramp-4)}
  .key{display:flex;align-items:center;justify-content:flex-end;gap:4px;margin-top:8px;font-size:.86em}
  .key i{width:12px}
  .key i:first-of-type{margin-left:4px}
  .key i:last-of-type{margin-right:4px}
</style>
