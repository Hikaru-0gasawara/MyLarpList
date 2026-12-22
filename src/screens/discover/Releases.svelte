<script lang="ts">
  import { askReleases, fromCatalog, visible, whenOut } from "../../lib/discover.svelte";
  import AskedLine from "../../lib/parts/AskedLine.svelte";
  import DiscoverPoster from "../../lib/parts/DiscoverPoster.svelte";
  import PosterGrid from "../../lib/parts/PosterGrid.svelte";
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import RowHead from "../../lib/parts/RowHead.svelte";
  import Via from "../../lib/parts/Via.svelte";
  import { app, keyOf } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { MediaType } from "../../lib/types";

  // What is new, and what comes soon: a row for each list of these types, or whole lists for one type.
  let { types }: { types: MediaType[] } = $props();

  const listed = $derived(types.filter((x) => t.discover.lists[x]));
  const answers = $derived(listed.map((x) => app.popular.releases[x]));
  const waiting = $derived(answers.some((a) => !a?.reply));
  const rows = $derived(
    listed.flatMap((type) =>
      (app.popular.releases[type]?.reply?.lists ?? []).flatMap(({ kind, source, found }) => {
        const [name, shown] = [type === "series" && kind === "soon" && source === "tmdb" ? t.discover.premieres : t.discover.lists[type]?.[kind], visible(found)];
        // The list of the albums is of the artists of the person: that it is empty says something.
        return name && (shown.length || type === "music") ? [{ id: `${kind}-${type}`, name, source, found: shown }] : [];
      }),
    ),
  );
</script>

{#if listed.length}<div class="line"><AskedLine {answers} onagain={() => askReleases(listed, true)} /></div>{/if}
{#each rows as { id, name, source, found } (id)}
  <section aria-labelledby={id}>
    <div class="rowhead"><RowHead {id} {name} /><Via {source} /></div>
    {#if !found.length}
      <p class="dim">{t.discover.noArtists}</p>
    {:else if types.length === 1}
      <PosterGrid label={name} items={found} key={keyOf}>
        {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={fromCatalog(f)} {i} {tab} note={whenOut(f)} />{/snippet}
      </PosterGrid>
    {:else}
      <PosterRow label={name} items={found} key={keyOf}>
        {#snippet item(f, i, tab)}<DiscoverPoster found={f} catalog={fromCatalog(f)} {i} {tab} note={whenOut(f)} />{/snippet}
      </PosterRow>
    {/if}
  </section>
{:else}
  {#if !waiting && !answers.some((a) => a?.reply?.problem)}<p class="none">{listed.length && answers.some((a) => a?.reply?.lists.length) ? t.discover.noneNew : t.discover.noReleases}</p>{/if}
{/each}

<style>
  .line{margin-bottom:18px}
  section{margin-bottom:28px}
  .none{max-width:75ch}
</style>
