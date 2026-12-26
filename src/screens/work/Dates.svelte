<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../../lib/api";
  import { canCount, entriesOf, plus, sayWhat, sayWhen, sayWho } from "../../lib/calendar";
  import { today } from "../../lib/dates";
  import { isOf } from "../../lib/library";
  import LastDay from "../../lib/parts/LastDay.svelte";
  import ScheduleForm from "../../lib/parts/ScheduleForm.svelte";
  import ScheduleRow from "../../lib/parts/ScheduleRow.svelte";
  import { ownCinemas, ownHere } from "../../lib/released.svelte";
  import { app, fail, inOrder, landing } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { CalendarDates, OwnCinema, Work } from "../../lib/types";

  // When more of this work comes out: what the Sources say, and the Schedules of the person. A movie also has its last day in theaters and the cinemas that the person wrote, which only the person can tell.
  const { work, onuntil }: { work: Work; onuntil: (day: string | null) => Promise<unknown> } = $props();
  const uid = $props.id();
  const x = t.calendar;
  const id = untrack(() => work.id);
  let dates = $state.raw<CalendarDates>();
  let form = $state<ScheduleForm>();
  let heading = $state<HTMLElement>();

  const read = () => inOrder(() => api.getCalendar(today(), plus(today(), 366), id)).then((got) => (dates = got), fail);

  async function changed() {
    await read();
    await tick();
    if (document.activeElement === document.body) (heading ?? landing())?.focus(); // the Schedule that was deleted had it, and this box may be gone with it
  }
  $effect(() => {
    app.checks; // the check at opening may bring new dates
    work; // so may a Sync, and a change of Status takes them away
    if (canCount()) untrack(() => void read());
  });
  const isMovie = untrack(() => isOf(work, "movie"));
  if (isMovie) void ownCinemas().catch(fail);
  const cinemas = $derived(isMovie ? ownHere() : []);

  const next = $derived(dates && entriesOf(dates, [work], today(), plus(today(), 366)).find((e) => e.source && (!e.at || Date.parse(e.at) >= Date.now())));

  async function saveUntil(day: string | null) {
    await onuntil(day);
    await stay();
  }
  /** Of a finished movie, this box goes away with its date and its cinemas. */
  async function stay() {
    await tick();
    if (!heading && document.activeElement === document.body) landing()?.focus();
  }
  async function showIn(cinema: OwnCinema, box: HTMLInputElement) {
    const on = box.checked;
    try {
      if (on && work.theaters_until && work.theaters_until < today()) await onuntil(null); // it is back: that was the last day of the other time
      await ownCinemas(() => api.showInOwnCinema(cinema.id, id, on));
    } catch (e) {
      box.checked = !on;
      fail(e);
    }
    await stay();
  }
</script>

<!-- A finished work has nothing left to wait for, unless something says so. -->
{#if dates && (next || dates.schedules.length || work.theaters_until || cinemas.some((c) => c.works.includes(id)) || work.status !== "finished")}
  <div>
    <h2 tabindex="-1" bind:this={heading}>{x.ofWork}</h2>
    <div class="panel">
      {#if next}<p>{x.next(sayWhen(next, app.settings))} <span class="dim">{sayWhat(next)}, {sayWho(next, today())}</span></p>{/if}
      {#if isMovie}<LastDay id="{uid}-until" value={work.theaters_until} onsave={saveUntil} />{/if}
      {#if cinemas.length}
        <fieldset>
          <legend>{t.theaters.shownIn}</legend>
          {#each cinemas as c (c.id)}<label><input type="checkbox" checked={c.works.includes(id)} onchange={(e) => showIn(c, e.currentTarget)} />{c.name}</label>{/each}
        </fieldset>
      {/if}
      {#each dates.schedules as schedule (schedule.id)}
        <div class="row"><ScheduleRow {schedule} title={work.title} onedit={() => form?.show(schedule)} /></div>
      {/each}
      <button class="btn" onclick={() => form?.show(null)}>{x.add}</button>
    </div>
    <ScheduleForm bind:this={form} fixed={work} onchange={changed} />
  </div>
{/if}

<style>
  h2{outline:0}
  .panel{display:grid;gap:12px;justify-items:start;padding:16px}
  .row{display:flex;align-items:center;gap:12px;width:100%}
  p,label{overflow-wrap:anywhere}
  fieldset{display:flex;flex-wrap:wrap;gap:4px 16px;min-width:0;margin:0;padding:0;border:0}
  legend{padding:0;margin-bottom:3px;font-size:.86em;color:var(--dim)}
  label{display:flex;align-items:center;gap:8px;min-height:1.9em}
  input{flex:none;--check:var(--pop);--check-on:var(--on-pop)}
</style>
