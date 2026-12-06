<script lang="ts">
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { app } from "../../lib/state.svelte";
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
    <SlotList slots={s.menu_types} name={typeName} keep={aType} note={(key) => (BY_HAND.includes(key) ? t.settings.byHand : undefined)} onchange={(menu_types) => set({ menu_types })} />
  </div>
</section>
