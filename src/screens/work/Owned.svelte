<script lang="ts">
  import { partsOf } from "../../lib/parts";
  import Icon from "../../lib/parts/Icon.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { notify } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Work } from "../../lib/types";
  import CountForm from "./CountForm.svelte";

  // The volumes of a manga that the person has on the shelf, each a box to check.
  let { work, onown, oncount }: { work: Work; onown: (numbers: number[], owned: boolean) => unknown; oncount: (season: number, count: number) => Promise<unknown> } = $props();
  const uid = $props.id();
  const x = t.work.owned;
  const volumes = $derived(partsOf(work, "volume"));
  const missing = $derived(volumes.filter((v) => !v.owned));
  let cur = $state(0);

  /** All at once. Which ones they were is easy to lose, so it can be undone. */
  function every(owned: boolean) {
    const numbers = volumes.filter((v) => v.owned !== owned).map((v) => v.number);
    onown(numbers, owned);
    notify(owned ? x.allMarked : x.allCleared, () => onown(numbers, !owned));
  }
</script>

<section aria-labelledby="{uid}-t">
  <div class="head">
    <h2 id="{uid}-t">{x.title}</h2>
    {#if volumes.length}
      <span class="dim">{x.count(volumes.length - missing.length, volumes.length)}</span>
      <button class="btn" onclick={() => every(missing.length > 0)}>{missing.length ? x.all : x.none}</button>
    {/if}
  </div>
  {#if volumes.length}
    <div class="shelf" role="group" aria-labelledby="{uid}-t" use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
      {#each volumes as v, i (v.number)}
        <button role="checkbox" aria-checked={v.owned} aria-label={t.work.part.nth(t.work.part.one.volume, v.number)} data-i={i} tabindex={i === Math.min(cur, volumes.length - 1) ? 0 : -1} onclick={() => onown([v.number], !v.owned)}>
          {v.number}{#if v.owned}<Icon name="check" />{/if}
        </button>
      {/each}
    </div>
  {:else}
    <CountForm unit="volume" hint={x.empty} {oncount} />
  {/if}
</section>

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin-bottom:12px}
  h2{margin:0}
  .btn{margin-left:auto}
  .shelf{display:grid;grid-template-columns:repeat(auto-fill,minmax(3.4em,1fr));gap:6px}
  .shelf button{position:relative;display:grid;place-items:center;aspect-ratio:3/4;padding:0;border:1px dashed var(--line);border-radius:calc(var(--r)*.4);background:none;color:var(--dim);font:600 1.05em/1 var(--num)}
  .shelf button:hover{border-color:var(--dim);color:var(--ink)}
  .shelf [aria-checked=true]{border:1px solid var(--ramp-2);background:var(--raise);color:var(--ink)}
  .shelf :global(svg.ic){position:absolute;right:4px;bottom:4px;width:1em;height:1em;stroke-width:2.4}
</style>
