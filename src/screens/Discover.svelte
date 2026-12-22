<script lang="ts">
  import { tick, untrack } from "svelte";
  import { addAs, bookmark, changeStatus } from "../lib/adding";
  import { LETTERS } from "../lib/alphabet";
  import { askPage, askTitles, askTypes, kindOf, Popular, readCodes, viaOf, whyNone } from "../lib/discover.svelte";
  import { onTypes } from "../lib/library";
  import FoundPoster from "../lib/parts/FoundPoster.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import { byStep, rove } from "../lib/roving";
  import { app, go, keyOf, nearEnd, openAdd, PAGE, say, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { Found, MediaType } from "../lib/types";

  // What is popular: a row for each type, or everything of one type, the best known first or from A to Z.
  let { type }: { type: MediaType | "all" } = $props();

  const ROW = 20;
  const types = $derived(onTypes(app.settings).filter((x) => app.popular.types?.includes(x)));

  // Kept in `app`, so that Back finds them. Only what is missing is asked for.
  $effect(() => {
    void type; // each type is a visit
    untrack(() => void askTypes());
  });
  $effect(() => {
    for (const x of type === "all" ? types : [type]) if (!app.popular.of[x]) untrack(() => void askPage(x, (app.popular.of[x] = new Popular())));
  });
  $effect(() => () => say(""));

  // A work of the list has its cover here too, with its status: added from this screen, or known by one of its codes.
  $effect(() => {
    void app.works;
    void readCodes();
  });
  const byId = $derived(new Map(shownWorks().map((w) => [w.id, w])));
  const workOf = (key: string) => byId.get(app.added[key] ?? app.joined[key] ?? app.codes[key]) ?? null;

  // The page of one type.
  const list = $derived(type === "all" ? undefined : app.popular.of[type]);
  const ordered = $derived(app.letter !== null && !!list?.reply.titles);
  const works = $derived((ordered ? list?.titles?.found : list?.reply.found) ?? []);
  const starts = $derived(list?.titles?.starts ?? {});
  const rest = $derived(ordered && app.letter ? works.slice(starts[app.letter]) : works); // from the letter that was pressed
  const shown = $derived(rest.slice(0, app.limit));

  let cur = $state(""); // the key of the cover with the tab stop
  const at = $derived(Math.max(0, shown.findIndex((f) => keyOf(f) === cur)));
  let grid = $state<HTMLElement>();
  let bar = $state<HTMLElement>(); // the letters, which stay at the top
  let barHeight = $state(0);
  const columns = () => getComputedStyle(grid!).gridTemplateColumns.split(" ").length;

  $effect(() => {
    if (ordered && type !== "all" && list) untrack(() => void askTitles(type, list));
  });

  /** Draws more of the list, and once all of it is drawn asks its Source for the next page. */
  function grow() {
    if (type === "all" || !list) return;
    if (shown.length < rest.length) app.limit += PAGE;
    else if (!ordered && list.reply.more && !list.reply.problem) void askPage(type, list);
  }
  $effect(() => {
    app.more = grow;
    return () => {
      if (app.more === grow) app.more = null;
    };
  });

  /** Fills a window taller than what is drawn, where nothing scrolls. */
  function fit() {
    barHeight = bar?.offsetHeight ?? 0;
    const main = document.querySelector("main");
    if (main && nearEnd(main)) grow();
  }
  $effect(() => {
    void [type, bar, shown.length, rest.length];
    untrack(fit);
  });

  function order(letter: string | null) {
    app.letter = letter;
    app.limit = PAGE;
  }

  async function toLetter(letter: string) {
    order(letter);
    await tick();
    const first = grid?.querySelector<HTMLElement>("[data-i]");
    first?.focus({ preventScroll: true });
    first?.scrollIntoView?.({ block: "nearest" }); // its scroll margin keeps it out from under the letters
  }

  /** The button that asks again goes away at once, so the focus goes to what is there: the last cover, or else this heading. */
  async function again(ask: () => unknown, heading: string) {
    say(""); // so that the same sentence is read again
    const last = grid?.querySelector<HTMLElement>("li:last-child [data-i]");
    void ask();
    await tick();
    (last ?? document.getElementById(heading))?.focus({ preventScroll: true });
  }

  const sourcesTab = () => go({ screen: "settings", tab: "sources" });
</script>

<svelte:window onresize={fit} />

{#snippet via(source: string, here: boolean)}<span class="via"><Icon name={here ? "here" : "live"} />{viaOf(source, here)}</span>{/snippet}

{#snippet cover(f: Found, i: number, tab: 0 | -1, catalog: boolean)}
  {@const work = workOf(keyOf(f))}
  <FoundPoster found={f} {catalog} {i} {tab} {work} onbookmark={() => bookmark(f)} onstatus={(s) => (work ? changeStatus(work, s) : addAs(f, s))} />
{/snippet}

{#snippet failed(text: string, ask: () => unknown, heading: string)}
  <div class="box">
    <p>{text} {t.discover.unaffected}</p>
    <button class="btn" onclick={() => again(ask, heading)}>{t.found.retry}</button>
  </div>
{/snippet}

<!-- What stands where the popular works of a type would be. -->
{#snippet instead(x: MediaType, one: Popular | undefined, heading: string)}
  {#if !one || one.busy}
    <p class="wait dim">{t.discover.loading(kindOf(x))}</p>
  {:else if one.reply.problem}
    {@render failed(one.reply.problem, () => askPage(x, one), heading)}
  {:else}
    <div class="box">
      <p>{whyNone(x, one.reply)}</p>
      {#if one.reply.source === null}
        <button class="btn solid" onclick={sourcesTab}>{t.found.openSources}</button>
        <button class="btn" onclick={() => openAdd(x)}>{t.add.byHand}</button>
      {/if}
    </div>
  {/if}
{/snippet}

<div class="head">
  <h1 id="discover" tabindex="-1">{t.pages.discover}</h1>
  {#if types.length}
    <div class="chips" role="group" aria-label={t.discover.type}>
      {#each ["all", ...types] as const as x (x)}
        <button class="chip" aria-pressed={type === x} onclick={() => type === x || go({ screen: "discover", type: x })}>{x === "all" ? t.types.all.one : t.types[x].many}</button>
      {/each}
    </div>
  {/if}
</div>

{#if type !== "all"}
  {@const popular = t.discover.popular(kindOf(type))}
  <div class="bar">
    {#if ordered}
      {@render via(list!.reply.titles!, true)}
      {#if works.length}<p class="dim">{t.discover.inOrder(works.length, kindOf(type))}</p>{/if}
    {:else if works.length}
      {@render via(list!.reply.source!, list!.reply.catalog)}
    {/if}
    {#if list?.reply.titles}
      <div class="seg" role="group" aria-label={t.discover.order}>
        <button aria-pressed={!ordered} onclick={() => order(null)}>{t.discover.byPopularity}</button>
        <button aria-pressed={ordered} onclick={() => order("")}>{t.discover.fromAToZ}</button>
      </div>
    {/if}
  </div>
  {#if works.length}
    {#if ordered}
      <div class="letters" role="group" aria-label={t.discover.letters} bind:this={bar}>
        {#if "#" in starts}<button aria-label={t.discover.numbers} aria-pressed={app.letter === "#"} onclick={() => toLetter("#")}>#</button>{/if}
        {#each LETTERS as letter (letter)}<button disabled={!(letter in starts)} aria-pressed={app.letter === letter} onclick={() => toLetter(letter)}>{letter}</button>{/each}
      </div>
    {/if}
    {#if type === "movie" && (ordered ? list!.reply.titles : list!.reply.source) === "imdb"}<NoPictures />{/if}
    <ul class="grid" style:--under="{barHeight}px" aria-label={ordered ? t.discover.listOf(t.types[type].many) : popular} bind:this={grid} use:rove={{ move: (key, i, n) => byStep(1, columns())(key, i, n), set: (i) => (cur = keyOf(shown[i])) }}>
      {#each shown as f, i (keyOf(f))}<li>{@render cover(f, i, i === at ? 0 : -1, ordered || list!.reply.catalog)}</li>{/each}
    </ul>
    {#if !ordered}
      <div class="foot dim">
        {#if list!.busy}
          <p>{t.discover.loadingMore}</p>
        {:else if list!.reply.problem}
          <p>{list!.reply.problem}</p>
          <button class="btn" onclick={() => again(() => askPage(type, list!), "discover")}>{t.found.retry}</button>
        {/if}
      </div>
    {/if}
  {:else if ordered && list!.titlesProblem}
    {@render failed(list!.titlesProblem, () => askTitles(type, list!), "discover")}
  {:else if ordered}
    <p class="wait dim">{t.discover.loadingOrder(kindOf(type))}</p>
  {:else}
    {@render instead(type, list, "discover")}
  {/if}
{:else if app.popular.types && !types.length}
  <div class="box">
    <p>{t.found.noneServed}</p>
    <button class="btn solid" onclick={sourcesTab}>{t.found.openSources}</button>
  </div>
{:else}
  {#each types as x (x)}
    {@const one = app.popular.of[x]}
    {@const popular = t.discover.popular(kindOf(x))}
    <section aria-labelledby="popular-{x}">
      <div class="over">
        <h2 id="popular-{x}" tabindex="-1">{popular}</h2>
        {#if one?.reply.found.length}
          {@render via(one.reply.source!, one.reply.catalog)}
          <button class="btn" aria-label={t.discover.seeAll(kindOf(x))} onclick={() => go({ screen: "discover", type: x })}>{t.home.seeAllShort}</button>
        {/if}
      </div>
      {#if one?.reply.found.length}
        {#if x === "movie" && one.reply.source === "imdb"}<NoPictures />{/if}
        <PosterRow label={popular} items={one.reply.found.slice(0, ROW)} key={keyOf}>
          {#snippet item(f, i, tab)}{@render cover(f, i, tab, one.reply.catalog)}{/snippet}
        </PosterRow>
      {:else}
        {@render instead(x, one, `popular-${x}`)}
      {/if}
    </section>
  {/each}
{/if}

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:12px 20px;margin-bottom:18px}
  section{margin-bottom:24px}
  h2{margin:0}
  .over{display:flex;flex-wrap:wrap;align-items:center;gap:4px 12px;min-height:2.3em;margin-bottom:8px}
  .over .btn{padding:4px 10px;font-size:.92em}
  .via{display:inline-flex;align-items:center;gap:5px;font-size:.9em;color:var(--dim)}
  .via :global(svg.ic){width:1.15em;height:1.15em}
  .wait{min-height:calc(var(--cover)*1.5 + 5em)} /* as high as the covers to come, so that the rows below stay where they are */
  .box{display:flex;flex-wrap:wrap;gap:8px;padding:16px 18px;border:1px dashed var(--line);border-radius:var(--r);max-width:640px}
  .box p{flex:1 0 100%;margin-bottom:4px;overflow-wrap:anywhere}
  /* A strong button that is not the accent, which no other action here needs. */
  .solid{background:var(--ink);border-color:var(--ink);color:var(--bg);font-weight:600}
  .solid:hover{background:color-mix(in srgb,var(--ink) 84%,var(--bg))}
  .bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;margin-bottom:14px}
  .bar .seg{margin-left:auto}
  /* At the very top of the page, over the padding that App.svelte gives it. */
  .letters{position:sticky;top:-26px;z-index:3;display:grid;grid-template-columns:repeat(auto-fit,minmax(1.7em,1fr));gap:2px;margin:0 -6px 14px;padding:8px 6px;background:var(--bg);border-bottom:1px solid var(--line)}
  .letters button{padding:.5em 0;border:0;border-radius:calc(var(--r)*.5);background:none;font:600 1em/1.15 var(--num);color:var(--ink)}
  .letters button:hover:not(:disabled){background:var(--raise)}
  .letters button:disabled{color:var(--dim);opacity:.4;cursor:default}
  .letters [aria-pressed=true]{background:var(--raise);color:var(--accent)}
  /* Columns as wide as a cover: an item is the box of the buttons over its cover (PosterActions). */
  .grid{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,var(--cover));justify-content:space-between;align-items:start;gap:calc(22px*var(--space)) calc(16px*var(--space))}
  li{position:relative;min-width:0}
  .grid :global(button){scroll-margin-top:calc(var(--under) + 14px)} /* what gets the focus stays out from under the letters */
  .foot{display:grid;justify-items:center;gap:10px;min-height:4em;padding-top:26px;text-align:center}
  @media (max-width:900px){.letters{top:-16px}}
</style>
