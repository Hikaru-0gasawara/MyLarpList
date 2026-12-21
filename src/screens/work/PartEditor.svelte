<script lang="ts">
  import { untrack } from "svelte";
  import { autosave } from "../../lib/autosave";
  import { formatDay } from "../../lib/dates";
  import ScoreInput from "../../lib/parts/ScoreInput.svelte";
  import { sourceName } from "../../lib/sources";
  import { app, fail, sentence, unsaved } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Part } from "../../lib/types";

  // The chosen part: what it is, your score and a short review. One of these is one part: Parts.svelte makes another for another.
  let { part, name, onscore, onreview }: { part: Part; name: string; onscore: (p: Part, score: number | null) => Promise<unknown>; onreview: (p: Part, text: string) => Promise<unknown> } = $props();
  const x = t.work.part;
  // Kept apart: while this one closes, with a text to save, `part` already is the next one.
  const mine = untrack(() => part);
  const uid = $props.id();
  let review = $state(mine.review); // the text of the person: no answer writes it
  let stored = mine.review;
  let note = $state("");
  let error = $state("");
  let left = false;

  const saver = autosave(async (text) => {
    try {
      await onreview(mine, text);
    } catch (e) {
      if (left) fail(e); // nobody would see it here
      error = sentence(e);
      note = "";
      throw e;
    }
    stored = text;
    error = "";
    if (review === text) note = t.work.saved;
  });

  function onInput() {
    note = t.work.saving;
    saver.input(review);
  }

  $effect(() => {
    const check = async () => {
      await saver.flush();
      return review !== stored;
    };
    unsaved.add(check);
    return () => {
      unsaved.delete(check);
      left = true;
      void saver.flush();
    };
  });
</script>

<div class="editor">
  <div>
    <span class="dim where">{name}</span>
    <h3>{part.title || name}</h3>
    {#if part.aired_on}<span class="dim where">{formatDay(part.aired_on, app.settings)}</span>{/if}
  </div>
  {#if part.rating !== null && part.source}
    <p class="public"><span class="dim">{sourceName(part.source)}</span> <strong>{x.outOfTen(part.rating)}</strong></p>
  {/if}
  <ScoreInput score={part.score} settings={app.settings} onsave={(v) => onscore(mine, v).catch(fail)} />
  <div>
    <textarea class="field" bind:value={review} oninput={onInput} onblur={() => void saver.flush()} placeholder={x.review} aria-label={x.reviewOf(name)} aria-describedby="{uid}-n"></textarea>
    <p id="{uid}-n" class="note" class:err={error} role="status">{error || note}</p>
  </div>
</div>

<style>
  .editor{display:grid;grid-template-columns:minmax(0,1fr);gap:14px;align-content:start;padding:16px;border-radius:var(--r);background:var(--panel);border:1px solid var(--line)}
  h3{margin:2px 0 0;font-size:1.25em;overflow-wrap:anywhere}
  .where{font-size:.86em}
  .public{margin:0;display:grid}
  .public span{font-size:.86em}
  .public strong{font:600 1.3em/1.2 var(--num)}
  textarea{width:100%;min-height:74px;field-sizing:content;resize:none;padding:8px 10px;line-height:1.5}
  .note{min-height:1.3em;margin:4px 0 0;font-size:.86em}
  .note:not(.err){color:var(--dim)}
</style>
