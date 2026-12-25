<script lang="ts">
  import { formatDay, formatTime } from "../dates";
  import type { Answer } from "../discover.svelte";
  import { app, say } from "../state.svelte";
  import { t } from "../strings";
  import Icon from "./Icon.svelte";

  // When the Sources were asked for what a part of Discover shows, what went wrong, and a button that asks again.
  let { answers, onagain }: { answers: (Answer<{ asked_at: string | null; problem: string | null }> | undefined)[]; onagain: () => unknown } = $props();

  const busy = $derived(answers.some((a) => a?.busy));
  const at = $derived(answers.flatMap((a) => a?.reply?.asked_at ?? []).sort()[0]); // the oldest: nothing shown is older
  const text = $derived(busy ? t.discover.asking : at ? t.discover.asked(formatDay(at.slice(0, 10), app.settings), formatTime(at.slice(11, 16), app.settings)) : "");
  const problems = $derived([...new Set(answers.flatMap((a) => a?.reply?.problem || []))]);

  let again = false; // the person asked: they hear how it ended
  function ask() {
    if (busy) return;
    again = true;
    onagain();
  }
  $effect(() => {
    if (busy || !again) return;
    again = false;
    say([...problems, text].join(" "));
  });
</script>

<div>
  <!-- Never disabled: a button that is off loses the focus. -->
  <button class="btn" aria-disabled={busy} onclick={ask}>{t.discover.refresh}</button>
  <p class="dim">{text}</p>
</div>
{#each problems as problem (problem)}<p class="problem"><Icon name="warning" />{problem} {t.discover.unaffected}</p>{/each}

<style>
  div{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px;min-height:2.4em}
  .problem{display:flex;gap:8px;margin-top:8px;max-width:75ch;overflow-wrap:anywhere}
  .problem :global(svg.ic){flex:none;width:1.2em;height:1.2em;margin-top:.12em}
</style>
