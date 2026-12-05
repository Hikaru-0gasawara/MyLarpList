<script lang="ts">
  import { untrack } from "svelte";
  import { formatScore, LETTERS, letterOf, parseTyped } from "../score";
  import { t } from "../strings";
  import { inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";
  import Plate from "./Plate.svelte";

  // onlive: every value the person tries or chooses, and the stored score once a save ends.
  // onsave: when the choice ends; it may return a promise. `solo`: the score and the tier are shown somewhere else.
  let { score, settings, onlive, onsave, solo = false }: {
    score: number | null;
    settings: Settings;
    onlive?: (v: number | null) => void;
    onsave: (v: number | null) => void | Promise<unknown>;
    solo?: boolean;
  } = $props();

  const uid = $props.id();
  const format = $derived(settings.score_format);
  const numeric = $derived(format === "ten" || format === "hundred" || format === "percent");

  // `score` is the only truth. Over it, the value waiting to be stored; over that, the one being tried (null is a value).
  let trial = $state<number | null | undefined>(undefined);
  let pending = $state<number | null | undefined>(undefined);
  let typed = $state<string | undefined>(undefined);
  let invalid = $state(false);
  let started = 0; // saves started
  let settled = 0; // saves settled

  const kept = $derived(pending === undefined ? score : pending);
  const shown = $derived(trial === undefined ? kept : trial);
  const tier = $derived(tierOf(shown, settings));
  const textOf = (v: number | null) => (v === null ? "" : format === "ten" ? formatScore(v, "ten") : `${v}`);
  const bar = $derived(shown === null ? (format === "ten" ? 5 : 50) : format === "ten" ? shown / 10 : shown);
  const message = $derived(format === "ten" ? t.score.invalidTen : t.score.invalidHundred);
  const typedValue = (text: string) => parseTyped(text, format as "ten" | "hundred" | "percent");

  // A change from outside wins over a trial, unless the person is typing or it only answers a save from here.
  // Only a real change: the same score in a new answer must not drop the bar from under the mouse.
  const stored = $derived(score);
  $effect.pre(() => {
    stored;
    untrack(() => {
      if (trial === undefined || typed !== undefined || started !== settled) return;
      trial = undefined;
      onlive?.(kept);
    });
  });

  // What was being tried in another format means nothing in this one.
  $effect.pre(() => {
    format;
    untrack(back);
  });

  function trying(v: number) {
    typed = undefined;
    invalid = false;
    trial = v;
    onlive?.(v);
  }

  function back() {
    const wasTrying = trial !== undefined;
    trial = undefined;
    typed = undefined;
    invalid = false;
    if (wasTrying) onlive?.(kept);
  }

  function save(v: number | null) {
    trial = undefined;
    typed = undefined;
    invalid = false;
    if (v === kept) return;
    pending = v;
    onlive?.(v);
    const mine = ++started;
    const done = () => {
      settled++;
      if (mine !== started) return;
      pending = undefined; // the parent has updated `score` by now if the save worked
      if (trial === undefined) onlive?.(score);
    };
    // A refusal is already told to the person by the parent; it must not escape from here.
    Promise.resolve(onsave(v)).then(done, done);
  }

  function onType(e: Event & { currentTarget: HTMLInputElement }) {
    typed = e.currentTarget.value;
    const v = typedValue(typed);
    invalid = v === null && typed.trim() !== "";
    if (v !== null) {
      trial = v;
      onlive?.(v);
    } else if (trial !== undefined) {
      trial = undefined;
      onlive?.(kept);
    }
  }

  function commit() {
    const v = typed === undefined ? null : typedValue(typed);
    if (v === null) back();
    else save(v);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && typed !== undefined) {
      const v = typedValue(typed);
      if (v !== null) save(v);
      else if (typed.trim() === "") back();
    } else if (e.key === "Escape" && (typed !== undefined || trial !== undefined)) {
      e.preventDefault();
      e.stopPropagation();
      back();
    }
  }

  const onBar = (e: Event & { currentTarget: HTMLInputElement }) => Math.round(parseFloat(e.currentTarget.value) * (format === "ten" ? 10 : 1));
</script>

<div class="si" class:solo>
  {#if !solo}<Plate score={shown} {settings} size="l" />{/if}
  {#if numeric}
    <div>
      <div class="num">
        <input
          type="range"
          class="bar"
          min="0"
          max={format === "ten" ? 10 : 100}
          step={format === "ten" ? 0.1 : 1}
          value={bar}
          aria-label={t.score.label}
          aria-valuetext={`${formatScore(shown, format)}, ${tier ? tier.name : t.score.none}`}
          oninput={(e) => trying(onBar(e))}
          onchange={(e) => save(onBar(e))}
          onblur={back}
          onkeydown={onKey} />
        <input
          class="field"
          value={typed ?? textOf(shown)}
          placeholder={formatScore(null, format)}
          inputmode="decimal"
          autocomplete="off"
          aria-label={t.score.typeLabel}
          aria-invalid={invalid ? "true" : undefined}
          aria-describedby="{uid}-err"
          oninput={onType}
          onblur={commit}
          onkeydown={onKey} />
        {#if format === "percent"}{t.score.percentSign}{/if}
      </div>
      <div class="err" role="status" id="{uid}-err">{invalid ? message : ""}</div>
    </div>
  {:else if format === "letters"}
    <div class="letters">
      {#each LETTERS as l (l.label)}
        {@const lt = tierOf(l.value, settings)}
        <button
          type="button"
          aria-pressed={shown !== null && letterOf(shown) === l.label}
          style:--t={lt?.color}
          style:--tk={lt && inkOn(lt.color)}
          onclick={() => save(l.value)}>{l.label}</button>
      {/each}
    </div>
  {:else}
    <div class="starbox">
      <button type="button" class="btn" aria-label={t.score.stars(0)} aria-pressed={shown !== null && Math.round(shown / 10) === 0} onclick={() => save(0)}>0</button>
      <div class="stars">
        {#each { length: 10 } as _, i}
          <button
            type="button"
            class:on={shown !== null && Math.round(shown / 10) > i}
            aria-label={t.score.stars((i + 1) / 2)}
            aria-pressed={shown !== null && Math.round(shown / 10) === i + 1}
            onclick={() => save((i + 1) * 10)}>{t.score.star}</button>
        {/each}
      </div>
    </div>
  {/if}
  {#if !solo}<span class="tn">{tier ? tier.name : t.score.none}</span>{/if}
</div>
{#if shown !== null}
  <button type="button" class="remove" onclick={() => save(null)}>{t.score.remove}</button>
{/if}

<style>
  .si{display:grid;grid-template-columns:auto minmax(0,1fr);gap:8px 16px;align-items:center}
  .si.solo{grid-template-columns:minmax(0,1fr)}
  .tn{grid-column:1/-1;font-weight:600}
  .num{display:flex;gap:12px;align-items:center}
  .bar{accent-color:var(--accent);width:100%}
  .num .field{width:78px;text-align:center;font:600 17px/1.2 var(--num)}
  .err{min-height:1.4em}
  .letters{display:grid;grid-template-columns:repeat(6,minmax(40px,56px));gap:4px}
  .letters button{border:1px solid var(--line);background:var(--panel);border-radius:5px;padding:6px 0;font:600 15px/1 var(--num)}
  .letters button:hover{background:var(--raise)}
  .letters button[aria-pressed=true]{background:var(--t);color:var(--tk);border-color:transparent}
  .starbox{display:flex;align-items:center;gap:12px}
  .stars{display:flex}
  .stars button{border:0;background:none;width:19px;overflow:hidden;font-size:38px;line-height:1;padding:0;color:color-mix(in srgb,var(--dim) 70%,var(--panel));text-align:left}
  .stars button:nth-child(even){direction:rtl}
  .stars button.on{color:var(--ink)}
  .remove{justify-self:start;border:0;background:transparent;padding:0;font-size:.88em;color:var(--dim)}
  .remove:hover{text-decoration:underline}
</style>
