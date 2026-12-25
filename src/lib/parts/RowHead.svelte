<script lang="ts">
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // The title of a row of covers. It opens all of them, and its arrow says so.
  let { name, count, id, onopen }: { name: string; count?: number; id?: string; onopen?: () => unknown } = $props();
</script>

{#snippet text()}{name}{#if count !== undefined}{" "}<span class="n">{count.toLocaleString("en-US")}</span>{/if}{/snippet}

<h2 {id} tabindex="-1">
  {#if onopen}<button title={t.home.seeAll} onclick={onopen}>{@render text()}<Icon name="right" /></button>{:else}{@render text()}{/if}
</h2>

<style>
  h2{margin:0}
  button{display:inline-flex;align-items:center;gap:.3em;margin:0 -8px;padding:4px 8px;border:0;border-radius:calc(var(--r)*.6);background:none;font:inherit;color:inherit;text-align:left}
  button :global(svg.ic){width:1em;height:1em;stroke-width:2.2;color:var(--dim);transition:translate .16s var(--ease-out),color .16s}
  button:hover :global(svg.ic){color:var(--ink)}
  @media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference){button:hover :global(svg.ic){translate:3px}}
</style>
