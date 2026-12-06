<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { dropIndex, moveIndex } from "../lib/collections";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { app, back, dropCollection, fail, go, inOrder, notify, say, sentence, shownWorks, unsaved } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard } from "../lib/types";

  // One page is one collection: App.svelte makes another for another one.
  const { id: given }: { id: number } = $props();
  const id = untrack(() => given);

  const uid = $props.id();
  let found = $state.raw<CollectionCard | null>(null);
  let name = $state(""); // never written by an answer: it is the text of the person
  let description = $state("");
  let note = $state("");
  let error = $state("");
  let sure = $state<Confirm>();
  let taking = $state<number | null>(null); // the work whose Remove was pressed
  let sureTake = $state<Confirm>();
  let dragging = $state<number | null>(null);
  let gone = false;
  let left = false; // the page was closed
  let heading = $state<HTMLElement>();

  const byId = $derived(new Map(shownWorks().map((w) => [w.id, w])));
  const full = $derived(found?.work_ids ?? []);
  const works = $derived(full.flatMap((w) => byId.get(w) ?? []));
  const shownIds = $derived(works.map((w) => w.id));
  const hidden = $derived(full.length - works.length);

  inOrder(() => api.getCollection(id)).then(
    (card) => {
      found = card;
      name = card.name;
      description = card.description;
    },
    (e) => {
      fail(e);
      dropCollection(id);
    },
  );

  let edits = 0; // changes typed so far
  let saved = 0; // the last of them that Rust stored

  const saver = autosave(async () => {
    if (gone) return;
    const mine = edits;
    try {
      await inOrder(() => api.editCollection(id, name, description));
    } catch (e) {
      error = sentence(e);
      note = "";
      if (left) fail(e); // the field that would show it is no longer on screen
      throw e;
    }
    saved = mine;
    error = "";
    note = t.work.saved;
  });

  function onInput() {
    edits++;
    // A blank name is only sent when the field is left: while retyping it is not a mistake yet.
    if (!name.trim()) return void (note = "");
    note = t.work.saving;
    saver.input(name);
  }

  /** Leaving a field sends what is missing, a blank name included, so that Rust's refusal is shown. */
  function flushNow() {
    if (edits > saved && !name.trim()) saver.input(name);
    return saver.flush();
  }

  // What is typed and not saved when the person leaves, or closes the window, is sent now.
  $effect(() => {
    const check = async () => {
      await flushNow();
      return !gone && edits > saved;
    };
    unsaved.add(check);
    return () => {
      unsaved.delete(check);
      left = true;
      void flushNow();
    };
  });

  async function reread() {
    found = await inOrder(() => api.getCollection(id));
  }

  /** Sends the move, reads the order again and keeps the keyboard on the button that was used. */
  async function move(work: number, index: number | null, focus?: string) {
    if (index === null) return;
    const title = byId.get(work)?.title ?? "";
    try {
      await inOrder(() => api.moveInCollection(id, work, index));
      await reread();
    } catch (e) {
      return fail(e);
    }
    say(t.collections.moved(title, shownIds.indexOf(work) + 1, shownIds.length));
    if (!focus) return;
    await tick();
    const own = document.querySelector<HTMLButtonElement>(`[data-move="${work}-${focus}"]`);
    (own && !own.disabled ? own : document.querySelector<HTMLButtonElement>(`[data-move="${work}-${focus === "up" ? "down" : "up"}"]`))?.focus();
  }

  /** Alt+Up/Down on any control of a row moves the work, like its buttons; the keyboard stays on that control. */
  async function onKey(e: KeyboardEvent, work: number, i: number) {
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    const up = e.key === "ArrowUp";
    const here = e.target as HTMLButtonElement;
    const row = e.currentTarget as HTMLElement;
    if (up ? i === 0 : i === works.length - 1) return;
    await move(work, moveIndex(full, shownIds, work, up ? -1 : 1));
    await tick();
    (here.disabled ? row.querySelector<HTMLButtonElement>("[data-move]:not(:disabled)") : here)?.focus(); // a button that reached the end is disabled now
  }

  function askTake(work: number) {
    taking = work;
    sureTake?.show();
  }

  async function take(work: number) {
    sureTake?.close();
    taking = null;
    const title = byId.get(work)?.title ?? "";
    const near = works[works.findIndex((w) => w.id === work) + 1] ?? works.at(-2);
    try {
      await inOrder(() => api.removeFromCollection(id, work));
      await reread();
    } catch (e) {
      return fail(e);
    }
    notify(t.collections.removedWork(title));
    await tick(); // the button that was used went away: the keyboard goes to its neighbour
    ((near && document.querySelector<HTMLElement>(`[data-take="${near.id}"]`)) || heading)?.focus();
  }

  function drop(target: number) {
    const work = dragging;
    dragging = null;
    if (work !== null && work !== target) void move(work, dropIndex(full, shownIds, work, target));
  }

  async function remove() {
    if (gone) return;
    gone = true;
    try {
      await inOrder(() => api.deleteCollection(id));
    } catch (e) {
      gone = false;
      sure?.close();
      return fail(e);
    }
    dropCollection(id);
    notify(t.collections.deleted(name.trim()));
  }
</script>

<svelte:document onvisibilitychange={() => void flushNow()} />

{#if found}
  <button class="btn ghost" onclick={back}><Icon name="back" />{t.back}</button>
  <div class="panel top">
    <label>
      <span>{t.collections.name}</span>
      <input class="field title" bind:value={name} maxlength="80" oninput={onInput} onblur={() => void flushNow()} aria-invalid={error ? "true" : undefined} aria-describedby="{uid}-error" />
    </label>
    <label>
      <span>{t.collections.description}</span>
      <textarea class="field" bind:value={description} placeholder={t.collections.descriptionHint} oninput={onInput} onblur={() => void flushNow()}></textarea>
    </label>
    <div>
      <p class="note" role="status">{note}</p>
      <p class="err" role="alert" id="{uid}-error">{#if error}{error} {t.work.notSaved}{/if}</p>
    </div>
  </div>

  <h2 tabindex="-1" bind:this={heading}>{t.collections.order}</h2>
  {#if works.length}
    <ol>
      {#each works as work, i (work.id)}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -- the key reaches the row from the control inside it -->
        <li
          class:over={dragging !== null && dragging !== work.id}
          class:lifted={dragging === work.id}
          draggable="true"
          onkeydown={(e) => onKey(e, work.id, i)}
          ondragstart={(e) => {
            dragging = work.id;
            e.dataTransfer?.setData("text/plain", String(work.id));
          }}
          ondragover={(e) => dragging !== null && e.preventDefault()}
          ondrop={(e) => {
            e.preventDefault();
            drop(work.id);
          }}
          ondragend={() => (dragging = null)}>
          <button class="open" data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
            <span class="art"><Cover {work} thumb /></span>
            <b>{work.title}</b>
          </button>
          <span class="acts">
            <button class="mv" data-move="{work.id}-up" disabled={i === 0} aria-label={t.collections.moveUp(work.title)} title={t.collections.moveUpShort} onclick={() => move(work.id, moveIndex(full, shownIds, work.id, -1), "up")}><Icon name="up" /></button>
            <button class="mv" data-move="{work.id}-down" disabled={i === works.length - 1} aria-label={t.collections.moveDown(work.title)} title={t.collections.moveDownShort} onclick={() => move(work.id, moveIndex(full, shownIds, work.id, 1), "down")}><Icon name="down" /></button>
            <button class="btn" data-take={work.id} aria-label={t.collections.removeFrom(work.title)} onclick={() => askTake(work.id)}>{t.collections.remove}</button>
          </span>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="dim">{t.collections.emptyList}</p>
  {/if}
  {#if hidden}<p class="dim">{t.collections.hidden(hidden)}</p>{/if}

  <button class="quiet remove" onclick={() => sure?.show()}>{t.collections.delete}</button>
  <Confirm
    bind:this={sureTake}
    title={t.collections.removeAsk(byId.get(taking ?? -1)?.title ?? "")}
    text={t.collections.removeText}
    yes={t.collections.remove}
    onyes={() => taking !== null && void take(taking)}
    oncancel={() => {
      document.querySelector<HTMLElement>(`[data-take="${taking}"]`)?.focus();
      taking = null;
    }} />
  <Confirm bind:this={sure} title={t.collections.deleteTitle(name.trim() || found.name)} text={t.collections.deleteText} yes={t.collections.deleteYes} onyes={remove} />
{/if}

<style>
  .ghost{margin:-8px 0 14px -10px;padding:5px 10px;border-color:transparent;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--raise) 70%,transparent)}
  .top{display:grid;gap:12px;max-width:640px;margin-bottom:22px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  .title{font-size:1.3rem;font-weight:600}
  textarea{min-height:84px;field-sizing:content;resize:none;padding:8px 10px}
  .note{min-height:1.4em;margin:-6px 0 -8px;font-size:.86em;color:var(--dim)}
  h2{margin:0 0 10px}
  ol{list-style:none;margin:0 0 14px;padding:0;display:grid;gap:8px}
  li{display:flex;align-items:center;gap:12px;padding:8px 12px 8px 8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);cursor:grab}
  li.over{border-style:dashed}
  li.lifted{opacity:.5}
  .open{display:flex;align-items:center;gap:14px;flex:1;min-width:0;text-align:left;border:0;background:none;padding:0;color:var(--ink)}
  .open:hover b{text-decoration:underline}
  .art{width:44px;flex:none;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  b{overflow-wrap:anywhere}
  .mv{display:grid;place-items:center;width:28px;height:28px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim);cursor:pointer;opacity:0}
  li:hover .mv,li:focus-within .mv,:global([data-density=compact]) .mv{opacity:1}
  .mv:hover:not(:disabled){background:var(--raise);color:var(--ink)}
  .mv:disabled{cursor:default;color:var(--line)}
  .acts{display:flex;align-items:center;gap:6px;flex-wrap:wrap;justify-content:flex-end}
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}
  .remove{margin:24px 0 0 -8px}
  .remove:hover{color:#e5604f}
  @media (max-width:720px){li{flex-wrap:wrap}.acts{justify-content:flex-start}}
</style>
