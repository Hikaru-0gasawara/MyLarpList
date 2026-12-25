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
    <span class="face">
      <span class="says">{over ? t.progress.finish : t.progress.plusOne}</span>
      <span class="ok"><Icon name="check" /></span>
    </span>
    {#key hits}{#if hits && !over}<span class="burst"></span>{/if}{/key}
  </button>
{/if}

<style>
  /* A face with two layers of color behind it, one on each side. They open under the pointer, close under the press and spring back.
     Marked and finished turn the face to the third color, so that a press is seen with the motion of Windows off too. */
  .plus{--split:.22em;--face:var(--ink);--on:var(--bg);--right:var(--pop);--spring:cubic-bezier(.34,1.8,.5,1);position:relative;isolation:isolate;min-width:3.3em;height:2.4em;padding:0;border:0;border-radius:calc(var(--r)*.9);background:none;color:var(--on);font:700 1.07em/1 var(--num);outline-offset:.4em;transition:opacity .14s}
  .plus::before,.plus::after{content:"";position:absolute;inset:0;z-index:-1;border-radius:inherit;background:var(--accent);transform:translateX(calc(var(--split)*-1));transition:transform .25s var(--spring)}
  .plus::after{background:var(--right);transform:translateX(var(--split))}
  .face{display:grid;place-items:center;height:100%;padding:0 .65em;overflow:hidden;border:1px solid transparent;border-radius:inherit;background:var(--face);transition:transform .25s var(--spring)}
  .plus:hover{--split:.38em}
  .plus:active{--split:0em}
  .hit,.over{--face:var(--pop);--on:var(--on-pop);--right:var(--ink)}
  .cover{position:absolute;top:8px;right:12px;opacity:0}
  .cover::before,.cover::after{box-shadow:0 2px 10px #000b}
  :global(li:is(:hover,:has(:focus-visible))) .cover{opacity:1}
  @media (hover:none),(any-pointer:coarse){.cover{opacity:1}} /* a finger never hovers, and would press what it cannot see */
  /* The two words are one over the other: the check pops in as the +1 leaves. */
  .says,.ok{grid-area:1/1;transition:opacity .167s,transform .25s var(--spring)}
  .ok{opacity:0;transform:scale(.3) rotate(-30deg)}
  .hit .ok{opacity:1;transform:none}
  .hit .says{opacity:0;transform:translateY(-70%)}
  .ok :global(svg.ic){display:block;width:1.35em;height:1.35em;stroke-width:3}
  /* A ring and eight dots that fly out from behind the button, again at each press. */
  .burst{display:none;position:absolute;inset:0;z-index:-1;border-radius:inherit;pointer-events:none}
  .burst::before{content:"";position:absolute;inset:0;border:2px solid var(--pop);border-radius:inherit;animation:ring .4s var(--ease-out) both}
  .burst::after{content:"";position:absolute;left:50%;top:50%;width:.38em;height:.38em;margin:-.19em;border-radius:50%;box-shadow:.2em -1.9em var(--accent),1.5em -1.65em 0 -.03em var(--pop),2.3em -.3em var(--accent),1.7em 1.6em var(--pop),-.1em 1.95em 0 -.03em var(--accent),-1.6em 1.5em var(--pop),-2.35em .2em 0 -.03em var(--accent),-1.4em -1.7em var(--pop);animation:dots .55s var(--ease-out) both}
  @keyframes ring{from{opacity:.9;transform:none}to{opacity:0;transform:scale(1.35,1.6)}}
  @keyframes dots{from{opacity:1;transform:scale(.3)}55%{opacity:1}to{opacity:0;transform:none}}
  @media (prefers-reduced-motion:no-preference){
    .plus:active .face{transform:scale(.9)}
    .burst{display:block}
  }
  /* What the keyboard pressed changes at once. */
  .plus:focus-visible :is(.face,.says,.ok),.plus:focus-visible::before,.plus:focus-visible::after{transition:none}
  .plus:focus-visible .burst{display:none}
</style>
