<script lang="ts">
  import { searchWorks } from "../lib/library";
  import Poster from "../lib/parts/Poster.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/strings";

  const found = $derived(searchWorks(app.works, app.search.text, app.search.type));
</script>

{#if app.search.text.trim()}
  <div aria-live="polite">
    <h2>{t.search.inList} <span class="n">{found.length}</span></h2>
    {#if !found.length}<p class="dim">{t.search.none(app.search.text.trim())}</p>{/if}
  </div>
  <div class="posters">
    {#each found as work (work.id)}<Poster {work} />{/each}
  </div>
{:else}
  <h1>{t.search.title}</h1>
  <p class="dim">{t.search.hint}</p>
{/if}

<style>
  h1{margin-bottom:12px}
  p{overflow-wrap:anywhere}
</style>
