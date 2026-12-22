<script lang="ts">
  import { tick } from "svelte";
  import { sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { PartUnit } from "../../lib/types";

  // Asks how many parts there are, when no Source tells or tells it wrong. `seasons`: by season. `hint`: what the number is for; without it there already is one, and the form waits behind a line.
  let { unit, seasons = false, hint, oncount }: { unit: PartUnit; seasons?: boolean; hint?: string; oncount: (season: number, count: number) => Promise<unknown> } = $props();
  const uid = $props.id();
  const x = t.work.part;
  let season = $state(1);
  let count = $state<number | null>(null);
  let error = $state("");

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (count === null) return void (error = x.badCount);
    const near = (e.currentTarget as HTMLElement).closest("section") ?? document.querySelector("main");
    try {
      await oncount(seasons ? season : 1, count);
      error = "";
      count = null;
      await tick();
      // The first count puts the parts where the form was: the focus goes to the first of them.
      if (document.activeElement === document.body) (near?.querySelector<HTMLElement>('[data-i][tabindex="0"]') ?? near?.querySelector<HTMLElement>("button"))?.focus();
    } catch (e) {
      error = sentence(e);
    }
  }
</script>

{#snippet form()}
<form onsubmit={save}>
  {#if seasons}<label>{x.seasonField}<input class="field" type="number" min="0" max="9999" step="1" required bind:value={season} /></label>{/if}
  <label>{x.howMany[unit]}<input class="field" type="number" min="0" max="2000" step="1" required bind:value={count} aria-describedby="{uid}-c" /></label>
  <button class="btn">{x.save}</button>
  <p id="{uid}-c" class="err" role="status">{error}</p>
</form>
{/snippet}

{#if !hint && !seasons}
  <details><summary>{x.change[unit]}</summary>{@render form()}</details>
{:else}
  {#if hint}<p class="dim">{hint}</p>{/if}
  {@render form()}
{/if}

<style>
  details{margin-top:14px}
  summary{width:max-content;max-width:100%;font-size:.86em;color:var(--dim);cursor:pointer}
  summary:hover{color:var(--ink)}
  p{margin:0}
  form{display:flex;flex-wrap:wrap;align-items:end;gap:8px 12px;margin-top:14px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  input{width:9em}
  .err{flex-basis:100%;margin:0;min-height:1.3em}
</style>
