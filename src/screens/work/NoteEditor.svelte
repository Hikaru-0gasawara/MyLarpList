<script module lang="ts">
  // What could not be saved, so that it is still there when the person comes back to the Note. The time tells it from another Note that got its number.
  // `drop`: whoever wrote it leaves it to the one that opens now.
  const kept = new Map<string, { title: string; body: string; drop: () => unknown }>();
  /** The Notes that closed with something still on its way to be stored, each until it is. */
  export const leaving = new Map<number, Promise<unknown>>();
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { autosave } from "../../lib/autosave";
  import { read, write } from "../../lib/board";
  import { fail, sentence, unsaved } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Note } from "../../lib/types";
  import Board from "./Board.svelte";

  // One Note: its title and its board. One of these is one Note: Notes.svelte makes another for another.
  let { note, onsave, ondelete, onphoto }: { note: Note; onsave: (id: number, title: string, body: string) => Promise<Note>; ondelete: (id: number) => unknown; onphoto: (photo: Blob) => Promise<string> } = $props();
  const x = t.notes;
  const uid = $props.id();
  // While this one closes, with something to save, `note` already is the next one.
  const mine = untrack(() => note);
  let key = `${mine.id} ${mine.changed_at}`;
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
  let photos: Promise<unknown> = Promise.resolve(); // on their way to the board

  const saver = autosave(async () => {
    const sent = now();
    dirty = false;
    if (sent.title === stored.title && sent.body === stored.body) return void (said = ""); // changed and changed back
    try {
      const { changed_at } = await onsave(mine.id, sent.title, sent.body);
      kept.delete(key);
      key = `${mine.id} ${changed_at}`;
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
      const end = check().then((still) => {
        if (leaving.get(mine.id) === end) leaving.delete(mine.id);
        if (!still) unsaved.delete(check); // what was refused is sent again when the window closes
      });
      leaving.set(mine.id, end);
    };
  });

  let going = false;
  async function remove(e: MouseEvent) {
    if (going || e.detail > 1) return; // the second click of a double-click would take the next Note, whose button comes to the same place
    going = true;
    await check(); // Undo brings back what is stored
    await ondelete(mine.id);
    going = false;
  }
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

<div class="editor">
  <div class="top">
    <input class="field" bind:value={title} oninput={onInput} onblur={() => void saver.flush()} maxlength="200" placeholder={x.titleHint} aria-label={x.titleField} aria-describedby="{uid}-e" />
    <span role="status">{said}</span>
    <button onclick={remove}>{x.delete}</button>
  </div>
  <p class="err" role="alert" id="{uid}-e">{#if error}{error} {x.notSaved}{/if}</p>
  <Board bind:items onchange={onInput} {onphoto} onwait={(end) => (photos = Promise.all([photos, end]))} />
</div>

<style>
  .editor{display:grid;grid-template-columns:minmax(0,1fr);gap:10px}
  .top{display:flex;align-items:center;gap:14px;font-size:.86em;color:var(--dim)}
  input{flex:1;min-width:0;font:600 1.45em/1.3 var(--num);color:var(--ink);padding:7px 14px}
  .top button{border:0;padding:0;background:none;color:inherit}
  .top button:hover{color:var(--ink);text-decoration:underline}
</style>
