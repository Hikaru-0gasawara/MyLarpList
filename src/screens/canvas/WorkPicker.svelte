<script lang="ts">
  import { searchWorks, workMeta } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import { shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { WorkCard } from "../../lib/types";
  import Pop from "./Pop.svelte";

  // The works of the list, to put on a Canvas one after the other. `on`: those already there.
  let { on, onpick, onclose }: { on: Set<number>; onpick: (work: WorkCard) => unknown; onclose: () => void } = $props();
  const x = t.canvas;
  const MOST = 40; // at a time: a list may have thousands
  let text = $state("");
  const found = $derived((text.trim() ? searchWorks(shownWorks(), text, "all") : shownWorks()).slice(0, MOST));

  /** The arrows go from the field to the works and back. */
  function onKey(e: KeyboardEvent) {
    const stops = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("input,button")];
    const at = stops.indexOf(e.target as HTMLElement);
    if (e.key === "Enter" && at === 0 && found.length) {
      onpick(found[0]);
      (e.target as HTMLInputElement).select(); // the next letters are another work
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") stops[at + (e.key === "ArrowDown" ? 1 : -1)]?.focus();
    else return;
    e.preventDefault();
  }
</script>

<Pop label={x.addWork} {onclose}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pick" onkeydown={onKey}>
    <input class="field" bind:value={text} placeholder={x.find} aria-label={x.find} maxlength="300" autocomplete="off" />
    <ul>
      {#each found as w (w.id)}
        <li>
          <button title={w.title} onclick={() => onpick(w)}>
            <span class="cv"><Cover work={w} thumb /></span>
            <span class="tx"><b>{w.title}</b><span class="dim">{workMeta(w)}</span></span>
            {#if on.has(w.id)}<span class="on"><Icon name="check" /><span class="sr">{x.there}</span></span>{/if}
          </button>
        </li>
      {:else}
        <li class="dim none">{x.noWork}</li>
      {/each}
    </ul>
  </div>
</Pop>

<style>
  .pick{display:flex;flex-direction:column;gap:8px;min-height:0;width:min(21em,calc(100vw - 34px))}
  ul{list-style:none;margin:0;padding:0;min-height:0;max-height:22em;overflow-y:auto}
  button{display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:10px;align-items:center;width:100%;padding:5px 8px 5px 5px;border:0;border-radius:calc(var(--r)*.55);background:none;text-align:left}
  button:hover{background:var(--raise)}
  button:focus-visible{outline-offset:-2px}
  .cv{width:2.4em;aspect-ratio:2/3;border-radius:calc(var(--r)*.35);overflow:hidden;background:var(--raise)}
  .tx{display:grid;min-width:0}
  b{font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .tx .dim{font-size:.86em}
  .on{color:var(--accent)}
  .none{padding:8px}
</style>
