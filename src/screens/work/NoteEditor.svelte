<script module lang="ts">
  // Of a Note or of a Canvas, whose numbers are not the same ones: "note 3", "canvas 3".
  // What could not be saved, so that it is still there when the person comes back to it. The time tells it from another that got its number.
  // `drop`: whoever wrote it leaves it to the one that opens now.
  const kept = new Map<string, { title: string; body: string; drop: () => unknown }>();
  /** Those that closed with something still on its way to be stored, each until it is. */
  export const leaving = new Map<string, Promise<unknown>>();
</script>

<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { autosave } from "../../lib/autosave";
  import { read, write, type View } from "../../lib/board";
  import { fail, sentence, unsaved } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Note } from "../../lib/types";
  import Board from "./Board.svelte";

  // One Note: its title and its board. One of these is one Note: Notes.svelte makes another for another.
  // `free`: a Canvas instead, whose page shows and writes the title and deletes it (`named`, `rename`, `remove`). `view` and `lead` are for its board.
  let { note, onsave, ondelete, onphoto, free = false, view = $bindable(), lead }: { note: Note; onsave: (id: number, title: string, body: string) => Promise<Note>; ondelete: (id: number, last: { title: string; body: string }) => unknown; onphoto: (photo: Blob) => Promise<string>; free?: boolean; view?: View; lead?: Snippet } = $props();
  const x = t.notes;
  const uid = $props.id();
  // While this one closes, with something to save, `note` already is the next one.
  const mine = untrack(() => note);
  const who = untrack(() => `${free ? "canvas" : "note"} ${mine.id}`);
  let key = `${who} ${mine.changed_at}`;
  const back = kept.get(key);
  back?.drop();
  const first = back ?? mine;
  // What the person made: no answer writes it.
  let title = $state(first.title);
  let items = $state.raw(read(first.body));
  const now = () => ({ title, body: write(items) });
  let stored = { title: mine.title, body: mine.body };
  let said = $state("");
  let error = $state("");
  let left = false;
  let dirty = !!back;
  let gone = false; // being deleted: a change made meanwhile would be refused, and that sentence would take the place of the Undo
  let photos: Promise<unknown> = Promise.resolve(); // on their way to the board

  const saver = autosave(async () => {
    const sent = now();
    dirty = false;
    if (gone) return;
    if (sent.title === stored.title && sent.body === stored.body) return void ((said = error = ""), kept.delete(key)); // changed and changed back: also what was refused on the way
    try {
      const { changed_at } = await onsave(mine.id, sent.title, sent.body);
      kept.delete(key);
      key = `${who} ${changed_at}`;
    } catch (e) {
      dirty = true;
      kept.set(key, { ...now(), drop: () => unsaved.delete(check) });
      if (left) fail(e); // nobody would see it here
      error = sentence(e);
      said = "";
      throw e;
    }
    stored = sent;
    error = "";
    if (!dirty) said = t.work.saved;
  });

  function onInput() {
    dirty = true;
    said = t.work.saving;
    saver.input("");
  }
  if (dirty) onInput();

  async function check() {
    await photos;
    await saver.flush();
    return dirty;
  }

  $effect(() => {
    unsaved.add(check);
    return () => {
      left = true;
      const end = check().then(async (still) => {
        await going;
        if (leaving.get(who) === end) leaving.delete(who);
        if (!still) unsaved.delete(check); // what was refused is sent again when the window closes
      });
      leaving.set(who, end);
    };
  });

  let going: Promise<void> | null = null;
  export const remove = () => (going ??= drop());
  async function drop() {
    await check(); // the Undo of a Note brings back what is stored
    gone = true;
    await ondelete(mine.id, now());
    going = null;
    if (left) return;
    gone = false;
    onInput(); // it is still here: so are the changes made meanwhile
  }

  export const named = () => title;
  export function rename(to: string) {
    title = to;
    onInput();
  }
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

{#snippet head()}{@render lead?.()}<span class="said" role="status">{said}</span>{/snippet}

<div class="editor" class:free>
  {#if !free}<div class="top">
    <input class="field" bind:value={title} oninput={onInput} onblur={() => void saver.flush()} maxlength="200" placeholder={x.titleHint} aria-label={x.titleField} aria-describedby="{uid}-e" />
    <span role="status">{said}</span>
    <!-- The second click of a double-click would take the next Note, whose button comes to the same place. -->
    <button onclick={(e) => e.detail < 2 && remove()}>{x.delete}</button>
  </div>{/if}
  <p class="err" role="alert" id="{uid}-e">{#if error}{error} {x.notSaved}{/if}</p>
  <Board bind:items bind:view {free} lead={free ? head : undefined} onchange={onInput} {onphoto} onwait={(end) => (photos = Promise.all([photos, end]))} />
</div>

<style>
  .editor{display:grid;grid-template-columns:minmax(0,1fr);gap:10px}
  .free{display:flex;flex-direction:column;gap:0;height:100%}
  .free .err:not(:empty){margin:0;padding:8px 16px}
  .said{min-width:4.2em;font-size:.86em;color:var(--dim)} /* the tools stay where they are as it comes and goes */
  .top{display:flex;align-items:center;gap:14px;font-size:.86em;color:var(--dim)}
  input{flex:1;min-width:0;font:600 1.45em/1.3 var(--num);color:var(--ink);padding:7px 14px}
  .top button{border:0;padding:0;background:none;color:inherit}
  .top button:hover{color:var(--ink);text-decoration:underline}
</style>
