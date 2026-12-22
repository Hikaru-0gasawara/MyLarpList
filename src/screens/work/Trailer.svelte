<script lang="ts">
  import * as api from "../../lib/api";
  import Icon from "../../lib/parts/Icon.svelte";
  import SectionHead from "../../lib/parts/SectionHead.svelte";
  import { sourceName } from "../../lib/sources";
  import { fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Shown, Trailer } from "../../lib/types";

  // `title`: a video is itself what opens, and has no trailer.
  const { trailer, title = t.work.trailer }: { trailer: Shown<Trailer>; title?: string } = $props();
</script>

<div>
  <SectionHead {title} via={t.work.via(sourceName(trailer.source))} />
  <button class="trailer" onclick={() => api.openLink(trailer.data.url).catch(fail)}>
    <span class="play" aria-hidden="true"><Icon name="play" /></span>
    <span><b>{trailer.data.name || title}</b> <span class="dim">{t.work.inBrowser}</span></span>
  </button>
</div>

<style>
  .trailer{display:flex;align-items:center;gap:12px;width:100%;max-width:360px;padding:12px 14px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);text-align:left}
  .trailer:hover{border-color:var(--dim)}
  .trailer b{display:block;overflow-wrap:anywhere}
  .trailer .dim{font-size:.86em}
  .play{flex:none;display:grid;place-items:center;width:2.6em;height:2.6em;border-radius:50%;background:var(--raise)}
  .play :global(.ic){fill:currentColor;stroke:none;margin-left:2px}
</style>
