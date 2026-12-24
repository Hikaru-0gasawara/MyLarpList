<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import { openImport } from "../../lib/importing.svelte";
  import Confirm from "../../lib/parts/Confirm.svelte";
  import { TYPES } from "../../lib/library";
  import { app, drafts, dropWork, fail, inOrder, notify, refreshWorks, saveAll, start } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { MediaType } from "../../lib/types";

  const uid = $props.id();
  const folder = $derived(app.settings.backup_folder ?? api.backupsDir());

  let busy = $state(false); // a window of the system is open, or a copy is being made
  let restoreSure = $state<Confirm>();
  let restoreButton = $state<HTMLButtonElement>();
  let deleteSure = $state<Confirm>();
  let kind = $state<MediaType>(TYPES[0]);
  let typed = $state("");
  const many = $derived(t.types[kind].many);
  const count = $derived(app.works.filter((w) => w.media_type === kind).length);

  /** One at a time: a window of the system waits for the person, and a copy takes a while. */
  async function run(button: HTMLElement | undefined, act: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    try {
      await act();
    } catch (e) {
      fail(e);
    }
    busy = false;
    await tick();
    if (document.activeElement === document.body) button?.focus(); // a button that is off loses the focus
  }

  const changeFolder = () =>
    inOrder(async () => {
      const answer = await api.pickBackupFolder();
      if (answer) app.settings = answer;
    });

  const backUp = async () => notify(t.settings.backedUp(await inOrder(() => api.backupNow())));

  async function exportList() {
    const path = await inOrder(() => api.exportList());
    if (path) notify(t.settings.exported(path));
  }

  function restore() {
    restoreSure?.close();
    void run(restoreButton, async () => {
      await saveAll(); // the copy made before restoring has the reviews a refused save left behind; refused again, they go anyway
      const copy = await inOrder(async () => {
        const copy = await api.restoreList();
        if (copy) await start(); // in the line: a change clicked meanwhile is made on the restored list, not on the old one
        return copy;
      });
      if (copy) notify(t.settings.restored(copy)); // after: start() clears what was said
    });
  }

  const openFolder = () => api.openDataFolder();

  function askDelete() {
    typed = "";
    deleteSure?.show();
  }

  /** The copy is made by Rust before anything goes. Reviews that were waiting for those works go too. */
  async function deleteData() {
    deleteSure?.close();
    const [type, name] = [kind, many];
    const ids = app.works.filter((w) => w.media_type === type).map((w) => w.id);
    try {
      const [n, copy] = await inOrder(() => api.deleteType(type));
      app.codes = {}; // of Discover, which reads them again when it opens: to take thousands of works out of them one by one takes seconds
      for (const id of ids) {
        drafts.delete(id);
        dropWork(id);
      }
      await refreshWorks();
      notify(t.settings.typeDeleted(n, name, copy));
    } catch (e) {
      fail(e);
    }
  }
</script>

<section class="panel" aria-labelledby="{uid}-backup">
  <h2 id="{uid}-backup">{t.settings.backup}</h2>
  <div class="set">
    <span class="top">{t.settings.folder}</span>
    <div class="folder">
      <p class="path">{folder}</p>
      <p class="dim">{t.settings.daily}</p>
      <div class="acts">
        <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, changeFolder)}>{t.settings.changeFolder}</button>
        <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, backUp)}>{t.settings.backUp}</button>
      </div>
    </div>
    <span>{t.settings.dataFolder}</span>
    <div class="acts">
      <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, openFolder)}>{t.settings.openFolder}</button>
    </div>
    <span>{t.settings.list}</span>
    <div class="acts">
      <button class="btn" disabled={busy} onclick={(e) => run(e.currentTarget, exportList)}>{t.settings.export}</button>
      <button class="btn" disabled={busy} bind:this={restoreButton} onclick={() => restoreSure?.show()}>{t.settings.restore}</button>
    </div>
  </div>
</section>

<section class="panel">
  <h2>{t.import.title}</h2>
  <p class="dim about">{t.import.lead}</p>
  <button class="btn" onclick={() => openImport()}>{t.import.open}</button>
</section>

<section class="panel">
  <h2 id="{uid}-delete">{t.settings.deleteType}</h2>
  <div class="acts">
    <select aria-labelledby="{uid}-delete" bind:value={kind}>
      {#each TYPES as type (type)}<option value={type}>{t.types[type].many}</option>{/each}
    </select>
    <button class="btn" onclick={askDelete}>{t.settings.deleteTypeButton}</button>
  </div>
</section>

<Confirm bind:this={restoreSure} title={t.settings.restoreTitle} text={t.settings.restoreText} yes={t.settings.restore} onyes={restore} />
<Confirm bind:this={deleteSure} title={t.settings.deleteTypeTitle(many)} text={t.settings.deleteTypeText(count, many)} yes={t.settings.deleteTypeYes} yesOff={typed !== many} onyes={deleteData}>
  <input class="field typed" aria-label={t.settings.deleteTypeField} autocomplete="off" bind:value={typed} />
</Confirm>

<style>
  .panel+.panel{margin-top:16px}
  h2{font-size:17px;margin:0 0 16px}
  .folder{display:grid;gap:6px;min-width:0}
  .path{overflow-wrap:anywhere;font-weight:600}
  .acts{display:flex;flex-wrap:wrap;gap:8px}
  .folder .acts{margin-top:4px}
  .about{max-width:70ch;margin:-6px 0 12px}
  .typed{display:block;width:100%;margin-top:14px}
</style>
