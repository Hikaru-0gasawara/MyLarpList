<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import { fail, go, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { Sheet } from "../lib/types";
  import { listed, make, nameOf } from "./Canvas.svelte";

  // Where the Canvas starts: a card for each one. `onread`: told when they are on screen.
  const { onread }: { onread?: () => void } = $props();
  const x = t.canvas;
  let sheets = $state.raw<Sheet[] | null>(null);
  let left = false;
  onDestroy(() => (left = true));

  // Only the works of types that are on are counted and drawn.
  const byId = $derived(new Map(shownWorks().map((w) => [w.id, w])));

  void (async () => {
    try {
      sheets = await listed();
    } catch (e) {
      return fail(e);
    }
    await tick();
    if (left) return;
    onread?.();
    // The one that was open is the first one now, wherever its card was before.
    document.activeElement?.closest("[data-canvas]")?.scrollIntoView?.({ block: "center" });
  })();
</script>

{#snippet add()}<button class="btn main new" onclick={(e) => e.detail < 2 && make()}><Icon name="plus" />{x.new}</button>{/snippet}

<PageTitle name={t.pages.canvas} />
{#if sheets?.length}
  {@render add()}
  <ul aria-label={x.all}>
    {#each sheets as s (s.id)}
      {@const works = s.work_ids.flatMap((id) => byId.get(id) ?? [])}
      <li>
        <!-- The second click of a double-click on Delete, which leads here, would open the card that comes to the same place and take the Undo away. -->
        <button data-canvas={s.id} title={nameOf(s)} onclick={(e) => e.detail < 2 && go({ screen: "canvas", id: s.id })}>
          <span class="paper" aria-hidden="true">
            {#each works.slice(0, 4) as work (work.id)}<span class="art"><Cover {work} thumb /></span>{:else}<Icon name="canvas" />{/each}
          </span>
          <b>{nameOf(s)}</b>
          <span class="dim">{x.works(works.length)}</span>
        </button>
      </li>
    {/each}
  </ul>
{:else if sheets}
  <div class="none">
    <Icon name="canvas" />
    <p>{x.none}</p>
    {@render add()}
  </div>
{/if}

<style>
  .none{display:grid;justify-items:center;gap:16px;padding:22vh 24px 24px;text-align:center;color:var(--dim)}
  .none>:global(.ic){width:44px;height:44px;stroke-width:1.2;color:var(--accent)}
  .none p{max-width:32em;margin:0;line-height:1.5}
  ul{list-style:none;margin:22px 0 0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,18em),1fr));gap:16px}
  li button{display:grid;grid-template-columns:minmax(0,1fr);width:100%;padding:0 0 14px;overflow:clip;text-align:left;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);transition:border-color .14s}
  li button:hover{border-color:color-mix(in srgb,var(--dim) 55%,var(--line))}
  b,.dim{padding:0 16px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  b{margin:12px 0 2px;font:700 1.22em/1.3 var(--num)}
  /* A piece of the sheet, with the first works on it. */
  .paper{display:flex;align-items:center;justify-content:center;gap:.6em;height:10.4em;padding:0 16px;border-bottom:1px solid var(--line);background:radial-gradient(color-mix(in srgb,var(--dim) 32%,transparent) 1px,transparent 1.4px) 0 0/18px 18px var(--bg)}
  .paper>:global(.ic){width:2.4em;height:2.4em;stroke-width:1.2;color:var(--dim)}
  .art{position:relative;flex:0 1 4.4em;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise);box-shadow:0 0 0 1px var(--panel),0 8px 18px -10px #000a;transform:translateY(-.55em);transition:transform .2s var(--ease-out)}
  .art:nth-child(even){transform:translateY(.55em)}
  @media (hover:hover) and (pointer:fine){:global([data-motion=on]) li button:hover .art{transform:translateY(-.25em)}:global([data-motion=on]) li button:hover .art:nth-child(even){transform:translateY(.25em)}}
</style>
