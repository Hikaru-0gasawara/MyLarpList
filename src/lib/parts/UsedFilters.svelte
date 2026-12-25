<script lang="ts">
  import { tick } from "svelte";
  import { arrive, fold, glide, leave, unfold } from "../motion";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // What is filtered stays in sight while the filters are closed, each with its own way out. `tag`: it has the dot of its color. `last`: takes the focus once none is left.
  let { items, onclear, last }: { items: { name: string; tag?: { color: string | undefined }; off: () => unknown }[]; onclear: () => unknown; last: () => unknown } = $props();
  let box = $state<HTMLElement>();
  // A tag may have the name of a topic.
  const keyed = $derived(items.map((x, i) => ({ ...x, key: `${items.slice(0, i).filter((y) => y.name === x.name).length}/${x.name}` })));

  /** The chip goes away with its click: the focus goes to the one that takes its place. */
  async function release(off: () => unknown, i: number) {
    off();
    await tick();
    const left = box?.querySelectorAll("button");
    if (left?.length) left[Math.min(i, left.length - 1)].focus();
    else last();
  }
</script>

{#if items.length}
  <div class="chips" role="group" aria-label={t.filter.used} bind:this={box} in:unfold out:fold>
    {#each keyed as { name, tag, off, key }, i (key)}
      <button class="chip" in:arrive out:leave animate:glide aria-label={t.filter.remove(name)} title={t.filter.remove(name)} onclick={() => release(off, i)}>{#if tag}<i class="dot" style:background={tag.color}></i>{/if}{name}<Icon name="close" /></button>
    {/each}
    {#if items.length > 1}<button class="clear" out:leave onclick={() => release(onclear, 0)}>{t.library.clear}</button>{/if}
  </div>
{/if}

<style>
  .chips{margin:-4px 0 18px}
  .chip{display:inline-flex;align-items:center;gap:5px;padding-right:8px;background:var(--raise);border-color:transparent;color:var(--ink)}
  .chip:hover{border-color:var(--dim)}
  .chip :global(svg.ic){width:.95em;height:.95em;stroke-width:2.2}
  .dot{margin-right:0}
  .clear{border:0;background:none;padding:3px 8px;color:var(--dim);border-radius:99px}
  .clear:hover{color:var(--ink);text-decoration:underline}
</style>
