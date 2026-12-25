<script lang="ts">
  import { workMeta } from "../library";
  import { go, keyOf } from "../state.svelte";
  import { t } from "../strings";
  import type { Found, Status, WorkCard } from "../types";
  import Countdown, { type Ahead } from "./Countdown.svelte";
  import Cover from "./Cover.svelte";
  import Poster from "./Poster.svelte";
  import PosterActions from "./PosterActions.svelte";
  import Thumb from "./Thumb.svelte";

  // A search result of a Source, in a row of covers (see PosterRow): `tab` is its tabindex and `i` its place. A click opens its page and adds nothing.
  // `catalog`: a Catalog found it, so its picture is asked for by its code.
  // `work`: the work it became, from its page, Bookmark or Add to list; the cover is then that work's, with its status, and opens its page.
  // `note`: what stands under the title in place of its type and year. `next`: how long until it comes out, on the cover. `why`: a line more, with why it is there. `onhide`: where the work can be hidden from Discover.
  let { found, catalog, i, tab, work, note, next, why, onbookmark, onstatus, onhide }: { found: Found; catalog: boolean; i: number; tab: 0 | -1; work: WorkCard | null; note?: string; next?: Ahead; why?: string; onbookmark: () => unknown; onstatus: (s: Status) => unknown; onhide?: () => unknown } = $props();
  const under = $derived(note ?? workMeta(found));
</script>

{#if work}
  <Poster {work} {i} {tab} badge {next} />
{:else}
  <button class="poster" data-i={i} data-found={keyOf(found)} tabindex={tab} aria-label={[t.found.openLabel(found.title, under), why].filter(Boolean).join(" ")} onclick={() => go({ screen: "found", found: $state.snapshot(found) })}>
    <!-- Until the thumbnail is here, and if it fails, the cover is drawn. -->
    <span class="art">
      <Thumb source={found.source} url={found.thumb} type={catalog ? found.media_type : undefined} code={found.code} cover><Cover work={found} /></Thumb>
      {#if next}<Countdown {...next} />{/if}
    </span>
    <b>{found.title}</b>
    <span>{under}</span>
    {#if why}<span>{why}</span>{/if}
  </button>
{/if}
<PosterActions title={found.title} type={found.media_type} {tab} status={work?.status ?? null} {onbookmark} {onstatus} {onhide} />

