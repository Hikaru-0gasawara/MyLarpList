<script module lang="ts">
  // The Notes on screen: the Undo of one that was closed meanwhile shows its Note here.
  let shown: ((work: number, made: Note) => void) | null = null;
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../../lib/api";
  import { firstWords, read } from "../../lib/board";
  import { formatDay } from "../../lib/dates";
  import { arrive, glide, leave } from "../../lib/motion";
  import Icon from "../../lib/parts/Icon.svelte";
  import { app, fail, inOrder, notify } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Note } from "../../lib/types";
  import NoteEditor, { leaving } from "./NoteEditor.svelte";

  // The Notes of a work: a row with the name of each, and the open one under it, with the whole width for its board.
  let { id: given }: { id: number } = $props();
  const id = untrack(() => given); // one of these is one work
  const x = t.notes;
  let notes = $state.raw<Note[] | null>(null); // in the order they were read: the one being written must not jump to the top
  let picked = $state<number | null>(null);
  const note = $derived(notes?.find((n) => n.id === picked));
  let section = $state<HTMLElement>();

  const nameOf = (n: Note) => n.title.trim() || firstWords(read(n.body)) || x.untitled;

  function show(work: number, made: Note) {
    if (work !== id) return;
    notes = [made, ...(notes ?? [])];
    picked = wanted = made.id; // one that was still to be opened gives up its turn
  }
  $effect(() => {
    shown = show;
    return () => void (shown === show && (shown = null));
  });

  // One that was just closed may still have a photo to store: it is read, or opened again, with it.
  let wanted: number | null = null;
  async function open(to: number) {
    wanted = to;
    if (leaving.has(`note ${to}`)) await leaving.get(`note ${to}`);
    if (wanted === to) picked = to;
  }

  Promise.all(leaving.values()).then(() => inOrder(() => api.listNotes(id))).then((all) => {
    notes = all;
    picked = all[0]?.id ?? null;
  }, fail);

  async function add(title = "", body = "") {
    try {
      const made = await inOrder(() => api.addNote(id, title, body));
      shown?.(id, made);
    } catch (e) {
      return fail(e);
    }
    await tick();
    section?.querySelector<HTMLElement>(".editor input")?.focus();
  }

  async function save(of: number, title: string, body: string) {
    const saved = await inOrder(() => api.saveNote(id, of, title, body));
    notes = notes?.map((n) => (n.id === of ? saved : n)) ?? null;
    return saved;
  }

  async function remove(of: number) {
    let gone: Note;
    try {
      gone = await inOrder(() => api.deleteNote(id, of));
    } catch (e) {
      return fail(e);
    }
    const at = notes!.findIndex((n) => n.id === of);
    notes = notes!.filter((n) => n.id !== of);
    picked = (notes[at] ?? notes.at(-1))?.id ?? null;
    wanted = null;
    notify(x.deleted(nameOf(gone)), () => add(gone.title, gone.body));
    await tick();
    section?.querySelector<HTMLElement>(picked === null ? ".new" : "[data-note][aria-pressed=true]")?.focus(); // the button that was pressed is gone
  }
</script>

<section aria-label={x.title} bind:this={section}>
  <div class="all">
    <button class="btn new" onclick={() => add()}><Icon name="plus" />{x.new}</button>
    {#each notes ?? [] as n (n.id)}
      <button class="btn" in:arrive out:leave animate:glide data-note={n.id} aria-pressed={n.id === picked} title="{nameOf(n)}, {formatDay(n.changed_at.slice(0, 10), app.settings)}" onclick={() => open(n.id)}>{nameOf(n)}</button>
    {/each}
  </div>
  {#if note}
    {#key note.id}<NoteEditor {note} onsave={save} ondelete={remove} onphoto={(photo) => api.addPhoto(id, photo)} />{/key}
  {:else if notes}
    <p class="dim none">{x.empty}</p>
  {/if}
</section>

<style>
  section{display:grid;grid-template-columns:minmax(0,1fr);gap:14px}
  .all{display:flex;flex-wrap:wrap;gap:6px}
  .all [data-note]{display:block;max-width:15em;overflow:hidden;text-overflow:ellipsis;border-color:transparent;background:none;color:var(--dim)}
  .all [data-note]:hover{color:var(--ink);background:var(--raise)}
  .all [aria-pressed=true]{color:var(--ink);font-weight:600;background:var(--raise)}
  .none{padding:16px;border:1px dashed var(--line);border-radius:var(--r)}
</style>
