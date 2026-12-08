<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { sizeText } from "../../lib/sizes";
  import { SOURCE_CATALOG, type SourceInfo } from "../../lib/sources";
  import { app, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Brand, Side, Slot } from "../../lib/types";
  import { set } from "./set";

  const uid = $props.id();
  const SIDES = Object.entries(t.settings.sides) as [Side, string][];
  const BRANDS = Object.entries(t.settings.brands) as [Brand, string][];
  // Types that no search finds yet: a work of these is added by hand.
  const BY_HAND = ["comic", "music", "game", "podcast", "audiobook", "board_game", "video"];
  const s = $derived(app.settings);

  const aPage = (slots: Slot[]) => slots.some((x) => x.shown);
  const aType = (slots: Slot[]) => slots.some((x) => x.shown && x.key !== "all");
  const typeName = (key: string) => t.types[key as keyof typeof t.types].many;

  // One line for each Catalog offered when a type is turned from off to on, each answered on its own; `said` is what the lines say once one was answered.
  let offers = $state<{ info: SourceInfo; size: string }[]>([]);
  let said = $state("");
  let line = $state<HTMLElement>();

  const on = (key: string) => s.menu_types.some((x) => x.key === key && x.shown);
  const offerText = (o: { info: SourceInfo; size: string }) =>
    t.sources.catalog.offered(o.info.types.filter(on).map((k, i) => (i ? t.types[k].many.toLowerCase() : t.types[k].many)).join(" and "), o.info.name, o.size);

  async function typesChanged(menu_types: Slot[]) {
    const turned = menu_types.filter((x) => x.shown && !s.menu_types.find((o) => o.key === x.key)?.shown).map((x) => x.key);
    await set({ menu_types });
    if (s.menu_types.some((x) => x.shown !== menu_types.find((o) => o.key === x.key)?.shown)) return; // the save was refused
    offers = offers.filter((o) => o.info.types.some(on)); // a line goes when none of its types is on
    if (!turned.length) return;
    said = "";
    try {
      const [states, live] = await Promise.all([api.catalogsState(), api.sourcesState()]);
      const fresh = SOURCE_CATALOG.filter((x) => x.types.some((k) => turned.includes(k)) && !offers.some((o) => o.info.id === x.id) && !app.settings.catalogs_offered.includes(x.id) && live.some((l) => l.id === x.id && l.on))
        .flatMap((info) => states.filter((c) => c.id === info.id && !c.installed && !c.job).map((c) => ({ info, size: sizeText(c.download_bytes) })));
      offers = [...offers, ...fresh.filter((f) => !offers.some((o) => o.info.id === f.info.id))];
    } catch {
      // the offer is a courtesy: when the Catalogs cannot be read, there is none
    }
  }

  async function answer(id: string, download: boolean) {
    const at = offers.findIndex((o) => o.info.id === id);
    offers = offers.filter((o) => o.info.id !== id);
    await set({ catalogs_offered: [...app.settings.catalogs_offered, id] });
    if (download) said = await api.downloadCatalog(id).then(() => t.sources.catalog.started, sentence);
    await tick();
    // The next line's first button (each follows its sentence), or the line itself when no buttons are left.
    const firsts = line?.querySelectorAll<HTMLElement>("p + button");
    (firsts?.[Math.min(at, firsts.length - 1)] ?? line)?.focus();
  }
</script>

<section class="panel">
  <div class="set">
    <span id="{uid}-side">{t.settings.side}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-side">
      {#each SIDES as [side, name] (side)}
        <button aria-pressed={s.menu_side === side} onclick={() => set({ menu_side: side })}>{name}</button>
      {/each}
    </div>

    <span id="{uid}-brand">{t.settings.brand}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-brand">
      {#each BRANDS as [brand, name] (brand)}
        <button aria-pressed={s.brand === brand} onclick={() => set({ brand })}>{name}</button>
      {/each}
    </div>

    <span class="top">{t.settings.menuPages}</span>
    <SlotList slots={s.menu_top} name={(key) => t.pages[key]} keep={aPage} onchange={(menu_top) => set({ menu_top })} />

    <span class="top">{t.settings.menuTypes}</span>
    <SlotList slots={s.menu_types} name={typeName} keep={aType} note={(key) => (BY_HAND.includes(key) ? t.settings.byHand : undefined)} onchange={typesChanged} />
    <div class="offer" role="status" tabindex="-1" bind:this={line}>
      {#each offers as o (o.info.id)}
        <p>{offerText(o)}</p>
        <button class="btn" onclick={() => answer(o.info.id, true)}>{t.sources.catalog.offerDownload}</button>
        <button class="btn" onclick={() => answer(o.info.id, false)}>{t.sources.catalog.notNow}</button>
      {/each}
      {#if said}<p>{said}</p>{/if}
    </div>
  </div>
</section>

<style>
  .offer{grid-column:1/-1}
  .offer .btn{margin:4px 8px 0 0}
</style>
