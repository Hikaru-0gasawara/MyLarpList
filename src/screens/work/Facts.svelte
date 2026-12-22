<script lang="ts">
  import * as api from "../../lib/api";
  import Icon from "../../lib/parts/Icon.svelte";
  import { sourceName } from "../../lib/sources";
  import { app, fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Work } from "../../lib/types";
  import { factRows, pagesOf } from "../../lib/work";

  const { work }: { work: Work } = $props();
  const uid = $props.id();
  const pages = $derived(pagesOf(work));
</script>

<h2>{t.work.sections.facts}</h2>
<dl class="facts">
  {#each factRows(work, app.settings) as row (row.label)}
    <div><dt>{row.label}</dt><dd>{row.value}</dd></div>
  {/each}
</dl>
{#if pages.length}
  <p class="dim label" id="{uid}-web">{t.work.web}</p>
  <ul class="web" aria-labelledby="{uid}-web">
    {#each pages as page (page.source)}
      <li><button class="link" title={t.work.inBrowser} onclick={() => api.openLink(page.url).catch(fail)}>{sourceName(page.source)}<Icon name="out" /></button></li>
    {/each}
  </ul>
{/if}

<style>
  .facts{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(210px,100%),1fr));gap:14px 26px;max-width:1000px;margin:0}
  .facts>div{min-width:0}
  dt,.label{font-size:.86em;color:var(--dim)}
  dd{margin:0;overflow-wrap:anywhere}
  .label{margin:0}
  .facts:not(:empty) + .label{margin-top:16px}
  .web{display:flex;flex-wrap:wrap;gap:4px 20px;list-style:none;margin:4px 0 0;padding:0}
  .link{display:inline-flex;align-items:center;gap:5px;min-height:24px;padding:0;border:0;background:none;color:var(--ink);text-decoration:underline;text-decoration-color:color-mix(in srgb,var(--ink) 40%,transparent);text-underline-offset:3px;transition:text-decoration-color .16s ease-out}
  .link:hover{text-decoration-color:currentColor}
  .link:focus-visible{outline:2px solid var(--accent);outline-offset:2px;border-radius:var(--r)}
  .link :global(svg.ic){width:.95em;height:.95em;color:var(--dim)}
</style>
