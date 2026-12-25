<script lang="ts">
  import { colorOf } from "../../lib/library";
  import { byStep, rove } from "../../lib/roving";
  import { formatScore } from "../../lib/score";
  import { app } from "../../lib/state.svelte";
  import { tierOf } from "../../lib/tier";
  import { tipOf } from "./tip.svelte";

  // Scores along a line from left to right: a dot for each, colored by its tier, and lines through some of them.
  // `x` goes from 0 to 100, and `text` is what the dot says. `picked`: the dot whose details are open somewhere else.
  // `stops`: the places of the line, with a score or not, for a chart that also chooses one. `at` is the chosen one, and `text` says it. `onpress`: the one chosen was pressed, by the mouse as it let go or with Enter.
  type Dot = { key: string | number; x: number; score: number; text: string };
  type Stops = { count: number; at: number; label: string; text: string; onmove: (at: number) => void; onpress: () => unknown };
  let { label, dots, lines, ticks, picked, onpick, stops }: { label: string; dots: Dot[]; lines: [x: number, score: number][][]; ticks: { x: number; text: string }[]; picked?: string | number; onpick: (key: Dot["key"]) => void; stops?: Stops } = $props();
  const placeOf = (i: number) => (stops!.count > 1 ? (100 * i) / (stops!.count - 1) : 50);

  // The bottom is the ten under the lowest score, of a dot or of a line: dots have no foot to stand on, so the empty part is left out.
  const all = $derived([...dots.map((d) => d.score), ...lines.flat().map(([, s]) => s)]);
  const low = $derived(all.length ? Math.min(90, Math.floor(all.reduce((a, s) => Math.min(a, s), 100) / 10) * 10) : 0);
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
    {#if stops}
      <!-- More marks than this would run into one another. -->
      {#if stops.count <= 150}{#each { length: stops.count } as _, i (i)}<i class="stop" style:left="{placeOf(i)}%"></i>{/each}{/if}
      <i class="cursor" style:left="{placeOf(stops.at)}%"></i>
      <!-- Over the whole chart and not seen: a click anywhere chooses the nearest place, and the arrows go one by one. The dots are over it. -->
      <input type="range" min="0" max={stops.count - 1} value={stops.at} aria-label={stops.label} aria-valuetext={stops.text} oninput={(e) => stops.onmove(Number(e.currentTarget.value))} onclick={(e) => e.detail && stops.onpress()} onkeydown={(e) => e.key === "Enter" && !e.repeat && stops.onpress()} />
    {/if}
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
  .score{position:absolute;right:calc(100% + 16px);transform:translateY(-50%);font-size:max(12px,.78em);font-variant-numeric:tabular-nums;white-space:nowrap}
  svg{position:absolute;inset:0;width:100%;height:100%;overflow:visible;pointer-events:none;animation:draw 1s var(--ease-out)}
  @keyframes draw{from{clip-path:inset(-20px 100% -20px -20px)}to{clip-path:inset(-20px)}}
  polyline{fill:none;stroke:var(--dim);stroke-width:2px;stroke-linejoin:round;stroke-linecap:round;vector-effect:non-scaling-stroke}
  .stop{position:absolute;top:100%;height:6px;border-left:1px solid var(--dim);opacity:.6}
  .cursor{position:absolute;top:0;bottom:-7px;border-left:2px solid var(--ink);transform:translateX(-1px);transition:left .24s var(--ease-out)}
  .cursor::after{content:"";position:absolute;left:-7px;bottom:-6px;width:12px;height:12px;border-radius:50%;background:var(--ink)}
  input{position:absolute;inset:0 0 -14px;width:100%;height:calc(100% + 14px);margin:0;opacity:0;appearance:none;cursor:pointer}
  input::-webkit-slider-thumb{appearance:none;width:1px;height:100%} /* a wider one puts the place off the pointer near the ends */
  .plot:has(input:focus-visible){outline:2px solid var(--accent);outline-offset:8px;border-radius:2px}
  /* Not .dot: that one is the dot of a tag. The button is larger than the dot it draws, for the pointer. */
  .pt{position:absolute;width:20px;height:20px;margin:-10px 0 0 -10px;padding:0;border:0;border-radius:50%;background:none;animation:arrive .4s var(--spring) backwards;animation-delay:calc(min(sibling-index(),50)*10ms);transition:top .4s var(--ease-out),left .4s var(--ease-out)}
  .pt::before{content:"";position:absolute;inset:4.5px;border-radius:50%;background:var(--c,var(--dim));box-shadow:0 0 0 2px var(--panel)}
  .pt:is(:hover,:focus-visible,[aria-pressed=true]){z-index:1}
  .pt:hover::before{inset:3px}
  .pt[aria-pressed=true]::before{inset:3px;box-shadow:0 0 0 2px var(--panel),0 0 0 4px var(--ink)}
  @media (forced-colors:active){.pt::before{forced-color-adjust:none;box-shadow:0 0 0 1px CanvasText}}
  .ticks{position:relative;height:1.4em;margin-top:10px;font-size:max(12px,.78em)}
  .plot:has(input)+.ticks{margin-top:18px}
  .ticks span{position:absolute;transform:translateX(-50%);white-space:nowrap}
</style>
