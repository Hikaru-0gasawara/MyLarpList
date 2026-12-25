<script lang="ts">
  import { arrive, glide, leave } from "../../lib/motion";
  import { askSuggested, kindOf, suggestionsOf, workOf } from "../../lib/discover.svelte";
  import AskedLine from "../../lib/parts/AskedLine.svelte";
  import SuggestionCard from "../../lib/parts/SuggestionCard.svelte";
  import { app, go, keyOf, openType, shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { canSuggest, FEWEST } from "../../lib/suggest";
  import type { MediaType } from "../../lib/types";

  // What Discover suggests of these types, each with its reason, and with its warning when there is one.
  let { types }: { types: MediaType[] } = $props();

  const works = $derived(shownWorks());
  const answers = $derived(types.map((x) => app.popular.suggested[x]));
  const waiting = $derived(answers.some((a) => !a?.reply));
  const list = $derived(suggestionsOf(types));
  const kind = $derived(types.length === 1 ? kindOf(types[0]) : t.discover.anyWork);
</script>

{#if !app.settings.suggestions}
  <div class="lack">
    <p>{t.discover.suggestionsOff}</p>
    <button class="btn" onclick={() => go({ screen: "settings", tab: "menu" })}>{t.library.turnOn}</button>
  </div>
{:else if !canSuggest(works)}
  <div class="lack">
    <p>{t.discover.fewScores(works.filter((w) => w.score !== null).length, FEWEST)}</p>
    <button class="btn" onclick={() => openType("all")}>{t.discover.toScore}</button>
  </div>
{:else}
  <p class="how dim">{t.discover.how}</p>
  <AskedLine {answers} onagain={() => askSuggested(types, true)} />
  {#if list.length}
    <ul aria-label={t.discover.views.suggestions}>
      {#each list.slice(0, app.limit) as s (keyOf(s.found))}<li in:arrive out:leave animate:glide><SuggestionCard suggestion={s} work={workOf(s.found)} /></li>{/each}
    </ul>
  {:else if !waiting}
    <p class="none">{t.discover.noSuggestions(kind)}</p>
  {/if}
{/if}

<style>
  .how{max-width:75ch;margin-bottom:12px}
  ul{list-style:none;margin:18px 0 0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,25em),1fr));gap:14px}
  .none{margin-top:18px;max-width:75ch}
</style>
