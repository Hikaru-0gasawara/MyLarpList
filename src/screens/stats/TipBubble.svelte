<script lang="ts">
  import { tip } from "./tip.svelte";

  // The tooltip is shared: one left over from a page that went away would stay on the next one.
  $effect(() => {
    tip.text = "";
    return () => (tip.text = "");
  });
</script>

<!-- Hidden from screen readers: every mark already says the same thing in its own label. -->
{#if tip.text}<div class="tip" aria-hidden="true" style:left="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>{/if}

<style>
  .tip{position:fixed;z-index:20;transform:translate(-50%,calc(-100% - 8px));max-width:min(320px,90vw);padding:5px 10px;border-radius:calc(var(--r)*.6);background:var(--ink);color:var(--bg);font-size:.86em;pointer-events:none;overflow-wrap:anywhere;text-align:center}
</style>
