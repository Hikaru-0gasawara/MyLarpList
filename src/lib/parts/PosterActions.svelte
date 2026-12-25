<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../strings";
  import type { MediaType, Status } from "../types";
  import Icon from "./Icon.svelte";
  import StatusMenu from "./StatusMenu.svelte";

  // The round buttons over a cover in a row, beside its button in the row's item: Bookmark adds it as Planned, the other opens the status menu.
  // `status` is null for a result that is not in the list: then `onhide`, where there is one, takes it out of Discover. They take the cover's `tab`, and show on hover, with the keyboard in the item and while their menu is open.
  let { title, type, tab, status, onbookmark, onstatus, onhide }: { title: string; type: MediaType; tab: 0 | -1; status: Status | null; onbookmark: () => unknown; onstatus: (s: Status) => unknown; onhide?: () => unknown } = $props();

  let menu = $state(false);
  let change: HTMLButtonElement;
  let busy = false; // one at a time: a second add would answer "already in your list" over the notice with Undo

  async function run(act: () => unknown) {
    if (busy) return;
    busy = true;
    try {
      await act();
    } finally {
      busy = false;
    }
  }

  async function bookmark() {
    await run(onbookmark);
    await tick();
    // The Bookmark went away with the add, and the focus with it, unless the person had moved it.
    if (status !== null && document.activeElement === document.body) change?.focus(); // gone, when the person left the screen meanwhile
  }
</script>

<div class="acts">
  {#if status === null}
    <button class="act" data-act="bookmark" tabindex={tab} aria-label={t.found.bookmark(title)} title={t.found.bookmarkTip} onclick={bookmark}><Icon name="bookmark" /></button>
  {/if}
  <button bind:this={change} class="act" data-act="status" tabindex={tab} aria-haspopup="menu" aria-expanded={menu} aria-label={status ? t.found.changeOf(title) : t.found.addTo(title)} title={status ? t.found.changeTip : t.found.addTip} onclick={() => {
      if (!busy) menu = !menu; // a status picked while an add runs would be lost
    }}>
    <Icon name={status ? "edit" : "plus"} />
  </button>
  {#if onhide && status === null}
    <button class="act" data-act="hide" tabindex={tab} aria-label={t.discover.hide(title)} title={t.discover.hideTip} onclick={() => run(onhide)}><Icon name="hide" /></button>
  {/if}
  {#if menu}
    <StatusMenu
      label={status ? t.found.statusOf(title) : t.found.addAs(title)}
      header={status ? t.found.changeTip : t.found.addAsHead}
      {type}
      current={status}
      onpick={(s) => {
        menu = false;
        run(() => onstatus(s));
      }}
      onclose={() => (menu = false)} />
  {/if}
</div>

<style>
  /* Over the foot of the cover: the row's item is their box (see PosterRow), as wide as a cover. */
  .acts{position:absolute;inset:calc(var(--cover)*1.5 - 3.2em) 0 auto;display:flex;justify-content:center;gap:8px;opacity:0;transition:opacity .14s;pointer-events:none}
  :global(li:is(:hover,:has(:focus-visible,[role=menu]))) > .acts{opacity:1}
  :global(li:is(:hover,:has(:focus-visible,[role=menu]))) > .acts > :global(*){pointer-events:auto}
  @media (hover:none){.acts{opacity:1}.acts > :global(*){pointer-events:auto}} /* a finger never hovers, and would press what it cannot see */
  .act{display:grid;place-items:center;width:2.4em;height:2.4em;padding:0;border:1px solid var(--line);border-radius:50%;background:var(--panel);box-shadow:var(--shade);transition:background .12s,transform .16s var(--ease-out)}
  .act:is(:hover,[aria-expanded=true]){background:var(--raise)}
  @media (prefers-reduced-motion:no-preference){.act:active{transform:scale(.94)}}
  .act:focus-visible{outline-offset:-2px} /* on the button, not on the cover around it */
  .act :global(svg.ic){width:1.2em;height:1.2em}
</style>
