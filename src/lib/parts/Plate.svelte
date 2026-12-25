<script lang="ts">
  import { pop, when } from "../motion";
  import { formatScore } from "../score";
  import { glows, inkOn, tierOf } from "../tier";
  import type { Settings } from "../types";

  let { score, settings, size = "s" }: { score: number | null; settings: Settings; size?: "s" | "l" } = $props();
  const tier = $derived(tierOf(score, settings));
  const text = $derived(formatScore(score, settings.score_format));
</script>

<span
  class="plate {size}"
  {@attach when(score, pop)}
  class:none={score === null}
  class:t-cinema={glows(tier)}
  style:--t={tier?.color}
  style:--tk={tier && inkOn(tier.color)}>{#if size === "l" && text.length > 4}<small>{text}</small>{:else}{text}{/if}</span>
