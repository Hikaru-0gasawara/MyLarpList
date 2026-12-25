<script lang="ts">
  import { STICKERS, type StickerName } from "../../lib/board";
  import { byStep, rove } from "../../lib/roving";
  import { t } from "../../lib/strings";
  import Pop from "./Pop.svelte";
  import StickerShape from "./StickerShape.svelte";

  let { onpick, onclose }: { onpick: (name: StickerName) => unknown; onclose: () => void } = $props();
  const x = t.canvas;
  const all = Object.keys(STICKERS) as StickerName[];
  let on = $state(0);
</script>

<Pop label={x.addSticker} {onclose}>
  <div class="all" use:rove={{ move: byStep(1, 4), set: (i) => (on = i) }}>
    {#each all as name, i (name)}
      <button data-i={i} tabindex={i === on ? 0 : -1} aria-label={x.stickers[name]} title={x.stickers[name]} onclick={() => onpick(name)}><StickerShape {name} /></button>
    {/each}
  </div>
</Pop>

<style>
  .all{display:grid;grid-template-columns:repeat(4,52px);gap:4px}
  button{width:52px;height:52px;padding:8px;border:0;border-radius:calc(var(--r)*.6);background:none;transition:background .12s,transform .16s var(--ease-out)}
  button:hover{background:var(--raise)}
  button:active{transform:scale(.95)}
  button:focus-visible{outline-offset:-2px}
</style>
