<script lang="ts">
  import { viaOf } from "../discover.svelte";
  import Icon from "./Icon.svelte";

  // Where a list came from: a live Source, or a Catalog on this computer (`here`).
  let { source, here = false }: { source: string; here?: boolean } = $props();
</script>

<span><Icon name={here ? "here" : "live"} />{viaOf(source, here)}</span>

<style>
  span{display:inline-flex;align-items:center;gap:5px;font-size:.9em;color:var(--dim)}
  span :global(svg.ic){width:1.15em;height:1.15em}
</style>
