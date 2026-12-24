<script lang="ts">
  import { onDestroy } from "svelte";
  import { isPastDay } from "../dates";
  import { fail, sentence } from "../state.svelte";
  import { t } from "../strings";
  import type { Pass } from "../types";
  import DateInput from "./DateInput.svelte";

  type Which = "started_on" | "finished_on";
  type Dates = Partial<Pick<Pass, Which>>;

  // onsave: gets only the date that changed; refuses with the sentence to show.
  let { pass, started, finished, onsave }: { pass: Pass; started: boolean; finished: boolean; onsave: (dates: Dates) => Promise<unknown> } = $props();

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

  // Clicking the menu leaves the field and, a moment later, the page: the person had no time to read why the date was refused.
  onDestroy(() => {
    if (error) fail(error.text);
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
<p class="err" role="alert" id="{uid}-error">{error?.text ?? ""}</p>

<style>
  div{display:grid;gap:3px;min-width:0}
  label{font-size:.86em;color:var(--dim)}
  .err{grid-column:1/-1;order:1} /* under the whole line, also under what the page puts after the dates */
</style>
