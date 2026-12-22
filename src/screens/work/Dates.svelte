<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../../lib/api";
  import { canCount, entriesOf, plus, sayWhat, sayWhen, sayWho } from "../../lib/calendar";
  import { today } from "../../lib/dates";
  import ScheduleForm from "../../lib/parts/ScheduleForm.svelte";
  import ScheduleRow from "../../lib/parts/ScheduleRow.svelte";
  import { app, fail, inOrder, landing } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { CalendarDates, Work } from "../../lib/types";

  // When more of this work comes out: what the Sources say, and the Schedules of the person.
  const { work }: { work: Work } = $props();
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
  const next = $derived(dates && entriesOf(dates, [work], today(), plus(today(), 366)).find((e) => e.kind !== "schedule" && (!e.at || Date.parse(e.at) >= Date.now())));
</script>

<!-- A finished work has nothing left to wait for, unless something says so. -->
{#if dates && (next || dates.schedules.length || work.status !== "finished")}
  <div>
    <h2 tabindex="-1" bind:this={heading}>{x.ofWork}</h2>
    <div class="panel">
      {#if next}<p>{x.next(sayWhen(next, app.settings))} <span class="dim">{sayWhat(next)}, {sayWho(next, today())}</span></p>{/if}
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
  p{overflow-wrap:anywhere}
</style>
