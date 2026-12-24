<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { isPastDay } from "../dates";
  import { minutesOf, timeText } from "../spent";
  import { app, fail, sentence, unsaved } from "../state.svelte";
  import { t } from "../strings";
  import type { Pass } from "../types";
  import DateInput from "./DateInput.svelte";

  type Which = "started_on" | "finished_on";
  type Dates = Partial<Pick<Pass, Which>>;

  // onsave: gets only the date that changed; refuses with the sentence to show. ontime: the same for the time it took, which only has a field with it.
  let { pass, started, finished, onsave, ontime }: { pass: Pass; started: boolean; finished: boolean; onsave: (dates: Dates) => Promise<unknown>; ontime?: (minutes: number | null) => Promise<unknown> } = $props();

  const uid = $props.id();
  let waiting = $state.raw<Dates>({}); // sent and not answered yet
  let error = $state.raw<{ which: Which; text: string } | null>(null);

  const shown = (which: Which) => (which in waiting ? waiting[which] : pass[which]) ?? "";

  // day: "" is an empty field, null is a text that is not a day. The part puts the shown date back afterwards.
  async function save(which: Which, day: string | null) {
    if (day === null || (day && !isPastDay(day))) {
      error = { which, text: t.badDate };
      return;
    }
    if (day === shown(which)) return;
    error = null;
    const mine = (waiting = { ...waiting, [which]: day || null });
    try {
      await onsave({ [which]: day || null });
    } catch (e) {
      error = { which, text: sentence(e) };
    }
    if (waiting === mine) waiting = {};
  }

  let timeField = $state<HTMLInputElement>();
  let timeError = $state(""); // of its own: a date that is corrected says nothing of the time
  const time = $derived(pass.minutes === null ? "" : timeText(pass.minutes, app.settings, true));
  // What is being typed is not written over by an answer that comes meanwhile.
  const followTime = (el: HTMLInputElement) => {
    const text = time;
    if (document.activeElement !== el) el.value = text;
  };
  /** Answers false when what is typed could not be stored. What is no time stays there to be corrected. */
  async function saveTime(): Promise<boolean> {
    const typed = timeField!.value;
    const was = time;
    const minutes = minutesOf(typed);
    if (minutes === undefined) return (timeError = t.work.badTime), false;
    timeError = "";
    try {
      if (minutes !== pass.minutes) await ontime!(minutes && Math.min(minutes, 600_001)); // one more than Rust takes, which refuses it in words
    } catch (e) {
      timeError = sentence(e);
    }
    await tick();
    // "90" is written "1h 30m", and what was typed meanwhile stays. Escape put back what is no longer stored.
    if (timeField && [typed, was].includes(timeField.value)) timeField.value = time;
    return !timeError;
  }
  $effect(() => {
    if (!ontime) timeError = ""; // it goes away with its field
  });
  function onTimeKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key !== "Escape" || e.currentTarget.value === time) return;
    e.preventDefault();
    e.currentTarget.value = time;
    timeError = "";
  }
  // The browser only tells a change when the person leaves the field: the window that closes asks, also of what could not be read before.
  $effect(() => {
    const check = async () => !!timeField && timeField.value.trim() !== time && !(await saveTime());
    unsaved.add(check);
    return () => void unsaved.delete(check);
  });

  // Clicking the menu leaves the field and, a moment later, the page: the person had no time to read why the date was refused.
  onDestroy(() => {
    if (error || timeError) fail(error?.text ?? timeError);
  });
</script>

{#snippet date(which: Which, name: string)}
  <div>
    <label for="{uid}-{which}">{name}</label>
    <DateInput
      id="{uid}-{which}"
      label={name}
      value={shown(which)}
      invalid={error?.which === which}
      describedby="{uid}-error"
      oninput={() => (error = null)}
      oncancel={() => (error = null)}
      oncommit={(day) => save(which, day)} />
  </div>
{/snippet}

{#if started}{@render date("started_on", t.work.started)}{/if}
{#if finished}{@render date("finished_on", t.work.finished)}{/if}
{#if ontime}
  <div>
    <label for="{uid}-time">{t.work.time}</label>
    <input id="{uid}-time" class="field" placeholder={t.work.optional} maxlength="20" autocomplete="off" aria-invalid={!!timeError || undefined} aria-describedby="{uid}-error" bind:this={timeField} {@attach followTime} onchange={saveTime} onkeydown={onTimeKey} />
  </div>
{/if}
<p class="err" role="alert" id="{uid}-error">{[error?.text, timeError].filter(Boolean).join(" ")}</p>

<style>
  div{display:grid;gap:3px;min-width:0}
  label{font-size:.86em;color:var(--dim)}
  input{width:100%;min-width:0}
  .err{grid-column:1/-1;order:1} /* under the whole line, also under what the page puts after the dates */
</style>
