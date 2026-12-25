<script lang="ts">
  import { pop, when } from "../motion";
  import { formatScore } from "../score";
  import { t } from "../strings";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Scorer, Settings } from "../types";
  import ScoreField from "./ScoreField.svelte";

  // `to`: the score is typed on it, with a press anywhere. Without it, it is only read.
  let { score, settings, to }: { score: number | null; settings: Settings; to?: Scorer } = $props();
  const tier = $derived(tierOf(score, settings));
  const text = $derived(formatScore(score, settings.score_format));
</script>

<svelte:element this={to ? "label" : "div"} class="stub" class:t-cinema={glows(tier)} style:--t={tier?.color} style:--tk={tier && inkOn(tier.color)}>
  {#if to}<ScoreField {score} {settings} {to} />
  {:else}
    <strong {@attach when(score, pop)}>{#if text.length > 4}<small>{text}</small>{:else}{text}{/if}</strong>
    <span>{tier ? tier.name : t.score.none}</span>
  {/if}
</svelte:element>

<style>
  .stub{position:relative;border-left:2px dashed var(--bg);display:grid;place-items:center;align-content:center;gap:3px;background-color:var(--t,var(--raise));color:var(--tk,var(--dim));text-align:center;padding:6px;transition:background-color .3s,color .3s,outline-color .16s}
  .stub::before,.stub::after{content:"";position:absolute;left:-8px;width:14px;height:14px;border-radius:50%;background:var(--bg)}
  .stub::before{top:-7px}
  .stub::after{bottom:-7px}
  strong{font:600 33px/1 var(--num)}
  .stub :global(span){font-size:max(12px,.86em);line-height:1.2;font-weight:600}
  /* The whole of it is the field, and wears its ring on the inside, as the ticket cuts what is outside. In high contrast the ring is always there. */
  label{cursor:text;user-select:none;border-radius:0 var(--r) var(--r) 0;outline:2px solid transparent;outline-offset:-7px}
  label:hover{outline-color:color-mix(in srgb,currentColor 60%,transparent)}
  label:focus-within{outline-color:currentColor}
  @media (forced-colors:active){label:focus-within{outline:4px double}}
  label :global(input:focus-visible){outline:0}
</style>
