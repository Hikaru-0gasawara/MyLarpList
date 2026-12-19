<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { workMeta } from "../library";
  import { sourceName } from "../sources";
  import { app, fail, go, notify, refreshWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Found, Status, WorkCard } from "../types";
  import Cover from "./Cover.svelte";
  import Poster from "./Poster.svelte";
  import PosterActions from "./PosterActions.svelte";
  import Thumb from "./Thumb.svelte";

  // A search result of a Source, in a row of covers (see PosterRow): `tab` is its tabindex and `i` its place. A click adds it as Planned and opens it.
  // `work`: the work it became, from Bookmark or Add to list; the cover is then that work's, with its status, and opens its page.
  let { found, i, tab, work, onbookmark, onstatus }: { found: Found; i: number; tab: 0 | -1; work: WorkCard | null; onbookmark: () => unknown; onstatus: (s: Status) => unknown } = $props();

  let busy = $state(false);
  let button = $state<HTMLButtonElement>();

  async function add() {
    busy = true;
    try {
      const { id, existing, missed } = await api.addFromSource(found.media_type, found.source, found.code); // not queued: it only creates a work, and Rust serialises it
      if (!existing) app.added[`${found.source}/${found.code}`] = id;
      await refreshWorks();
      const here = app.route.screen === "search";
      // It was in the list under another code: for Back, it joins the works of the list that its Source knew.
      const row = here && existing && app.search.answers.sections.flatMap((s) => s.rows).find((r) => r.found.includes(found));
      if (row) Object.assign(row, { found: row.found.filter((f) => f !== found), in_list: [...row.in_list, id] });
      if (here) go({ screen: "work", id }); // Back finds the results again, with this one as the work it became
      if (missed.length) notify(t.found.missed(missed.map(sourceName).join(", ")));
      else if (existing) notify(t.found.already(found.title));
      else if (!here) notify(t.add.added(found.title)); // the person did not wait, and is somewhere else now
    } catch (error) {
      fail(error);
      busy = false;
      await tick();
      button?.focus(); // the button was disabled, and the focus went away with it
      return;
    }
    busy = false;
  }
</script>

{#if work}
  <Poster {work} {i} {tab} badge />
{:else}
  <button bind:this={button} class="poster" data-i={i} data-found="{found.source}/{found.code}" tabindex={tab} disabled={busy} aria-label={t.found.openLabel(found.title, workMeta(found))} onclick={add}>
    <!-- Until the thumbnail is here, and if it fails, the cover is drawn. -->
    <span class="art">
      <Thumb source={found.source} url={found.thumb}><Cover work={{ title: found.title, cover: null, media_type: found.media_type }} /></Thumb>
    </span>
    <b>{found.title}</b>
    <span>{workMeta(found)}</span>
  </button>
{/if}
<PosterActions title={found.title} type={found.media_type} {tab} status={work?.status ?? null} {onbookmark} {onstatus} />

