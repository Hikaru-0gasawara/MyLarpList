<script lang="ts">
  import type { Snippet } from "svelte";
  import type { IconName } from "../../lib/parts/Icon.svelte";
  import Head from "./Head.svelte";

  // `summary` is for screen readers: the chart says the same in words. `tools`: choices of this panel, beside its title.
  let { icon, hue, title, hint, summary, tools, children }: { icon: IconName; hue: number; title: string; hint: string; summary?: string; tools?: Snippet; children: Snippet } = $props();
  const id = $props.id();
</script>

<section class="panel" aria-labelledby={id}>
  <div class="top">
    <Head {id} {icon} {hue} {title} {hint} />
    {@render tools?.()}
  </div>
  {#if summary}<p class="sr">{summary}</p>{/if}
  {@render children()}
</section>

<style>
  .top{display:flex;flex-wrap:wrap;justify-content:space-between;align-items:flex-start;gap:8px 16px;margin-bottom:14px}
  .top>:global(.head){flex:1 1 15em;min-width:0}
</style>
