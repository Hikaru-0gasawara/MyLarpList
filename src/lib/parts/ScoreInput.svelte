<script lang="ts">
  import { untrack } from "svelte";
  import { formatScore, LETTERS, letterOf, parseTyped, starsOf } from "../score";
  import { t } from "../strings";
  import { inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";
  import ScoreField from "./ScoreField.svelte";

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
  let root = $state<HTMLElement>();
  let started = 0; // saves started
  let settled = 0; // saves settled

  const kept = $derived(pending === undefined ? score : pending);
  const shown = $derived(trial === undefined ? kept : trial);
  const tier = $derived(tierOf(shown, settings));
  const textOf = (v: number | null) => (v === null ? "" : format === "ten" ? formatScore(v, "ten") : `${v}`);
  const bar = $derived(shown === null ? (format === "ten" ? 5 : 50) : format === "ten" ? shown / 10 : shown);
  const stars = $derived(shown === null ? 0 : starsOf(shown));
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

  export function trying(v: number) {
    typed = undefined;
    invalid = false;
    trial = v;
    onlive?.(v);
  }

  export function back() {
    const wasTrying = trial !== undefined;
    trial = undefined;
    typed = undefined;
    invalid = false;
    if (wasTrying) onlive?.(kept);
  }

  export function save(v: number | null) {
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

  /** A bar let go where it was pressed sends no `change`, and what it tried would stay on screen without being stored. After the `change` of one that did move. */
  const release = () => setTimeout(() => trial != null && (kept === null ? save(trial) : back()));

  /** The button goes away with the score. The focus stays on the group and not on a letter, which a held Enter would give. */
  function remove() {
    root?.focus();
    save(null);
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

  const onBar = (e: Event & { currentTarget: HTMLInputElement }) => Math.round(parseFloat(e.currentTarget.value) * { ten: 10, stars: 5, hundred: 1, percent: 1, letters: 1 }[format]);
</script>

<div class="si" class:solo tabindex="-1" bind:this={root}>
  {#if !solo}<label><ScoreField score={shown} {settings} to={{ trying, back, save }} plate /></label>{/if}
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
          onpointerup={release}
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
      {#each LETTERS as l, i (l.label)}
        {@const lt = tierOf(l.value, settings)}
        <button
          type="button"
          title={t.score.range(`${l.from}`, `${i ? LETTERS[i - 1].from - 1 : 100}`)}
          aria-pressed={shown !== null && letterOf(shown) === l.label}
          style:--t={lt?.color}
          style:--tk={lt && inkOn(lt.color)}
          onclick={() => save(l.value)}>{l.label}</button>
      {/each}
    </div>
  {:else}
    <div class="starbox">
      <button type="button" class="btn" aria-label={t.score.stars(0)} aria-pressed={shown !== null && stars === 0} onclick={() => save(0)}>0</button>
      <div class="stars">
        {#each { length: 5 } as _, i}<i style:--f="{Math.min(1, Math.max(0, stars - i)) * 100}%"></i>{/each}
        <!-- Over the stars and not seen: the mouse and the keyboard move it by quarters. -->
        <input
          type="range"
          min="0"
          max="20"
          value={stars * 4}
          aria-label={t.score.label}
          aria-valuetext={shown === null ? t.score.none : `${t.score.stars(stars)}, ${tier?.name}`}
          oninput={(e) => trying(onBar(e))}
          onchange={(e) => save(onBar(e))}
          onpointerup={release}
          onblur={back}
          onkeydown={onKey} />
      </div>
    </div>
  {/if}
</div>
{#if shown !== null}
  <button type="button" class="remove" onclick={remove}>{t.score.remove}</button>
{/if}

<style>
  .si{display:grid;grid-template-columns:auto minmax(0,1fr);gap:8px 16px;align-items:center}
  .si.solo{grid-template-columns:minmax(0,1fr)}
  /* The plate beside the control, and its tier under both. */
  label{display:contents}
  label :global(span){grid-area:2/1/auto/-1;justify-self:start;font-weight:600}
  .num{display:flex;gap:12px;align-items:center}
  .bar{accent-color:var(--ink);width:100%;min-width:0}
  .num .field{flex:none;width:4.6em;text-align:center;font:600 1.21em/1.2 var(--num)}
  .err{min-height:1.4em}
  .letters{display:grid;grid-template-columns:repeat(6,minmax(0,4em));gap:4px}
  .letters button{border:1px solid var(--line);background:var(--panel);border-radius:calc(var(--r)*.4);padding:.4em 0;font:600 1.07em/1 var(--num)}
  .letters button:hover{background:var(--raise)}
  .letters button[aria-pressed=true]{background:var(--t);color:var(--tk);border-color:transparent}
  .starbox{display:flex;align-items:center;gap:12px}
  /* As wide as its five stars, and not more: the range takes the pointer over that width. */
  .stars{position:relative;flex:0 1 13.5em;min-width:0;display:grid;grid-template-columns:repeat(5,minmax(0,1fr));border-radius:3px}
  .stars:has(:focus-visible){outline:2px solid var(--accent);outline-offset:3px}
  .stars i{aspect-ratio:1;clip-path:polygon(50% 2.5%,61.2% 37%,97.6% 37%,68.2% 58.4%,79.4% 93%,50% 71.6%,20.6% 93%,31.8% 58.4%,2.4% 37%,38.8% 37%);background:linear-gradient(90deg,var(--ink) var(--f),color-mix(in srgb,var(--dim) 75%,var(--panel)) 0);transition:--f .2s var(--ease-out),scale .2s}
  .stars:active i{scale:.94}
  @media (forced-colors:active){.stars i{forced-color-adjust:none;background:linear-gradient(90deg,CanvasText var(--f),color-mix(in srgb,CanvasText 50%,Canvas) 0)}}
  /* Half a quarter to the left, and the same room at the right end: a range gives the nearest step, and here the quarter under the pointer must be the one given. */
  .stars input{position:absolute;inset:0 auto 0 -2.5%;width:102.5%;height:100%;margin:0;padding:0 2.5% 0 0;opacity:0;appearance:none;cursor:pointer}
  .stars input::-webkit-slider-thumb{appearance:none;width:1px;height:100%} /* a wider one puts the pointer almost a quarter off */
  .remove{justify-self:start;border:0;background:transparent;padding:0;font-size:.88em;color:var(--dim)}
  .remove:hover{text-decoration:underline}
</style>
