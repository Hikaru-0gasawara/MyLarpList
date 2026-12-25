<script lang="ts">
  import { compare, criticsSentence, fewVotes, publicRating, toHundred } from "../../lib/compare";
  import ScoreField from "../../lib/parts/ScoreField.svelte";
  import { formatScore } from "../../lib/score";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { tierOf } from "../../lib/tier";
  import type { Scorer, Work } from "../../lib/types";

  /** Your score, typed on its plate, and how it stands against the others. `score`: the live one of the page, the one being tried while the bar is held. */
  const { work, score, to }: { work: Work; score: number | null; to: Scorer } = $props();
  const s = t.work.scores;
  const name = (origin: string) => t.work.origins[origin] ?? origin;
  const off = $derived(app.settings.ratings_off);
  const tier = $derived(tierOf(score, app.settings));
  const pub = $derived(publicRating(work, off));
  const versus = $derived(pub && score !== null ? compare(score, pub, app.settings.score_format) : null);
  const rt = $derived(work.ratings.find((r) => r.origin === "rotten_tomatoes" && !off.includes(r.origin)));
</script>

<div class="yours">
  <label class="plated"><ScoreField {score} settings={app.settings} {to} plate /></label>
  <div class="versus">
    {#if pub && score !== null && versus}
      {@const p = toHundred(pub)}
      <p class="says">{versus.sentence}</p>
      <div class="track" aria-hidden="true">
        <i class="gap" style:left="{Math.min(score, p)}%" style:right="{100 - Math.max(score, p)}%"></i>
        <i style:left="{p}%"></i>
        <i style:left="{score}%" style:--t={tier?.color}></i>
      </div>
      <p class="key">
        <span style:--t={tier?.color}>{s.you(formatScore(score, app.settings.score_format))}</span>
        <span>{s.them(name(pub.origin), pub.shown, versus.gap)}</span>
      </p>
    {:else if pub && score === null && !fewVotes(pub)}
      <p>{s.invite(s.who[pub.origin] ?? s.raters(name(pub.origin)))}</p>
    {/if}
    {#if rt}<p class="dim">{criticsSentence(score, toHundred(rt))}</p>{/if}
  </div>
</div>

<style>
  .yours{display:grid;grid-template-columns:auto minmax(0,1fr);align-items:center;gap:14px 20px;min-width:0;padding:16px 20px;background:var(--panel);border:1px solid var(--line);border-radius:var(--r)}
  .yours:not(:has(p)){grid-template-columns:minmax(0,1fr)} /* nothing to compare with: the score alone, in the middle */
  .plated{display:grid;justify-self:center;justify-items:center;gap:7px;min-width:6.4em;max-width:11em;font-size:.93em;text-align:center;overflow-wrap:anywhere;color:var(--dim);cursor:text}
  .versus{display:grid;gap:9px;max-width:60ch;min-width:0}
  .versus:empty{display:none}
  .says{font-weight:600;font-size:1.05em}
  .track{position:relative;height:22px;margin:0 8px}
  .track::before{content:"";position:absolute;left:0;right:0;top:9px;height:4px;border-radius:9px;background:var(--raise)}
  .track i{position:absolute;top:3px;width:16px;height:16px;border-radius:50%;transform:translateX(-50%);border:2px solid var(--panel);background:var(--t,var(--dim));transition:left .5s var(--spring),right .5s var(--spring),background-color .3s}
  .track .gap{top:9px;height:4px;width:auto;border:0;border-radius:0;transform:none;background:var(--dim)}
  .key{display:flex;flex-wrap:wrap;gap:4px 18px;font-size:.86em}
  .key span::before{content:"";display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:6px;background:var(--t,var(--dim))}
  @media (forced-colors:active){
    .track::before,.track i,.key span::before{forced-color-adjust:none}
    .track::before{background:GrayText}
    .track i{border-color:CanvasText}
    .track .gap{background:CanvasText}
  }
</style>
