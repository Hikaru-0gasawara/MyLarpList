<script lang="ts">
  import { homeRows, pickPlanned } from "../lib/home";
  import Icon from "../lib/parts/Icon.svelte";
  import NowCard from "../lib/parts/NowCard.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import { app, go, openAdd, openRow, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";

  const shown = $derived(shownWorks());
  const rows = $derived(homeRows(shown, app.settings));
  // An empty In progress row has its own Pick button, so the header shows only one.
  const rowPicks = $derived(rows.some((r) => r.key === "in_progress" && !r.works.length));
  const hasPlanned = $derived(shown.some((w) => w.status === "planned"));

  function pick() {
    const work = pickPlanned(shown);
    if (work) go({ screen: "work", id: work.id });
  }
</script>

{#if !shown.length}
  <div class="empty">
    <Icon name="all" />
    {#if app.works.length}
      <p>{t.library.allOff}</p>
      <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
    {:else}
      <p>{t.library.empty}</p>
      <button class="btn" onclick={() => openAdd()}>{t.library.addFirst}</button>
    {/if}
  </div>
{:else}
  <div class="head">
    <h1>{t.pages.home}</h1>
    {#if hasPlanned && !rowPicks}<button class="btn" onclick={pick}>{t.home.pick}</button>{/if}
  </div>
  {#each rows as row (row.key)}
    {@const name = t.home.rows[row.key]}
    <section>
      <div class="head">
        <h2>{name} <span class="n">{row.total.toLocaleString("en-US")}</span></h2>
        {#if row.works.length}<button class="btn" aria-label={row.key === "in_progress" || row.key === "up_next" ? t.home.seeEverything : t.home.seeAll(name)} onclick={() => openRow(row.key)}>{t.home.seeAllShort}</button>{/if}
      </div>
      {#if row.key === "in_progress" && row.works.length}
        <ul class="cards" aria-label={name}>
          {#each row.works as work (work.id)}<li><NowCard {work} /></li>{/each}
        </ul>
      {:else if row.works.length}
        <PosterRow label={name} items={row.works} key={(work) => work.id}>
          {#snippet item(work, i, tab)}<Poster {work} {i} {tab} />{/snippet}
        </PosterRow>
      {:else}
        <p class="dim">{t.home.nothingInProgress}</p>
        {#if hasPlanned}<button class="btn" onclick={pick}>{t.home.pick}</button>{/if}
      {/if}
    </section>
  {/each}
{/if}

<style>
  section{margin-bottom:26px}
  .head h2{margin:0}
  .head{display:flex;align-items:center;justify-content:space-between;gap:16px;margin-bottom:10px}
  /* What is in progress, all in view: low cards side by side, as many as fit a line. */
  .cards{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,300px),1fr));gap:12px}
</style>
