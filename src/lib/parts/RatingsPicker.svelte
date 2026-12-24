<script lang="ts">
  import { CRITICS_AND_AUDIENCE } from "../compare";
  import { app, changeSettings, fail } from "../state.svelte";
  import { t } from "../strings";

  // Which External Ratings the person sees, one switch each: Rotten Tomatoes has one for its critics and its audience. It changes what is on screen, and erases nothing.
  const { origins, label }: { origins: string[]; label: string } = $props();
  const off = $derived(app.settings.ratings_off);
  const all = $derived([...new Set(origins.map((o) => (CRITICS_AND_AUDIENCE.includes(o) ? CRITICS_AND_AUDIENCE[0] : o)))]);
  const under = (origin: string) => (CRITICS_AND_AUDIENCE.includes(origin) ? CRITICS_AND_AUDIENCE : [origin]);

  function flip(origin: string) {
    const mine = under(origin);
    changeSettings((s) => {
      const others = s.ratings_off.filter((o) => !mine.includes(o));
      return { ...s, ratings_off: mine.every((o) => s.ratings_off.includes(o)) ? others : [...others, ...mine] };
    }).catch(fail);
  }
</script>

<div class="pick" role="group" aria-label={label}>
  {#each all as origin (origin)}
    <label>
      <input
        type="checkbox"
        checked={under(origin).some((o) => !off.includes(o))}
        onclick={(e) => {
          e.preventDefault(); // it changes when Rust has stored it
          flip(origin);
        }} />
      {t.work.origins[origin] ?? origin}
    </label>
  {/each}
</div>

<style>
  .pick{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,15em),1fr));gap:7px 16px}
  label{display:flex;gap:8px;align-items:center;min-width:0}
  input{flex:none;accent-color:var(--ink);width:17px;height:17px;margin:0}
</style>
