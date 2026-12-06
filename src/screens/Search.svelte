<script lang="ts">
  import * as api from "../lib/api";
  import { searchWorks } from "../lib/library";
  import Poster from "../lib/parts/Poster.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import { app, inOrder, notify, openAdd, openAdded, refreshWorks, say, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { NewWork } from "../lib/types";

  const text = $derived(app.search.text.trim());
  const found = $derived(searchWorks(shownWorks(), text, app.search.type));

  $effect(() => {
    say(text ? t.search.count(found.length) : "");
    return () => say("");
  });

  async function add(fields: NewWork) {
    const work = await inOrder(() => api.createWork(fields));
    refreshWorks();
    if (app.route.screen === "search") openAdded(work.id);
    else notify(t.add.added(work.title)); // the person did not wait, and is somewhere else now
  }
</script>

{#if text}
  <h2>{t.search.inList} <span class="n">{found.length}</span></h2>
  {#if found.length}
    <div class="posters">
      {#each found.slice(0, app.limit) as work (work.id)}<Poster {work} />{/each}
    </div>
  {:else}
    <p class="dim">{t.search.none(text)}</p>
  {/if}
{:else}
  <h1>{t.add.title}</h1>
  <p class="dim">{t.add.hint}</p>
{/if}

{#if app.search.adding || !found.length}
  <!-- Once the person is in the form, the search no longer closes it. -->
  <section class="panel" aria-label={t.add.byHand} onfocusin={() => (app.search.adding = true)}>
    <h2>{t.add.byHand}</h2>
    <WorkForm title={app.search.text} type={app.search.type} fields={app.search.form} onsave={add} />
  </section>
{:else}
  <button class="btn" onclick={openAdd}>{t.add.byHand}</button>
{/if}

<style>
  h1{margin-bottom:8px}
  p{overflow-wrap:anywhere}
  .panel{container-type:inline-size;max-width:640px;margin-top:22px}
  .btn{margin-top:26px}
</style>
