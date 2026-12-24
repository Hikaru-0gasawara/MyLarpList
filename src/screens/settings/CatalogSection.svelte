<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import { formatDay } from "../../lib/dates";
  import Confirm from "../../lib/parts/Confirm.svelte";
  import { sizeText, sizeUp } from "../../lib/sizes";
  import type { SourceInfo } from "../../lib/sources";
  import { app, fail, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { CatalogState } from "../../lib/types";
  import { set } from "./set";

  // The Catalog part of an open Source card. `catalog` comes from the poll in SourcesTab; every answer of a command goes back through `onstates`.
  let { info, catalog, on, onstates }: { info: SourceInfo; catalog: CatalogState | undefined; on: boolean; onstates: (all: CatalogState[]) => void } = $props();

  const uid = $props.id();
  const c = t.sources.catalog;
  const types = $derived(info.catalogPart ?? info.types.map((x) => t.types[x].many.toLowerCase()).join(" and "));
  let card = $state<HTMLElement>();
  let sure = $state<Confirm>();
  let refused = $state("");
  let stopAsked = $state(false);
  // How the last job ended, said once it is over.
  let ended = $state("");
  // `installed.built_at` when the job was first seen: a job that changed it put a new Catalog in place.
  let builtBefore: string | null = null;

  const job = $derived(catalog?.job ?? null);
  const progress = $derived.by(() => {
    if (!job || job.step !== "download") return null;
    return job.total ? { now: job.done, max: job.total, text: c.of(sizeText(job.done), sizeText(job.total)) } : { text: sizeText(job.done) };
  });
  // The one polite region: a refusal, a problem, the step that runs, or how the job ended.
  const status = $derived(refused || catalog?.problem || (job ? c.steps[job.step] : ended));

  /** The first action that works now (it took the place of the one pressed, or of the job's Stop); the heading when none does. */
  async function focusActs() {
    await tick();
    (card?.querySelector<HTMLElement>("button:not(:disabled)") ?? card?.querySelector("h3"))?.focus();
  }

  let wasBusy = false;
  $effect(() => {
    const busy = !!job;
    const built = catalog?.installed?.built_at ?? null;
    const at = document.activeElement;
    if (wasBusy && !busy && (!at || at === document.body)) void focusActs();
    if (busy && !wasBusy) (stopAsked = false), (ended = ""), (builtBefore = built);
    // A new Catalog is ready, even after a late Stop. Without one, only a Stop the person asked for is said: a Source turned off says nothing.
    if (wasBusy && !busy) ended = built !== builtBefore ? c.ready : stopAsked ? c.stopped : "";
    wasBusy = busy;
  });

  async function run(call: () => Promise<CatalogState[]>) {
    refused = "";
    try {
      onstates(await call());
    } catch (e) {
      refused = sentence(e);
    }
    await focusActs();
  }

  const download = () => ((stopAsked = false), (ended = ""), run(() => api.downloadCatalog(info.id)));
  const stop = () => (job?.step === "stopping" ? undefined : ((stopAsked = true), run(() => api.cancelCatalog(info.id))));
  const remove = () => (sure?.close(), run(() => api.deleteCatalog(info.id)));
  const castChanged = (on: boolean) => set({ imdb_cast: on }).then(() => api.catalogsState().then(onstates, fail));
</script>

{#if catalog}
  <section aria-labelledby="{uid}-title" bind:this={card}>
    <h3 id="{uid}-title" tabindex="-1">{c.title}</h3>

    {#if job}
      <div class="bar" role="progressbar" aria-label={c.progress(info.name)} aria-valuemin={0} aria-valuemax={progress?.max} aria-valuenow={progress?.now} aria-valuetext={progress?.text ?? c.steps[job.step]}>
        <span style:width={progress?.max ? `${(100 * progress.now!) / progress.max}%` : undefined} class:wait={!progress?.max}></span>
      </div>
      {#if progress}<p class="dim">{progress.text}</p>{/if}
      {#if job.step === "stopping"}<p class="dim hint">{c.stoppingHint}</p>{/if}
    {:else if catalog.installed}
      <p>{c.installed(sizeText(catalog.installed.bytes), formatDay(catalog.installed.built_at.slice(0, 10), app.settings))}</p>
      {#if info.id === "imdb" && app.settings.imdb_cast && !catalog.installed.cast}<p class="dim">{c.castHint}</p>{/if}
    {:else}
      <p>{c.offer(types)}</p>
    {/if}

    {#if info.id === "imdb"}
      <label class="check">
        <input type="checkbox" checked={app.settings.imdb_cast} disabled={!!job} onchange={(e) => void castChanged(e.currentTarget.checked)} />
        {c.cast(c.castSize)}
      </label>
      <p class="dim hint">{c.terms}</p>
      {#if info.credit}<p class="dim hint">{info.credit.text}</p>{/if}
    {/if}

    <div class="acts">
      {#if job}
        <button class="btn" aria-disabled={job.step === "stopping" || undefined} onclick={stop}>{c.stop}</button>
      {:else}
        {#if catalog.installed}
          {#if info.id !== "manami"}<button class="btn" disabled={!on} onclick={download}>{c.update}</button>{/if}
        {:else}
          <button class="btn" disabled={!on} onclick={download}>{catalog.partial_bytes ? c.resume(sizeText(catalog.partial_bytes), sizeText(catalog.download_bytes)) : c.download(sizeText(catalog.download_bytes))}</button>
        {/if}
        <!-- What is on disk can go too when the Catalog was never finished: a half download, or a job that failed. -->
        {#if catalog.installed || catalog.on_disk || catalog.problem}<button class="btn" onclick={() => sure?.show()}>{c.delete}</button>{/if}
      {/if}
    </div>
    {#if !job && !catalog.installed}<p class="dim hint">{c.need(sizeUp(catalog.need_bytes))}</p>{/if}
    {#if !on && !job}<p class="dim hint">{c.off(info.name)}</p>{/if}
    <p class="said" class:err={!!(refused || catalog.problem)} role="status">{status}</p>
  </section>
  <Confirm bind:this={sure} title={c.deleteTitle(info.name)} text={catalog.installed ? c.deleteText(types) : c.deleteLeftovers(info.name)} yes={c.delete} onyes={remove} />
{/if}

<style>
  section{padding-top:18px;border-top:1px solid var(--line)}
  h3{font:600 16px/1.3 var(--num);margin:0 0 10px}
  .bar{height:8px;border-radius:4px;background:var(--raise);border:1px solid var(--line);overflow:hidden;max-width:440px;margin:6px 0}
  .bar span{display:block;height:100%;background:var(--dim);transition:width .3s}
  .bar .wait{width:40%;animation:slide 1.4s ease-in-out infinite alternate}
  @keyframes slide{from{margin-left:0}to{margin-left:60%}}
  @media (prefers-reduced-motion:reduce){.bar .wait{animation:none;width:100%;opacity:.5}.bar span{transition:none}}
  .check{display:flex;gap:9px;align-items:center;margin-top:12px;font-weight:600}
  .check input{accent-color:var(--ink);width:17px;height:17px;margin:0}
  .hint{margin-top:4px;font-size:.92em;max-width:70ch}
  .acts{display:flex;flex-wrap:wrap;gap:8px;margin-top:12px}
  .said{margin-top:6px}
  .said:empty{position:absolute}
  .err{color:#e5604f}
  :global([data-theme=light]) .err{color:#b02a1a}
</style>
