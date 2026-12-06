<script lang="ts">
  import type { Snippet } from "svelte";

  // `summary` is for screen readers: the chart says the same in words.
  let { title, hint, summary, children }: { title: string; hint: string; summary?: string; children: Snippet } = $props();
  const id = $props.id();
</script>

<section class="panel" aria-labelledby={id}>
  <h2 {id}>{title}</h2>
  <p class="hint dim">{hint}</p>
  {#if summary}<p class="sr">{summary}</p>{/if}
  {@render children()}
</section>

<style>
  h2{margin:0}
  .hint{margin:2px 0 14px;font-size:.9em}
</style>
