<script module lang="ts">
  let last = false; // the last answer, drawn at once: on Back, a line that came later would move the covers away from the scroll they had
</script>

<script lang="ts">
  import * as api from "../api";
  import { go } from "../state.svelte";
  import { t } from "../strings";

  // Why a movie from IMDb, or someone in it, has no picture, while TMDB waits for a key. With TMDB ready there is nothing to say, and with it off the person chose so.
  const { text = t.found.noPictures }: { text?: string } = $props();
  let waits = $state(last);
  api.sourcesState().then((all) => (waits = last = all.some((s) => s.id === "tmdb" && s.on && s.needs_key && (!s.key_saved || s.auth_failed))), () => {});
</script>

{#if waits}
  <div class="why">
    <p class="dim">{text}</p>
    <button class="btn" onclick={() => go({ screen: "settings", tab: "sources", source: "tmdb" })}>{t.found.openSources}</button>
  </div>
{/if}

<style>
  .why{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px;margin:2px 0 10px}
  p{font-size:.9em;overflow-wrap:anywhere}
  .why .btn{margin:0}
</style>
