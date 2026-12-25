<script lang="ts">
  import { tick, untrack } from "svelte";
  import { LETTERS } from "../lib/alphabet";
  import { today } from "../lib/dates";
  import { askFirst, askNarrowed, askPage, askReleases, askSuggested, askTitles, askTypes, fromCatalog, isRead, kindOf, listOf, nameOf, narrowsOf, newsShown, once, Popular, readCodes, readMarks, reasonOf, suggestionsOf, visible, whenOut, whyNone, workOf } from "../lib/discover.svelte";
  import { onTypes } from "../lib/library";
  import DiscoverPoster from "../lib/parts/DiscoverPoster.svelte";
  import NewsPoster from "../lib/parts/NewsPoster.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import PosterGrid from "../lib/parts/PosterGrid.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import RowHead from "../lib/parts/RowHead.svelte";
  import UsedFilters from "../lib/parts/UsedFilters.svelte";
  import Via from "../lib/parts/Via.svelte";
  import { anyWork, app, go, keyOf, nearEnd, noPicks, openAdd, PAGE, say, shownWorks, type DiscoverView, type Picks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import { mixed, ROW } from "../lib/home";
  import { LIKED, likedTopics, tastes } from "../lib/suggest";
  import type { Found, MediaType, Narrow } from "../lib/types";
  import Filters from "./discover/Filters.svelte";
  import Queue from "./discover/Queue.svelte";
  import Releases from "./discover/Releases.svelte";
  import Suggestions from "./discover/Suggestions.svelte";

  // Four parts, and one place to filter them. Without a `view`, the lists to browse: rows of every type or of the ones checked. With one type alone, a genre, a decade or an order, the works themselves; "popular" has them from the start.
  let { type, view }: { type: MediaType | "all"; view?: DiscoverView } = $props();

  const types = $derived(onTypes(app.settings).filter((x) => app.popular.types?.includes(x)));

  // Kept in `app`, so that Back finds them. Only what is missing is asked for.
  $effect(() => {
    void type; // each type is a visit
    untrack(() => void askTypes());
  });
  /** What is checked, with the type of the address among it. */
  const picked = $derived<Picks>({ ...app.picks, types: type === "all" ? types.filter((x) => app.picks.types.includes(x)) : [type] });
  const chosen = $derived(picked.types.length ? picked.types : types);
  const browsing = $derived(!view && type === "all" && !picked.topics.length && !picked.decades.length && !picked.best);
  $effect(() => {
    if (view && view !== "popular") return;
    const wanted = chosen.filter((x) => !app.popular.of[x]);
    untrack(() => askFirst(wanted));
  });
  $effect(() => {
    const [wanted, all] = [chosen, browsing];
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
  const settled = $derived(chosen.every((x) => !app.popular.suggested[x]?.busy));
  const suggested = $derived(browsing && settled ? suggestionsOf(chosen).filter((s) => !s.warning) : []); // a warning needs more room than a cover has
  const news = $derived(browsing ? newsShown().filter((x) => !picked.types.length || picked.types.includes(x.news.found?.media_type ?? x.work.media_type)) : []);
  // Of books there is only what people read this week, and of series what is on the air: both may be old ones.
  const fresh = $derived(browsing ? mixed(chosen.filter((x) => x !== "book" && x !== "series").map((x) => visible(app.popular.releases[x]?.reply?.lists.find((l) => l.kind === "new")?.found ?? []))) : []);
  /** Some may still come, and none is here: the row waits as high as it will be, over the ones that are being read. */
  const newer = $derived(!fresh.length && chosen.some((x) => x !== "book" && x !== "series" && app.popular.releases[x]?.busy && !app.popular.releases[x].reply));
  const best = $derived(browsing ? mixed(chosen.map((x) => visible(listOf(x, BEST)?.reply.found ?? []))) : []);
  // The best rated are asked for last, once what is popular came.
  $effect(() => {
    if (!browsing || !chosen.length || chosen.some((x) => !app.popular.of[x] || app.popular.of[x].busy)) return;
    const wanted = chosen.filter((x) => app.popular.of[x]?.reply.best);
    untrack(() => wanted.forEach((x) => askNarrowed(x, BEST)));
  });
  let current = $state<string | null>(null); // the one that the queue shows, which no row repeats
  const queue = $derived(picked.types.length ? null : app.queue); // it is made once a day, of every type
  const below = $derived(suggested.filter((s) => picked.types.length || keyOf(s.found) !== current));
  /** What the queue does not have, unless that is too little for a row. */
  const others = $derived.by(() => {
    const queued = new Set(queue?.items.map(keyOf));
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
    const all = chosen.flatMap((x) => [app.popular.of[x]?.reply.found, listOf(x, BEST)?.reply.found, app.popular.suggested[x]?.reply?.found].flatMap((found) => found ?? []));
    const here = [...new Map(visible(all, true).map((f) => [keyOf(f), f])).values()];
    return likedTopics(tastes(shownWorks(), today()))
      .map((topic) => ({ topic, items: here.filter((f) => f.topics?.includes(topic)) }))
      .filter((x) => x.items.length >= MANY)
      .slice(0, 2);
  });

  // The lists that the filters ask for. When there is only one it goes on page after page, and one type alone may be read from A to Z.
  const lists = $derived(browsing || (view && view !== "popular") ? [] : chosen.flatMap((x) => narrowsOf(x, picked).map((narrow) => ({ type: x, narrow, list: listOf(x, narrow) }))));
  const waiting = $derived(!app.popular.types || !chosen.every(isRead));
  const only = $derived(lists.length === 1 && (type !== "all" || !waiting) ? lists[0] : undefined);
  // `base`: what is popular, which also says what the list may be narrowed to.
  const base = $derived(only && app.popular.of[only.type]);
  const list = $derived(only?.list);
  const ordered = $derived(app.letter !== null && type !== "all" && !!base?.reply.titles);
  const works = $derived((ordered ? base?.titles?.found : list?.reply.found) ?? []);
  const starts = $derived(base?.titles?.starts ?? {});
  const rest = $derived(visible(ordered && app.letter ? works.slice(starts[app.letter]) : works)); // from the letter that was pressed
  const shown = $derived(rest.slice(0, app.limit));

  // One of each list in turn, and each work once.
  // shortcut: only what every list answered first, as a next page would come in between what is on screen. Read on once the pages of all of them can be put after it.
  const hits = $derived(only ? [] : once(mixed(lists.map((x) => visible(x.list?.reply.found ?? [])), Infinity)));
  const cards = $derived(view === "suggestions" ? suggestionsOf(chosen).length : hits.length);

  let grid = $state<HTMLElement>();
  let bar = $state<HTMLElement>(); // the letters, which stay at the top
  let barHeight = $state(0);

  $effect(() => {
    if (ordered && type !== "all" && base) untrack(() => void askTitles(type, base));
  });
  $effect(() => {
    const missing = lists.filter((x) => !x.list);
    untrack(() => missing.forEach((x) => askNarrowed(x.type, x.narrow)));
  });

  /** A part of Discover with these filters, which is a place: Back finds the ones before. */
  function visit(to: DiscoverView | undefined, picks: Picks, titles = false) {
    const all = typesOf(to);
    const kept = all.filter((x) => (titles && !picks.types.length) || picks.types.includes(x)); // A to Z is of one type, also when it is the only one
    go({ screen: "discover", type: kept.length === 1 ? kept[0] : "all", view: to });
    app.picks = { ...picks, types: kept.length > 1 && kept.length < all.length ? kept : [] };
    if (titles) app.letter = "";
  }
  const used = $derived([
    ...picked.types.map((x) => ({ name: t.types[x].many, off: () => visit(view, { ...picked, types: picked.types.filter((y) => y !== x) }) })),
    ...picked.topics.map((x) => ({ name: x, off: () => visit(view, { ...picked, topics: picked.topics.filter((y) => y !== x) }) })),
    ...picked.decades.map((x) => ({ name: t.discover.decadeOf(x), off: () => visit(view, { ...picked, decades: picked.decades.filter((y) => y !== x) }) })),
    ...(ordered || picked.best ? [{ name: ordered ? t.discover.fromAToZ : t.discover.byRating, off: () => visit(view, { ...picked, best: false }) }] : []),
  ]);
  let filters = $state<Filters>();

  /** Draws more of the list, and once all of it is drawn asks its Source for the next page. */
  function grow() {
    if (app.limit < cards) app.limit += PAGE;
    if (!only || !list) return;
    if (shown.length < rest.length) app.limit += PAGE;
    else if (!ordered && list.reply.more && !list.reply.problem) void askPage(only.type, list);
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
  // The types stay from one part to another; what a list is narrowed to is of that list.
  const toView = (x: DiscoverView | undefined) => visit(x, { ...noPicks(), types: picked.types });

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
    <div class="tools">
      {#if works.length}<Via source={ordered ? base!.reply.titles! : list!.reply.source!} here={ordered || list!.reply.catalog} />{/if}
      <Filters bind:this={filters} types={typesOf(view)} lists={!view || view === "popular"} {picked} {ordered} on={used.length} onpick={(picks, titles) => (titles === ordered && JSON.stringify(picks) === JSON.stringify(picked)) || visit(view, picks, titles)} />
    </div>
  </div>
  <UsedFilters items={used} onclear={() => visit(view, noPicks())} last={() => filters?.focus()} />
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
{:else if only}
  {#if works.length}
    {#if ordered}
      <p class="dim count">{t.discover.inOrder(works.length, kindOf(only.type))}</p>
      <div class="letters" role="group" aria-label={t.discover.letters} bind:this={bar}>
        {#if "#" in starts}<button aria-label={t.discover.numbers} aria-pressed={app.letter === "#"} onclick={() => toLetter("#")}>#</button>{/if}
        {#each LETTERS as letter (letter)}<button disabled={!(letter in starts)} aria-pressed={app.letter === letter} onclick={() => toLetter(letter)}>{letter}</button>{/each}
      </div>
    {/if}
    {#if only.type === "movie" && (ordered ? base!.reply.titles : list!.reply.source) === "imdb"}<NoPictures />{/if}
    <PosterGrid label={ordered ? t.discover.listOf(t.types[only.type].many) : nameOf(only.type, only.narrow)} items={shown} key={keyOf} under={barHeight} bind:grid>
      {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={ordered || list!.reply.catalog} {i} {tab} />{/snippet}
    </PosterGrid>
    {#if !ordered}
      <div class="foot dim">
        {#if list!.busy}
          <p>{t.discover.loadingMore}</p>
        {:else if list!.reply.problem}
          <p>{list!.reply.problem}</p>
          <button class="btn" onclick={() => again(() => askPage(only.type, list!), "discover")}>{t.found.retry}</button>
        {/if}
      </div>
    {/if}
  {:else if ordered && base!.titlesProblem}
    {@render failed(base!.titlesProblem, () => askTitles(only.type, base!), "discover")}
  {:else if ordered}
    <p class="wait dim">{t.discover.loadingOrder(kindOf(only.type))}</p>
  {:else}
    {@render instead(only.type, list, "discover")}
  {/if}
{:else if !browsing}
  {@const failures = lists.flatMap(({ type, list }) => (list?.reply.problem ? [{ type, list }] : []))}
  {#if hits.length}
    {#if lists.some((x) => x.type === "movie" && x.list?.reply.source === "imdb")}<NoPictures />{/if}
    <PosterGrid label={picked.best ? t.discover.byRating : t.discover.views.popular} items={hits.slice(0, app.limit)} key={keyOf} bind:grid>
      {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={fromCatalog(f)} {i} {tab} />{/snippet}
    </PosterGrid>
    <div class="foot dim">
      {#if waiting || lists.some((x) => !x.list || x.list.busy)}
        <p>{t.discover.loadingMore}</p>
      {:else if failures.length}
        <p>{failures[0].list.reply.problem}</p>
        <button class="btn" onclick={() => again(() => failures.forEach((x) => askPage(x.type, x.list)), "discover")}>{t.found.retry}</button>
      {:else if app.limit >= hits.length && lists.some((x) => x.list?.reply.more)}
        <p>{t.discover.firsts}</p>
      {/if}
    </div>
  {:else if waiting || lists.some((x) => !x.list || x.list.busy)}
    <p class="wait dim">{t.discover.loading(t.discover.views.popular)}</p>
  {:else if failures.length}
    {@render failed(failures[0].list.reply.problem!, () => failures.forEach((x) => askPage(x.type, x.list)), "discover")}
  {:else if lists.length}
    {@render instead(lists[0].type, lists[0].list, "discover")}
  {:else}
    <p class="lack">{t.discover.noneNarrow}</p>
  {/if}
{:else}
  {#if picked.types.length}
    {#if !settled}<p class="dim">{t.discover.asking}</p>{/if}
  {:else if !settled && !app.queue}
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
  {#if fresh.length}{@render row("row-new", t.discover.views.new, fresh.map((found) => ({ found, note: whenOut(found, true) })), () => toView("new"))}
  {:else if newer}
    <section>
      <div class="rowhead"><RowHead name={t.discover.views.new} /></div>
      <p class="wait dim">{t.discover.loading(t.discover.views.new)}</p>
    </section>
  {/if}
  {#each chosen as x (x)}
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
  /* One line: the parts at one end, and at the other who gave the list and the one button that filters it. */
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:12px 20px;margin-bottom:18px}
  section{margin-bottom:28px}
  .asking{min-height:16em} /* as high as the suggestion to come */
  .tools{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin-left:auto}
  .count{margin-bottom:10px}
  /* At the very top of the page, over the padding that App.svelte gives it. */
  .letters{position:sticky;top:-26px;z-index:3;display:grid;grid-template-columns:repeat(auto-fit,minmax(1.7em,1fr));gap:2px;margin:0 -6px 14px;padding:8px 6px;background:var(--bg);border-bottom:1px solid var(--line)}
  .letters button{padding:.5em 0;border:0;border-radius:calc(var(--r)*.5);background:none;font:600 1em/1.15 var(--num);color:var(--ink)}
  .letters button:hover:not(:disabled){background:var(--raise)}
  .letters button:disabled{color:var(--dim);opacity:.4;cursor:default}
  .letters [aria-pressed=true]{background:var(--raise);color:var(--accent)}
  .foot{display:grid;justify-items:center;gap:10px;min-height:4em;padding-top:26px;text-align:center}
  @media (max-width:900px){.letters{top:-16px}}
</style>
