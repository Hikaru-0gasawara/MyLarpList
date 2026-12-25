<script lang="ts">
  import { CARD } from "../../lib/board";
  import { workMeta } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { WorkCard } from "../../lib/types";

  // A work on a Canvas, as the list has it now. Without `work`, it was deleted or its type is off: only the title it had when it was put there is left.
  let { work, title, w }: { work: WorkCard | undefined; title: string; w: number } = $props();
</script>

<span class="card" class:gone={!work} style:width="{CARD.w}px" style:height="{CARD.h}px" style:transform="scale({w / CARD.w})">
  {#if work}
    <span class="cv"><Cover {work} thumb /></span>
    <span class="tx">
      <b>{work.title}</b>
      <span class="meta"><span>{workMeta(work)}</span>{#if work.score !== null}<Plate score={work.score} settings={app.settings} />{/if}</span>
    </span>
  {:else}
    <span class="tx"><b>{title}</b><span class="meta">{t.canvas.gone}</span></span>
  {/if}
</span>

<style>
  .card{display:flex;transform-origin:0 0;border:1px solid var(--line);border-radius:10px;overflow:hidden;background:var(--panel);box-shadow:var(--shade);line-height:1.25}
  .cv{flex:none;width:65px;background:var(--raise)}
  .tx{flex:1;min-width:0;display:flex;flex-direction:column;justify-content:space-between;gap:4px;padding:10px 12px}
  b{font-size:15px;font-weight:600;overflow:hidden;overflow-wrap:anywhere;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-clamp:2}
  .meta{display:flex;align-items:center;justify-content:space-between;gap:8px;min-height:24px;font-size:13px;color:var(--dim)}
  .gone{background:none;border-style:dashed;box-shadow:none}
  .gone b{color:var(--dim)}
</style>
