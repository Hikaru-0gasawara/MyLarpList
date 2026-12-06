<script lang="ts">
  import { homeRows, pickPlanned } from "../lib/home";
  import Icon from "../lib/parts/Icon.svelte";
  import Poster from "../lib/parts/Poster.svelte";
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

  // Tab walks the posters of a row; so do the arrows.
  function arrows(e: KeyboardEvent & { currentTarget: HTMLElement }) {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step || e.altKey || e.ctrlKey || e.shiftKey) return;
    const all = [...e.currentTarget.querySelectorAll<HTMLElement>(".poster")];
    const next = all[all.indexOf(e.target as HTMLElement) + step];
    if (!next) return;
    e.preventDefault();
    next.focus();
  }
</script>

{#if !shown.length}
  <div class="empty">
    <Icon name="all" />
    {#if app.works.length}
      <p>{t.library.allOff}</p>
      <button class="btn main" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
    {:else}
      <p>{t.library.empty}</p>
      <button class="btn main" onclick={openAdd}>{t.library.addFirst}</button>
    {/if}
  </div>
{:else}
  <div class="head">
    <h1>{t.pages.home}</h1>
    {#if hasPlanned && !rowPicks}<button class="btn" onclick={pick}>{t.home.pick}</button>{/if}
  </div>
  {#each rows as row (row.key)}
    <section>
      <div class="head">
        <h2>{t.home.rows[row.key]}</h2>
        {#if row.works.length}<button class="btn" aria-label={t.home.seeAll(t.home.rows[row.key])} onclick={() => openRow(row.key)}>{t.home.seeAllShort}</button>{/if}
      </div>
      {#if row.works.length}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="row" onkeydown={arrows}>
          {#each row.works as work (work.id)}<Poster {work} />{/each}
        </div>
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
  .row{display:grid;grid-auto-flow:column;grid-auto-columns:var(--cover);gap:calc(16px*var(--space));align-items:start;overflow-x:auto;padding:6px 6px 12px;margin:-6px -6px 0}
</style>
