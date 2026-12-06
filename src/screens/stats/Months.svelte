<script lang="ts">
  import { MONTHS } from "../../lib/dates";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText, tierOf } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";
  import { byStep, rove } from "./roving";
  import { tipOf } from "./tip.svelte";

  let { stats }: { stats: Stats } = $props();
  const m = t.stats.months;
  const name = (start: string) => (stats.by_year ? start.slice(0, 4) : `${MONTHS[Number(start.slice(5, 7)) - 1]} ${start.slice(2, 4)}`);
  const max = $derived(Math.max(1, ...stats.months.map((b) => Math.max(b.works.length, b.last_year))));
  // A block is as tall as the busiest column allows, but never taller than 18 or thinner than 4.
  const block = $derived(Math.max(4, Math.min(18, Math.floor(150 / max))));
  const best = $derived(stats.months.reduce((a, b) => (b.works.length > a.works.length ? b : a), stats.months[0]));
  const workText = (title: string, score: number | null) => `${title}: ${score === null ? m.unscored : scoreText(score, app.settings)}`;
  // A column is one mark: the arrows go from month to month, and its label has the count and the year before.
  let cur = $state(0);
</script>

<Panel title={m.title} hint={stats.by_year ? m.hintYears : m.hint} summary={m.summary(name(best.start), best.works.length)}>
  <div class="scroll">
    <div class="cols" role="group" aria-label={m.title} style:--block="{block}px" style:--max={max} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
      {#each stats.months as b, i (b.start)}
        <Mark label={m.bucket(name(b.start), b.works.length, b.last_year)} tab={i === Math.min(cur, stats.months.length - 1) ? 0 : -1} {i} class="col">
          <span class="stack">
            {#each b.works as [id, title, score], k (k)}
              {@const tier = tierOf(score, app.settings)}
              {@const text = workText(title, score)}
              <!-- For the pointer: the keyboard reads the column, and the work is one link away in the library. -->
              <button class="blk" class:none={score === null} style:--c={tier?.color} tabindex="-1" aria-hidden="true" onclick={() => go({ screen: "work", id })} {...tipOf(text)}></button>
            {/each}
            {#if b.last_year}<span class="lyw" style:bottom="calc({b.last_year} * (var(--block) + 2px))"><Mark label={m.lastYear(b.last_year)} tab={null} class="ly" /></span>{/if}
          </span>
          <span class="lbl dim">{name(b.start)}</span>
        </Mark>
      {/each}
    </div>
  </div>
</Panel>

<style>
  .scroll{overflow-x:auto;padding:3px 3px 6px}
  .cols{display:flex;gap:6px;align-items:flex-end;width:max-content;min-width:100%}
  .cols :global(.col){display:grid;gap:4px;justify-items:center;border-radius:4px}
  .stack{position:relative;display:flex;flex-direction:column-reverse;gap:2px;min-width:22px;min-height:calc(var(--max)*var(--block) + var(--max)*2px);justify-content:flex-start}
  .blk{display:block;width:22px;height:var(--block);padding:0;border:0;border-radius:3px;background:var(--c,transparent)}
  .blk.none{border:1px dashed var(--dim)}
  .lyw{position:absolute;left:-3px;right:-3px}
  .lyw :global(.ly){display:block;height:6px;border-top:2px solid var(--ink)}
  .lbl{font-size:.78em;white-space:nowrap}
</style>
