<script lang="ts">
  import { colorOf } from "../../lib/library";
  import { byStep, rove } from "../../lib/roving";
  import { formatScore } from "../../lib/score";
  import { app } from "../../lib/state.svelte";
  import { tierOf } from "../../lib/tier";
  import { tipOf } from "./tip.svelte";

  // Scores along a line from left to right: a dot for each, colored by its tier, and lines through some of them.
  // `x` goes from 0 to 100, and `text` is what the dot says. `picked`: the dot whose details are open somewhere else.
  type Dot = { key: string | number; x: number; score: number; text: string };
  let { label, dots, lines, ticks, picked, onpick }: { label: string; dots: Dot[]; lines: [x: number, score: number][][]; ticks: { x: number; text: string }[]; picked?: string | number; onpick: (key: Dot["key"]) => void } = $props();

  // The bottom is the ten under the lowest score: dots have no foot to stand on, so the empty part is left out.
  const low = $derived(Math.min(90, Math.floor(dots.reduce((a, d) => Math.min(a, d.score), 100) / 10) * 10));
  const y = (score: number) => (100 * (100 - score)) / (100 - low);
  const step = $derived(low >= 60 ? 10 : 20);
  const levels = $derived(Array.from({ length: Math.floor((100 - low) / step) + 1 }, (_, i) => 100 - i * step));
  let cur = $state(0);
</script>

<div class="chart">
  <div class="plot" role="group" aria-label={label} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
    {#each levels as level (level)}
      <i class="level" style:top="{y(level)}%"></i>
      <span class="score dim" aria-hidden="true" style:top="{y(level)}%">{formatScore(level, app.settings.score_format)}</span>
    {/each}
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      {#each lines as line, i (i)}<polyline points={line.map(([x, s]) => `${x},${y(s)}`).join(" ")} />{/each}
    </svg>
    {#each dots as d, i (d.key)}
      <button class="pt" aria-label={d.text} aria-pressed={picked === undefined ? undefined : picked === d.key} data-i={i} tabindex={i === Math.min(cur, dots.length - 1) ? 0 : -1} style:left="{d.x}%" style:top="{y(d.score)}%" style:--c={colorOf(tierOf(d.score, app.settings)?.color)} onclick={() => onpick(d.key)} {...tipOf(d.text)}></button>
    {/each}
  </div>
  <div class="ticks dim" aria-hidden="true">{#each ticks as k (k.x)}<span style:left="{k.x}%">{k.text}</span>{/each}</div>
</div>

<style>
  .chart{padding:8px 16px 0 46px}
  .plot{position:relative;height:230px}
  .level{position:absolute;left:0;right:0;border-top:1px solid var(--line)}
  .score{position:absolute;right:calc(100% + 16px);transform:translateY(-50%);font-size:.78em;font-variant-numeric:tabular-nums;white-space:nowrap}
  svg{position:absolute;inset:0;width:100%;height:100%;overflow:visible;pointer-events:none}
  polyline{fill:none;stroke:var(--dim);stroke-width:2px;stroke-linejoin:round;stroke-linecap:round;vector-effect:non-scaling-stroke}
  /* Not .dot: that one is the dot of a tag. The button is larger than the dot it draws, for the pointer. */
  .pt{position:absolute;width:20px;height:20px;margin:-10px 0 0 -10px;padding:0;border:0;border-radius:50%;background:none}
  .pt::before{content:"";position:absolute;inset:4.5px;border-radius:50%;background:var(--c,var(--dim));box-shadow:0 0 0 2px var(--panel)}
  .pt:is(:hover,:focus-visible,[aria-pressed=true]){z-index:1}
  .pt:hover::before{inset:3px}
  .pt[aria-pressed=true]::before{inset:3px;box-shadow:0 0 0 2px var(--panel),0 0 0 4px var(--ink)}
  .ticks{position:relative;height:1.4em;margin-top:10px;font-size:.78em}
  .ticks span{position:absolute;transform:translateX(-50%);white-space:nowrap}
</style>
