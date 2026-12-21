<script lang="ts">
  import { workMeta } from "../library";
  import { go, keyOf } from "../state.svelte";
  import { t } from "../strings";
  import type { Found, Status, WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Poster from "./Poster.svelte";
  import PosterActions from "./PosterActions.svelte";
  import Thumb from "./Thumb.svelte";

  // A search result of a Source, in a row of covers (see PosterRow): `tab` is its tabindex and `i` its place. A click opens its page and adds nothing.
  // `catalog`: a Catalog found it, so its picture is asked for by its code.
  // `work`: the work it became, from its page, Bookmark or Add to list; the cover is then that work's, with its status, and opens its page.
  let { found, catalog, i, tab, work, onbookmark, onstatus }: { found: Found; catalog: boolean; i: number; tab: 0 | -1; work: WorkCard | null; onbookmark: () => unknown; onstatus: (s: Status) => unknown } = $props();
</script>

{#if work}
  <Poster {work} {i} {tab} badge />
{:else}
  <button class="poster" data-i={i} data-found={keyOf(found)} tabindex={tab} aria-label={t.found.openLabel(found.title, workMeta(found))} onclick={() => go({ screen: "found", found: $state.snapshot(found) })}>
    <!-- Until the thumbnail is here, and if it fails, the cover is drawn. -->
    <span class="art">
      <Thumb source={found.source} url={found.thumb} type={catalog ? found.media_type : undefined} code={found.code}><Cover work={found} /></Thumb>
    </span>
    <b>{found.title}</b>
    <span>{workMeta(found)}</span>
  </button>
{/if}
<PosterActions title={found.title} type={found.media_type} {tab} status={work?.status ?? null} {onbookmark} {onstatus} />

