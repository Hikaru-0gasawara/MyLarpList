<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../lib/api";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { app, fail, go, inOrder, sentence, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard } from "../lib/types";

  const uid = $props.id();
  let cards = $state.raw<CollectionCard[] | null>(null);
  let adding = $state(false);
  let name = $state("");
  let description = $state("");
  let error = $state("");
  let sending = false;
  let newButton = $state<HTMLButtonElement>();

  inOrder(() => api.listCollections()).then((found) => (cards = found), fail);

  // Only the works of types that are on are counted and drawn.
  const byId = $derived(new Map(shownWorks().map((w) => [w.id, w])));
  const shown = (c: CollectionCard) => c.work_ids.flatMap((id) => byId.get(id) ?? []);

  async function open() {
    adding = true;
    await tick();
    document.getElementById(`${uid}-name`)?.focus();
  }

  async function close() {
    adding = false;
    error = "";
    await tick();
    newButton?.focus();
  }

  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (sending) return;
    sending = true;
    try {
      const id = await inOrder(() => api.createCollection(name, description));
      name = description = "";
      adding = false;
      go({ screen: "collection", id });
    } catch (e) {
      error = sentence(e);
    }
    sending = false;
  }
</script>

<div class="head">
  <h1>{t.pages.collections}</h1>
  {#if !adding}<button class="btn" bind:this={newButton} onclick={open}><Icon name="plus" />{t.collections.new}</button>{/if}
</div>

{#if adding}
  <form class="panel" onsubmit={create} aria-label={t.collections.new}>
    <label>
      <span>{t.collections.name}</span>
      <input id="{uid}-name" class="field" bind:value={name} maxlength="80" required aria-invalid={error ? "true" : undefined} aria-describedby="{uid}-error" />
    </label>
    <label>
      <span>{t.collections.description}</span>
      <textarea class="field" bind:value={description} placeholder={t.collections.descriptionHint}></textarea>
    </label>
    <p class="err" role="alert" id="{uid}-error">{error}</p>
    <div class="acts">
      <button type="button" class="btn" onclick={close}>{t.form.cancel}</button>
      <button class="btn main">{t.collections.create}</button>
    </div>
  </form>
{/if}

{#if cards && cards.length}
  <ul>
    {#each cards as c (c.id)}
      {@const works = shown(c)}
      <li>
        <button onclick={() => go({ screen: "collection", id: c.id })} aria-label={t.collections.cover(c.name)}>
          <span class="covers" aria-hidden="true">
            {#each works.slice(0, 4) as work (work.id)}<span class="art"><Cover {work} thumb /></span>{/each}
          </span>
          <b>{c.name}</b>
          <span class="dim">{t.collections.count(works.length)}</span>
        </button>
      </li>
    {/each}
  </ul>
{:else if cards && !adding}
  <div class="empty">
    <Icon name="collections" />
    <p>{t.collections.empty}</p>
  </div>
{/if}

<style>
  .head{display:flex;align-items:center;justify-content:space-between;gap:16px;margin-bottom:16px}
  .head h1{margin:0}
  form{display:grid;gap:12px;max-width:560px;margin-bottom:22px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  textarea{min-height:72px;resize:vertical;padding:8px 10px}
  .acts{display:flex;justify-content:flex-end;gap:8px}
  .err{min-height:1.4em;margin:0}
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:14px}
  li button{display:grid;gap:6px;width:100%;height:100%;align-content:start;text-align:left;padding:10px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink)}
  li button:hover{background:var(--raise)}
  .covers{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:4px;min-height:calc((100cqw - 20px) / 4 * 1.5)}
  li button{container-type:inline-size}
  .art{display:block;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise)}
  b{overflow-wrap:anywhere}
  .dim{font-size:.86em}
</style>
