<script module lang="ts">
  import { tick } from "svelte";
  import * as api from "../lib/api";
  import { app, dropCanvas, fail, go, inOrder, notify, sentence } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import NoteEditor, { leaving } from "./work/NoteEditor.svelte";

  export const nameOf = (s: { title: string }) => s.title.trim() || t.canvas.untitled;

  let fresh = 0; // the one that was made now, until it is on screen

  /** Makes one and goes to it. Answers whether it worked. */
  export async function make(title = "", body = "") {
    try {
      const { id } = await inOrder(() => api.addCanvas(title, body));
      if (!title && !body) fresh = id;
      go({ screen: "canvas", id });
      return true;
    } catch (e) {
      // What an Undo could not bring back has no other copy.
      if (title || body) notify(sentence(e), () => make(title, body));
      else fail(e);
      return false;
    }
  }

  /** All of them, once the one that was just left is stored: its name and its works are the ones it has now. */
  export async function listed() {
    await tick(); // it closes now
    await Promise.all(leaving.values());
    return inOrder(api.listCanvases);
  }
</script>

<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import { byStep, rove } from "../lib/roving";
  import type { Note, Sheet } from "../lib/types";
  import Pop from "./canvas/Pop.svelte";

  // A sheet that belongs to no work, with the whole page. One page is one Canvas: App.svelte makes another for another one. `onread`: told when it is on screen.
  const { id: given, onread }: { id: number; onread?: () => void } = $props();
  const id = untrack(() => given);
  const x = t.canvas;
  let sheet = $state.raw<Note | null>(null);
  let title = $state(""); // it is written in the menu, and the sheet is not read again
  let sheets = $state.raw<Sheet[]>([]); // for the menu
  let menu = $state(false);
  let spot = $state(0); // the one canvas of the menu that Tab stops at
  let editor = $state<NoteEditor>();
  let page = $state<HTMLElement>();
  let left = false;
  onDestroy(() => (left = true));

  void (async () => {
    try {
      await leaving.get(`canvas ${id}`); // it was just closed, and may still have a photo to store
      if (left) return;
      sheet = await inOrder(() => api.openCanvas(id));
      await tick();
      if (left) return;
      title = editor!.named(); // also one that was refused before
      onread?.();
      if (fresh === id) {
        fresh = 0;
        await toName();
        openMenu(); // to give it a name at once
      }
      sheets = await listed();
      spot = sheets.findIndex((s) => s.id === id);
    } catch (e) {
      fail(e);
    }
  })();

  async function toName() {
    await tick();
    page?.querySelector<HTMLElement>("[data-name]")?.focus();
  }

  function openMenu() {
    menu = !menu;
    spot = sheets.findIndex((s) => s.id === id);
  }

  async function another() {
    menu = false;
    if (!(await make())) await toName();
  }

  function pick(to: number) {
    menu = false;
    if (to === id) void toName();
    else go({ screen: "canvas", id: to });
  }

  /** The name on the button is the one that was stored, also when an earlier refusal is only now made good. Not under the hands of who is typing it. */
  async function save(_: number, to: string, body: string) {
    const saved = await inOrder(() => api.saveCanvas(id, to, body));
    if (!menu) title = saved.title;
    return saved;
  }

  function rename(to: string) {
    title = to;
    editor!.rename(to);
  }

  /** `last`: what was on screen, which a refused save may not have stored. */
  async function remove(_: number, last: { title: string; body: string }) {
    try {
      await inOrder(() => api.deleteCanvas(id));
    } catch (e) {
      fail(e);
      return toName();
    }
    dropCanvas(id); // to where the person came from, unless a photo on its way held this back and they left before
    await tick();
    notify(x.deleted(nameOf(last)), () => make(last.title, last.body));
  }
</script>

{#snippet lead()}
  <button class="btn name" data-name aria-haspopup="dialog" aria-expanded={menu} title={x.open(nameOf({ title }))} onclick={openMenu}><span>{nameOf({ title })}</span><Icon name="down" /></button>
  {#if menu}
    <Pop label={x.all} onclose={() => (menu = false)}>
      <div class="menu">
        <label>{x.name}<input class="field" value={title} placeholder={x.untitled} maxlength="200" autocomplete="off" oninput={(e) => rename(e.currentTarget.value)} onkeydown={(e) => e.key === "Enter" && ((menu = false), toName())} /></label>
        <ul aria-label={x.all} use:rove={{ move: byStep(0, 1), set: (i) => (spot = i) }}>
          {#each sheets as s, i (s.id)}
            <li><button data-i={i} tabindex={i === spot ? 0 : -1} title={nameOf(s.id === id ? { title } : s)} aria-current={s.id === id ? "true" : undefined} onclick={() => pick(s.id)}><Icon name="check" /><span>{nameOf(s.id === id ? { title } : s)}</span></button></li>
          {/each}
        </ul>
        <div class="do">
          <!-- After the first click of a double-click, another button may be at the same place. -->
          <button onclick={(e) => e.detail < 2 && go({ screen: "canvas" })}><Icon name="canvas" />{x.start}</button>
          <button onclick={(e) => e.detail < 2 && another()}><Icon name="plus" />{x.new}</button>
          <button onclick={() => ((menu = false), editor?.remove())}><Icon name="trash" />{x.delete}</button>
        </div>
      </div>
    </Pop>
  {/if}
{/snippet}

<div class="page" bind:this={page}>
  <PageTitle name={t.pages.canvas} />
  {#if sheet}<NoteEditor bind:this={editor} bind:view={app.views[id]} free note={sheet} {lead} onsave={save} ondelete={remove} onphoto={(photo) => api.addPhoto(0, photo)} />{/if}
</div>

<style>
  .page{height:100%}
  .name{max-width:15em;padding:5px 9px 5px 14px;border-color:transparent;font-weight:600}
  .name span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .menu{display:flex;flex-direction:column;gap:8px;min-height:0;width:min(19em,calc(100vw - 34px))}
  label{display:grid;gap:4px;font-size:.86em;color:var(--dim)}
  label input{font-size:1rem;color:var(--ink)}
  ul{list-style:none;margin:0;padding:0;min-height:3em;overflow-y:auto}
  .menu button{display:flex;align-items:center;gap:9px;width:100%;padding:7px 9px;border:0;border-radius:calc(var(--r)*.55);background:none;text-align:left}
  .menu button:hover{background:var(--raise)}
  .menu button:focus-visible{outline-offset:-2px}
  li button span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  li button :global(.ic){flex:none;visibility:hidden}
  li button[aria-current] :global(.ic){visibility:visible}
  .do{padding-top:6px;border-top:1px solid var(--line)}
</style>
