<script lang="ts">
  import { tick, untrack } from "svelte";
  import { flip } from "svelte/animate";
  import { quintOut } from "svelte/easing";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { dropIndex, moveIndex } from "../lib/collections";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import StateMark from "../lib/parts/StateMark.svelte";
  import { fold, statusName, workMeta } from "../lib/library";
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
  let byMouse = $state(false); // only what the mouse moves is seen to move
  let gone = false;
  let left = false; // the page was closed
  let heading = $state<HTMLElement>();

  const byId = $derived(new Map(shownWorks().map((w) => [w.id, w])));
  const full = $derived(found?.work_ids ?? []);
  const works = $derived(full.flatMap((w) => byId.get(w) ?? []));
  const shownIds = $derived(works.map((w) => w.id));
  const hidden = $derived(full.length - works.length);

  let text = $state("");
  let open = $state(false);
  let active = $state(0);
  let adder = $state<HTMLInputElement>();
  const offered = $derived.by(() => {
    const wanted = fold(text.trim());
    // Best match first, so that the cap of 8 cannot hide the work that was typed in full.
    const rank = (f: string) => (f === wanted ? 0 : f.startsWith(wanted) ? 1 : f.includes(` ${wanted}`) ? 2 : 3);
    return shownWorks()
      .filter((w) => !full.includes(w.id))
      .map((w) => ({ w, f: fold(w.title) }))
      .filter(({ f }) => f.includes(wanted))
      .sort((a, b) => rank(a.f) - rank(b.f) || a.f.localeCompare(b.f))
      .slice(0, 8)
      .map(({ w }) => w);
  });
  const listed = $derived(open && offered.length > 0);
  let list = $state<HTMLUListElement>();
  $effect(() => {
    if (listed) list?.children[active]?.scrollIntoView?.({ block: "nearest" });
  });

  async function add(work: { id: number; title: string }) {
    try {
      await inOrder(() => api.addToCollection(id, work.id));
      await reread();
    } catch (e) {
      return fail(e); // the text stays, so that it can be tried again
    }
    text = "";
    open = false;
    active = 0;
    say(t.collections.addedWork(work.title));
    adder?.focus();
  }

  function onAddKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      if (listed && offered[active]) void add(offered[active]);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (e.altKey) return;
      e.preventDefault();
      if (!listed) active = e.key === "ArrowDown" ? -1 : 0;
      open = true;
      const n = offered.length;
      if (n) active = e.key === "ArrowDown" ? (active + 1) % n : (active <= 0 ? n : active) - 1;
    } else if (e.key === "Escape" && listed) {
      e.preventDefault();
      e.stopPropagation();
      open = false;
    }
  }

  function onLeave(e: FocusEvent & { currentTarget: HTMLElement }) {
    if (document.activeElement === adder || e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    open = false;
  }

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
    byMouse = false;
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
    byMouse = false;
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
    byMouse = true;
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
  <div class="top">
    <label>
      <span class="sr">{t.collections.name}</span>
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
  <div class="add" onfocusout={onLeave}>
    <input
      class="field"
      role="combobox"
      aria-label={t.collections.addWork}
      aria-autocomplete="list"
      aria-expanded={listed}
      aria-controls="{uid}-add"
      aria-activedescendant={listed && active >= 0 ? `${uid}-add-${active}` : undefined}
      placeholder={t.collections.addWork}
      autocomplete="off"
      bind:this={adder}
      bind:value={text}
      oninput={() => {
        open = true;
        active = 0;
      }}
      onclick={() => {
        if (!listed) active = 0;
        open = true;
      }}
      onkeydown={onAddKey} />
    <!-- The keys are handled in the field, which never loses the focus to this list. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <ul class="list" role="listbox" id="{uid}-add" aria-label={t.collections.addWork} bind:this={list} hidden={!listed} onmousedown={(e) => e.preventDefault()}>
      {#if listed}
        {#each offered as work, i (work.id)}
          <li role="option" id="{uid}-add-{i}" aria-selected={i === active} onclick={() => add(work)}>{work.title} <span class="dim">{workMeta(work)}</span></li>
        {/each}
      {/if}
    </ul>
  </div>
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
          ondragend={() => (dragging = null)}
          animate:flip={{ duration: byMouse && !matchMedia("(prefers-reduced-motion: reduce)").matches ? 167 : 0, easing: quintOut }}>
          <button class="open" data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
            <span class="art"><Cover {work} thumb /></span>
            <b>{work.title}</b>
            <span class="state dim"><StateMark status={work.status} type={work.media_type} />{statusName(work.status, work.media_type)}</span>
          </button>
          <span class="acts">
            <button class="mv" data-move="{work.id}-up" disabled={i === 0} aria-label={t.collections.moveUp(work.title)} title={t.collections.moveUpShort} onclick={(e) => ((byMouse = e.detail > 0), move(work.id, moveIndex(full, shownIds, work.id, -1), "up"))}><Icon name="up" /></button>
            <button class="mv" data-move="{work.id}-down" disabled={i === works.length - 1} aria-label={t.collections.moveDown(work.title)} title={t.collections.moveDownShort} onclick={(e) => ((byMouse = e.detail > 0), move(work.id, moveIndex(full, shownIds, work.id, 1), "down"))}><Icon name="down" /></button>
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
  .ghost{margin:-8px 0 14px -10px;padding:5px 10px;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}
  .top{display:grid;gap:12px;margin-bottom:22px}
  .top textarea{max-width:640px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  /* Its name is the title of the page, and is written right there. */
  .title{margin:0 0 0 -11px;padding:2px 10px;font:700 clamp(2em,4.2vw,3.7em)/1.1 var(--num);letter-spacing:-.02em;color:var(--ink);background:none;border-color:transparent;text-overflow:ellipsis}
  .title:is(:hover,:focus){background:var(--panel);border-color:var(--line)}
  textarea{min-height:84px;field-sizing:content;resize:none;padding:8px 10px}
  .note{min-height:1.4em;margin:-6px 0 -8px;font-size:.86em;color:var(--dim)}
  h2{margin:0 0 10px}
  .add{position:relative;max-width:640px;margin-bottom:12px}
  .add .field{width:100%}
  .list{position:absolute;z-index:3;top:calc(100% + 4px);left:0;right:0;max-height:232px;overflow-y:auto;list-style:none;margin:0;padding:4px;border:1px solid var(--line);border-radius:calc(var(--r)*.75);background:var(--panel);box-shadow:var(--shade)}
  .list li{display:block;padding:6px 10px;border:0;border-radius:calc(var(--r)*.5);background:none;cursor:pointer;overflow-wrap:anywhere}
  .list li:hover{background:color-mix(in srgb,var(--raise) 60%,transparent)}
  .list [aria-selected=true]{background:var(--raise);outline:2px solid var(--accent);outline-offset:-2px}
  .list .dim{font-size:.86em}
  ol{list-style:none;margin:0 0 14px;padding:0;display:grid;gap:8px}
  li{display:flex;align-items:center;gap:12px;padding:8px 12px 8px 8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);cursor:grab}
  li.over{border-style:dashed}
  li.lifted{opacity:.5}
  .open{display:flex;align-items:center;gap:14px;flex:1;min-width:0;text-align:left;border:0;background:none;padding:0;color:var(--ink)}
  .open:hover b{text-decoration:underline}
  .art{width:44px;flex:none;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  b{overflow-wrap:anywhere}
  .state{display:inline-flex;align-items:center;gap:7px;flex:none;font-size:.86em}
  .mv{display:grid;place-items:center;width:28px;height:28px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim);cursor:pointer;opacity:0}
  li:hover .mv,li:focus-within .mv,:global([data-density=compact]) .mv{opacity:1}
  .mv:hover:not(:disabled){background:var(--raise);color:var(--ink)}
  .mv:disabled{cursor:default;color:var(--line)}
  .acts{display:flex;align-items:center;gap:6px;flex-wrap:wrap;justify-content:flex-end}
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}
  .remove{margin:24px 0 0 -8px}
  .remove:hover{color:var(--bad)}
  @media (max-width:720px){li{flex-wrap:wrap}.acts{justify-content:flex-start}}
</style>
