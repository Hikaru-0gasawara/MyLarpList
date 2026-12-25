<script lang="ts">
  import { STICKERS, type StickerName } from "../../lib/board";

  // Fills its parent.
  let { name }: { name: StickerName } = $props();
  const s = $derived(STICKERS[name]);
</script>

<svg viewBox="0 0 24 24" class={s.tone} aria-hidden="true"><path class="shape" d={s.shape} /><path d={s.marks} /></svg>

<style>
  svg{display:block;width:100%;height:100%;overflow:visible;fill:none;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .accent{stroke:var(--on-accent);--fill:var(--accent)}
  .pop{stroke:var(--on-pop);--fill:var(--pop)}
  /* The white edge of a sticker, in the color of the panels. */
  .shape{fill:var(--fill);stroke:var(--panel);stroke-width:1.6;paint-order:stroke;filter:drop-shadow(0 .6px .7px #0006)}
</style>
