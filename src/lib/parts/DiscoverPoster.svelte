<script lang="ts">
  import { addAs, bookmark, changeStatus, hide } from "../adding";
  import { workOf } from "../discover.svelte";
  import type { Found } from "../types";
  import type { Ahead } from "./Countdown.svelte";
  import FoundPoster from "./FoundPoster.svelte";

  // A cover of Discover, here or at home, with its three actions. One that is in the list has its status in their place.
  // `catalog`, `note`, `next` and `why` are as in FoundPoster.
  let { found, catalog, i, tab, note, next, why }: { found: Found; catalog: boolean; i: number; tab: 0 | -1; note?: string; next?: Ahead; why?: string } = $props();
  const work = $derived(workOf(found));
</script>

<FoundPoster {found} {catalog} {i} {tab} {work} {note} {next} {why} onbookmark={() => bookmark(found)} onstatus={(s) => (work ? changeStatus(work, s) : addAs(found, s))} onhide={() => hide(found)} />
