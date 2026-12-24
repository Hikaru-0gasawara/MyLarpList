<script lang="ts">
  import { formatDay, today } from "../../lib/dates";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Clock, DateFormat, Settings } from "../../lib/types";
  import { set } from "./set";

  const uid = $props.id();
  const FORMATS = Object.entries(t.settings.dateFormats) as [DateFormat, string][];
  const CLOCKS = Object.entries(t.settings.clocks) as [Clock, string][];
  const DURATIONS = Object.entries(t.settings.durations) as [Settings["duration"], string][];
  type Guess = keyof typeof t.settings.guesses;
  const GUESSES: [Guess, number, number][] = [["words_per_page", 50, 1000], ["words_per_minute", 50, 1000], ["chapter_minutes", 1, 240], ["issue_minutes", 1, 240]];
  const s = $derived(app.settings);
  /** The field goes back to what Rust stored when the change was refused. A number that Rust cannot even hold is sent as the nearest it can, to be refused in words. */
  const setGuess = (key: Guess, input: HTMLInputElement) => set({ [key]: input.value ? Math.min(65535, Math.max(0, Math.round(Number(input.value)))) : s[key] }).then(() => (input.value = String(app.settings[key])));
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

    <span id="{uid}-duration">{t.settings.duration}</span>
    <div class="seg" role="group" aria-labelledby="{uid}-duration">
      {#each DURATIONS as [duration, name] (duration)}
        <button aria-pressed={s.duration === duration} onclick={() => set({ duration })}>{name}</button>
      {/each}
    </div>

    <span class="top" id="{uid}-guesses">{t.settings.estimates}</span>
    <div class="guesses" role="group" aria-labelledby="{uid}-guesses" aria-describedby="{uid}-gh">
      {#each GUESSES as [key, min, max] (key)}
        <label>{t.settings.guesses[key]}<input class="field" type="number" {min} {max} step="1" value={s[key]} onchange={(e) => setGuess(key, e.currentTarget)} /></label>
      {/each}
      <p class="dim" id="{uid}-gh">{t.settings.estimatesHint}</p>
    </div>
  </div>
</section>

<style>
  .guesses{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,15em),1fr));gap:10px 18px}
  label{display:grid;gap:3px;align-content:end;font-size:.86em;color:var(--dim)}
  input{width:100%;font-size:1.16em}
  p{grid-column:1/-1;font-size:.86em}
</style>
