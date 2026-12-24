<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../../lib/strings";
  import type { ImportLeft } from "../../lib/types";

  // Titles, each with why. Nothing when there is none.
  let { title, all }: { title: string; all: ImportLeft[] } = $props();
  const SOME = 200; // a longer list takes long to draw
  let limit = $state(SOME);
  let list = $state<HTMLElement>();

  async function more() {
    const first = limit;
    limit += SOME;
    await tick(); // the button may be gone by now
    (list?.children[first] as HTMLElement | undefined)?.focus();
  }
</script>

{#if all.length}
  <details>
    <summary>{title}</summary>
    <ul bind:this={list}>
      {#each all.slice(0, limit) as { title, why }, i (i)}<li tabindex="-1">{#if title}<b>{title}</b>{/if} <span class="dim">{why}</span></li>{/each}
    </ul>
    {#if all.length > limit}<button class="btn" onclick={more}>{t.import.more(Math.min(SOME, all.length - limit))}</button>{/if}
  </details>
{/if}

<style>
  summary{cursor:pointer;border-radius:calc(var(--r)*.4)}
  ul{list-style:none;margin:8px 0 0;padding:0 0 0 1.2em;max-height:20em;overflow:auto;display:grid;gap:4px;overflow-wrap:anywhere}
  b{font-weight:500}
  .btn{margin:8px 0 0 1.2em}
</style>
