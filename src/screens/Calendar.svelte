<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { entriesOf, icsOf, otherMonth, plus, sayWhat, sayWho, weekdayOf, weeksOf, type Entry } from "../lib/calendar";
  import { formatDay, formatTime, today } from "../lib/dates";
  import { onTypes } from "../lib/library";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import ScheduleForm from "../lib/parts/ScheduleForm.svelte";
  import ScheduleRow from "../lib/parts/ScheduleRow.svelte";
  import { app, fail, go, inOrder, notify, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CalendarDates, MediaType } from "../lib/types";

  const x = t.calendar;
  const WEEKDAYS = t.stats.when.weekdays;
  const MONTH = new Intl.DateTimeFormat("en", { month: "long", year: "numeric", timeZone: "UTC" });
  const VIEWS = Object.entries(x.views) as ["month" | "list", string][];
  /** How many dates a day of the month shows before the rest is counted. */
  const FIT = 3;

  const uid = $props.id();
  let now = $state(today());
  let dates = $state.raw<CalendarDates | null>(null);
  let gen = 0; // each month asked for: an answer that comes late is dropped
  let saving = $state(false);
  let form = $state<ScheduleForm>();
  let heading = $state<HTMLElement>();
  let exportButton = $state<HTMLButtonElement>();

  const types = $derived(onTypes(app.settings));
  // A type turned off while this page is open cannot stay chosen.
  const type = $derived(app.calendar.type === "all" || types.includes(app.calendar.type) ? app.calendar.type : "all");
  const month = $derived(app.calendar.month ?? now.slice(0, 7));
  const view = $derived(app.calendar.view ?? (innerWidth < 760 ? "list" : "month"));
  const name = $derived(MONTH.format(new Date(`${month}-01`)));
  const weeks = $derived(weeksOf(month, app.settings.week_start));

  // A Schedule without a work has no type. One of a Dropped work can still be changed, but gives no date.
  const works = $derived(shownWorks().filter((w) => type === "all" || w.media_type === type));
  const active = $derived(works.filter((w) => w.status !== "dropped"));
  const ofType = (c: CalendarDates): CalendarDates => (type === "all" ? c : { ...c, schedules: c.schedules.filter((s) => s.work_id !== null) });
  const byDay = $derived.by(() => {
    const by = new Map<string, Entry[]>();
    for (const e of dates ? entriesOf(ofType(dates), active, weeks[0][0], weeks.at(-1)![6]) : []) by.set(e.day, [...(by.get(e.day) ?? []), e]);
    return by;
  });
  const days = $derived([...byDay].filter(([day]) => day.startsWith(month)));
  const passed = $derived(month === now.slice(0, 7) && !app.calendar.whole ? days.filter(([day]) => day < now).length : 0);
  const mine = $derived(
    (dates?.schedules ?? [])
      .flatMap((schedule) => {
        const work = works.find((w) => w.id === schedule.work_id) ?? null;
        return work || (schedule.work_id === null && type === "all") ? [{ schedule, work, title: work?.title ?? schedule.title }] : [];
      })
      .sort((a, b) => a.title.localeCompare(b.title, "en")),
  );

  async function read() {
    const own = ++gen;
    const got = await inOrder(() => api.getCalendar(weeks[0][0], weeks.at(-1)![6]));
    if (own === gen) dates = got;
  }
  $effect(() => {
    weeks;
    app.checks; // the check at opening may bring new dates
    untrack(() => read().catch(fail));
    return () => gen++;
  });

  async function changed() {
    await read().catch(fail);
    await tick();
    if (document.activeElement === document.body) heading?.focus(); // the Schedule that was deleted had it
  }

  function turn(to: string) {
    app.calendar.month = to === now.slice(0, 7) ? null : to;
    app.calendar.whole = false;
  }

  const open = (e: Entry) => (e.work ? go({ screen: "work", id: e.work.id }) : form?.show(e.schedule));

  /** To a day in the list, from the month or from the button of the earlier days. Both go away with their own click, and the focus with them. */
  async function openDay(day: string) {
    if (!day.startsWith(month)) turn(day.slice(0, 7));
    app.calendar.view = "list";
    app.calendar.whole = day < now;
    await tick();
    const title = document.getElementById(`${uid}-${day}`);
    title?.scrollIntoView?.({ block: "start" });
    title?.focus({ preventScroll: true });
  }

  async function save() {
    if (saving) return;
    saving = true;
    try {
      const to = plus(now, 365);
      const all = entriesOf(ofType(await inOrder(() => api.getCalendar(now, to))), active, now, to);
      const path = all.length ? await api.saveCalendar(icsOf(all)) : null; // outside the line, because it waits for the person
      if (!all.length) notify(x.nothingToExport);
      else if (path) notify(x.exported(all.length, path));
    } catch (e) {
      fail(e);
    }
    saving = false;
    await tick();
    if (document.activeElement === document.body) exportButton?.focus(); // a button that is off loses the focus
  }
</script>

{#snippet art(work: Entry["work"])}
  <span class="art">{#if work}<Cover {work} thumb />{:else}<Icon name="calendar" />{/if}</span>
{/snippet}

<!-- Left open past midnight, it is another day when the person comes back. -->
<svelte:window onfocus={() => (now = today())} />
<h1 tabindex="-1" bind:this={heading}>{t.pages.calendar}</h1>

<div class="tools">
  <div class="turn">
    <button class="btn round" aria-label={x.before} title={x.before} onclick={() => turn(otherMonth(month, -1))}><Icon name="earlier" /></button>
    <button class="btn round" aria-label={x.after} title={x.after} onclick={() => turn(otherMonth(month, 1))}><Icon name="right" /></button>
    <h2 id="{uid}-month" aria-live="polite">{name}</h2>
    {#if app.calendar.month}<button class="btn" onclick={() => (turn(now.slice(0, 7)), heading?.focus())}>{x.today}</button>{/if}
  </div>
  <select aria-label={x.type} bind:value={() => type, (to: MediaType | "all") => (app.calendar.type = to)}>
    <option value="all">{t.types.all.many}</option>
    {#each types as key (key)}<option value={key}>{t.types[key].many}</option>{/each}
  </select>
  <div class="seg" role="group" aria-label={x.view}>
    {#each VIEWS as [key, text] (key)}<button aria-pressed={view === key} onclick={() => (app.calendar.view = key)}>{text}</button>{/each}
  </div>
  <button class="btn" title={x.exportHint} disabled={saving} bind:this={exportButton} onclick={save}>{x.export}</button>
  <button class="btn main" onclick={() => form?.show(null)}><Icon name="plus" />{x.new}</button>
</div>

{#if !dates}
  <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
  <p class="sr">{x.loading}</p>
  <div style:height="{app.scroll + innerHeight}px"></div>
{:else}
  {#if view === "month"}
    <table aria-labelledby="{uid}-month">
      <thead>
        <tr>{#each weeks[0] as day (day)}{@const weekday = WEEKDAYS[weekdayOf(day)]}<th scope="col"><abbr title={weekday}>{weekday.slice(0, 3)}</abbr></th>{/each}</tr>
      </thead>
      <tbody>
        {#each weeks as week (week[0])}
          <tr>
            {#each week as day (day)}
              {@const list = byDay.get(day) ?? []}
              <td class:out={!day.startsWith(month)} aria-current={day === now ? "date" : undefined}>
                <span class="num">{Number(day.slice(8))}</span>
                {#each list.slice(0, FIT) as e (e.id)}
                  {@const what = [sayWhat(e), sayWho(e, now)].filter(Boolean).join(", ")}
                  <button class="date" class:told={e.kind !== "schedule"} data-date={e.id} title="{e.title}: {what}" onclick={() => open(e)}>
                    {@render art(e.work)}
                    <span class="text"><b>{e.title}</b>{#if e.time}<i>{formatTime(e.time, app.settings)}</i>{/if}<span class="sr">{what}</span></span>
                  </button>
                {/each}
                {#if list.length > FIT}<button class="more" aria-label={x.moreOn(list.length - FIT, formatDay(day, app.settings))} onclick={() => openDay(day)}>{x.more(list.length - FIT)}</button>{/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}
    {#if passed}<button class="btn earlier" onclick={() => openDay(days[0][0])}>{x.earlier(passed)}</button>{/if}
    {#each days.slice(passed) as [day, list] (day)}
      <section>
        <h3 id="{uid}-{day}" tabindex="-1">{day === now ? `${x.today}, ` : ""}{WEEKDAYS[weekdayOf(day)]}, {formatDay(day, app.settings)}</h3>
        <ul>
          {#each list as e (e.id)}
            <li>
              <button class="line" class:told={e.kind !== "schedule"} data-date={e.id} onclick={() => open(e)}>
                {@render art(e.work)}
                <span class="text"><b>{e.title}</b><span class="dim">{[sayWhat(e), sayWho(e, now)].filter(Boolean).join(", ")}</span></span>
                {#if e.time}<i>{formatTime(e.time, app.settings)}</i>{/if}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  {/if}
  {#if days.length === passed && (view === "list" || !days.length)}<p class="dim none">{passed ? x.emptyRest(name) : x.emptyMonth(name)}</p>{/if}
  {#if days.some(([, list]) => list.some((e) => e.source))}<p class="dim legend">{x.legend}</p>{/if}

  <section class="mine">
    <h2>{x.yours}</h2>
    {#if mine.length}
      <ul>
        {#each mine as { schedule, work, title } (schedule.id)}
          <li class="own">{@render art(work)}<ScheduleRow {schedule} {title} named onedit={() => form?.show(schedule)} /></li>
        {/each}
      </ul>
    {:else}
      <p class="dim">{x.none}</p>
    {/if}
  </section>
{/if}
<ScheduleForm bind:this={form} onchange={changed} />

<style>
  h1{outline:0}
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:10px;margin:16px 0 14px}
  .turn{display:flex;align-items:center;gap:6px;margin-right:auto}
  .turn h2{margin:0 8px 0 6px;min-width:8.6em}
  .round{padding:6px;border-radius:99px}

  /* The month. Each day has the height of three dates, so that a week with nothing keeps the shape of the others. */
  table{width:100%;table-layout:fixed;border-collapse:separate;border-spacing:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);overflow:hidden}
  th{padding:8px 10px;font-weight:500;font-size:.86em;text-align:left;color:var(--dim)}
  abbr{text-decoration:none}
  td{height:8.4em;padding:5px;vertical-align:top;border-top:1px solid var(--line)}
  td+td{border-left:1px solid var(--line)}
  .out{background:color-mix(in srgb,var(--bg) 70%,var(--panel))}
  .num{display:grid;place-items:center;width:max-content;min-width:1.9em;height:1.9em;margin-bottom:3px;border-radius:99px;font-size:.93em;font-variant-numeric:tabular-nums}
  .out .num{color:var(--dim)}
  [aria-current=date] .num{background:var(--accent);color:var(--on-accent);font-weight:600}
  .date{display:grid;grid-template-columns:auto minmax(0,1fr);gap:7px;align-items:center;width:100%;margin-bottom:4px;padding:3px 6px 3px 3px;text-align:left;color:var(--ink);border:1px solid transparent;border-radius:calc(var(--r)*.5);background:color-mix(in srgb,var(--ink) 8%,transparent);transition:background .16s}
  .date:hover{background:color-mix(in srgb,var(--ink) 15%,transparent)}
  .date .text{line-height:1.2;font-size:.86em}
  .date b{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-clamp:2;overflow:hidden;overflow-wrap:anywhere;font-weight:500}
  .told{background:none;border:1px dashed color-mix(in srgb,var(--ink) 38%,transparent)}
  i{font-style:normal;font-variant-numeric:tabular-nums}
  .line i{color:var(--dim)}
  .more{padding:2px 6px;border:0;border-radius:calc(var(--r)*.5);background:none;font-size:.86em;color:var(--dim)}
  .more:hover{color:var(--ink);text-decoration:underline}
  .art{display:grid;place-items:center;width:1.6em;aspect-ratio:2/3;border-radius:calc(var(--r)*.25);overflow:hidden;color:var(--dim)}
  .art :global(svg.ic){width:1.3em;height:1.3em}
  .text{display:grid;gap:1px;min-width:0;overflow-wrap:anywhere}

  h3{margin:18px 0 8px;font-size:1em;font-weight:600;outline:0;scroll-margin-top:14px}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  .line,.own{display:flex;align-items:center;gap:14px;width:100%;padding:8px 14px 8px 8px;text-align:left;color:var(--ink);border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  .line{transition:background .16s}
  .line:hover{background:var(--raise)}
  .line.told{border-style:dashed;border-color:color-mix(in srgb,var(--ink) 38%,transparent)}
  .line .text{flex:1}
  .line .dim{font-size:.86em}
  :is(.line,.own) .art{width:2.6em;border-radius:calc(var(--r)*.4)}
  .none{padding:26px 0}
  .legend{margin-top:10px;font-size:.86em}
  .mine{margin-top:34px}
  .mine>p{max-width:60ch}
  @media (max-width:900px){
    .date{grid-template-columns:minmax(0,1fr);padding:3px 5px}
    .date .art{display:none}
    td{padding:3px}
    .turn{flex-basis:100%}
  }
</style>
