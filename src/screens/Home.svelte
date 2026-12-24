<script lang="ts">
  import { untrack } from "svelte";
  import { weekdayOf } from "../lib/calendar";
  import { formatDay, today } from "../lib/dates";
  import { askFirst, askSuggested, askTypes, fromCatalog, newsShown, readCodes, readMarks, reasonOf, suggestionsOf, visible } from "../lib/discover.svelte";
  import { homeRows, mixed, ROW, type HomeRow } from "../lib/home";
  import { onTypes } from "../lib/library";
  import DiscoverPoster from "../lib/parts/DiscoverPoster.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import NewsPoster from "../lib/parts/NewsPoster.svelte";
  import NowCard from "../lib/parts/NowCard.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import PlusOne from "../lib/parts/PlusOne.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import RowHead from "../lib/parts/RowHead.svelte";
  import { app, go, keyOf, openAdd, openRow, shownWorks } from "../lib/state.svelte";
  import { canSuggest } from "../lib/suggest";
  import { t } from "../lib/strings";

  let day = $state(today());
  const shown = $derived(shownWorks());
  const rows = $derived(homeRows(shown, app.settings));
  const nameOf = ({ key, type }: HomeRow) => (type ? t.home.inProgress(t.types[type].many) : t.home.rows[key]);

  // The rows of one type stand side by side while they are short, so they are drawn in one box.
  const groups = $derived.by(() => {
    const out: HomeRow[][] = [];
    for (const row of rows) if (row.type && out.at(-1)?.[0].type) out.at(-1)!.push(row);
      else out.push([row]);
    return out;
  });

  // What is popular and what may be suggested come from Discover, which keeps them. Without an answer there is no row.
  const has = (key: string) => rows.some((row) => row.key === key) && shown.length > 0;
  const suggests = $derived(has("suggested") && app.settings.suggestions);
  const asks = $derived(has("popular") || suggests);
  const types = $derived(onTypes(app.settings).filter((x) => app.popular.types?.includes(x)));
  $effect(() => {
    if (asks) untrack(() => void askTypes());
  });
  $effect(() => {
    const [popular, suggested] = [has("popular") && types.length > 0, suggests && types.length > 0];
    untrack(() => {
      if (popular) askFirst(types);
      if (suggested) askSuggested(types);
    });
  });
  $effect(() => {
    void app.works;
    if (asks) void readCodes();
  });
  $effect(() => {
    void app.checks; // the check in the background may bring news
    if (asks || has("news")) void readMarks();
  });
  const news = $derived(newsShown());
  const suggested = $derived(suggestionsOf(types).filter((s) => !s.warning).slice(0, ROW)); // a warning needs more room than a cover has
  // A work that was in the list before is left out; one added from this row stays in its place.
  const popular = $derived(mixed(types.map((x) => visible(app.popular.of[x]?.reply.found ?? [], true))));
  // Until every type answered, the row waits as high as it will be: one that came later would push the rows below from under the pointer.
  const early = $derived(!app.popular.types || types.some((x) => !app.popular.of[x] || (app.popular.of[x].busy && !app.popular.of[x].reply.found.length)));
  const guessing = $derived(suggests && canSuggest(shown) && (!app.popular.types || types.some((x) => !app.popular.suggested[x]?.reply)));
  const catalogs = $derived(new Set(types.filter((x) => app.popular.of[x]?.reply.catalog)));
</script>

{#snippet covers(row: HomeRow)}
  <section>
    <div class="head"><RowHead name={nameOf(row)} count={row.total} onopen={() => openRow(row.key, row.type)} /></div>
    <PosterRow label={nameOf(row)} items={row.works} key={(work) => work.id} all={{ count: row.total, onopen: () => openRow(row.key, row.type) }}>
      {#snippet item(work, i, tab)}
        <Poster {work} {i} {tab} progress={row.key === "in_progress"} rated={row.key === "planned"} />
        {#if row.key === "in_progress"}<PlusOne {work} {tab} />{/if}
      {/snippet}
    </PosterRow>
  </section>
{/snippet}

{#snippet coming(row: HomeRow)}
  <section>
    <div class="head"><RowHead name={nameOf(row)} /></div>
    <p class="wait dim">{t.discover.loading(nameOf(row))}</p>
  </section>
{/snippet}

<svelte:window onfocus={() => (day = today())} />
<PageTitle name={t.pages.home} said={`${t.stats.when.weekdays[weekdayOf(day)]}, ${formatDay(day, app.settings)}`} />
{#if !shown.length}
  <div class="empty">
    <Icon name="all" />
    {#if app.works.length}
      <p>{t.library.allOff}</p>
      <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
    {:else}
      <p>{t.library.empty}</p>
      <button class="btn main" onclick={() => go({ screen: "discover", type: "all" })}>{t.library.addFirst}</button>
      <button class="link" onclick={() => openAdd()}>{t.add.byHand}</button>
    {/if}
  </div>
{:else}
  {#each groups as group (group[0].key)}
    {@const [row] = group}
    {#if row.key === "continue"}
      <section>
        <div class="head"><RowHead name={nameOf(row)} count={row.total || undefined} onopen={row.total ? () => openRow(row.key) : undefined} /></div>
        {#if row.works.length}
          <ul class="cards" aria-label={nameOf(row)}>
            {#each row.works as work (work.id)}<li><NowCard {work} /></li>{/each}
          </ul>
        {:else}
          <p class="dim">{t.home.nothingInProgress}</p>
        {/if}
      </section>
    {:else if row.type}
      <div class="types">{#each group as one (one.type)}{@render covers(one)}{/each}</div>
    {:else if row.key === "popular"}
      {#if early}{@render coming(row)}
      {:else if popular.length}
        <section>
          <div class="head"><RowHead name={nameOf(row)} onopen={() => openRow(row.key)} /></div>
          <PosterRow label={nameOf(row)} items={popular} key={keyOf} all={{ count: null, onopen: () => openRow(row.key) }}>
            {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={catalogs.has(f.media_type)} {i} {tab} />{/snippet}
          </PosterRow>
        </section>
      {/if}
    {:else if row.key === "news"}
      {#if news.length}
        <section>
          <div class="head"><RowHead name={nameOf(row)} onopen={() => openRow(row.key)} /></div>
          <PosterRow label={nameOf(row)} items={news} key={(x) => x.news.id}>
            {#snippet item(x, i, tab)}<NewsPoster {...x} {i} {tab} />{/snippet}
          </PosterRow>
        </section>
      {/if}
    {:else if row.key === "suggested"}
      {#if guessing}{@render coming(row)}
      {:else if suggested.length}
        <section>
          <div class="head"><RowHead name={nameOf(row)} onopen={() => openRow(row.key)} /></div>
          <PosterRow label={nameOf(row)} items={suggested} key={(s) => keyOf(s.found)} all={{ count: null, onopen: () => openRow(row.key) }}>
            {#snippet item(s, i, tab)}<DiscoverPoster found={s.found} catalog={fromCatalog(s.found)} {i} {tab} why={reasonOf(s, app.settings, 1)} />{/snippet}
          </PosterRow>
        </section>
      {/if}
    {:else}
      {@render covers(row)}
    {/if}
  {/each}
{/if}

<style>
  section{margin-bottom:30px}
  .head{margin-bottom:12px}
  /* What was marked last, all in view: low cards side by side, as many as fit a line. */
  .cards{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,300px),1fr));gap:12px}
  /* A row takes the width of its covers, two at least, and another one goes beside it when there is room. */
  .types{display:flex;flex-wrap:wrap;column-gap:calc(40px*var(--space))}
  .types section{min-width:min(100%,calc(var(--cover)*2 + 16px*var(--space)));max-width:100%}
  .types :global(li>.plus){position:absolute;top:8px;right:8px}
</style>
