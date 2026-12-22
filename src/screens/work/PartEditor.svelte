<script lang="ts">
  import { untrack } from "svelte";
  import { autosave } from "../../lib/autosave";
  import { formatDay } from "../../lib/dates";
  import Brief from "../../lib/parts/Brief.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import ScoreInput from "../../lib/parts/ScoreInput.svelte";
  import { sourceName } from "../../lib/sources";
  import { app, fail, sentence, unsaved } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Part } from "../../lib/types";

  // The chosen part: what it is, your score and a short review. One of these is one part: Parts.svelte makes another for another.
  // `done`: whether the progress of the work is past it. `onmark`: takes the progress up to it, or back to the one before; without it, the progress counts something else.
  let { part, name, verb, done, onmark, onscore, onreview }: { part: Part; name: string; verb: string; done: boolean; onmark?: (e: MouseEvent) => unknown; onscore: (p: Part, score: number | null) => Promise<unknown>; onreview: (p: Part, text: string) => Promise<unknown> } = $props();
  const x = t.work.part;
  // Kept apart: while this one closes, with a text to save, `part` already is the next one.
  const mine = untrack(() => part);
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
  <div class="in">
    <div class="what">
      {#if part.title}<h3>{part.title}</h3>{/if}
      <p class="told">
        {#if part.aired_on}<span class="dim">{formatDay(part.aired_on, app.settings)}</span>{/if}
        {#if part.rating !== null && part.source}<span class="dim">{sourceName(part.source)} <strong>{x.outOfTen(part.rating)}</strong></span>{/if}
      </p>
      {#if onmark}<button class="btn" onclick={onmark}>{#if !done}<Icon name="check" />{/if}{done ? x.notFrom : x.upTo(verb)}</button>{/if}
    </div>
    <div class="rate"><ScoreInput score={part.score} settings={app.settings} onsave={(v) => onscore(mine, v).catch(fail)} /></div>
    <div class="say"><Brief bind:value={review} said={note} {error} oninput={onInput} onblur={() => void saver.flush()} placeholder={x.review} aria-label={x.reviewOf(name)} /></div>
  </div>
</div>

<style>
  .editor{container-type:inline-size}
  .in{display:grid;grid-template-columns:minmax(0,1fr);gap:16px 26px;padding:16px}
  .what{display:grid;gap:8px;justify-items:start;align-content:start}
  .what:not(:has(h3,button,span)){display:none}
  h3{margin:0;font-size:1.25em;overflow-wrap:anywhere}
  .told{display:flex;flex-wrap:wrap;gap:2px 16px;margin:0;font-size:.9em}
  .told:empty{display:none}
  .told strong{color:var(--ink);font-family:var(--num)}
  .rate{display:grid;gap:8px;align-content:start}
  /* By the width of the panel: the review goes beside the score, and the name too when there is one and room for three. */
  @container (min-width:42em){
    .in{grid-template-columns:repeat(2,minmax(0,1fr));grid-template-rows:auto 1fr}
    .say{grid-column:2;grid-row:1/3}
    .what:not(:has(h3,button,span))+.rate{grid-row:1/3}
  }
  @container (min-width:68em){
    .in:has(h3,.told span){grid-template-columns:minmax(0,.8fr) repeat(2,minmax(0,1fr));grid-template-rows:auto}
    .in:has(h3,.told span) .say{grid-column:3;grid-row:1}
  }
</style>
