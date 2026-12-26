<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { comingOf, entriesOf, icsOf, otherMonth, plus, sayWhat, sayWho, weekdayOf, weeksOf, type Entry } from "../lib/calendar";
  import { formatDay, formatTime, today } from "../lib/dates";
  import { readCodes, readMarks } from "../lib/discover.svelte";
  import { fold, isOf, onTypes, TYPES } from "../lib/library";
  import { leave, roll, turn as slide, when } from "../lib/motion";
  import AskedLine from "../lib/parts/AskedLine.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import FilterButton from "../lib/parts/FilterButton.svelte";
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
  import Theaters from "./Theaters.svelte";

  const x = t.calendar;
  const WEEKDAYS = t.stats.when.weekdays;
  const MONTH = new Intl.DateTimeFormat("en", { month: "long", year: "numeric", timeZone: "UTC" });
  type View = keyof typeof x.views;
  const VIEWS = Object.entries(x.views) as [View, string][];
  /** How many dates a day shows before the rest is counted: in the month, and of the releases in the list. */
  const [FIT, FIT_LIST] = [3, 8];
  const WAIT_MS = 300; // the person may be going past this month

  const uid = $props.id();
  let now = $state(today());
  let dates = $state.raw<CalendarDates | null>(null);
  let gen = 0; // each month asked for: an answer that comes late is dropped
  let saving = false;
  let form = $state<ScheduleForm>();
  let heading = $state<HTMLElement>();
  let options = $state<FilterButton>();

  const month = $derived(app.calendar.month ?? now.slice(0, 7));
  const usual = (): View => (innerWidth < 760 ? "list" : "month");
  const view = $derived(app.calendar.view ?? usual());
  const byDate = $derived(view === "month" || view === "list"); // the others have what they need inside
  const weeks = $derived(weeksOf(month, app.settings.week_start));
  const [from, to] = $derived([weeks[0][0], weeks.at(-1)![6]]);
  const name = $derived(MONTH.format(new Date(`${month}-01`)));

  // One filter for all of it: a type turned off here shows neither its dates nor what comes out of it. A Schedule without a work has no type, and always shows.
  const isOn = (key: MediaType) => !app.settings.releases_off.includes(key);
  const all = $derived(shownWorks());
  const works = $derived(all.filter((w) => isOf(w, ...TYPES.filter(isOn))));
  const planned = $derived(app.settings.calendar_planned);
  // One of a Dropped work can still be changed, but gives no date, and so does a Planned one while those are off.
  const active = $derived(works.filter((w) => w.status !== "dropped" && (planned || w.status !== "planned")));

  // The types with a Source that tells their days, also one that is off in the menu, and any other that has a date of the person.
  const dateTypes = $derived(new Set(dates && Object.values(dates).flatMap((list: { work_id: number | null }[]) => list.map((d) => all.find((w) => w.id === d.work_id)?.media_type))));
  const types = $derived([...DATED, ...onTypes(app.settings).filter((key) => !DATED.includes(key) && dateTypes.has(key))]);
  /** How much the options leave out of the days, for the button that hides them. */
  const off = $derived(byDate ? Number(!app.settings.releases) + Number(!planned) + types.filter((key) => !isOn(key)).length : 0);
  const wanted = $derived(app.settings.releases && byDate ? DATED.filter(isOn) : []);
  const answers = $derived(wanted.map((key) => releasedOf(key, from, to)));
  const waiting = $derived(answers.some((a) => !a?.reply));

  const own = $derived(dates ? entriesOf(dates, active, from, to) : []);
  const find = $derived(fold(app.calendar.find.trim()));
  const found = (e: Entry) => !find || [e.title, all.find((w) => w.id === e.work?.id)?.original_title ?? ""].some((name) => fold(name).includes(find));
  const byDay = $derived.by(() => {
    const by = new Map<string, Entry[]>();
    for (const e of [...own, ...comingOf(comingFrom(answers), own, from, to)].filter(found)) by.set(e.day, [...(by.get(e.day) ?? []), e]);
    return by;
  });
  const days = $derived([...byDay].filter(([day]) => day.startsWith(month)).sort(([a], [b]) => a.localeCompare(b)));
  const passed = $derived(month === now.slice(0, 7) && !app.calendar.whole ? days.filter(([day]) => day < now).length : 0);
  const mine = $derived(
    (dates?.schedules ?? [])
      .flatMap((schedule) => {
        const work = works.find((w) => w.id === schedule.work_id) ?? null;
        return work || schedule.work_id === null ? [{ schedule, work, title: work?.title ?? schedule.title }] : [];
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

  let sheet = $state<HTMLElement>();
  function turn(to: string) {
    if (sheet) leave(sheet, { opacity: 0, translate: `${to > month ? -28 : 28}px 0` });
    app.calendar.month = to === now.slice(0, 7) ? null : to;
    app.calendar.whole = false;
  }
  function toToday() {
    turn(now.slice(0, 7));
    heading?.focus();
  }

  /** From Season and In theaters, whose own controls leave the switch of the views out of sight. */
  async function toDays() {
    app.calendar.view = usual();
    await tick();
    heading?.focus();
  }

  const open = (e: Entry) => (e.work ? go({ screen: "work", id: e.work.id }) : e.out ? go({ screen: "found", found: $state.snapshot(e.out) }) : form?.show(e.schedule));
  /** A word or two under a title on a day of the month. */
  const brief = (e: Entry) => (e.time ? formatTime(e.time, app.settings) : e.kind === "airing" ? x.episode : e.kind === "theaters" ? x.lastDayShort : e.out ? x.comesShort(e.out.media_type === "music" ? x.album : t.types[e.out.media_type].one, e.out.kind, e.out.part) : "");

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
    if (!day.startsWith(month)) turn(day.slice(0, 7));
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

  function add() {
    options?.close();
    void form?.show(null);
  }

  async function save() {
    options?.close();
    if (saving) return;
    saving = true;
    try {
      const last = plus(now, 365);
      const all = entriesOf(await inOrder(() => api.getCalendar(now, last)), active, now, last);
      const path = all.length ? await api.saveCalendar(icsOf(all)) : null; // outside the line, because it waits for the person
      if (!all.length) notify(x.nothingToExport);
      else if (path) notify(x.exported(all.length, path));
    } catch (e) {
      fail(e);
    }
    saving = false;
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
  {#if byDate}
    <div class="turn">
      <button class="btn round" aria-label={x.before} title={x.before} onclick={() => turn(otherMonth(month, -1))}><Icon name="earlier" /></button>
      <button class="btn round" aria-label={x.after} title={x.after} onclick={() => turn(otherMonth(month, 1))}><Icon name="right" /></button>
      <h2 id="{uid}-month" aria-live="polite" {@attach when(month, roll)}>{name}</h2>
      {#if app.calendar.month}<button class="btn" onclick={toToday}>{x.today}</button>{/if}
      {#if wanted.length}
        <!-- It takes only what is left of the line: a word that came and went would push the days. -->
        <span class="dim asking" class:still={!waiting} aria-hidden="true">{t.discover.asking}</span>
        <span class="sr" role="status">{waiting ? t.discover.asking : ""}</span>
      {/if}
    </div>
    <input class="field" type="search" aria-label={x.find} placeholder={x.find} autocomplete="off" spellcheck="false" bind:value={app.calendar.find} />
  {:else}
    <button class="btn days" onclick={toDays}><Icon name="back" />{x.toDays}</button>
  {/if}
  <FilterButton bind:this={options} icon="settings" text={x.options} title={off ? x.optionsOff(off) : x.options} on={off}>
    <div>
      <b>{x.view}</b>
      <div class="seg" role="group" aria-label={x.view}>
        {#each VIEWS as [key, text] (key)}<button aria-pressed={view === key} onclick={() => (app.calendar.view = key)}>{text}</button>{/each}
      </div>
    </div>
    {#if byDate}
      <div class="show">
        <b>{x.show}</b>
        <label class="switch" title={x.releasesHint}><input type="checkbox" role="switch" checked={app.settings.releases} onchange={(e) => void set({ releases: e.currentTarget.checked })} />{x.releases}</label>
        <label class="switch" title={x.plannedHint}><input type="checkbox" role="switch" checked={planned} onchange={(e) => void set({ calendar_planned: e.currentTarget.checked })} />{x.planned}</label>
        <div class="chips" role="group" aria-label={x.types}>
          {#each types as key (key)}
            <button class="chip" aria-pressed={isOn(key)} onclick={() => void show(key, !isOn(key))}>{#if isOn(key)}<Icon name="check" />{/if}{t.types[key].many}</button>
          {/each}
        </div>
      </div>
      <div class="acts">
        <button class="btn" title={x.exportHint} onclick={save}>{x.export}</button>
        <button class="btn main" onclick={add}><Icon name="plus" />{x.new}</button>
      </div>
    {/if}
  </FilterButton>
</div>
{#if view === "season"}
  <Season {now} />
{:else if view === "theaters"}
  <Theaters {now} />
{:else}
  <div bind:this={sheet} {@attach when(month + view, slide)}>
  {#if !dates}
    <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
    <p class="sr">{x.loading}</p>
    <div style:height="{app.scroll + innerHeight}px"></div>
  {:else}
    {#if view !== "list"}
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
                    <button class="date" class:told={e.source && !e.out} class:new={e.out} data-date={e.id} title="{e.title}: {what}" onclick={() => open(e)}>
                      {@render art(e.work, e.out)}
                      <span class="text"><b>{e.title}</b>{#if brief(e)}<i>{brief(e)}</i>{/if}<span class="sr">{what}</span></span>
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
        {@const [mineOf, news] = [list.filter((e) => !e.out), list.filter((e) => e.out)]}
        {@const few = !app.calendar.open.includes(day) && news.length > FIT_LIST + 1}
        <section>
          <h3 id="{uid}-{day}" tabindex="-1">{day === now ? `${x.today}, ` : day === plus(now, 1) ? `${x.tomorrow}, ` : ""}{WEEKDAYS[weekdayOf(day)]}, {formatDay(day, app.settings)}</h3>
          {#if mineOf.length}<ul>
            {#each mineOf as e (e.id)}
              <li>
                <button class="line" class:told={e.source} data-date={e.id} onclick={() => open(e)}>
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
    {#if days.length === passed && (view === "list" || !days.length) && !(waiting && wanted.length)}<p class="dim none">{passed ? x.emptyRest(name) : find ? x.emptyFind(app.calendar.find.trim(), name) : x.emptyMonth(name)}</p>{/if}
    {#if days.some(([, list]) => list.some((e) => e.source && !e.out))}<p class="dim legend">{x.legend}</p>{/if}
    {#if app.settings.releases}
      {#if days.some(([, list]) => list.some((e) => e.out))}<p class="dim legend">{x.releasesLegend}</p>{/if}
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
  </div>
{/if}
<ScheduleForm bind:this={form} onchange={changed} />

<style>
  /* The month, a title to look for, and one button with all the rest: one line, two only in the least window. */
  .tools{display:flex;flex-wrap:wrap;align-items:center;justify-content:flex-end;gap:10px;margin:0 0 14px}
  .turn{flex:1 1 auto;display:flex;align-items:center;gap:6px}
  .tools .field{flex:1 1 7em;max-width:12em}
  .days{margin-right:auto}
  .turn h2{margin:0 8px 0 6px;min-width:8.6em}
  .round{padding:6px;border-radius:99px}
  .show{display:grid;gap:9px}
  .show b{margin:0}
  .chips{margin-top:3px}
  .chip{display:inline-flex;align-items:center;gap:5px;font-size:.93em}
  .chip[aria-pressed=true]{background:var(--raise);border-color:var(--line);color:var(--ink)}
  .chip :global(svg.ic){width:1em;height:1em;stroke-width:2.4}
  .acts{display:flex;flex-wrap:wrap;gap:8px;padding-top:16px;border-top:1px solid var(--line)}
  .asking{flex:1;min-width:0;contain:inline-size;margin-left:6px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:.9em}
  .still{visibility:hidden}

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
  }
</style>
