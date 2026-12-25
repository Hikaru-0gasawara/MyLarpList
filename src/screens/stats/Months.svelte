<script lang="ts">
  import { MONTHS } from "../../lib/dates";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText, tierOf } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { tipOf } from "./tip.svelte";

  let { stats }: { stats: Stats } = $props();
  const m = t.stats.months;
  const name = (start: string) => (stats.by_year ? start.slice(0, 4) : `${MONTHS[Number(start.slice(5, 7)) - 1]} ${start.slice(2, 4)}`);
  const max = $derived(Math.max(1, ...stats.months.map((b) => Math.max(b.works.length, b.last_year))));
  // A block is as tall as the busiest column allows, but never taller than 18 or thinner than 4.
  const block = $derived(Math.max(4, Math.min(18, Math.floor(150 / max))));
  const best = $derived(stats.months.reduce((a, b) => (b.works.length > a.works.length ? b : a), stats.months[0]));
  const workText = (title: string, score: number | null) => `${title}, ${score === null ? m.unscored : scoreText(score, app.settings)}`;
  // A column is one mark: the arrows go from month to month, and its label has the count and the year before.
  let cur = $state(0);

  // The second level follows the picture: the works stack up from the month's name, so Up from the name goes into them, Up and Down
  // move along the stack, and Down from the lowest goes back to the name. Left and Right from a work go to the next column.
  // The columns themselves are handled by `rove`, which ignores what is not a column.
  function levels(node: HTMLElement) {
    const keydown = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      const col = el.closest<HTMLElement>(".col");
      if (!col) return;
      const blocks = [...col.querySelectorAll<HTMLElement>(".blk")];
      const head = col.querySelector<HTMLElement>("[data-i]");
      const at = blocks.indexOf(el);
      let to: HTMLElement | undefined;
      if (at < 0 && e.key === "ArrowUp") to = blocks[0];
      else if (at >= 0 && e.key === "ArrowUp") to = blocks[at + 1];
      else if (at >= 0 && e.key === "ArrowDown") to = at ? blocks[at - 1] : head ?? undefined;
      else if (at >= 0 && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
        const cols = [...node.querySelectorAll<HTMLElement>(".col")];
        to = cols[cols.indexOf(col) + (e.key === "ArrowLeft" ? -1 : 1)]?.querySelector<HTMLElement>("[data-i]") ?? undefined;
      }
      if (!to) return;
      e.preventDefault();
      to.focus();
    };
    node.addEventListener("keydown", keydown);
    return { destroy: () => node.removeEventListener("keydown", keydown) };
  }
</script>

<Panel icon="check" hue={6} title={m.title} hint={stats.by_year ? m.hintYears : m.hint} summary={m.summary(name(best.start), best.works.length)}>
  <div class="scroll">
    <div class="cols" role="group" aria-label={m.title} style:--block="{block}px" style:--max={max} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }} use:levels>
      {#each stats.months as b, i (b.start)}
        <div class="col">
          <span class="stack">
            {#each b.works as [id, title, score], k (k)}
              {@const tier = tierOf(score, app.settings)}
              {@const text = workText(title, score)}
              <button class="blk" class:none={score === null} style:--c={tier?.color} tabindex="-1" aria-label={text} onclick={() => go({ screen: "work", id })} {...tipOf(text)}></button>
            {/each}
            {#if b.last_year}<span class="lyw" style:bottom="calc({b.last_year} * (var(--block) + 2px))"><Mark label={m.lastYear(b.last_year)} tab={null} class="ly" /></span>{/if}
          </span>
          <Mark label={m.bucket(name(b.start), b.works.length, b.last_year)} tab={i === Math.min(cur, stats.months.length - 1) ? 0 : -1} {i} class="lbl dim">{name(b.start).replace(" ", "\n")}</Mark>
        </div>
      {/each}
    </div>
  </div>
</Panel>

<style>
  .scroll{overflow-x:auto;padding:3px 3px 6px}
  .cols{display:flex;justify-content:space-between;gap:6px;align-items:flex-end;width:max-content;min-width:100%}
  .col{display:grid;gap:4px;justify-items:center}
  .stack{position:relative;display:flex;flex-direction:column-reverse;gap:2px;min-width:22px;min-height:calc(var(--max)*var(--block) + var(--max)*2px);justify-content:flex-start}
  .blk{display:block;width:22px;height:var(--block);padding:0;border:0;border-radius:3px;background:var(--c,transparent)}
  .blk.none{border:1px dashed var(--dim)}
  @media (forced-colors:active){.blk:not(.none){forced-color-adjust:none;border:1px solid CanvasText;outline-color:CanvasText}}
  .lyw{position:absolute;left:-3px;right:-3px}
  .lyw :global(.ly){display:block;height:6px;border-top:2px solid var(--ink)}
  .col :global(.lbl){font-size:max(12px,.78em);text-align:center;line-height:1.25;white-space:pre;border-radius:4px;padding:0 3px} /* the year under the month: a year of columns fits half the page */
</style>
