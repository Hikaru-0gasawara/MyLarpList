<script lang="ts">
  import { app, changeSettings, fail } from "../state.svelte";
  import { t } from "../strings";

  // Which External Ratings the person sees, one switch each. It changes what is on screen, and erases nothing.
  const { origins, label }: { origins: string[]; label: string } = $props();
  const off = $derived(app.settings.ratings_off);

  function flip(origin: string) {
    changeSettings((s) => ({ ...s, ratings_off: s.ratings_off.includes(origin) ? s.ratings_off.filter((o) => o !== origin) : [...s.ratings_off, origin] })).catch(fail);
  }
</script>

<div class="pick" role="group" aria-label={label}>
  {#each origins as origin (origin)}
    <label>
      <input
        type="checkbox"
        checked={!off.includes(origin)}
        onclick={(e) => {
          e.preventDefault(); // it changes when Rust has stored it
          flip(origin);
        }} />
      {t.work.origins[origin] ?? origin}
    </label>
  {/each}
</div>

<style>
  .pick{display:grid;grid-template-columns:repeat(auto-fill,minmax(15em,1fr));gap:7px 16px}
  label{display:flex;gap:8px;align-items:center;min-width:0}
  input{flex:none;accent-color:var(--ink);width:17px;height:17px;margin:0}
</style>
