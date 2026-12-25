<script lang="ts">
  import { pop, when } from "../motion";
  import { formatScore } from "../score";
  import { t } from "../strings";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";

  let { score, settings }: { score: number | null; settings: Settings } = $props();
  const tier = $derived(tierOf(score, settings));
  const text = $derived(formatScore(score, settings.score_format));
</script>

<div class="stub" class:t-cinema={glows(tier)} style:--t={tier?.color} style:--tk={tier && inkOn(tier.color)}>
  <strong {@attach when(score, pop)}>{#if text.length > 4}<small>{text}</small>{:else}{text}{/if}</strong>
  <span>{tier ? tier.name : t.score.none}</span>
</div>

<style>
  .stub{position:relative;border-left:2px dashed var(--bg);display:grid;place-items:center;align-content:center;gap:3px;background-color:var(--t,var(--raise));color:var(--tk,var(--dim));text-align:center;padding:6px;transition:background-color .3s,color .3s}
  .stub::before,.stub::after{content:"";position:absolute;left:-8px;width:14px;height:14px;border-radius:50%;background:var(--bg)}
  .stub::before{top:-7px}
  .stub::after{bottom:-7px}
  strong{font:600 33px/1 var(--num)}
  span{font-size:max(12px,.86em);line-height:1.2;font-weight:600}
</style>
