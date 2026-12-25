<script lang="ts">
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { SectionKey } from "../../lib/work";
  import { set } from "./set";

  const uid = $props.id();
</script>

<section class="panel">
  <p class="fixed">{t.settings.workHint}</p>
  <SlotList
    slots={app.settings.work_sections}
    name={(key) => t.work.sections[key as SectionKey]}
    keep={() => true}
    onchange={(work_sections) => set({ work_sections })} />
  <div class="set">
    <span id="{uid}-r">{t.settings.readBy}</span>
    <div>
      <div class="seg" role="group" aria-labelledby="{uid}-r">
        {#each ["volumes", "chapters"] as const as by (by)}<button aria-pressed={app.settings.read_by === by} onclick={() => set({ read_by: by })}>{t.settings.readBys[by]}</button>{/each}
      </div>
      <p class="dim hint">{t.settings.readByHint}</p>
    </div>
  </div>
  <label class="switch">
    <input type="checkbox" role="switch" checked={app.settings.hide_unseen} aria-describedby="{uid}-h" onchange={(e) => void set({ hide_unseen: e.currentTarget.checked })} />
    {t.settings.hideUnseen}
  </label>
  <p class="dim hint" id="{uid}-h">{t.settings.hideUnseenHint}</p>
</section>

<style>
  .set,.switch{margin-top:18px}
  .hint{margin:6px 0 0;font-size:.86em}
  .fixed{max-width:560px;margin-bottom:14px;padding:8px 10px;border:1px dashed var(--line);border-radius:calc(var(--r)*.7);color:var(--dim)}
</style>
