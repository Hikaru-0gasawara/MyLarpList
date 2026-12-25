<script lang="ts">
  import { t } from "../../lib/strings";
</script>

<section class="panel">
  <dl>
    {#each t.settings.shortcuts as [keys, does] (keys)}
      <div><dt><kbd>{keys}</kbd></dt><dd>{does}</dd></div>
    {/each}
  </dl>
</section>

<style>
  dl{display:grid;gap:10px;margin:0}
  div{display:grid;grid-template-columns:7.5em minmax(0,1fr);gap:12px;align-items:baseline}
  dd{margin:0}
</style>
