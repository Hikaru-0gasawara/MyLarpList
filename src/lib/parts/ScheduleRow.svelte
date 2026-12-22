<script lang="ts">
  import { isPaused, nextOf, sayRule, sayWhen } from "../calendar";
  import { today } from "../dates";
  import { app } from "../state.svelte";
  import { t } from "../strings";
  import type { Schedule } from "../types";

  // The rule in one sentence, what comes next, and the way to change it. `title`: for a list with many works.
  let { schedule, title, named = false, onedit }: { schedule: Schedule; title: string; named?: boolean; onedit: () => void } = $props();
  const x = t.calendar;
  const rule = $derived(sayRule(schedule, app.settings));
  const next = $derived(nextOf(schedule));
  const when = $derived(next && sayWhen(next, app.settings));
</script>

<div class="text">
  {#if named}<b>{title}</b>{/if}
  <span>{rule}</span>
  <!-- One date in the zone of this computer has already said it all. -->
  {#if when !== rule}<span class="dim">{when ? (isPaused(schedule, today()) ? `${x.paused} · ` : "") + x.next(when) : x.ended}</span>{/if}
</div>
<button class="btn" aria-label={x.edit(title)} onclick={onedit}>{t.work.edit}</button>

<style>
  .text{display:grid;gap:1px;min-width:0;flex:1;overflow-wrap:anywhere}
  .dim{font-size:.86em}
</style>
