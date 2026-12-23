<script lang="ts">
  import type { Snippet } from "svelte";

  // `summary` is for screen readers: the chart says the same in words. `tools`: choices of this panel, beside its title.
  let { title, hint, summary, tools, children }: { title: string; hint: string; summary?: string; tools?: Snippet; children: Snippet } = $props();
  const id = $props.id();
</script>

<section class="panel" aria-labelledby={id}>
  <div class="top">
    <div><h2 {id}>{title}</h2><p class="hint dim">{hint}</p></div>
    {@render tools?.()}
  </div>
  {#if summary}<p class="sr">{summary}</p>{/if}
  {@render children()}
</section>

<style>
  .top{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:flex-start;gap:8px 16px;margin-bottom:14px}
  .top>div:first-child{flex:1 1 15em;min-width:0}
  h2{margin:0}
  .hint{margin:2px 0 0;font-size:.9em}
</style>
