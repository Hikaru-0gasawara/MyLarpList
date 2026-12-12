<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Work } from "../../lib/types";
  import { factRows } from "../../lib/work";

  const { work }: { work: Work } = $props();
</script>

<h2>{t.work.sections.facts}</h2>
<dl class="facts">
  {#each factRows(work, app.settings) as row (row.label)}
    <div><dt>{row.label}</dt><dd>{row.value}</dd></div>
  {/each}
</dl>

<style>
  .facts{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(210px,100%),1fr));gap:14px 26px;max-width:1000px;margin:0}
  .facts>div{min-width:0}
  dt{font-size:.86em;color:var(--dim)}
  dd{margin:0;overflow-wrap:anywhere}
</style>
