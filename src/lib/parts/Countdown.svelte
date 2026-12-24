<script module lang="ts">
  import { createSubscriber } from "svelte/reactivity";
  import type { When } from "../calendar";

  /** What it counts to, and that moment in words. */
  export type Ahead = { to: When; text: string };

  // One clock for every countdown on the page. It stops when none is there.
  const ticks = createSubscriber((update) => {
    const each = setInterval(update, 1000);
    return () => clearInterval(each);
  });
  const clock = () => (ticks(), Date.now());

  const [SECOND, HOUR, DAY] = [1000, 3_600_000, 86_400_000];
  const two = (n: number) => String(n).padStart(2, "0");
</script>

<script lang="ts">
  import { today } from "../dates";
  import { t } from "../strings";

  // On the foot of a cover: how long is left until it comes out, to the second when the hour is known, and in days when it is not.
  // The day is under the cover in words, so it is not read out loud: it changes every second.
  let { to, text }: Ahead = $props();
  const x = t.season;

  const left = $derived.by(() => {
    const now = clock();
    if (!to.at) {
      const days = Math.max(0, Math.round((Date.parse(to.day) - Date.parse(today())) / DAY));
      return { soon: days < 1, words: x.days(days) };
    }
    const ms = Date.parse(to.at) - now;
    if (ms < SECOND) return { soon: true, words: x.out };
    // Up to two days it is all in hours, as people count them.
    const days = ms < 2 * DAY ? 0 : Math.floor(ms / DAY);
    const rest = new Date(ms); // its minutes and seconds in UTC are those that are left
    const parts = [[two(Math.floor((ms - days * DAY) / HOUR)), x.units.h], [two(rest.getUTCMinutes()), x.units.m], [two(rest.getUTCSeconds()), x.units.s]];
    return { soon: ms < DAY, parts: days ? [[String(days), x.units.d], ...parts] : parts };
  });
</script>

<span class="clock" class:soon={left.soon} title={text} aria-hidden="true">
  {#if left.parts}{#each left.parts as [n, unit] (unit)}<span><strong>{n}</strong>{unit}</span>{/each}{:else}<strong>{left.words}</strong>{/if}
</span>

<style>
  /* Its size follows the cover, so that four numbers fit in the smallest one. The last day has the color that calls. */
  .clock{position:absolute;inset:auto 0 0;z-index:1;contain:content;display:flex;justify-content:center;gap:.5em;height:2em;line-height:2em;background:#0b0c10e0;color:#fff;font-size:clamp(12px,calc(var(--cover)*.093),17px);font-family:var(--num);font-variant-numeric:tabular-nums;white-space:nowrap}
  .clock strong{font-weight:700}
  .soon{background:var(--pop);color:var(--on-pop)}
  /* What else stands on the foot of the cover goes above it, and so do the buttons over it. */
  :global(.art:has(> .clock) > :is(.plate,.most)){translate:0 -1.9em}
  :global(.art:has(> .clock) > .bar){translate:0 calc(var(--cover)*-.186)}
  :global(li:has(.clock) > .acts){margin-top:-1.9em} /* not a transform: their menu is placed in the window */
</style>
