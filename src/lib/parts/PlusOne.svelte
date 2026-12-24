<script lang="ts">
  import { KINDS, type Unit } from "../library";
  import { finish, markOne } from "../marking";
  import { numbersOf } from "../progress";
  import { t } from "../strings";
  import type { WorkCard } from "../types";
  import Icon from "./Icon.svelte";

  // Marks the next episode, chapter or issue of a work in progress, from its item in a list. Pages, hours and minutes do not go one by one.
  // It shows on hover of the item and with the keyboard focus in it, and always keeps its room, so that nothing moves.
  // `tab`: in a row with one Tab stop, only the button of the cover that has it is one too.
  let { work, tab = 0 }: { work: WorkCard; tab?: 0 | -1 } = $props();

  const ONE_BY_ONE: (Unit | null)[] = ["episode", "chapter", "issue"];
  const kind = $derived(KINDS[work.media_type]);
  const n = $derived(numbersOf(work));
  const over = $derived(n.left === 0);
  // All seen of a work still coming out: there is no next one to mark, and it is not the end.
  const shown = $derived(ONE_BY_ONE.includes(kind.unit) && !n.caught);
  const mark = $derived(kind.unit ? t.progress.mark(t.unitNames[kind.unit], n.done + 1, t.verbs[kind.verb].done) : "");

  // The button turns into Finish under the pointer of who marks fast: only a click of its own finishes, never the second of a double-click.
  // The same for Enter held down, which presses again and again.
  const press = (e: MouseEvent) => (over ? e.detail < 2 && finish(work) : markOne(work));
</script>

{#if shown}
  <button class="plus" data-plus={work.id} tabindex={tab} aria-label={over ? t.progress.finishOf(work.title) : t.progress.markOf(work.title, mark)} title={over ? t.progress.finish : mark} onclick={press} onkeydown={(e) => e.repeat && e.key === "Enter" && e.preventDefault()}>
    {#if over}<Icon name="check" />{:else}{t.progress.plusOne}{/if}
  </button>
{/if}

<style>
  .plus{display:grid;place-items:center;width:2.7em;height:2.7em;padding:0;border:1px solid var(--line);border-radius:50%;background:var(--panel);font:600 .92em/1 var(--num);opacity:0;transition:opacity .14s,background .12s,transform .16s var(--ease-out)}
  :global(li:is(:hover,:has(:focus-visible))) .plus{opacity:1}
  @media (hover:none),(any-pointer:coarse){.plus{opacity:1}} /* a finger never hovers, and would press what it cannot see */
  .plus:hover{background:var(--raise);border-color:var(--dim)}
  @media (prefers-reduced-motion:no-preference){.plus:active{transform:scale(.94)}}
  .plus :global(svg.ic){width:1.25em;height:1.25em}
</style>
