<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../lib/api";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { fold, unfold } from "../lib/motion";
  import PageTitle from "../lib/parts/PageTitle.svelte";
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

<PageTitle name={t.pages.collections} />
{#if !adding}<button class="btn main new" bind:this={newButton} onclick={open}><Icon name="plus" />{t.collections.new}</button>{/if}

{#if adding}
  <form class="panel" in:unfold out:fold onsubmit={create} aria-label={t.collections.new}>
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
      <button class="btn main">{t.collections.create}</button>
      <button type="button" class="btn" onclick={close}>{t.form.cancel}</button>
    </div>
  </form>
{/if}

{#if cards && cards.length}
  <ul>
    {#each cards as c (c.id)}
      {@const works = shown(c)}
      <li>
        <button onclick={() => go({ screen: "collection", id: c.id })}>
          <span class="tx">
            <b>{c.name}</b>
            {#if c.description.trim()}<span class="about">{c.description}</span>{/if}
            <span class="dim">{t.collections.count(works.length)}</span>
          </span>
          <span class="covers" aria-hidden="true">
            {#each works.slice(0, 4) as work, i (work.id)}<span class="art" style:--i={i}><Cover {work} thumb /></span>{/each}
          </span>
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
  .new{margin-bottom:22px}
  form{display:grid;gap:12px;max-width:560px;margin-bottom:22px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  textarea{min-height:72px;resize:vertical;padding:8px 10px}
  .acts{display:flex;justify-content:flex-end;gap:8px}
  .err{min-height:1.4em;margin:0}
  ul{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,30em),1fr));gap:16px}
  li button{position:relative;display:grid;grid-template-columns:minmax(0,1fr) 15.4em;gap:18px;width:100%;height:13.4em;padding:0 0 0 20px;overflow:clip;text-align:left;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);transition:border-color .14s}
  li button:hover{border-color:color-mix(in srgb,var(--dim) 55%,var(--line))}
  .tx{display:flex;flex-direction:column;gap:8px;min-width:0;padding:18px 0 16px}
  b{font:700 1.86em/1.12 var(--num);letter-spacing:-.015em;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;line-clamp:3;overflow:hidden;overflow-wrap:anywhere}
  .about{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-clamp:2;overflow:hidden;overflow-wrap:anywhere}
  .tx .dim{margin-top:auto}
  /* The first covers, one over the other as books held in a hand. They run out of the card at its foot. */
  .covers{position:relative}
  .art{position:absolute;top:18px;left:calc(var(--i)*2.7em);z-index:calc(4 - var(--i));width:8.6em;aspect-ratio:2/3;border-radius:calc(var(--r)*.6);overflow:hidden;background:var(--raise);box-shadow:0 0 0 1px var(--panel),0 10px 22px -10px #000a;transform:translateY(calc(var(--i)*.5em));transition:transform .2s var(--ease-out)}
  @media (hover:hover) and (pointer:fine){:global([data-motion=on]) li button:hover .art{transform:translateX(calc(var(--i)*.34em)) translateY(calc(var(--i)*.3em))}}
  @media (max-width:560px){li button{grid-template-columns:minmax(0,1fr) 10em}.art{left:calc(var(--i)*1.5em)}}
</style>
