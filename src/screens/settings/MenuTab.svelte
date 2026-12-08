<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../../lib/api";
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { sizeText } from "../../lib/sizes";
  import { SOURCE_CATALOG } from "../../lib/sources";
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

  // The Catalog offered when a type is turned from off to on; `said` is what the line says once it was answered.
  let offer = $state<{ id: string; text: string } | null>(null);
  let said = $state("");
  let line = $state<HTMLElement>();

  async function typesChanged(menu_types: Slot[]) {
    const turned = menu_types.filter((x) => x.shown && !s.menu_types.find((o) => o.key === x.key)?.shown).map((x) => x.key);
    await set({ menu_types });
    if (!turned.length) return;
    offer = null;
    said = "";
    try {
      const [states, live] = await Promise.all([api.catalogsState(), api.sourcesState()]);
      const info = SOURCE_CATALOG.find((x) => states.some((c) => c.id === x.id && !c.installed) && live.some((l) => l.id === x.id && l.on) && !app.settings.catalogs_offered.includes(x.id) && x.types.some((k) => turned.includes(k)));
      if (!info) return;
      const names = info.types.filter((k) => menu_types.some((x) => x.key === k && x.shown)).map((k, i) => (i ? t.types[k].many.toLowerCase() : t.types[k].many));
      offer = { id: info.id, text: t.sources.catalog.offered(names.join(" and "), info.name, sizeText(states.find((c) => c.id === info.id)!.download_bytes)) };
    } catch {
      // the offer is a courtesy: when the Catalogs cannot be read, there is none
    }
  }

  async function answer(download: boolean) {
    const id = offer!.id;
    offer = null;
    await set({ catalogs_offered: [...app.settings.catalogs_offered, id] });
    if (download) said = await api.downloadCatalog(id).then(() => t.sources.catalog.started, sentence);
    await tick();
    line?.focus(); // the buttons are gone: the line takes the focus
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
      {#if offer}
        <p>{offer.text}</p>
        <button class="btn" onclick={() => answer(true)}>{t.sources.catalog.offerDownload}</button>
        <button class="btn" onclick={() => answer(false)}>{t.sources.catalog.notNow}</button>
      {:else if said}<p>{said}</p>{/if}
    </div>
  </div>
</section>

<style>
  .offer{grid-column:1/-1}
  .offer .btn{margin:4px 8px 0 0}
</style>
