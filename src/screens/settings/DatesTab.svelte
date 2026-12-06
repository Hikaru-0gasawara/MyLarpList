<script lang="ts">
  import { formatDay, today } from "../../lib/dates";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Clock, DateFormat } from "../../lib/types";
  import { set } from "./set";

  const uid = $props.id();
  const FORMATS = Object.entries(t.settings.dateFormats) as [DateFormat, string][];
  const CLOCKS = Object.entries(t.settings.clocks) as [Clock, string][];
  const s = $derived(app.settings);
</script>

<section class="panel">
  <div class="set">
    <span id="{uid}-format">{t.settings.dateFormat}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-format">
      {#each FORMATS as [date_format, name] (date_format)}
        <button aria-pressed={s.date_format === date_format} onclick={() => set({ date_format })}>
          <span>{name}</span> <i>{formatDay(today(), { ...s, date_format })}</i>
        </button>
      {/each}
    </div>

    <span id="{uid}-clock">{t.settings.clock}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-clock">
      {#each CLOCKS as [clock, name] (clock)}
        <button aria-pressed={s.clock === clock} onclick={() => set({ clock })}>{name}</button>
      {/each}
    </div>

    <span id="{uid}-week">{t.settings.weekStart}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-week">
      {#each t.stats.when.weekdays as name, week_start (week_start)}
        <button aria-pressed={s.week_start === week_start} onclick={() => set({ week_start })}>{name}</button>
      {/each}
    </div>
  </div>
</section>
