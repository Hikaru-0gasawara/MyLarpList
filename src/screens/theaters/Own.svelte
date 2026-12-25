<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import { afterClose } from "../../lib/motion";
  import Confirm from "../../lib/parts/Confirm.svelte";
  import { ownCinemas, ownHere } from "../../lib/released.svelte";
  import { sentence, setSearch } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { OwnCinema } from "../../lib/types";
  import Shows from "./Shows.svelte";

  // The cinemas that the person writes, in a small window: the name of each and the movies that are in it. What changes is saved at once, and `onchange` told.
  let { onchange }: { onchange: () => unknown } = $props();
  const x = t.theaters;
  const uid = $props.id();
  const cinemas = $derived(ownHere());

  let open = $state(false);
  let dialog = $state<HTMLDialogElement>();
  let sure = $state<Confirm>();
  let field = $state<HTMLInputElement>();
  let name = $state("");
  let going = $state.raw<OwnCinema | null>(null); // the one whose Delete was pressed
  let error = $state.raw({ at: 0, text: "" }); // `at`: the cinema, or 0 for the one that is being written

  function show() {
    open = true;
    dialog?.showModal();
  }
  /** Whether it was taken. */
  async function change(at: number, send: () => Promise<OwnCinema[]>) {
    try {
      await ownCinemas(send);
    } catch (e) {
      error = { at, text: sentence(e) };
      return false;
    }
    error = { at, text: "" };
    onchange();
    return true;
  }
  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (await change(0, () => api.addOwnCinema(name))) name = "";
    field?.focus();
  }
  async function pick(cinema: OwnCinema, work: number, box: HTMLInputElement) {
    const on = box.checked;
    if (!(await change(cinema.id, () => api.showInOwnCinema(cinema.id, work, on)))) box.checked = !on;
  }
  async function remove() {
    const { id } = going!;
    sure?.close();
    await change(id, () => api.deleteOwnCinema(id));
    await tick();
    if (!dialog?.contains(document.activeElement)) field?.focus(); // its button had the focus
  }
</script>

{#snippet said(at: number)}<p class="err" role="alert" id="{uid}-error-{at}">{error.at === at ? error.text : ""}</p>{/snippet}

<button class="btn" title={x.ownHint} aria-haspopup="dialog" onclick={show}>{cinemas.length ? x.own : x.addOwn}</button>

<dialog bind:this={dialog} aria-labelledby="{uid}-head" aria-describedby="{uid}-hint" onclose={(e) => afterClose(e, () => ((open = false), (error = { at: 0, text: "" })))}>
  {#if open}
    <div class="in">
      <h2 id="{uid}-head">{x.own}</h2>
      <div class="body">
        <p class="dim" id="{uid}-hint">{x.ownHint}</p>
        <form onsubmit={add}>
          <label for="{uid}-new">{x.newName}</label>
          <div class="row">
            <input id="{uid}-new" class="field" bind:this={field} bind:value={name} placeholder={x.newHint} maxlength="80" autocomplete="off" aria-invalid={error.at === 0 && error.text ? "true" : undefined} aria-describedby="{uid}-error-0" />
            <button class="btn">{x.add}</button>
          </div>
          {@render said(0)}
        </form>
        {#each cinemas as c (c.id)}
          <section aria-label={c.name}>
            <div class="row">
              <input class="field" value={c.name} aria-label={x.nameOf(c.name)} maxlength="80" autocomplete="off" aria-invalid={error.at === c.id && error.text ? "true" : undefined} aria-describedby="{uid}-error-{c.id}" onchange={(e) => { const to = e.currentTarget.value; void change(c.id, () => api.renameOwnCinema(c.id, to)); }} />
              <button class="btn" aria-label={x.deleteOf(c.name)} onclick={() => ((going = c), sure?.show())}>{x.delete}</button>
            </div>
            {@render said(c.id)}
            <Shows cinema={c} onpick={(work, box) => pick(c, work, box)} onfind={(text) => (dialog?.close(), setSearch(text))} />
          </section>
        {/each}
      </div>
      <div class="acts"><button class="btn main" onclick={() => dialog?.close()}>{x.done}</button></div>
    </div>
  {/if}
</dialog>
<Confirm bind:this={sure} title={x.deleteTitle(going?.name ?? "")} text={x.deleteText} yes={x.delete} onyes={remove} />

<style>
  dialog{width:min(36em,calc(100vw - 40px));max-height:calc(100dvh - 40px);padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade)}
  /* The name and the button stay in sight, and what is between them scrolls. */
  .in{display:grid;grid-template-rows:auto minmax(0,1fr) auto;max-height:calc(100dvh - 42px)}
  h2{margin:0;padding:20px 24px 12px}
  .body{display:grid;gap:16px;padding:2px 24px 20px;overflow-y:auto;overscroll-behavior:contain}
  .body>p{margin:0}
  form{display:grid;gap:3px}
  form label{font-size:.86em;color:var(--dim)}
  section{display:grid;gap:8px;padding-top:16px;border-top:1px solid var(--line)}
  .row{display:flex;gap:8px}
  .row .field{flex:1;min-width:0}
  .acts{display:flex;justify-content:flex-end;padding:14px 24px;border-top:1px solid var(--line)}
</style>
