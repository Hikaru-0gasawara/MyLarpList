<script lang="ts">
  import { pop, when } from "../motion";
  import { formatScore } from "../score";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";

  let { score, settings }: { score: number | null; settings: Settings } = $props();
  const tier = $derived(tierOf(score, settings));
</script>

<span
  class="plate s"
  {@attach when(score, pop)}
  class:none={score === null}
  class:t-cinema={glows(tier)}
  style:--t={tier?.color}
  style:--tk={tier && inkOn(tier.color)}>{formatScore(score, settings.score_format)}</span>
