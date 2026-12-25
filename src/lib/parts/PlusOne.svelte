<script lang="ts">
  import { KINDS, type Unit } from "../library";
  import { finish, markOne } from "../marking";
  import { burst, still } from "../motion";
  import { numbersOf } from "../progress";
  import { t } from "../strings";
  import type { WorkCard } from "../types";
  import { PATHS } from "./Icon.svelte";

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
  function press(e: MouseEvent & { currentTarget: HTMLElement }) {
    if (over) {
      if (e.detail >= 2) return;
      burst(e.currentTarget, { pieces: 34 });
      return void finish(work);
    }
    hits++;
    presses++;
    // The color floods the face from where it was pressed; a key presses it in its middle.
    const { left, top, width, height } = e.currentTarget.getBoundingClientRect();
    from = e.detail && width ? `${(100 * (e.clientX - left)) / width}% ${(100 * (e.clientY - top)) / height}%` : "50% 50%";
    if (!still()) e.currentTarget.querySelector(".face")!.animate(SQUASH, { duration: 620, easing: "ease-out" });
    burst(e.currentTarget, { word: t.progress.plusOne });
    void markOne(work);
  }
  // Pressed flat, it jumps up thin, lands and settles.
  const SQUASH = { scale: ["1", "1.14 .7", ".9 1.16", "1.05 .94", ".99 1.02", "1"], translate: ["0 0", "0 2px", "0 -5px", "0 1px", "0 0", "0 0"], offset: [0, 0.14, 0.38, 0.6, 0.8, 1] };

  // Each press shows a check for a moment, and one more press starts it again. Never in place of Finish, which has to be read before it is pressed.
  let hits = $state(0);
  let presses = $state(0); // the color of each press is its own, and goes back to where it came from
  let from = $state("");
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
      {#key presses}<span class="flood" style:--from={from}><svg viewBox="0 0 24 24" aria-hidden="true"><path pathLength="1" d={PATHS.check} /></svg></span>{/key}
    </span>
  </button>
{/if}

<style>
  /* A face with two layers of color behind it, one on each side. They open under the pointer, close under the press and spring back.
     Pressed, the third color floods the face from the point of the press, the check draws itself on it, and the +1 leaves upward and comes back from below. What flies out of it is in lib/motion.ts.
     Marked and finished turn the face to the third color, so that a press is seen with nothing moving too. */
  .plus{--split:.22em;--face:var(--ink);--on:var(--bg);--right:var(--pop);position:relative;isolation:isolate;min-width:3.3em;height:2.4em;padding:0;border:0;border-radius:calc(var(--r)*.9);background:none;color:var(--on);font:700 1.07em/1 var(--num);outline-offset:.4em;transition:opacity .14s}
  .plus::before,.plus::after{content:"";position:absolute;inset:0;z-index:-1;border-radius:inherit;background:var(--accent);transform:translateX(calc(var(--split)*-1));transition:transform .5s var(--spring)}
  .plus::after{background:var(--right);transform:translateX(var(--split))}
  .face{position:relative;display:grid;place-items:center;height:100%;padding:0 .65em;overflow:hidden;border:1px solid transparent;border-radius:inherit;background:var(--face);transition:background .3s}
  .plus:hover{--split:.38em}
  .plus:active{--split:0em}
  .hit{--split:.5em;--right:var(--ink)}
  .over{--face:var(--pop);--on:var(--on-pop);--right:var(--ink)}
  .cover{position:absolute;top:8px;right:12px;opacity:0}
  .cover::before,.cover::after{box-shadow:0 2px 10px #000b}
  :global(li:is(:hover,:has(:focus-visible))) .cover,.hit.cover{opacity:1}
  @media (hover:none),(any-pointer:coarse){.cover{opacity:1}} /* a finger never hovers, and would press what it cannot see */
  .says{transition:opacity .2s,translate .5s var(--spring)}
  .hit .says{opacity:0;translate:0 140%;transition:none} /* it left with the piece that leaps, and comes back from below */
  .flood{position:absolute;inset:-1px;display:grid;place-items:center;background:var(--pop);color:var(--on-pop);clip-path:circle(0 at var(--from,50% 50%));transition:clip-path .34s var(--ease-out)}
  .hit .flood{clip-path:circle(150% at var(--from));animation:flood .46s var(--ease-out)}
  @keyframes flood{from{clip-path:circle(0 at var(--from))}}
  svg{width:1.5em;height:1.5em;fill:none;stroke:currentColor;stroke-width:3.2;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:1;stroke-dashoffset:1}
  .hit svg{stroke-dashoffset:0;animation:draw .3s .13s var(--ease-out) backwards,check .5s .13s var(--spring) backwards}
  @keyframes draw{from{stroke-dashoffset:1}}
  @keyframes check{from{scale:.4;rotate:-28deg}}
</style>
