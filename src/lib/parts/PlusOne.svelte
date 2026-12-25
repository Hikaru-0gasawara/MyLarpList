<script lang="ts">
  import { KINDS, type Unit } from "../library";
  import { finish, markOne } from "../marking";
  import { numbersOf } from "../progress";
  import { t } from "../strings";
  import type { WorkCard } from "../types";
  import Icon from "./Icon.svelte";

  // Marks the next episode, chapter or issue of a work in progress, from its item in a list. Pages, hours and minutes do not go one by one.
  // `cover`: over the corner of a cover, where it shows on hover of the item and with the keyboard focus in it.
  // `tab`: in a row with one Tab stop, only the button of the cover that has it is one too.
  let { work, tab = 0, cover = false }: { work: WorkCard; tab?: 0 | -1; cover?: boolean } = $props();

  const ONE_BY_ONE: (Unit | null)[] = ["episode", "chapter", "issue"];
  const kind = $derived(KINDS[work.media_type]);
  const n = $derived(numbersOf(work));
  const over = $derived(n.left === 0);
  // All seen of a work still coming out: there is no next one to mark, and it is not the end.
  const shown = $derived(ONE_BY_ONE.includes(kind.unit) && !n.caught);
  const mark = $derived(kind.unit ? t.progress.mark(t.unitNames[kind.unit], n.done + 1, t.verbs[kind.verb].done) : "");

  // The button turns into Finish under the pointer of who marks fast: only a click of its own finishes, never the second of a double-click.
  // The same for Enter held down, which presses again and again.
  function press(e: MouseEvent) {
    if (over) return void (e.detail < 2 && finish(work));
    hits++;
    void markOne(work);
  }

  // Each press shows a check for a moment, and one more press starts it again. Never in place of Finish, which has to be read before it is pressed.
  let hits = $state(0);
  $effect(() => {
    if (!hits) return;
    const end = setTimeout(() => (hits = 0), 900);
    return () => clearTimeout(end);
  });
</script>

{#if shown}
  <button class="plus" class:cover class:over class:hit={hits && !over} data-plus={work.id} tabindex={tab} aria-label={over ? t.progress.finishOf(work.title) : t.progress.markOf(work.title, mark)} title={over ? undefined : mark} onclick={press} onkeydown={(e) => e.repeat && e.key === "Enter" && e.preventDefault()}>
    <span class="says">{over ? t.progress.finish : t.progress.plusOne}</span>
    <span class="ok"><Icon name="check" /></span>
  </button>
{/if}

<style>
  .plus{display:grid;place-items:center;min-width:3.5em;height:2.5em;padding:0 .9em;overflow:hidden;border:1px solid transparent;border-radius:99px;background:color-mix(in srgb,var(--ink) 14%,transparent);color:var(--ink);font:600 1em/1 var(--num);transition:opacity .14s,background .14s,color .14s,transform .16s var(--ease-out)}
  .over{background:var(--ink);color:var(--bg)}
  .cover{position:absolute;top:8px;right:8px;background:#0b0c10d9;color:#fff;box-shadow:0 2px 8px #0009;opacity:0}
  :global(li:is(:hover,:has(:focus-visible))) .cover{opacity:1}
  @media (hover:none),(any-pointer:coarse){.cover{opacity:1}} /* a finger never hovers, and would press what it cannot see */
  .plus:hover{background:var(--pop);color:var(--on-pop)}
  @media (prefers-reduced-motion:no-preference){.plus:active{transform:scale(.94)}}
  /* The two faces are one over the other: the check comes up as the +1 leaves, and what the keyboard pressed changes at once. */
  span{grid-area:1/1;transition:opacity .167s,transform .167s var(--ease-out)}
  .ok{opacity:0;transform:translateY(70%)}
  .hit .ok{opacity:1;transform:none}
  .hit .says{opacity:0;transform:translateY(-70%)}
  .plus:focus-visible span{transition:none}
  .ok :global(svg.ic){display:block;width:1.35em;height:1.35em;stroke-width:2.6}
</style>
