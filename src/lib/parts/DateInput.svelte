<script lang="ts">
  import { dateOrder, FIRST_DAY, parseTyped, showTyped, today } from "../dates";
  import { app } from "../state.svelte";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // A day typed in the order of the settings, or chosen in the calendar. `value` is the day to show (`YYYY-MM-DD` or "").
  // `future`: a day after today is fine too.
  // oninput: each change of the text, as a day, "" when empty, or null when it cannot be read.
  // oncommit: Enter, leaving a changed field, or a day chosen in the calendar. With it, the field shows `value` again afterwards.
  let { id, label, value, invalid = false, future = false, describedby, oninput, oncommit, oncancel }: {
    id: string;
    label?: string;
    value: string;
    invalid?: boolean;
    future?: boolean;
    describedby?: string;
    oninput?: (day: string | null) => void;
    oncommit?: (day: string | null) => unknown;
    oncancel?: () => void;
  } = $props();

  const order = $derived(dateOrder(app.settings));
  let field = $state<HTMLInputElement>();
  let picker = $state<HTMLInputElement>();
  let changed = false;

  const read = (text: string) => (text.trim() ? parseTyped(text, order) : "");
  const shown = () => (value ? showTyped(value, order) : "");

  // The field keeps its own text while the person changes it. The rest of the time it shows the day.
  // Not while it has the focus: a date half typed into an empty field tells nothing.
  const follow = (el: HTMLInputElement) => {
    const text = shown();
    if (!changed && document.activeElement !== el) el.value = text;
  };

  async function commit(day: string | null) {
    changed = false;
    await oncommit?.(day);
    if (oncommit && !changed && field) field.value = shown(); // with the focus still in it, `follow` leaves it alone
  }

  function onkeydown(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === "Enter" && changed) commit(read(e.currentTarget.value));
    else if (e.key === "Escape" && changed) {
      e.preventDefault();
      changed = false;
      e.currentTarget.value = shown();
      oncancel?.();
    }
  }

  function open() {
    if (!picker) return;
    picker.max = future ? "" : today();
    picker.value = value;
    try {
      picker.showPicker?.();
    } catch {} // refused when the window is not in front: the typed field still works
  }

  function picked() {
    if (!picker || !field) return;
    const day = picker.value;
    field.value = day ? showTyped(day, order) : "";
    changed = false;
    oninput?.(day);
    commit(day);
  }
</script>

<span class="dateinput">
  <input
    class="field"
    {id}
    bind:this={field}
    inputmode="numeric"
    autocomplete="off"
    placeholder={t.datePlaceholder[order]}
    aria-label={label}
    aria-invalid={invalid ? "true" : undefined}
    aria-describedby={describedby}
    {@attach follow}
    {onkeydown}
    oninput={(e) => {
      changed = true;
      oninput?.(read(e.currentTarget.value));
    }}
    onblur={(e) => changed && commit(read(e.currentTarget.value))} />
  <button type="button" class="pick" aria-label={t.chooseDate(label ?? "")} title={t.chooseDate(label ?? "")} onclick={open}><Icon name="calendar" /></button>
  <!-- Rendered, so that it can open its calendar beside the button; out of sight, of the tab order and of the screen reader. -->
  <input class="hidden" type="date" tabindex="-1" aria-hidden="true" min={FIRST_DAY} max={future ? undefined : today()} bind:this={picker} onchange={picked} />
</span>

<style>
  .dateinput{position:relative;display:block;min-width:0}
  .field{width:100%;padding-right:36px}
  .pick{position:absolute;top:50%;right:4px;transform:translateY(-50%);display:grid;place-items:center;width:28px;height:28px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:transparent;color:var(--dim)}
  .pick:hover{color:var(--ink);background:var(--raise)}
  /* The field's ring stays while the focus is in the button; the button also gets the hover look. */
  .pick:focus-visible{outline:0;color:var(--ink);background:var(--raise)}
  .dateinput:focus-within .field{outline:2px solid var(--accent);outline-offset:2px}
  .hidden{position:absolute;right:0;bottom:0;width:1px;height:1px;opacity:0;pointer-events:none;border:0;padding:0}
</style>
