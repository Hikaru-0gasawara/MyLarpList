<script lang="ts">
  import SlotList from "../../lib/parts/SlotList.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { set } from "./set";

  const uid = $props.id();
</script>

<section class="panel">
  <div class="set">
    <span class="top" id="{uid}-rows">{t.settings.homeRows}</span>
    <SlotList slots={app.settings.home_rows} name={(key) => t.home.rows[key]} keep={() => true} onchange={(home_rows) => set({ home_rows })} />
  </div>
</section>
