<script lang="ts">
  import { onDestroy } from "svelte";
  import { fail, sentence } from "../state.svelte";
  import { t } from "../strings";
  import DateInput from "./DateInput.svelte";

  // The last day of a movie in theaters, which only the person can tell. `of`: its title, where there is one of these for each of many movies.
  // onsave: gets a day that changed, or null when it was taken out; refuses with the sentence to show.
  let { id, value, of, onsave }: { id: string; value: string | null; of?: string; onsave: (day: string | null) => Promise<unknown> } = $props();
  const name = t.calendar.theatersUntil;
  let error = $state("");
  let gone = false;

  // day: "" is an empty field, null is a text that is not a day.
  async function save(day: string | null) {
    if (day === null) return void (error = t.calendar.form.badDay);
    error = "";
    if ((day || null) === value) return;
    try {
      await onsave(day || null);
    } catch (e) {
      if (gone) fail(e);
      else error = sentence(e);
    }
  }
  // A click on the menu, or a shortcut, leaves the field and the page at once: there was no time to read it.
  onDestroy(() => {
    gone = true;
    if (error) fail(error);
  });
</script>

<div>
  <label for={id}>{name}</label>
  <DateInput future {id} label={of ? `${name}: ${of}` : name} value={value ?? ""} invalid={!!error} describedby="{id}-error" oninput={() => (error = "")} oncancel={() => (error = "")} oncommit={save} />
  <p class="err" role="alert" id="{id}-error">{error}</p>
</div>

<style>
  div{display:grid;gap:3px;width:min(13em,100%)}
  label{font-size:.86em;color:var(--dim)}
</style>
