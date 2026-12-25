<script lang="ts">
  import { colorOf } from "../../lib/library";
  import { formatScore } from "../../lib/score";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { inkOn, tierOf } from "../../lib/tier";
  import type { Stats, WorkCard } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";

  // How a series went, season after season. The ones that changed the most come first.
  let { seasons, works }: { seasons: Stats["seasons"]; works: WorkCard[] } = $props();
  const x = t.stats.seasons;
  const MOST = 8;
  const rows = $derived.by(() => {
    const of = new Map(works.map((w) => [w.id, w]));
    return seasons
      .flatMap(({ id, scores }) => {
        const work = of.get(id);
        const own = scores.filter(([season]) => season); // the specials are no step of the way
        return work ? [{ work, scores, gap: own.length > 1 ? own[own.length - 1][1] - own[0][1] : 0 }] : [];
      })
      .sort((a, b) => Math.abs(b.gap) - Math.abs(a.gap) || a.work.title.localeCompare(b.work.title));
  });
  const went = (gap: number) => x.went[gap > 5 ? "up" : gap < -5 ? "down" : "even"];
</script>

{#if rows.length}
  <Panel icon="series" hue={3} title={x.title} hint={x.hint}>
    <ul>
      {#each rows.slice(0, MOST) as { work, scores, gap } (work.id)}
        <li>
          <button class="name" onclick={() => go({ screen: "work", id: work.id })}>{work.title}</button>
          <span class="cells">
            {#each scores as [season, score] (season)}
              {@const color = colorOf(tierOf(score, app.settings)?.color)}
              {@const text = formatScore(score, app.settings.score_format)}
              <span style:--ink-on={color && inkOn(color)}><Mark label={x.season(season, text)} tab={null} {color} class="cell">{text}</Mark></span>
            {/each}
          </span>
          <span class="dim">{went(gap)}</span>
        </li>
      {/each}
    </ul>
    {#if rows.length > MOST}<p class="dim">{t.stats.more(rows.length - MOST)}</p>{/if}
  </Panel>
{/if}

<style>
  ul{list-style:none;margin:0;padding:0;display:grid;gap:10px}
  li{display:grid;grid-template-columns:minmax(90px,170px) minmax(0,1fr) auto;gap:12px;align-items:center}
  .name{padding:2px 0;border:0;background:none;text-align:left;overflow-wrap:anywhere;border-radius:4px}
  .name:hover{text-decoration:underline;text-underline-offset:3px}
  .cells{display:flex;flex-wrap:wrap;gap:3px}
  .cells :global(.cell){display:block;min-width:2.9em;padding:3px 6px;border-radius:4px;text-align:center;font-size:.86em;font-weight:600;font-variant-numeric:tabular-nums;background:var(--c,var(--raise));color:var(--ink-on,var(--ink))}
  .dim{font-size:.86em}
  p{margin:12px 0 0}
</style>
