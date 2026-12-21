<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { ofType, onTypes, searchWorks, statusName } from "../lib/library";
  import { whereSent } from "../lib/search";
  import { sourceName } from "../lib/sources";
  import FoundPoster from "../lib/parts/FoundPoster.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import PosterActions from "../lib/parts/PosterActions.svelte";
  import PosterRow from "../lib/parts/PosterRow.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { addResult, app, blankAnswers, dropWork, fail, go, inOrder, keyOf, notify, openAdd, openAdded, refreshWorks, say, sentence, shownWorks, type AnswerRow, type Answers } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { Found, MediaType, NewWork, Status, WorkCard } from "../lib/types";

  const text = $derived(app.search.text.trim());
  // Kept in `app`, so that Back finds them.
  const { sections, ran, showAll } = $derived(app.search.answers);
  // What was searched is only what is on screen while the text and the type are still the same.
  const current = $derived(ran !== null && ran.text === text && ran.type === app.search.type);
  // While the search is the same, a work added from one of its rows shows there, with its status, and not here as well.
  const inRows = $derived(new Set(current ? sections.flatMap((s) => s.rows.flatMap((r) => r.found.map((f) => app.added[keyOf(f)]))) : []));
  const elsewhere = (w: WorkCard) => inRows.has(w.id);
  const byText = $derived(searchWorks(shownWorks(), text, app.search.type).filter((w) => !elsewhere(w)));
  // Then the works that only a Source of this search knew by the text, as under a title the list does not have.
  const bySource = $derived.by(() => {
    const ids = new Set(current ? sections.flatMap((s) => s.rows.flatMap((r) => r.in_list)) : []);
    return ofType(shownWorks(), app.search.type).filter((w) => ids.has(w.id) && !byText.includes(w) && !elsewhere(w));
  });
  const found = $derived([...byText, ...bySource]);
  const listed = $derived(found.length + shownWorks().filter(elsewhere).length); // with those that show in the rows below
  const byId = $derived(new Map(app.works.map((w) => [w.id, w]))); // for the covers of the works added, read once per change of the list
  const ROW = 20; // with the results, what is in the list is a row: Show all turns it into the grid
  // All that the Sources found is in the row: cut too, a work that joins would push out the cover that has the focus.
  const inRow = $derived([...byText.slice(0, ROW), ...bySource]);

  $effect(() => {
    say(text ? t.search.count(listed) : "");
    return () => say("");
  });

  const row = (skip: string[] = []): AnswerRow => ({ id: 0, state: "busy", source: null, catalog: false, found: [], in_list: [], error: "", skip, page: 1, more: false, adding: false, said: "" });
  let ids = 0; // asks made for any row, so that a retry drops the answer it replaces
  let seen = app.asked;

  // The rows that answered, for the sentence on where the text went.
  const sent = $derived(sections.flatMap((s) => s.rows.filter((r) => r.state === "found").map((r) => ({ type: s.type, source: r.source!, catalog: r.catalog }))));

  // Back brings the answers as they were when the person left: a row that still waited for its Source asks it again. One that waited for another page has its button again.
  $effect(() => {
    void app.route;
    untrack(() => {
      for (const { rows } of sections) for (const r of rows) Object.assign(r, { adding: false, said: "" });
      const waiting = sections.flatMap(({ type, rows }) => rows.flatMap((r, at) => (r.state === "busy" ? [{ type, at }] : [])));
      if (waiting.length && !current) app.search.answers = blankAnswers(); // the text changed since: nobody would see what they bring
      else for (const { type, at } of waiting) void ask(type, app.search.answers, at);
    });
  });

  $effect(() => {
    if (app.asked === seen) return;
    seen = app.asked;
    void search();
  });

  async function search() {
    app.search.answers = blankAnswers(); // nothing of an older search stays on screen while this one starts
    const mine = app.search.answers; // another search, or leaving the screen, puts others there: what still comes for these is dropped
    const asked = { text, type: app.search.type };
    let types: MediaType[] = onTypes(app.settings);
    if (app.search.type !== "all") types = [app.search.type];
    else {
      const served = await api.sourcesState().then((all) => new Set(all.flatMap((s) => s.types)), () => null);
      if (mine !== app.search.answers) return;
      if (served) types = types.filter((type) => served.has(type));
    }
    mine.ran = asked;
    mine.sections = types.map((type) => ({ type, rows: [row()] }));
    await Promise.all(types.map((type) => ask(type, mine)));
  }

  async function ask(type: MediaType, mine: Answers, at = 0) {
    const section = mine.sections.find((s) => s.type === type);
    const one = section?.rows[at];
    if (!section || !one) return;
    const id = (one.id = ++ids);
    Object.assign(one, { state: "busy", found: [], in_list: [], error: "", more: false, said: "" });
    try {
      const reply = await api.searchSources(type, mine.ran!.text, one.skip);
      if (mine !== app.search.answers || one.id !== id) return;
      Object.assign(one, { source: reply.source, catalog: reply.catalog, found: reply.found, in_list: reply.in_list, more: reply.more, state: reply.source === null ? "none" : "found" });
      // A Source answered: the next ready one is asked too, in a row of its own, until none is left or the text changed since.
      if (reply.source !== null && current) {
        section.rows[at + 1] = row([...one.skip, ...reply.asked]);
        void ask(type, mine, at + 1);
      }
    } catch (error) {
      if (mine !== app.search.answers || one.id !== id) return;
      Object.assign(one, { state: "error", error: sentence(error) });
    }
  }

  async function retry(type: MediaType, at: number) {
    void ask(type, app.search.answers, at); // the row is busy at once, and its button gone
    await tick();
    document.getElementById(`found-${type}`)?.focus(); // so the heading of the section takes the focus now, not once the Source answers
  }

  /** Puts the next page of what a Source found after what its row shows. */
  async function more(type: MediaType, one: AnswerRow, button: HTMLElement) {
    if (one.adding) return;
    const mine = app.search.answers;
    const row = button.closest(".row")!;
    const name = sourceName(one.source!);
    Object.assign(one, { adding: true, said: "" });
    try {
      const reply = await api.searchMore(type, mine.ran!.text, one.source!, one.page + 1);
      if (mine !== app.search.answers) return;
      // The lists of a Source move between two calls, so a page may repeat what came before.
      const have = new Set(one.found.map(keyOf));
      const fresh = reply.found.filter((f) => !have.has(keyOf(f)));
      const first = one.found.length;
      Object.assign(one, { page: one.page + 1, more: reply.more, found: [...one.found, ...fresh], in_list: [...new Set([...one.in_list, ...reply.in_list])], adding: false, said: fresh.length ? "" : reply.more ? t.found.noNew(name) : t.found.noMore(name) });
      const waited = document.activeElement === button;
      await tick();
      // The first new cover takes the focus, unless the person put it somewhere else meanwhile.
      if (waited) (row.querySelector<HTMLElement>(`[data-i="${first}"]`) ?? (one.more ? button : document.getElementById(`found-${type}`)))?.focus();
    } catch (error) {
      if (mine === app.search.answers) one.said = sentence(error);
    } finally {
      one.adding = false;
    }
  }

  async function revealAll() {
    app.search.answers.showAll = true;
    await tick();
    document.getElementById("in-list")?.focus(); // the button is gone: the heading takes the focus
  }

  const sourcesTab = () => go({ screen: "settings", tab: "sources" });

  /** Bookmark and Add as: the result becomes a work, which Undo deletes. One that was already in the list only says so, and keeps its status. */
  async function addFound(f: Found, status: Status, said: string) {
    const mine = app.search.answers;
    try {
      const { id, existing, missed } = await addResult(f, status);
      if (existing) return notify(t.found.already(f.title));
      // Once the person left, even if they came back, or searched again, no Undo.
      notify(missed.length ? t.found.missed(missed.map(sourceName).join(", ")) : said, mine === app.search.answers ? () => undo(keyOf(f), id) : undefined);
    } catch (error) {
      fail(error);
    } finally {
      await refreshWorks();
    }
  }
  const bookmark = (f: Found) => addFound(f, "planned", t.found.bookmarked(f.title));
  const addAs = (f: Found, status: Status) => addFound(f, status, t.found.addedAs(f.title, statusName(status, f.media_type)));

  /** No Undo: going back would not undo the dates the change wrote. The same menu changes it again. */
  async function changeStatus(work: WorkCard, status: Status) {
    try {
      await inOrder(() => api.setStatus(work.id, status));
      notify(t.found.changed(work.title, statusName(status, work.media_type)));
    } catch (error) {
      fail(error);
    }
    await refreshWorks();
    await refocus(work.id); // what changed last comes first in the list: its cover may have moved, and the focus in it was lost
  }

  /** Deletes the work just added. Its Undo button went with the notice, so the focus goes to the Bookmark of its cover, or to its Change status when the work is still there. */
  async function undo(key: string, id: number) {
    try {
      await inOrder(() => api.deleteWork(id));
      await refreshWorks();
      dropWork(id); // only now: with the list not read yet, the work would show in your list for a moment
      notify(t.found.undone);
    } catch (error) {
      fail(error);
    }
    await refocus(id, key);
  }

  /** Puts a focus that was lost on the Bookmark or the Change status of the cover of this work, or of this result (its key); in the search field when the cover is gone. */
  async function refocus(id: number, key = "") {
    await tick();
    if (app.route.screen !== "search") return; // the person went elsewhere meanwhile, and the focus went with them
    if (document.activeElement && !document.activeElement.matches("body, main")) return; // or put it somewhere meanwhile: it stays there
    const cover = [...document.querySelectorAll<HTMLElement>("[data-found],[data-work]")].find((e) => e.dataset.found === key || e.dataset.work === String(id));
    (cover?.parentElement?.querySelector<HTMLElement>("[data-act=bookmark],[data-act=status]") ?? document.getElementById("search-field"))?.focus();
  }

  async function add(fields: NewWork) {
    const work = await inOrder(() => api.createWork(fields));
    refreshWorks();
    if (app.route.screen === "search") openAdded(work.id);
    else notify(t.add.added(work.title)); // the person did not wait, and is somewhere else now
  }
</script>

{#if text}
  {#if current}
    <h1>{t.found.results(text)}</h1>
    <p class="dim told">{whereSent(sent)}</p>
  {/if}
  <h2 id="in-list" tabindex="-1">{t.search.inList} <span class="n">{listed.toLocaleString("en-US")}</span></h2>
  {#if !found.length}
    <p class="dim">{listed ? t.search.below : t.search.none(text)}</p>
  {:else if current && !showAll}
    <PosterRow label={t.search.inList} items={inRow} key={(work) => work.id}>
      {#snippet item(work, i, tab)}
        <Poster {work} {i} {tab} badge />
        <!-- A work in the list has a status, so its Bookmark is never drawn. -->
        <PosterActions title={work.title} type={work.media_type} {tab} status={work.status} onbookmark={() => {}} onstatus={(s) => changeStatus(work, s)} />
      {/snippet}
    </PosterRow>
    {#if found.length > inRow.length}
      <button class="btn more" onclick={revealAll}>{t.found.showAll(found.length)}</button>
    {/if}
  {:else}
    <div class="posters">
      {#each found.slice(0, app.limit) as work (work.id)}<Poster {work} badge={current} />{/each}
    </div>
  {/if}
{:else}
  <h1>{t.add.title}</h1>
  <p class="dim">{t.add.hint}</p>
{/if}

{#if text}
  <section class="found" aria-label={t.found.title}>
    {#if !current}
      <h2>{t.found.title}</h2>
      <p class="dim">{t.found.hint}</p>
      <button class="btn" onclick={() => { void search(); document.getElementById("search-field")?.focus(); }}><Icon name="search" />{t.found.button}</button>
    {:else}
      {#each sections as section (section.type)}
        {@const kind = t.types[section.type].many}
        <section class="type" aria-labelledby="found-{section.type}">
          <h2 id="found-{section.type}" tabindex="-1">{kind}</h2>
          {#each section.rows as one, at (at)}
            <!-- A next row with no Source left is not drawn. -->
            {#if !(at && one.state === "none")}
              {@const name = one.source ? sourceName(one.source) : ""}
              <div class="row" aria-busy={one.state === "busy"}>
                {#if one.state === "found"}
                  <!-- Read out in the status below, as a sentence. -->
                  <p class="via" aria-hidden="true"><Icon name={one.catalog ? "here" : "live"} />{t.found.origin(name, one.catalog, one.found.length)}</p>
                {:else if one.state === "busy"}
                  <p class="dim">{t.found.busy(kind.toLowerCase())}</p>
                {/if}
                <!-- Always there, so that what arrives in it is read out. -->
                <div role="status">
                  {#if one.state === "error"}
                    <p>{one.error}</p>
                  {:else if one.state === "none"}
                    <p class="dim">{t.found.noSource(kind.toLowerCase())}</p>
                  {:else if one.state === "found"}
                    {#if one.found.length}
                      <p class="sr">{t.found.count(one.found.length, name, one.catalog)}</p>
                    {:else}
                      <p class="nothing"><Icon name={one.catalog ? "here" : "live"} />{one.in_list.length ? t.found.onlyListed(name, one.catalog) : one.more ? t.found.noneYet(name, one.catalog) : t.found.nothing(name, one.catalog)}</p>
                    {/if}
                  {/if}
                </div>
                {#if one.state === "error"}
                  <button class="btn" onclick={() => retry(section.type, at)}>{t.found.retry}</button>
                {:else if one.state === "none"}
                  <button class="btn" onclick={sourcesTab}>{t.found.openSources}</button>
                {:else if one.state === "found" && one.found.length}
                  {#if one.source === "imdb" && section.type === "movie"}<NoPictures />{/if}
                  <PosterRow label={one.catalog ? t.found.here(kind, name) : t.found.section(kind, name)} items={one.found} key={(f, i) => `${f.source}/${f.code}/${i}`}>
                    {#snippet item(f, i, tab)}
                      {@const work = byId.get(app.added[keyOf(f)]) ?? null}
                      <FoundPoster found={f} catalog={one.catalog} {i} {tab} {work} onbookmark={() => bookmark(f)} onstatus={(s) => (work ? changeStatus(work, s) : addAs(f, s))} />
                    {/snippet}
                  </PosterRow>
                {/if}
                {#if one.more}
                  <button class="btn" aria-disabled={one.adding || undefined} aria-label={one.adding ? undefined : t.found.moreOf(kind, name)} onclick={(e) => more(section.type, one, e.currentTarget)}>{one.adding ? t.found.adding : t.found.more}</button>
                {/if}
                <!-- What the last press of Show more brought, when it was no cover: next to the button, and always there so that it is read out. -->
                <div class="after" role="status">{#if one.said}<p>{one.said}</p>{/if}</div>
              </div>
            {/if}
          {/each}
        </section>
      {/each}
    {/if}
    <!-- In the page before its sentence arrives, so that it is read out. -->
    <div role="status">
      {#if current && !sections.length}<p class="dim">{t.found.noneServed}</p>{/if}
    </div>
    {#if current && !sections.length}
      <button class="btn" onclick={sourcesTab}>{t.found.openSources}</button>
    {/if}
  </section>
{/if}

{#if app.search.adding || !listed}
  {#if current}<p class="dim byhand">{t.found.notIt}</p>{/if}
  <!-- Once the person is in the form, the search no longer closes it. -->
  <section class="panel" aria-label={t.add.byHand} onfocusin={() => (app.search.adding = true)}>
    <h2>{t.add.byHand}</h2>
    <!-- Back and Forward may go from one search to another, each with its own form. -->
    {#key app.search.form}<WorkForm title={app.search.text} type={app.search.type} fields={app.search.form} onsave={add} />{/key}
  </section>
{:else}
  <div class="byhand">
    {#if current}<p class="dim">{t.found.notIt}</p>{/if}
    <button class="btn" onclick={() => openAdd()}>{t.add.byHand}</button>
  </div>
{/if}

<style>
  h1{margin-bottom:8px;overflow-wrap:anywhere}
  .told{max-width:80ch;margin-bottom:22px}
  .found{margin-top:26px}
  .type{margin-top:22px}
  .row + .row{margin-top:14px}
  .via{display:flex;align-items:center;gap:5px;font-size:.9em;color:var(--dim);margin-bottom:8px}
  .via :global(svg.ic){width:1.15em;height:1.15em}
  .nothing{display:flex;align-items:center;gap:10px;padding:16px 18px;border:1px dashed var(--line);border-radius:var(--r);color:var(--dim);max-width:640px}
  .found .btn,.after p{margin-top:8px}
  p{overflow-wrap:anywhere}
  .panel{container-type:inline-size;max-width:640px;margin-top:22px}
  .btn{margin-top:26px}
  .more{margin-top:12px}
  .byhand{display:flex;flex-wrap:wrap;align-items:center;gap:12px;margin-top:26px}
  .byhand .btn{margin-top:0}
</style>
