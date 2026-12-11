<script lang="ts">
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { SectionKey } from "../../lib/work";
  import { set } from "./set";
</script>

<section class="panel">
  <p class="fixed">{t.settings.workHint}</p>
  <SlotList
    slots={app.settings.work_sections}
    name={(key) => t.work.sections[key as SectionKey]}
    keep={() => true}
    note={(key) => (key === "parts" || key === "links" ? t.settings.nothingYet : undefined)}
    onchange={(work_sections) => set({ work_sections })} />
</section>

<style>
  .fixed{max-width:560px;margin-bottom:14px;padding:8px 10px;border:1px dashed var(--line);border-radius:calc(var(--r)*.7);color:var(--dim)}
</style>
