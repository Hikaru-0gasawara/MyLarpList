<script lang="ts">
  import { leave } from "../../lib/motion";
  import { tip } from "./tip.svelte";

  // The tooltip is shared: one left over from a page that went away would stay on the next one.
  $effect(() => {
    tip.text = "";
    return () => (tip.text = "");
  });
</script>

<!-- Hidden from screen readers: every mark already says the same thing in its own label. -->
{#if tip.text}<div class="tip" out:leave aria-hidden="true" style:--x="{tip.x}px" style:top="{tip.y}px">{tip.text}</div>{/if}

<style>
  /* Over the middle of its mark, but never past the sides of the window. */
  .tip{position:fixed;z-index:20;left:var(--x);transform:translate(max(8px - var(--x),min(-50%,100vw - 8px - var(--x) - 100%)),calc(-100% - 8px));width:max-content;max-width:min(320px,90vw);padding:5px 10px;border-radius:calc(var(--r)*.6);background:var(--ink);color:var(--bg);font-size:.86em;pointer-events:none;overflow-wrap:anywhere;text-align:center;animation:tip .18s var(--ease-out)}
  @keyframes tip{from{opacity:0;scale:.94}}
</style>
