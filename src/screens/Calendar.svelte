<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { comingOf, entriesOf, icsOf, otherMonth, plus, sayWhat, sayWho, weekdayOf, weeksFrom, weeksOf, type Entry } from "../lib/calendar";
  import { formatDay, formatTime, MONTHS, today } from "../lib/dates";
  import { kindOf, readCodes, readMarks } from "../lib/discover.svelte";
  import { onTypes } from "../lib/library";
  import AskedLine from "../lib/parts/AskedLine.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import ScheduleForm from "../lib/parts/ScheduleForm.svelte";
  import ScheduleRow from "../lib/parts/ScheduleRow.svelte";
  import Thumb from "../lib/parts/Thumb.svelte";
  import { askReleased, comingFrom, DATED, nobody, releasedOf } from "../lib/released.svelte";
  import { app, fail, go, inOrder, notify, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CalendarDates, MediaType, Out } from "../lib/types";
  import Season from "./Season.svelte";
  import { set } from "./settings/set";

  const x = t.calendar;
  const WEEKDAYS = t.stats.when.weekdays;
  const MONTH = new Intl.DateTimeFormat("en", { month: "long", year: "numeric", timeZone: "UTC" });
  type View = keyof typeof x.views;
  const VIEWS = Object.entries(x.views) as [View, string][];
  const WEEKS = 3;
  /** How many dates a day shows before the rest is counted: in the month, in the 3 weeks, and of the releases in the list. */
  const [FIT, FIT_WEEKS, FIT_LIST] = [3, 7, 8];
  const WAIT_MS = 300; // the person may be going past this month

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
  const weeks = $derived(view === "weeks" ? weeksFrom(app.calendar.week ?? now, WEEKS, app.settings.week_start) : weeksOf(month, app.settings.week_start));
  const [from, to] = $derived([weeks[0][0], weeks.at(-1)![6]]);
  const name = $derived(view === "weeks" ? x.fromTo(formatDay(from, app.settings), formatDay(to, app.settings)) : MONTH.format(new Date(`${month}-01`)));
  const away = $derived(view === "weeks" ? app.calendar.week : app.calendar.month);
  const fit = $derived(view === "weeks" ? FIT_WEEKS : FIT);

  // A Schedule without a work has no type. One of a Dropped work can still be changed, but gives no date.
  const works = $derived(shownWorks().filter((w) => type === "all" || w.media_type === type));
  const active = $derived(works.filter((w) => w.status !== "dropped"));
  const ofType = (c: CalendarDates): CalendarDates => (type === "all" ? c : { ...c, schedules: c.schedules.filter((s) => s.work_id !== null) });

  // What comes out besides the list, of every type that says it, also one that is off in the menu, but for those the person turned off here.
  const dated = $derived(type === "all" ? DATED : DATED.filter((key) => key === type));
  const wanted = $derived(app.settings.releases && view !== "season" ? dated.filter((key) => !app.settings.releases_off.includes(key)) : []);
  const answers = $derived(wanted.map((key) => releasedOf(key, from, to)));
  const waiting = $derived(answers.some((a) => !a?.reply));

  const own = $derived(dates ? entriesOf(ofType(dates), active, from, to) : []);
  const byDay = $derived.by(() => {
    const by = new Map<string, Entry[]>();
    for (const e of [...own, ...comingOf(comingFrom(answers), own, from, to)]) by.set(e.day, [...(by.get(e.day) ?? []), e]);
    return by;
  });
  const days = $derived([...byDay].filter(([day]) => view === "weeks" || day.startsWith(month)).sort(([a], [b]) => a.localeCompare(b)));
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
    const got = await inOrder(() => api.getCalendar(from, to));
    if (own === gen) dates = got;
  }
  $effect(() => {
    weeks;
    app.checks; // the check at opening may bring new dates
    untrack(() => read().catch(fail));
    return () => gen++;
  });

  $effect(() => {
    const [mine, first, last] = [wanted, from, to];
    const wait = setTimeout(() => askReleased(mine, first, last), WAIT_MS);
    return () => clearTimeout(wait);
  });
  // Which work of the list each thing that comes out is, and what the person hid.
  $effect(() => {
    void app.works;
    void readCodes();
  });
  $effect(() => {
    void app.checks;
    void readMarks();
  });
  const show = (key: MediaType, on: boolean) => set({ releases_off: [...app.settings.releases_off.filter((k) => k !== key), ...(on ? [] : [key])] });

  async function changed() {
    await read().catch(fail);
    await tick();
    if (document.activeElement === document.body) heading?.focus(); // the Schedule that was deleted had it
  }

  function turn(to: string) {
    app.calendar.month = to === now.slice(0, 7) ? null : to;
    app.calendar.whole = false;
  }
  function step(by: 1 | -1) {
    if (view !== "weeks") return turn(otherMonth(month, by));
    const first = plus(from, by * WEEKS * 7);
    app.calendar.week = first === weeksFrom(now, 1, app.settings.week_start)[0][0] ? null : first;
  }
  function toToday() {
    app.calendar.week = null;
    turn(now.slice(0, 7));
    heading?.focus();
  }
  /** Another view of the same days. */
  function look(as: View) {
    if (as === "weeks" && view !== as) app.calendar.week = app.calendar.month && `${app.calendar.month}-01`;
    if (as !== "weeks" && view === "weeks") turn((app.calendar.week ?? now).slice(0, 7));
    app.calendar.view = as;
  }

  const open = (e: Entry) => (e.work ? go({ screen: "work", id: e.work.id }) : e.out ? go({ screen: "found", found: $state.snapshot(e.out) }) : form?.show(e.schedule));
  /** A word or two under a title on a day of the month. */
  const brief = (e: Entry) => (e.time ? formatTime(e.time, app.settings) : e.kind === "airing" ? x.episode : e.out ? x.comesShort(e.out.media_type === "music" ? x.album : t.types[e.out.media_type].one, e.out.kind, e.out.part) : "");

  const titleOf = (day: string) => document.getElementById(`${uid}-${day}`);
  function toDay(title: HTMLElement) {
    title.scrollIntoView?.({ block: "start" });
    title.focus({ preventScroll: true });
  }
  let coming = ""; // the day to stay at while the releases arrive and push it down, until the person does something else
  $effect(() => {
    void days;
    const [title, last] = [coming && titleOf(coming), !waiting];
    if (title) toDay(title);
    if (last) coming = "";
  });
  const stay = () => (coming = "");

  /** To a day in the list, all of it, from the month or from the button of the earlier days. Both go away with their own click, and the focus with them. */
  async function openDay(day: string) {
    if (view === "weeks" || !day.startsWith(month)) turn(day.slice(0, 7));
    app.calendar.view = "list";
    app.calendar.whole = day < now;
    app.calendar.open = [...app.calendar.open, day];
    await tick();
    const title = titleOf(day);
    coming = waiting ? day : "";
    if (title) toDay(title);
    else heading?.focus();
  }

  /** The rest of the releases of a day, in the list. The button goes away, and the focus moves to the first of them. */
  async function openRest(day: string) {
    app.calendar.open = [...app.calendar.open, day];
    await tick();
    titleOf(day)?.parentElement?.querySelectorAll<HTMLElement>(".new")[FIT_LIST]?.focus();
  }

  async function save() {
    if (saving) return;
    saving = true;
    try {
      const last = plus(now, 365);
      const all = entriesOf(ofType(await inOrder(() => api.getCalendar(now, last))), active, now, last);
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

{#snippet art(work: Entry["work"], out: Out | null = null)}
  <span class="art">
    {#if work}<Cover {work} thumb />{:else if out}<Thumb source={out.source} url={out.thumb} cover><Cover work={out} thumb /></Thumb>{:else}<Icon name="calendar" />{/if}
  </span>
{/snippet}

<!-- Left open past midnight, it is another day when the person comes back. -->
<svelte:window onfocus={() => (now = today())} onwheel={stay} onkeydown={stay} onpointerdown={stay} />
<PageTitle name={t.pages.calendar} bind:heading />

<div class="tools">
  <div class="seg" role="group" aria-label={x.view}>
    {#each VIEWS as [key, text] (key)}<button aria-pressed={view === key} onclick={() => look(key)}>{text}</button>{/each}
  </div>
  {#if view !== "season"}
    <div class="turn">
      <button class="btn round" aria-label={view === "weeks" ? x.beforeWeeks : x.before} title={view === "weeks" ? x.beforeWeeks : x.before} onclick={() => step(-1)}><Icon name="earlier" /></button>
      <button class="btn round" aria-label={view === "weeks" ? x.afterWeeks : x.after} title={view === "weeks" ? x.afterWeeks : x.after} onclick={() => step(1)}><Icon name="right" /></button>
      <h2 id="{uid}-month" aria-live="polite">{name}</h2>
      {#if away}<button class="btn" onclick={toToday}>{x.today}</button>{/if}
    </div>
    <select aria-label={x.type} bind:value={() => type, (to: MediaType | "all") => (app.calendar.type = to)}>
      <option value="all">{t.types.all.many}</option>
      {#each types as key (key)}<option value={key}>{t.types[key].many}</option>{/each}
    </select>
    <button class="btn" title={x.exportHint} disabled={saving} bind:this={exportButton} onclick={save}>{x.export}</button>
    <button class="btn main" onclick={() => form?.show(null)}><Icon name="plus" />{x.new}</button>
  {/if}
</div>
{#if view === "season"}
  <Season {now} />
{:else}
  {#if dated.length}
    <div class="coming">
      <label class="switch" title={x.releasesHint}><input type="checkbox" role="switch" checked={app.settings.releases} onchange={(e) => void set({ releases: e.currentTarget.checked })} />{x.releases}</label>
      {#if app.settings.releases}
        <div class="chips" role="group" aria-label={x.releaseTypes}>
          {#each dated as key (key)}
            {@const on = !app.settings.releases_off.includes(key)}
            <button class="chip" aria-pressed={on} onclick={() => void show(key, !on)}>{#if on}<Icon name="check" />{/if}{t.types[key].many}</button>
          {/each}
        </div>
        {#if waiting && wanted.length}<span class="dim">{t.discover.asking}</span>{/if}
      {/if}
    </div>
  {/if}

  {#if !dates}
    <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
    <p class="sr">{x.loading}</p>
    <div style:height="{app.scroll + innerHeight}px"></div>
  {:else}
    {#if view !== "list"}
      <table class:weeks={view === "weeks"} aria-labelledby="{uid}-month">
        <thead>
          <tr>{#each weeks[0] as day (day)}{@const weekday = WEEKDAYS[weekdayOf(day)]}<th scope="col"><abbr title={weekday}>{weekday.slice(0, 3)}</abbr></th>{/each}</tr>
        </thead>
        <tbody>
          {#each weeks as week (week[0])}
            <tr>
              {#each week as day (day)}
                {@const list = byDay.get(day) ?? []}
                <td class:out={view === "month" && !day.startsWith(month)} aria-current={day === now ? "date" : undefined}>
                  <!-- The 3 weeks may be of two months: the first day of each says which. -->
                  <span class="num">{Number(day.slice(8))}{view === "weeks" && (day === from || day.endsWith("-01")) ? ` ${MONTHS[Number(day.slice(5, 7)) - 1]}` : ""}</span>
                  {#each list.slice(0, fit) as e (e.id)}
                    {@const what = [sayWhat(e), sayWho(e, now)].filter(Boolean).join(", ")}
                    <button class="date" class:told={e.kind !== "schedule" && !e.out} class:new={e.out} data-date={e.id} title="{e.title}: {what}" onclick={() => open(e)}>
                      {@render art(e.work, e.out)}
                      <span class="text"><b>{e.title}</b>{#if brief(e)}<i>{brief(e)}</i>{/if}<span class="sr">{what}</span></span>
                    </button>
                  {/each}
                  {#if list.length > fit}<button class="more" aria-label={x.moreOn(list.length - fit, formatDay(day, app.settings))} onclick={() => openDay(day)}>{x.more(list.length - fit)}</button>{/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      {#if passed}<button class="btn earlier" onclick={() => openDay(days[0][0])}>{x.earlier(passed)}</button>{/if}
      {#each days.slice(passed) as [day, list] (day)}
        {@const [mineOf, news] = [list.filter((e) => !e.out), list.filter((e) => e.out)]}
        {@const few = !app.calendar.open.includes(day) && news.length > FIT_LIST + 1}
        <section>
          <h3 id="{uid}-{day}" tabindex="-1">{day === now ? `${x.today}, ` : day === plus(now, 1) ? `${x.tomorrow}, ` : ""}{WEEKDAYS[weekdayOf(day)]}, {formatDay(day, app.settings)}</h3>
          {#if mineOf.length}<ul>
            {#each mineOf as e (e.id)}
              <li>
                <button class="line" class:told={e.kind !== "schedule"} data-date={e.id} onclick={() => open(e)}>
                  {@render art(e.work)}
                  <span class="text"><b>{e.title}</b><span class="dim">{[sayWhat(e), sayWho(e, now)].filter(Boolean).join(", ")}</span></span>
                  {#if e.time}<i>{formatTime(e.time, app.settings)}</i>{/if}
                </button>
              </li>
            {/each}
          </ul>{/if}
          {#if news.length}
            <ul class="news" aria-label={x.allReleases(formatDay(day, app.settings))}>
              {#each few ? news.slice(0, FIT_LIST) : news as e (e.id)}
                <li>
                  <button class="new" data-date={e.id} onclick={() => open(e)}>
                    {@render art(e.work, e.out)}
                    <span class="text"><b>{e.title}</b><span class="dim">{[sayWhat(e), e.time && formatTime(e.time, app.settings), sayWho(e, now)].filter(Boolean).join(", ")}</span></span>
                  </button>
                </li>
              {/each}
            </ul>
            {#if few}<button class="more" aria-label={x.moreOn(news.length - FIT_LIST, formatDay(day, app.settings))} onclick={() => openRest(day)}>{x.more(news.length - FIT_LIST)}</button>{/if}
          {/if}
        </section>
      {/each}
    {/if}
    {#if view !== "weeks" && days.length === passed && (view === "list" || !days.length) && !(waiting && wanted.length)}<p class="dim none">{passed ? x.emptyRest(name) : x.emptyMonth(name)}</p>{/if}
    {#if days.some(([, list]) => list.some((e) => e.source && !e.out))}<p class="dim legend">{x.legend}</p>{/if}
    {#if app.settings.releases}
      {#if days.some(([, list]) => list.some((e) => e.out))}<p class="dim legend">{x.releasesLegend}</p>{/if}
      {#if type !== "all" && !DATED.includes(type)}<p class="dim legend">{x.noneKnown(kindOf(type))}</p>{/if}
      {#if wanted.some((_, i) => nobody(answers[i]))}
        <div class="needs">
          {#each wanted.filter((_, i) => nobody(answers[i])) as key (key)}<p class="dim legend">{x.needs[key]}</p>{/each}
          <button class="btn" onclick={() => go({ screen: "settings", tab: "sources" })}>{t.found.openSources}</button>
        </div>
      {/if}
      {#if wanted.length}<div class="asked"><AskedLine {answers} onagain={() => askReleased(wanted, from, to, true)} /></div>{/if}
    {/if}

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
{/if}
<ScheduleForm bind:this={form} onchange={changed} />

<style>
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:10px;margin:0 0 14px}
  .turn{display:flex;align-items:center;gap:6px;margin-right:auto}
  .turn h2{margin:0 8px 0 6px;min-width:8.6em}
  .round{padding:6px;border-radius:99px}
  .coming{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin:0 0 12px}
  .coming .chip{display:inline-flex;align-items:center;gap:5px;font-size:.93em}
  .coming .chip[aria-pressed=true]{background:var(--raise);border-color:var(--line);color:var(--ink)}
  .coming .chip :global(svg.ic){width:1em;height:1em;stroke-width:2.4}
  .coming .dim{font-size:.9em}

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
  /* What is not in the list stays behind what is: no frame, and it says what it is under its title. */
  .date.new{background:none}
  .date.new b{-webkit-line-clamp:1;line-clamp:1;overflow-wrap:normal;word-break:break-all;font-weight:400}
  .new i{color:var(--dim)}
  .date.new:hover,.news .new:hover{background:color-mix(in srgb,var(--ink) 10%,transparent)}
  .weeks td{height:15em}
  .weeks .num{padding:0 .5em}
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
  .news{grid-template-columns:repeat(auto-fill,minmax(min(17em,100%),1fr));gap:4px 10px}
  ul+.news{margin-top:8px}
  .news .new{display:flex;align-items:center;gap:11px;width:100%;padding:6px 10px 6px 6px;text-align:left;color:var(--ink);border:0;border-radius:var(--r);background:none;transition:background .16s}
  .news b{font-weight:500}
  .news .dim{font-size:.86em}
  .news .art{flex:none;width:2.3em;border-radius:calc(var(--r)*.35)}
  .legend{margin-top:10px;font-size:.86em}
  .needs{display:flex;flex-wrap:wrap;align-items:center;gap:4px 14px;margin-top:10px}
  .needs .legend{margin:0;flex-basis:100%}
  .asked{margin-top:12px;font-size:.93em}
  .mine{margin-top:34px}
  .mine>p{max-width:60ch}
  @media (max-width:900px){
    .date{grid-template-columns:minmax(0,1fr);padding:3px 5px}
    .date .art{display:none}
    td{padding:3px}
    .turn{flex-basis:100%}
  }
</style>
