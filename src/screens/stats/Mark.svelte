<script lang="ts">
  import type { Snippet } from "svelte";
  import { colorOf } from "../../lib/library";
  import { tipOf } from "./tip.svelte";

  // A mark that shows its name and value. `tab` is its tabindex: 0 for the one stop of a chart, -1 for the rest it reaches by arrow, null for none.
  // `i` is its place in the chart (see lib/roving.ts).
  let { label, color, tab = 0, i, at, class: cls = "", children }: { label: string; color?: string | null; tab?: number | null; i?: number; at?: number; class?: string; children?: Snippet } = $props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<span role="img" aria-label={label} tabindex={tab ?? undefined} data-i={i} class="m {cls}" style:--c={colorOf(color)} style:left={at === undefined ? undefined : `${at}%`} {...tipOf(label)}>{@render children?.()}</span>
