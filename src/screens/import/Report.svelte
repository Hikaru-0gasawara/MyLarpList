<script lang="ts">
  import { imp } from "../../lib/importing.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import { SOURCE_CATALOG } from "../../lib/sources";
  import { go, openType } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { ImportReport } from "../../lib/types";
  import LeftList from "./LeftList.svelte";

  // What came of an import.
  let { report }: { report: ImportReport } = $props();
  const x = t.import;
  imp.seen = true;
  const idOf = (name: string) => SOURCE_CATALOG.find((s) => s.name === name)?.id;
</script>

<section class="panel">
  <h2>{x.done}</h2>
  <ul class="sums">
    <li><Icon name="check" />{x.added(report.added)}</li>
    {#if report.filled}<li><Icon name="check" />{x.filled(report.filled)}</li>{/if}
    {#if report.same}<li><Icon name="dash" />{x.same(report.same)}</li>{/if}
  </ul>
  <LeftList title={x.kept(report.kept.length)} all={report.kept} />
  <LeftList title={x.left(report.left.length)} all={report.left} />
  <LeftList title={x.unread(report.unread.length)} all={report.unread} />
  {#each report.waiting as [name, n] (name)}
    <div class="note"><Icon name="key" /><p>{x.waiting(x.works(n), name)}</p><button class="btn" onclick={() => go({ screen: "settings", tab: "sources", source: idOf(name) })}>{x.waitingOpen(name)}</button></div>
  {/each}
  {#if report.added && report.check_off}
    <div class="note"><Icon name="info" /><p>{x.checkOff}</p><button class="btn" onclick={() => go({ screen: "settings", tab: "sources" })}>{x.checkOpen}</button></div>
  {:else if report.added}
    <p>{x.soon}</p>
  {/if}
  <p class="dim path">{x.backup(report.backup)}</p>
  <div class="note">
    <button class="btn main" onclick={() => openType("all")}>{x.library}</button>
    <button class="btn" onclick={() => (imp.report = null)}>{x.anotherOne}</button>
  </div>
</section>

<style>
  .panel{display:grid;gap:14px;justify-items:start;margin-top:20px;max-width:820px}
  h2{margin:0}
  .sums{list-style:none;margin:0;padding:0;display:grid;gap:6px;font-size:1.08em}
  .sums li,.note{display:flex;flex-wrap:wrap;gap:8px 10px;align-items:center}
  .note p{flex:0 1 auto;max-width:62ch}
  .path{overflow-wrap:anywhere}
</style>
