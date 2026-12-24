<script lang="ts">
  import * as api from "../api";
  import { cardState, SOURCE_CATALOG } from "../sources";
  import { go } from "../state.svelte";
  import { t } from "../strings";

  // Why a score is not here, when the Source that gives it waits for a key or had its key refused. Nothing when that Source works, or when the person turned it off.
  const { source, what }: { source: string; what: string } = $props();
  const info = $derived(SOURCE_CATALOG.find((x) => x.id === source)!);
  let state = $state("");
  $effect(() => {
    const of = info;
    api.sourcesState().then((all) => (state = cardState(of, all.find((x) => x.id === of.id))), () => {});
  });
  const why = $derived(state === "needs_key" ? t.work.scores.needsKey(what, info.name) : state === "attention" ? t.work.scores.refusedKey(what, info.name) : "");
</script>

{#if why}<p class="dim">{why} <button class="link" onclick={() => go({ screen: "settings", tab: "sources", source })}>{t.found.openSources}</button></p>{/if}

<style>
  p{margin-top:10px;font-size:.93em}
</style>
