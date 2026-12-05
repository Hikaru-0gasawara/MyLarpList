<script lang="ts">
  import { formatScore } from "../score";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";

  let { score, settings, size = "s" }: { score: number | null; settings: Settings; size?: "s" | "l" } = $props();
  const tier = $derived(tierOf(score, settings));
</script>

<span
  class="plate {size}"
  class:none={score === null}
  class:t-cinema={glows(tier)}
  style:--t={tier?.color}
  style:--tk={tier && inkOn(tier.color)}>{formatScore(score, settings.score_format)}</span>
