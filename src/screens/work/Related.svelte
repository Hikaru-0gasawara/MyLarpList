<script lang="ts">
  import { tick } from "svelte";
  import { optionOf, workMeta, workNamed } from "../../lib/library";
  import { arrive, fold, glide, leave, unfold } from "../../lib/motion";
  import Cover from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import { fail, go, notify, sentence, shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Work, WorkCard } from "../../lib/types";

  // The works that the person linked to this one: the book of a movie, the sequel of a game. `onlink` saves a link, or takes it away.
  let { work, onlink }: { work: Work; onlink: (other: number, linked: boolean) => Promise<unknown> } = $props();
  const uid = $props.id();
  const x = t.work.related;
  const MOST = 50; // suggestions at a time: a list may have thousands
  let open = $state(false);
  let text = $state("");
  let error = $state("");
  let field = $state<HTMLInputElement>();
  let button = $state<HTMLButtonElement>();

  const others = $derived(shownWorks().filter((w) => w.id !== work.id));
  const linked = $derived(work.links.flatMap((id) => others.find((w) => w.id === id) ?? []));
  const offered = $derived.by(() => {
    const typed = text.trim().toLowerCase();
    return typed ? others.filter((w) => !work.links.includes(w.id) && optionOf(w).toLowerCase().includes(typed)).slice(0, MOST) : [];
  });

  async function show(on: boolean) {
    open = on;
    text = error = "";
    await tick();
    (on ? field : button)?.focus();
  }

  async function link(e: SubmitEvent) {
    e.preventDefault();
    // Of two that read the same, the one that is not linked yet.
    const other = workNamed(text, [...others.filter((w) => !linked.includes(w)), ...linked]);
    if (!other || work.links.includes(other.id)) return void (error = other ? x.twice : x.none);
    try {
      await onlink(other.id, true);
      notify(x.linked(other.title));
      await show(false);
    } catch (e) {
      error = sentence(e);
    }
  }

  async function unlink(other: WorkCard) {
    try {
      await onlink(other.id, false);
      notify(x.unlinked(other.title), () => onlink(other.id, true).catch(fail));
    } catch (e) {
      error = sentence(e);
    }
    await tick();
    if (document.activeElement === document.body) (open ? field : button)?.focus(); // the button that was used is gone
  }
</script>

<div class="head">
  <h2>{t.work.sections.links}</h2>
  {#if !open}<button class="btn" bind:this={button} onclick={() => show(true)}><Icon name="plus" />{x.link}</button>{/if}
</div>
{#if open}
  <form in:unfold out:fold onsubmit={link} aria-label={x.link}>
    <label for="{uid}-w">{x.field}</label>
    <div class="line">
      <input id="{uid}-w" class="field" bind:this={field} bind:value={text} list="{uid}-list" required maxlength="300" autocomplete="off" aria-invalid={!!error || undefined} aria-describedby="{uid}-h {uid}-e" oninput={() => (error = "")} />
      <datalist id="{uid}-list">{#each offered as w (w.id)}<option value={optionOf(w)}></option>{/each}</datalist>
      <button class="btn main">{x.yes}</button>
      <button type="button" class="btn" onclick={() => show(false)}>{t.form.cancel}</button>
    </div>
    <p class="dim" id="{uid}-h">{x.hint}</p>
  </form>
{/if}
<p class="err" role="alert" id="{uid}-e">{error}</p>
{#if linked.length}
  <ul>
    {#each linked as w (w.id)}
      <li in:arrive out:leave animate:glide>
        <button class="to" data-work={w.id} onclick={() => go({ screen: "work", id: w.id })}>
          <span class="cv"><Cover work={w} thumb /></span>
          <span class="tx"><b>{w.title}</b><span class="dim">{workMeta(w)}</span></span>
        </button>
        <button class="x" aria-label={x.unlink(w.title)} title={x.unlink(w.title)} onclick={() => unlink(w)}><Icon name="close" /></button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px 16px}
  h2{margin:0}
  form{display:grid;gap:4px;max-width:560px;margin-top:12px}
  label,form p{font-size:.86em;color:var(--dim)}
  .line{display:flex;flex-wrap:wrap;gap:8px}
  .line input{flex:1 1 12em;min-width:0}
  ul{list-style:none;margin:14px 0 0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,17em),1fr));gap:10px}
  li{position:relative;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  li:hover{background:var(--raise)}
  .to{display:grid;grid-template-columns:auto minmax(0,1fr);gap:12px;align-items:center;width:100%;padding:8px 2.6em 8px 8px;border:0;border-radius:inherit;background:none;text-align:left}
  .cv{width:3.2em;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .tx{display:grid;gap:2px;min-width:0}
  b{overflow-wrap:anywhere;line-height:1.3}
  .tx .dim{font-size:.86em}
  .x{position:absolute;top:6px;right:6px;display:grid;place-items:center;width:26px;height:26px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim)}
  .x:hover{color:var(--ink);background:var(--panel)}
</style>
