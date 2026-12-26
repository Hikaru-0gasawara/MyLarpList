<script lang="ts">
  import { isDrawing, paint, peeking } from "../folders";
  import type { MediaType, WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Picture from "./Picture.svelte";

  // A Folder, in a box of the shape of a cover, that is its size container. With no picture of the person (`src`), the covers of the first works in it stick out of it.
  let { type, icon, color, src, works }: { type: MediaType | "all"; icon: string | null; color: string | null; src: string | null; works: WorkCard[] } = $props();
  const sign = $derived(icon ?? (type === "all" ? "folder" : type));
  let failed = $state<string | null>(null);
  const own = $derived(src !== null && src !== failed);
</script>

<span class="folded" class:own style={paint(color)} aria-hidden="true">
  <i class="back"></i>
  {#if own}
    <span class="picture"><Picture src={src!} onerror={() => (failed = src)} /></span>
  {:else}
    {#each peeking(works) as work, i (work.id)}<span class="peek p{i}"><Cover {work} thumb /></span>{/each}
  {/if}
  <span class="front">{#if isDrawing(sign)}<Icon name={sign} />{:else}<span class="sign">{sign}</span>{/if}</span>
</span>

<style>
  .folded{--c:var(--accent);--on-c:var(--on-accent);--deep:color-mix(in oklab,var(--c) 72%,#000);--round:min(var(--r),9cqi);position:absolute;inset:0}
  .folded>*{position:absolute}
  .back{inset:17cqi 0 0;border-radius:0 var(--round) var(--round) var(--round);background:var(--deep)}
  .back::before{content:"";position:absolute;left:0;bottom:calc(100% - 1px);width:46cqi;height:9cqi;border-radius:var(--round) var(--round) 0 0;background:inherit}
  /* The first one in the middle, over the other two. */
  .peek{left:21cqi;top:2cqi;z-index:1;width:58cqi;aspect-ratio:2/3;border-radius:calc(var(--round)*.7);overflow:hidden;background:var(--raise);box-shadow:0 0 0 1px #00000040,0 6px 14px -6px #000a;transition:transform .34s var(--spring)}
  .p1,.p2{z-index:0;top:8cqi}
  .p1{transform:translateX(-13cqi) rotate(-7deg)}
  .p2{transform:translateX(13cqi) rotate(7deg)}
  .front{z-index:2;inset:74cqi 0 0;display:grid;place-items:center;border-radius:var(--round);background:linear-gradient(color-mix(in oklab,var(--c) 90%,#fff),var(--c));color:var(--on-c);box-shadow:0 -5px 14px -6px #0009,inset 0 1px #ffffff45;transform-origin:50% 100%;transition:transform .34s var(--spring)}
  .front :global(svg.ic){width:34cqi;height:34cqi;stroke-width:1.5}
  .sign{font:700 32cqi/1 var(--num)}
  /* A picture of the person takes the whole Folder, and the icon goes to a corner of it. */
  .picture{inset:17cqi 0 0;z-index:1;overflow:hidden;border-radius:0 var(--round) var(--round) var(--round);box-shadow:inset 0 0 0 1px #ffffff1f}
  .own .back::before{background:var(--c)}
  .own .front{inset:auto auto 6cqi 6cqi;width:27cqi;height:27cqi;border-radius:min(var(--round),8cqi)}
  .own .front :global(svg.ic){width:17cqi;height:17cqi;stroke-width:1.8}
  .own .sign{font-size:16cqi}
  @media (forced-colors:active){.folded{--c:Canvas;--on-c:CanvasText;forced-color-adjust:none}.folded>*{outline:1px solid CanvasText}}
  /* Under the pointer, or with a cover held over it, it opens. */
  :global(:is([data-motion=on] .folder:hover,[data-over])) .p0{transform:translateY(-3cqi)}
  :global(:is([data-motion=on] .folder:hover,[data-over])) .p1{transform:translateX(-19cqi) translateY(-2cqi) rotate(-11deg)}
  :global(:is([data-motion=on] .folder:hover,[data-over])) .p2{transform:translateX(19cqi) translateY(-2cqi) rotate(11deg)}
  :global(:is([data-motion=on] .folder:hover,[data-over])) .folded:not(.own) .front{transform:perspective(190cqi) rotateX(-16deg)}
</style>
