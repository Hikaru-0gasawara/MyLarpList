<script lang="ts">
  import type { Snippet } from "svelte";
  import { colorOf } from "../../lib/library";
  import { tipOf } from "./tip.svelte";

  // A mark that only shows its name and value. `focusable` is off for the many empty ones.
  let { label, color, focusable = true, at, class: cls = "", children }: { label: string; color?: string | null; focusable?: boolean; at?: number; class?: string; children?: Snippet } = $props();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<span role="img" aria-label={label} tabindex={focusable ? 0 : undefined} class="m {cls}" style:--c={colorOf(color)} style:left={at === undefined ? undefined : `${at}%`} {...tipOf(label)}>{@render children?.()}</span>
