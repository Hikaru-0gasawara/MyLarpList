<script lang="ts">
  import { onDestroy } from "svelte";
  import { FIRST_DAY, isPastDay, today } from "../dates";
  import { fail, sentence } from "../state.svelte";
  import { t } from "../strings";
  import type { Pass } from "../types";

  type Which = "started_on" | "finished_on";
  type Dates = Partial<Pick<Pass, Which>>;

  // onsave: gets only the date that changed; refuses with the sentence to show.
  let { pass, started, finished, onsave }: { pass: Pass; started: boolean; finished: boolean; onsave: (dates: Dates) => Promise<unknown> } = $props();

  const uid = $props.id();
  let waiting = $state.raw<Dates>({}); // sent and not answered yet
  let error = $state.raw<{ which: Which; text: string } | null>(null);
  let max = $state(today());
  const changed = { started_on: false, finished_on: false }; // and not sent yet
  let typing = false;

  const shown = (which: Which) => (which in waiting ? waiting[which] : pass[which]) ?? "";

  // The field keeps its own text while the person changes it. The rest of the time it shows the stored date.
  // Not while it has the focus, or its calendar is open: a date half typed into an empty field tells nothing.
  const follow = (which: Which) => (field: HTMLInputElement) => {
    const day = shown(which);
    if (!changed[which] && document.activeElement !== field) field.value = day;
  };

  async function save(which: Which, field: HTMLInputElement) {
    const day = field.value;
    changed[which] = false;
    // Half erased, the field says that it is empty.
    if (field.validity.badInput || (day && !isPastDay(day))) {
      error = { which, text: t.badDate };
      field.value = shown(which);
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
    if (!changed[which]) field.value = shown(which); // with the focus still in it, `follow` leaves it alone
  }

  // Clicking the menu leaves the field and, a moment later, the page: the person had no time to read why the date was refused.
  onDestroy(() => {
    if (error) fail(error.text);
  });

  const isOpen = (which: Which, field: HTMLInputElement) => changed[which] || field.validity.badInput;

  function onKey(e: KeyboardEvent & { currentTarget: HTMLInputElement }, which: Which) {
    const field = e.currentTarget;
    if (e.key === "Enter") {
      if (isOpen(which, field)) save(which, field);
    } else if (e.key === "Escape" && isOpen(which, field)) {
      e.preventDefault();
      changed[which] = false;
      error = null;
      field.value = shown(which);
    } else {
      typing = true;
    }
  }
</script>

{#snippet date(which: Which, name: string)}
  <div>
    <label for="{uid}-{which}">{name}</label>
    <!-- Typing 2019 passes through the years 0002, 0020 and 0201: only a day chosen in the calendar is saved as it changes. -->
    <input
      class="field"
      type="date"
      id="{uid}-{which}"
      min={FIRST_DAY}
      {max}
      aria-invalid={error?.which === which ? "true" : undefined}
      aria-describedby="{uid}-error"
      {@attach follow(which)}
      onfocus={() => (max = today())}
      onpointerdown={() => (typing = false)}
      onkeydown={(e) => onKey(e, which)}
      oninput={() => {
        changed[which] = true;
        error = null;
      }}
      onchange={(e) => typing || save(which, e.currentTarget)}
      onblur={(e) => isOpen(which, e.currentTarget) && save(which, e.currentTarget)} />
  </div>
{/snippet}

{#if started}{@render date("started_on", t.work.started)}{/if}
{#if finished}{@render date("finished_on", t.work.finished)}{/if}
<p class="err" role="alert" id="{uid}-error">{error?.text ?? ""}</p>

<style>
  div{display:grid;gap:3px;min-width:0}
  label{font-size:.86em;color:var(--dim)}
  input{width:100%;min-width:0}
  .err{grid-column:1/-1}
</style>
