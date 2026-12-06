<script lang="ts">
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
</script>

<section class="panel">
  <p><b>{t.appName}</b></p>
  <p class="dim">{t.settings.version(app.version)}</p>
  <h2>{t.settings.credits}</h2>
  <p>{t.settings.creditsText}</p>
</section>

<style>
  h2{font-size:17px;margin:20px 0 8px}
  p{max-width:60ch}
</style>
