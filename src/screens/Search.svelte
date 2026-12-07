<script lang="ts">
  import * as api from "../lib/api";
  import { onTypes, searchWorks } from "../lib/library";
  import { sourceName } from "../lib/sources";
  import FoundCard from "../lib/parts/FoundCard.svelte";
  import Poster from "../lib/parts/Poster.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { app, go, inOrder, notify, openAdd, openAdded, refreshWorks, say, sentence, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { Found, MediaType, NewWork } from "../lib/types";

  const text = $derived(app.search.text.trim());
  const found = $derived(searchWorks(shownWorks(), text, app.search.type));

  $effect(() => {
    say(text ? t.search.count(found.length) : "");
    return () => say("");
  });

  type Section = { type: MediaType; id: number; state: "busy" | "found" | "error" | "none"; source: string | null; found: Found[]; error: string };
  let sections = $state<Section[]>([]);
  let ran = $state<{ text: string; type: string } | null>(null);
  let gen = 0; // searches started: an answer to an older one is dropped
  let ids = 0; // asks made for any type, so that a retry drops the answer it replaces
  let seen = app.asked;

  // What was searched is only what is on screen while the text and the type are still the same.
  const current = $derived(ran !== null && ran.text === text && ran.type === app.search.type);

  $effect(() => {
    if (app.asked === seen) return;
    seen = app.asked;
    void search();
  });

  async function search() {
    const mine = ++gen;
    ran = { text, type: app.search.type };
    let types: MediaType[] = onTypes(app.settings);
    if (app.search.type !== "all") types = [app.search.type];
    else {
      const served = await api.sourcesState().then((all) => new Set(all.flatMap((s) => s.types)), () => null);
      if (mine !== gen) return;
      if (served) types = types.filter((type) => served.has(type));
    }
    sections = types.map((type) => ({ type, id: 0, state: "busy", source: null, found: [], error: "" }));
    await Promise.all(types.map((type) => ask(type, mine)));
  }

  async function ask(type: MediaType, mine: number) {
    const section = sections.find((s) => s.type === type);
    if (!section) return;
    const id = (section.id = ++ids);
    section.state = "busy";
    try {
      const reply = await api.searchSources(type, ran!.text);
      if (mine !== gen || section.id !== id) return;
      Object.assign(section, { source: reply.source, found: reply.found, state: reply.source === null ? "none" : "found" });
    } catch (error) {
      if (mine !== gen || section.id !== id) return;
      Object.assign(section, { state: "error", error: sentence(error) });
    }
  }

  const sourcesTab = () => go({ screen: "settings", tab: "sources" });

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

{#if text}
  <section class="found" aria-label={t.found.title}>
    <h2>{t.found.title}</h2>
    {#if !current}
      <p class="dim">{t.found.hint}</p>
      <button class="btn" onclick={() => { void search(); document.getElementById("search-field")?.focus(); }}><Icon name="search" />{t.found.button}</button>
    {:else}
      {#each sections as section (section.type)}
        {@const kind = t.types[section.type].many}
        <section class="type" aria-label={kind} aria-busy={section.state === "busy"}>
          <h3>{section.source ? t.found.section(kind, sourceName(section.source)) : kind}</h3>
          {#if section.state === "busy"}
            <p class="dim">{t.found.busy(kind.toLowerCase())}</p>
          {:else if section.state === "error"}
            <p>{section.error}</p>
            <button class="btn" onclick={() => ask(section.type, gen)}>{t.found.retry}</button>
          {:else if section.state === "none"}
            <p class="dim">{t.found.noSource(kind.toLowerCase())}</p>
            <button class="btn" onclick={sourcesTab}>{t.found.openSources}</button>
          {:else if section.found.length}
            <ul>{#each section.found as one (one.source + one.code)}<FoundCard found={one} />{/each}</ul>
          {:else}
            <p class="dim">{t.found.nothing(sourceName(section.source!))}</p>
          {/if}
          <p class="sr" aria-live="polite">{section.state === "found" ? t.found.count(section.found.length, sourceName(section.source!)) : ""}</p>
        </section>
      {/each}
    {/if}
  </section>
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
  .found{margin-top:26px;max-width:640px}
  .type{margin-top:14px}
  h3{font-size:1em;margin-bottom:8px}
  .found .btn{margin-top:8px}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  p{overflow-wrap:anywhere}
  .panel{container-type:inline-size;max-width:640px;margin-top:22px}
  .btn{margin-top:26px}
</style>
