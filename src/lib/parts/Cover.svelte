<script module lang="ts">
  // The same title always gets the same color, so a work is recognized by it. From teal to rust, the long way around:
  // the yellows and greens in between look like dirt when they are this dark.
  export const hueOf = (title: string) => 180 + ([...title].reduce((h, c) => (h * 31 + c.codePointAt(0)!) % 997, 0) % 215);
</script>

<script lang="ts">
  import { coverUrl } from "../api";
  import type { WorkCard } from "../types";
  import Icon from "./Icon.svelte";

  // Fills its parent. `thumb` is for places too small for a title: the first letter stands for it. `src`: the address of the picture, for one that is not the work's own file.
  let { work, thumb = false, src }: { work: Pick<WorkCard, "title" | "media_type"> & { cover?: string | null }; thumb?: boolean; src?: string | null } = $props();
  const picture = $derived(src === undefined ? work.cover && coverUrl(work.cover) : src);

  let failed = $state<string | null>(null);

  // In hundredths of the cover's width: as large as the longest word and the whole title allow.
  const size = $derived.by(() => {
    // Chinese and Japanese letters are twice as wide, and a line can break after any of them.
    const title = work.title.replace(/[\p{scx=Han}\p{scx=Hiragana}\p{scx=Katakana}]/gu, "  ");
    const longest = Math.max(...title.split(/[\s-]+/).map((w) => w.length));
    return Math.max(7.5, Math.min(17, 145 / longest, 105 / Math.sqrt(title.length)));
  });
</script>

{#if picture && picture !== failed}
  <img src={picture} alt="" loading="lazy" decoding="async" onerror={() => (failed = picture)} />
{:else}
  <span class="drawn" class:thumb aria-hidden="true" style:--h={hueOf(work.title)} style:--size="{size}cqi">
    {#if thumb}
      {[...work.title][0]}
    {:else}
      <span>{work.title}</span>
      <Icon name={work.media_type} />
    {/if}
  </span>
{/if}

<style>
  img,.drawn{width:100%;height:100%;display:block}
  img{object-fit:cover}
  /* Low chroma on purpose: strong color belongs to the tiers. */
  .drawn{--l:.39;container-type:inline-size;position:relative;overflow:hidden;color:oklch(.96 .015 var(--h));background:linear-gradient(165deg,oklch(calc(var(--l) + .05) .05 var(--h)),oklch(calc(var(--l) - .11) .045 calc(var(--h) + 24)))}
  :global([data-theme=light]) .drawn{--l:.47}
  .drawn span{position:absolute;inset:9cqi 9cqi 24cqi;overflow:hidden;font:600 var(--size)/1.16 var(--num);letter-spacing:-.01em;overflow-wrap:anywhere}
  .drawn :global(.ic){position:absolute;left:-25cqi;bottom:-27cqi;width:132cqi;height:132cqi;stroke-width:.65;opacity:.11}
  .thumb{display:grid;place-items:center;font:600 16px/1 var(--num)}
</style>
