<script lang="ts">
  import { untrack } from "svelte";
  import * as api from "../api";
  import { toHex } from "../color";
  import { colorOf } from "../library";
  import { fold, unfold } from "../motion";
  import { app, fail, inOrder, notify, refreshTags, refreshWorks, sentence } from "../state.svelte";
  import { t } from "../strings";
  import Confirm from "./Confirm.svelte";

  // The bar of the one tag that filters the library. The library draws it again for another tag.
  const { name }: { name: string } = $props();

  const uid = $props.id();
  const color = $derived(app.tags.find((x) => x.name === name)?.color ?? null);
  let newName = $state(untrack(() => name));
  let colorText = $state(untrack(() => color ?? ""));
  let colorError = $state("");
  let sure = $state<Confirm>();

  // With no colour the swatch shows the accent; nothing is saved until it is used.
  const swatch = $derived(toHex(colorText) ?? toHex(getComputedStyle(document.documentElement).getPropertyValue("--accent")) ?? "#000000");

  const withTags = (change: (tags: string[]) => string[]) => (app.filters = { ...app.filters, tags: change(app.filters.tags) });

  async function saveColor() {
    const text = colorText.trim().toLowerCase();
    if (text !== "" && !colorOf(text)) {
      colorError = t.tags.badColor;
      return;
    }
    try {
      await inOrder(() => api.setTagColor(name, text || null));
      colorError = "";
      colorText = text;
      await refreshTags();
    } catch (e) {
      colorError = sentence(e);
    }
  }

  async function rename() {
    const to = newName.trim();
    if (!to || to === name) return;
    try {
      await inOrder(() => api.renameTag(name, to));
    } catch (e) {
      return fail(e);
    }
    await Promise.all([refreshTags(), refreshWorks()]);
    withTags((tags) => tags.map((x) => (x === name ? to : x)));
    notify(t.tags.renamed(to));
  }

  async function remove() {
    try {
      await inOrder(() => api.deleteTag(name));
    } catch (e) {
      sure?.close();
      return fail(e);
    }
    sure?.close();
    await Promise.all([refreshTags(), refreshWorks()]);
    withTags((tags) => tags.filter((x) => x !== name));
    notify(t.tags.deleted(name));
  }
</script>

<div class="bar" in:unfold out:fold role="group" aria-label={t.tags.bar(name)}>
  <i class="dot" style:background={colorOf(color)}></i>
  <form onsubmit={(e) => (e.preventDefault(), rename())}>
    <input class="field" aria-label={t.tags.name} bind:value={newName} />
    <button class="btn" disabled={!newName.trim() || newName.trim() === name}>{t.tags.rename}</button>
  </form>
  <span class="cf">
    <label>
      {t.tags.color}
      <input class="field hex" placeholder={t.tags.colorHint} aria-invalid={colorError ? "true" : undefined} aria-describedby="{uid}-error" bind:value={colorText} onchange={saveColor} />
    </label>
    <input type="color" aria-label={t.tags.picker} value={swatch} onchange={(e) => ((colorText = e.currentTarget.value), void saveColor())} />
  </span>
  <button class="btn" onclick={() => sure?.show()}>{t.tags.delete}</button>
  <p class="err" role="alert" id="{uid}-error">{colorError}</p>
</div>
<Confirm bind:this={sure} title={t.tags.deleteTitle(name)} text={t.tags.deleteText} yes={t.tags.deleteYes} onyes={remove} />

<style>
  .bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin-bottom:18px;padding:10px 12px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  form,label{display:flex;align-items:center;gap:8px}
  label{color:var(--dim)}
  .cf{display:flex;align-items:center;gap:8px}
  [type=color]{width:38px;height:30px;padding:2px;border:1px solid var(--line);border-radius:calc(var(--r)*.5);background:var(--panel)}
  .hex{width:9.5em}
</style>
