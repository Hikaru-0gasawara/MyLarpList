<script lang="ts">
  import { tick, untrack } from "svelte";
  import { LETTERS } from "../lib/alphabet";
  import { today } from "../lib/dates";
  import { askFirst, askNarrowed, askPage, askReleases, askSuggested, askTitles, askTypes, fromCatalog, kindOf, listOf, nameOf, newsShown, Popular, readCodes, readMarks, reasonOf, suggestionsOf, visible, whenOut, whyNone, workOf } from "../lib/discover.svelte";
  import { onTypes } from "../lib/library";
  import DiscoverPoster from "../lib/parts/DiscoverPoster.svelte";
  import FilterButton from "../lib/parts/FilterButton.svelte";
  import NewsPoster from "../lib/parts/NewsPoster.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import PosterGrid from "../lib/parts/PosterGrid.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import RowHead from "../lib/parts/RowHead.svelte";
  import UsedFilters from "../lib/parts/UsedFilters.svelte";
  import Via from "../lib/parts/Via.svelte";
  import { anyWork, app, go, keyOf, nearEnd, openAdd, PAGE, say, shownWorks, type DiscoverView } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import { mixed, ROW } from "../lib/home";
  import { LIKED, likedTopics, tastes } from "../lib/suggest";
  import type { Found, MediaType, Narrow } from "../lib/types";
  import Queue from "./discover/Queue.svelte";
  import Releases from "./discover/Releases.svelte";
  import Suggestions from "./discover/Suggestions.svelte";

  // Four parts. Without a `view`, the lists to browse: rows of every type, or everything of one type, the best known first, the best rated first or from A to Z. "popular" has the best known of every type together, or of one.
  let { type, view }: { type: MediaType | "all"; view?: DiscoverView } = $props();

  const types = $derived(onTypes(app.settings).filter((x) => app.popular.types?.includes(x)));

  // Kept in `app`, so that Back finds them. Only what is missing is asked for.
  $effect(() => {
    void type; // each type is a visit
    untrack(() => void askTypes());
  });
  const chosen = $derived(type === "all" ? types : [type]);
  $effect(() => {
    if (view && view !== "popular") return;
    const wanted = chosen.filter((x) => !app.popular.of[x]);
    untrack(() => askFirst(wanted));
  });
  $effect(() => {
    const [wanted, all] = [chosen, !view && type === "all"];
    void app.popular; // asked again when it is dropped
    untrack(() => {
      if (all || view === "suggestions") askSuggested(wanted);
      if (all || view === "new") askReleases(wanted);
    });
  });
  $effect(() => () => say(""));

  // A work of the list has its cover here too, with its status: added from this screen, or known by one of its codes.
  $effect(() => {
    void app.works;
    void readCodes();
  });
  $effect(() => {
    void app.checks; // the check in the background may bring news
    void readMarks();
  });

  // The rows of All. The suggestions wait for every type, so that the first one is not another a moment later.
  const BEST: Narrow = { ...anyWork(), best: true };
  const MANY = 6; // fewer covers than this are no row
  const browsing = $derived(!view && type === "all");
  const settled = $derived(types.every((x) => !app.popular.suggested[x]?.busy));
  const suggested = $derived(browsing && settled ? suggestionsOf(types).filter((s) => !s.warning) : []); // a warning needs more room than a cover has
  const news = $derived(browsing ? newsShown() : []);
  // Of books there is only what people read this week, and of series what is on the air: both may be old ones.
  const fresh = $derived(browsing ? mixed(types.filter((x) => x !== "book" && x !== "series").map((x) => visible(app.popular.releases[x]?.reply?.lists.find((l) => l.kind === "new")?.found ?? []))) : []);
  const best = $derived(browsing ? mixed(types.map((x) => visible(listOf(x, BEST)?.reply.found ?? []))) : []);
  // The best rated are asked for last, once what is popular came.
  $effect(() => {
    if (!browsing || !types.length || types.some((x) => !app.popular.of[x] || app.popular.of[x].busy)) return;
    const wanted = types.filter((x) => app.popular.of[x]?.reply.best);
    untrack(() => wanted.forEach((x) => askNarrowed(x, BEST)));
  });
  let current = $state<string | null>(null); // the one that the queue shows, which no row repeats
  const below = $derived(suggested.filter((s) => keyOf(s.found) !== current));
  /** What the queue does not have, unless that is too little for a row. */
  const others = $derived.by(() => {
    const queued = new Set(app.queue?.items.map(keyOf));
    const rest = below.filter((s) => !queued.has(keyOf(s.found)));
    return rest.length >= MANY ? rest : below;
  });
  /** "Because you liked": the two liked works that lead to the most. */
  const alike = $derived(
    shownWorks()
      .filter((w) => w.score !== null && w.score >= LIKED)
      .map((work) => ({ work, items: below.filter((s) => s.found.because.includes(work.id)) }))
      .filter((x) => x.items.length >= MANY)
      .sort((a, b) => b.items.length - a.items.length)
      .slice(0, 2),
  );
  /** Rows of the two topics the person likes the most, out of what is already here: nothing more is asked for. */
  const byTopic = $derived.by(() => {
    if (!browsing || !settled || !app.settings.suggestions) return [];
    const all = types.flatMap((x) => [app.popular.of[x]?.reply.found, listOf(x, BEST)?.reply.found, app.popular.suggested[x]?.reply?.found].flatMap((found) => found ?? []));
    const here = [...new Map(visible(all, true).map((f) => [keyOf(f), f])).values()];
    return likedTopics(tastes(shownWorks(), today()))
      .map((topic) => ({ topic, items: here.filter((f) => f.topics?.includes(topic)) }))
      .filter((x) => x.items.length >= MANY)
      .slice(0, 2);
  });

  // The page of one type. `base`: what is popular, which also says what the list may be narrowed to.
  const base = $derived(type === "all" ? undefined : app.popular.of[type]);
  const list = $derived(type === "all" ? undefined : listOf(type, app.narrow));
  const ordered = $derived(app.letter !== null && !!base?.reply.titles);
  const works = $derived((ordered ? base?.titles?.found : list?.reply.found) ?? []);
  const starts = $derived(base?.titles?.starts ?? {});
  const rest = $derived(visible(ordered && app.letter ? works.slice(starts[app.letter]) : works)); // from the letter that was pressed
  const shown = $derived(rest.slice(0, app.limit));

  /** A list of works on screen, of one type. */
  const one = $derived(type !== "all" && (!view || view === "popular"));
  // One of each type in turn, of what every one answered first: a next page would come in between what is on screen.
  const hits = $derived(view === "popular" && type === "all" ? mixed(types.map((x) => visible(app.popular.of[x]?.reply.found ?? [])), Infinity) : []);
  const catalogs = $derived(new Set(types.filter((x) => app.popular.of[x]?.reply.catalog)));
  const cards = $derived(view === "suggestions" ? suggestionsOf(chosen).length : hits.length);

  let grid = $state<HTMLElement>();
  let bar = $state<HTMLElement>(); // the letters, which stay at the top
  let barHeight = $state(0);

  $effect(() => {
    if (ordered && type !== "all" && base) untrack(() => void askTitles(type, base));
  });
  $effect(() => {
    const { narrow } = app;
    void app.popular;
    if (type !== "all" && !view) untrack(() => askNarrowed(type, narrow));
  });

  /** Another list of the type. Only the IMDb Catalog crosses genres with the ratings and the years; the others take one or the other. */
  function narrowTo(change: Partial<Narrow>) {
    let next = { ...app.narrow, ...change };
    if (base?.reply.titles !== "imdb" && next.topic !== null) next = change.topic ? { ...anyWork(), topic: change.topic } : { ...next, topic: null };
    app.narrow = next;
    order(null);
  }
  const used = $derived([
    ...(app.narrow.topic === null ? [] : [{ name: app.narrow.topic, off: () => narrowTo({ topic: null }) }]),
    ...(app.narrow.decade === null ? [] : [{ name: t.discover.decadeOf(app.narrow.decade), off: () => narrowTo({ decade: null }) }]),
  ]);
  let filters = $state<FilterButton>();
  const DECADES = Array.from({ length: 11 }, (_, i) => Math.floor(new Date().getFullYear() / 10) * 10 - i * 10);

  /** Draws more of the list, and once all of it is drawn asks its Source for the next page. */
  function grow() {
    if (app.limit < cards) app.limit += PAGE;
    if (!one || type === "all" || !list) return;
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
    void [type, view, bar, shown.length, rest.length, cards, app.limit];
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

  const VIEWS = [undefined, "popular", "suggestions", "new"] as const;
  /** No Source has lists of the works of the other types by genre, by rating, or alike to another. */
  const SUGGESTED: MediaType[] = ["movie", "series", "anime", "manga", "book", "game"];
  /** The types of a part: not every one has something to suggest, or a list of what is new. */
  const typesOf = (x: DiscoverView | undefined) => types.filter((one) => (x === "new" ? t.discover.lists[one] : x !== "suggestions" || SUGGESTED.includes(one)));
  const toView = (x: DiscoverView | undefined) => go({ screen: "discover", type: type !== "all" && typesOf(x).includes(type) ? type : "all", view: x });

  const sourcesTab = () => go({ screen: "settings", tab: "sources" });
</script>

<svelte:window onresize={fit} />

<!-- A row of covers of All. `more`: what its title opens. -->
{#snippet row(id: string, name: string, items: { found: Found; note?: string; why?: string }[], more?: () => unknown)}
  <section aria-labelledby={id}>
    <div class="rowhead"><RowHead {id} {name} onopen={more} /></div>
    <PosterRow label={name} items={items.slice(0, ROW)} key={(x) => keyOf(x.found)} all={more && { count: null, onopen: more }}>
      {#snippet item(x, i, tab)}<DiscoverPoster found={x.found} catalog={fromCatalog(x.found)} {i} {tab} note={x.note} why={x.why} />{/snippet}
    </PosterRow>
  </section>
{/snippet}

{#snippet failed(text: string, ask: () => unknown, heading: string)}
  <div class="lack">
    <p>{text} {t.discover.unaffected}</p>
    <button class="btn" onclick={() => again(ask, heading)}>{t.found.retry}</button>
  </div>
{/snippet}

<!-- What stands where the works of a list would be. -->
{#snippet instead(x: MediaType, one: Popular | undefined, heading: string)}
  {#if !one || one.busy}
    <p class="wait dim">{t.discover.loading(nameOf(x, one?.filter ?? anyWork()))}</p>
  {:else if one.reply.problem}
    {@render failed(one.reply.problem, () => askPage(x, one), heading)}
  {:else}
    <div class="lack">
      <p>{whyNone(x, one)}</p>
      {#if one.reply.source === null && one === app.popular.of[x]}
        <button class="btn solid" onclick={sourcesTab}>{t.found.openSources}</button>
        <button class="btn" onclick={() => openAdd(x)}>{t.add.byHand}</button>
      {/if}
    </div>
  {/if}
{/snippet}

<PageTitle id="discover" name={t.pages.discover} />
{#if types.length}
  <div class="head">
    <div class="seg" role="group" aria-label={t.discover.view}>
      {#each VIEWS as x (x)}<button aria-pressed={view === x} onclick={() => view === x || toView(x)}>{t.discover.views[x ?? "browse"]}</button>{/each}
    </div>
    <div class="chips" role="group" aria-label={t.discover.type}>
      {#each ["all", ...typesOf(view)] as const as x (x)}
        <button class="chip" aria-pressed={type === x} onclick={() => type === x || go({ screen: "discover", type: x, view })}>{x === "all" ? t.types.all.one : t.types[x].many}</button>
      {/each}
    </div>
  </div>
{/if}

{#if app.popular.types && !types.length}
  <div class="lack">
    <p>{t.found.noneServed}</p>
    <button class="btn solid" onclick={sourcesTab}>{t.found.openSources}</button>
  </div>
{:else if view === "suggestions"}
  <Suggestions types={chosen} />
{:else if view === "new"}
  <Releases types={chosen} />
{:else if view === "popular" && type === "all"}
  {#if hits.length}
    <PosterGrid label={t.discover.views.popular} items={hits.slice(0, app.limit)} key={keyOf} bind:grid>
      {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={catalogs.has(f.media_type)} {i} {tab} />{/snippet}
    </PosterGrid>
  {:else if types.length && types.every((x) => app.popular.of[x] && !app.popular.of[x].busy)}
    {@const failures = types.filter((x) => app.popular.of[x]!.reply.problem)}
    {#if failures.length}
      {@render failed(app.popular.of[failures[0]]!.reply.problem!, () => failures.forEach((x) => askPage(x, app.popular.of[x]!)), "discover")}
    {:else}
      {@render instead(types[0], app.popular.of[types[0]], "discover")}
    {/if}
  {:else}
    <p class="wait dim">{t.discover.loading(t.discover.views.popular)}</p>
  {/if}
{:else if type !== "all"}
  <div class="bar">
    {#if ordered}
      <Via source={base!.reply.titles!} here />
      {#if works.length}<p class="dim">{t.discover.inOrder(works.length, kindOf(type))}</p>{/if}
    {:else if works.length}
      <Via source={list!.reply.source!} here={list!.reply.catalog} />
    {/if}
    <div class="tools">
      {#if !view && (base?.reply.topics?.length || base?.reply.titles)}
        <FilterButton bind:this={filters} on={used.length}>
          {#if base.reply.topics?.length}
            <div role="group" aria-label={t.discover.genre}>
              <b aria-hidden="true">{t.discover.genre}</b>
              <div class="chips">
                {#each base.reply.topics as topic (topic)}<button class="chip" aria-pressed={app.narrow.topic === topic} onclick={() => narrowTo({ topic: app.narrow.topic === topic ? null : topic })}>{topic}</button>{/each}
              </div>
            </div>
          {/if}
          {#if base.reply.titles}
            <div>
              <b aria-hidden="true">{t.discover.decade}</b>
              <select aria-label={t.discover.decade} value={String(app.narrow.decade ?? "")} onchange={(e) => narrowTo({ decade: Number(e.currentTarget.value) || null })}>
                <option value="">{t.discover.anyDecade}</option>
                {#each DECADES as year (year)}<option value={String(year)}>{t.discover.decadeOf(year)}</option>{/each}
              </select>
            </div>
          {/if}
        </FilterButton>
      {/if}
      {#if !view && (base?.reply.titles || base?.reply.best)}
        <div class="seg" role="group" aria-label={t.discover.order}>
          <button aria-pressed={!ordered && !app.narrow.best} onclick={() => narrowTo({ best: false })}>{t.discover.byPopularity}</button>
          {#if base.reply.best}<button aria-pressed={!ordered && app.narrow.best} onclick={() => narrowTo({ best: true })}>{t.discover.byRating}</button>{/if}
          {#if base.reply.titles}<button aria-pressed={ordered} onclick={() => ((app.narrow = anyWork()), order(""))}>{t.discover.fromAToZ}</button>{/if}
        </div>
      {/if}
    </div>
  </div>
  <UsedFilters items={used} onclear={() => narrowTo({ topic: null, decade: null })} last={() => filters?.focus()} />
  {#if works.length}
    {#if ordered}
      <div class="letters" role="group" aria-label={t.discover.letters} bind:this={bar}>
        {#if "#" in starts}<button aria-label={t.discover.numbers} aria-pressed={app.letter === "#"} onclick={() => toLetter("#")}>#</button>{/if}
        {#each LETTERS as letter (letter)}<button disabled={!(letter in starts)} aria-pressed={app.letter === letter} onclick={() => toLetter(letter)}>{letter}</button>{/each}
      </div>
    {/if}
    {#if type === "movie" && (ordered ? base!.reply.titles : list!.reply.source) === "imdb"}<NoPictures />{/if}
    <PosterGrid label={ordered ? t.discover.listOf(t.types[type].many) : nameOf(type, app.narrow)} items={shown} key={keyOf} under={barHeight} bind:grid>
      {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={ordered || list!.reply.catalog} {i} {tab} />{/snippet}
    </PosterGrid>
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
  {:else if ordered && base!.titlesProblem}
    {@render failed(base!.titlesProblem, () => askTitles(type, base!), "discover")}
  {:else if ordered}
    <p class="wait dim">{t.discover.loadingOrder(kindOf(type))}</p>
  {:else}
    {@render instead(type, list, "discover")}
  {/if}
{:else}
  {#if !settled && !app.queue}
    <p class="asking dim">{t.discover.asking}</p>
  {:else if app.settings.suggestions}
    <Queue from={suggested} onall={() => toView("suggestions")} oncurrent={(key) => (current = key)} />
  {/if}
  {#if news.length}
    <section aria-labelledby="row-news">
      <div class="rowhead"><RowHead id="row-news" name={t.home.rows.news} /></div>
      <PosterRow label={t.home.rows.news} items={news} key={(x) => x.news.id}>
        {#snippet item(x, i, tab)}<NewsPoster {...x} {i} {tab} />{/snippet}
      </PosterRow>
    </section>
  {/if}
  {#if others.length}{@render row("row-suggested", t.home.rows.suggested, others.map((s) => ({ found: s.found, why: reasonOf(s, app.settings, 1) })), () => toView("suggestions"))}{/if}
  {#each alike as { work, items } (work.id)}{@render row(`row-liked-${work.id}`, t.discover.becauseLiked(work.title), items)}{/each}
  {#if fresh.length}{@render row("row-new", t.discover.views.new, fresh.map((found) => ({ found, note: whenOut(found, true) })), () => toView("new"))}{/if}
  {#each types as x (x)}
    {@const one = app.popular.of[x]}
    {@const popular = t.discover.popular(kindOf(x))}
    {@const found = visible(one?.reply.found ?? [])}
    {@const open = () => go({ screen: "discover", type: x })}
    <section aria-labelledby="popular-{x}">
      <div class="rowhead">
        <RowHead id="popular-{x}" name={popular} onopen={found.length ? open : undefined} />
        {#if one && found.length}<Via source={one.reply.source!} here={one.reply.catalog} />{/if}
      </div>
      {#if one && found.length}
        {#if x === "movie" && one.reply.source === "imdb"}<NoPictures />{/if}
        <PosterRow label={popular} items={found.slice(0, ROW)} key={keyOf} all={{ count: null, onopen: open }}>
          {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={one.reply.catalog} {i} {tab} />{/snippet}
        </PosterRow>
      {:else}
        {@render instead(x, one, `popular-${x}`)}
      {/if}
    </section>
  {/each}
  {#if best.length}{@render row("row-best", t.discover.byRating, best.map((found) => ({ found })))}{/if}
  {#each byTopic as { topic, items } (topic)}{@render row(`row-${topic}`, t.discover.becauseTopic(topic), items.map((found) => ({ found })))}{/each}
{/if}

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:12px 20px;margin-bottom:18px}
  section{margin-bottom:24px}
  .asking{min-height:16em} /* as high as the suggestion to come */
  /* A strong button that is not the accent, which no other action here needs. */
  .solid{background:var(--ink);border-color:var(--ink);color:var(--bg);font-weight:600}
  .solid:hover{background:color-mix(in srgb,var(--ink) 84%,var(--bg))}
  .bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;margin-bottom:14px}
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-left:auto}
  /* At the very top of the page, over the padding that App.svelte gives it. */
  .letters{position:sticky;top:-26px;z-index:3;display:grid;grid-template-columns:repeat(auto-fit,minmax(1.7em,1fr));gap:2px;margin:0 -6px 14px;padding:8px 6px;background:var(--bg);border-bottom:1px solid var(--line)}
  .letters button{padding:.5em 0;border:0;border-radius:calc(var(--r)*.5);background:none;font:600 1em/1.15 var(--num);color:var(--ink)}
  .letters button:hover:not(:disabled){background:var(--raise)}
  .letters button:disabled{color:var(--dim);opacity:.4;cursor:default}
  .letters [aria-pressed=true]{background:var(--raise);color:var(--accent)}
  .foot{display:grid;justify-items:center;gap:10px;min-height:4em;padding-top:26px;text-align:center}
  @media (max-width:900px){.letters{top:-16px}}
</style>
