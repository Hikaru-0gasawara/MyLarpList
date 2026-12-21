<script module lang="ts">
  type View = "grid" | "wrapped" | "timeline" | "list";
  type What = "mine" | "public" | "both";
  // Kept from one work to the next, until the program closes.
  const seen = $state<{ view: View; what: What }>({ view: "grid", what: "mine" });
</script>

<script lang="ts">
  import { tick } from "svelte";
  import { formatDay } from "../../lib/dates";
  import { colorOf } from "../../lib/library";
  import { columnsOf, gridMove, keyOfPart, mean, partsOf, publicScore, seasonsOf, totalCounts, type Column } from "../../lib/parts";
  import Plate from "../../lib/parts/Plate.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { formatScore } from "../../lib/score";
  import { sourceName } from "../../lib/sources";
  import { app, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { inkOn, scoreText, tierOf } from "../../lib/tier";
  import type { Part, PartUnit, Work } from "../../lib/types";
  import ScoreChart from "../stats/ScoreChart.svelte";
  import TipBubble from "../stats/TipBubble.svelte";
  import { tipOf } from "../stats/tip.svelte";
  import PartEditor from "./PartEditor.svelte";

  // The pieces of a work with a score of their own, in four views. `onscore` and the others send the change and show the work that comes back.
  let { work, unit, onscore, onreview, oncount }: {
    work: Work;
    unit: PartUnit;
    onscore: (p: Part, score: number | null) => Promise<unknown>;
    onreview: (p: Part, text: string) => Promise<unknown>;
    oncount: (season: number, count: number) => Promise<unknown>;
  } = $props();
  const uid = $props.id();
  const x = t.work.part;
  const VIEWS: View[] = ["grid", "wrapped", "timeline", "list"];

  const parts = $derived(partsOf(work, unit));
  const seasons = $derived(seasonsOf(parts));
  const many = $derived(seasons.length > 1);
  const columns = $derived(columnsOf(seasons));
  const rows = $derived(columns.reduce((a, c) => Math.max(a, c.parts[c.parts.length - 1].number - c.first + 1), 0));
  // Who gave the public ratings. Without one, there is only the person's score to show.
  const source = $derived(parts.find((p) => p.rating !== null)?.source ?? null);
  const what = $derived<What>(source ? seen.what : "mine");

  let picked = $state<string | null>(null);
  const chosen = $derived(parts.find((p) => keyOfPart(p) === picked));
  let cur = $state(0);
  const stop = $derived(Math.min(cur, parts.length - 1));
  let editor = $state<HTMLElement>();

  const valueOf = (p: Part) => (what === "public" ? publicScore(p) : p.score);
  // The public speaks in tens, as it was given.
  const written = (v: number | null) => formatScore(v, what === "public" ? "ten" : app.settings.score_format);
  const average = (list: Part[]) => {
    const v = mean(list.map(valueOf));
    return v === null ? "–" : written(Math.round(v));
  };
  const nameOf = (p: Part) => (many ? x.inSeason(x.season(p.season), x.one[unit], p.number) : x.nth(x.one[unit], p.number));
  const says = (p: Part) =>
    [nameOf(p) + (p.title ? `: ${p.title}` : ""), x.mine(p.score === null ? t.score.none : scoreText(p.score, app.settings)), p.rating !== null && p.source && x.theirs(sourceName(p.source), x.outOfTen(p.rating))].filter(Boolean).join(". ");
  const head = (c: Column) => (many ? x.shortSeason(c.season) : `${c.first}–${c.first + rows - 1}`);

  const dots = $derived(
    parts.flatMap((p, i) => {
      const score = valueOf(p);
      return score === null ? [] : [{ key: keyOfPart(p), x: placeOf(i), score, text: says(p) }];
    }),
  );
  function placeOf(i: number) {
    return parts.length > 1 ? (100 * i) / (parts.length - 1) : 50;
  }
  // A line for each season. Side by side, the dots are yours and the line is what the public gave.
  const lines = $derived.by(() => {
    let i = 0;
    return seasons.map((s) => s.parts.flatMap((p): [number, number][] => {
      const v = what === "both" ? publicScore(p) : valueOf(p);
      const at = placeOf(i++);
      return v === null ? [] : [[at, v]];
    })).filter((l) => l.length > 1);
  });
  const ticks = $derived.by(() => {
    let i = 0;
    const all = many ? seasons.map((s) => ({ at: (i += s.parts.length) - s.parts.length, text: x.shortSeason(s.season) })) : [0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(f * (parts.length - 1))).map((at) => ({ at, text: String(parts[at].number) }));
    // Names too near each other would run into one another.
    let last = -Infinity;
    return all.map((k) => ({ x: placeOf(k.at), text: k.text })).filter((k) => k.x - last >= 5 && ((last = k.x), true));
  });

  async function pick(key: string) {
    picked = key;
    await tick();
    // Under the grid on a narrow page, the panel may be out of sight.
    editor?.scrollIntoView?.({ block: "nearest" });
  }

  let season = $state(1);
  let count = $state<number | null>(null);
  let countError = $state("");
  const bySeason = $derived(work.media_type === "series" || work.media_type === "podcast");
  // The total of the work already says how many there are, or a Source does.
  const asks = $derived(!totalCounts(work, unit) && !parts.some((p) => p.source));

  async function saveCount(e: SubmitEvent) {
    e.preventDefault();
    if (count === null) return void (countError = x.badCount);
    try {
      await oncount(bySeason ? season : 1, count);
      countError = "";
      count = null;
    } catch (e) {
      countError = sentence(e);
    }
  }
</script>

{#snippet cell(p: Part, i: number, numbered: boolean, row?: number)}
  {@const v = valueOf(p)}
  {@const tier = tierOf(v, app.settings)}
  <button class="cell" class:none={v === null} style:--c={colorOf(tier?.color)} style:--k={tier && inkOn(tier.color)} style:grid-row={row} data-i={i} tabindex={i === stop ? 0 : -1} aria-label={says(p)} aria-pressed={picked === keyOfPart(p)} onclick={() => pick(keyOfPart(p))} {...tipOf(says(p))}>
    {#if numbered}<small>{p.number}</small>{/if}
    <span>{written(v)}</span>
    {#if what === "both"}<em>{formatScore(publicScore(p), "ten")}</em>{/if}
  </button>
{/snippet}

<div class="head">
  <h2>{x.title[many ? "seasons" : unit]}</h2>
  {#if parts.length}
    {#if source}
      <div class="seg" role="group" aria-label={x.what}>
        <button aria-pressed={what === "mine"} onclick={() => (seen.what = "mine")}>{x.myScores}</button>
        <button aria-pressed={what === "public"} onclick={() => (seen.what = "public")}>{sourceName(source)}</button>
        <button aria-pressed={what === "both"} onclick={() => (seen.what = "both")}>{x.sideBySide}</button>
      </div>
    {/if}
    <div class="seg" role="group" aria-label={x.view}>
      {#each VIEWS as v (v)}<button aria-pressed={seen.view === v} onclick={() => ((seen.view = v), (cur = 0))}>{x.views[v]}</button>{/each}
    </div>
  {/if}
</div>

{#if parts.length}
  <div class="body" class:near={seen.view === "grid"} class:wide={seen.view === "timeline"}>
    <div class="view">
      {#if seen.view === "grid"}
        <div class="scroll" role="group" aria-label={x.views.grid} use:rove={{ move: gridMove(columns), set: (i) => (cur = i) }}>
          <div class="cols" style:--rows={rows}>
            <div class="col names dim" aria-hidden="true">
              <span></span>
              {#each { length: rows } as _, r (r)}<span>{many ? `${x.letter[unit]}${r + 1}` : r + 1}</span>{/each}
              <span>{x.average}</span>
            </div>
            {#each columns as c, n (`${c.season}-${c.first}`)}
              {@const before = columns.slice(0, n).reduce((a, b) => a + b.parts.length, 0)}
              <div class="col">
                <span class="top dim">{head(c)}</span>
                {#each c.parts as p, i (p.number)}{@render cell(p, before + i, false, p.number - c.first + 2)}{/each}
                <span class="avg" style:grid-row={rows + 2}>{average(c.parts)}</span>
              </div>
            {/each}
          </div>
        </div>
      {:else if seen.view === "wrapped"}
        <div class="wrapped" role="group" aria-label={x.views.wrapped} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
          {#each seasons as s, n (s.season)}
            {@const before = seasons.slice(0, n).reduce((a, b) => a + b.parts.length, 0)}
            <div>
              <p class="line"><b>{many ? x.season(s.season) : x.all[unit](s.parts.length)}</b> <span class="dim">{x.averageOf(average(s.parts))}</span></p>
              <div class="tiles">{#each s.parts as p, i (p.number)}{@render cell(p, before + i, true)}{/each}</div>
            </div>
          {/each}
        </div>
      {:else if seen.view === "timeline"}
        {#if dots.length}
          <ScoreChart label={x.views.timeline} {dots} {lines} {ticks} picked={picked ?? ""} onpick={(key) => pick(String(key))} />
          {#if what === "both" && source}<p class="dim small">{x.bothHint(sourceName(source))}</p>{/if}
        {:else}
          <p class="dim">{x.noScores}</p>
        {/if}
      {:else}
        <div class="list" role="group" aria-label={x.views.list} use:rove={{ move: byStep(0, 1), set: (i) => (cur = i) }}>
          {#each parts as p, i (keyOfPart(p))}
            <button class="row" data-i={i} tabindex={i === stop ? 0 : -1} aria-label={says(p)} aria-pressed={picked === keyOfPart(p)} onclick={() => pick(keyOfPart(p))}>
              <span class="dim num">{many ? `${x.shortSeason(p.season)} ${x.letter[unit]}${p.number}` : p.number}</span>
              <span class="name">{p.title || nameOf(p)}{#if p.review.trim()}<small class="dim">{p.review}</small>{/if}</span>
              <span class="dim day">{p.aired_on ? formatDay(p.aired_on, app.settings) : ""}</span>
              {#if source}<span class="dim num">{formatScore(publicScore(p), "ten")}</span>{/if}
              <Plate score={p.score} settings={app.settings} />
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <div class="side" bind:this={editor}>
      {#if chosen}
        {#key picked}<PartEditor part={chosen} name={nameOf(chosen)} {onscore} {onreview} />{/key}
      {:else}
        <p class="dim hint">{x.choose[unit]}</p>
      {/if}
    </div>
  </div>
{/if}

{#if asks}
  {#if !parts.length}<p class="dim">{x.empty[unit]}</p>{/if}
  <form class="count" onsubmit={saveCount}>
    {#if bySeason}<label>{x.seasonField}<input class="field" type="number" min="0" max="9999" step="1" required bind:value={season} /></label>{/if}
    <label>{x.howMany[unit]}<input class="field" type="number" min="0" max="2000" step="1" required bind:value={count} aria-describedby="{uid}-c" /></label>
    <button class="btn">{x.save}</button>
    <p id="{uid}-c" class="err" role="status">{countError}</p>
  </form>
{/if}
<TipBubble />

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:10px 14px;margin-bottom:14px}
  h2{margin:0 auto 0 0}
  .body{display:grid;grid-template-columns:minmax(0,1fr) 340px;gap:18px;align-items:start}
  .near{grid-template-columns:minmax(0,max-content) 340px;gap:32px} /* a few narrow columns: the panel stays next to them */
  /* The line of scores reads from left to right: it takes the whole width, and the panel goes below it. */
  .wide{grid-template-columns:minmax(0,1fr)}
  .wide .side{position:static;max-width:640px}
  .view,.side{min-width:0}
  .side{position:sticky;top:12px}
  .hint{margin:0;padding:16px;border:1px dashed var(--line);border-radius:var(--r)}
  .small{font-size:.86em}

  .cell{position:relative;display:grid;place-content:center;justify-items:center;min-height:32px;padding:2px 4px;border:0;border-radius:calc(var(--r)*.4);background:var(--c);color:var(--k);font:600 .95em/1.1 var(--num);font-variant-numeric:tabular-nums}
  .cell.none{background:var(--raise);color:var(--dim)}
  .cell:hover{filter:brightness(1.12)}
  .cell[aria-pressed=true]{outline:2px solid var(--ink);outline-offset:1px;z-index:1}
  .cell:focus-visible{outline:2px solid var(--accent);outline-offset:2px;z-index:1}
  .cell em{font:400 .8em/1.1 var(--num);opacity:.85}
  .cell small{font-size:.72em;font-weight:400;opacity:.8}

  .scroll{overflow:auto;max-height:min(720px,80vh);padding:3px}
  .cols{display:flex;gap:4px;width:max-content}
  .col{min-width:3.1em;display:grid;gap:4px;grid-template-rows:1.7em repeat(var(--rows),minmax(32px,auto)) 1.9em;text-align:center}
  .names{min-width:0;position:sticky;left:-3px;z-index:2;padding:0 8px 0 3px;background:var(--bg);text-align:left;align-items:center}
  .names span{font-size:.82em}
  .top{font-size:.86em;white-space:nowrap}
  .avg{align-self:center;font:600 .95em/1 var(--num)}

  .wrapped{display:grid;gap:18px}
  .line{margin:0 0 6px}
  .tiles{display:grid;grid-template-columns:repeat(auto-fill,3.1em);gap:4px}
  .tiles .cell{min-height:44px}

  .list{display:grid;max-height:min(720px,80vh);overflow:auto;padding:3px}
  .row{display:flex;gap:14px;align-items:center;padding:8px 10px;border:0;border-bottom:1px solid var(--line);background:none;text-align:left}
  .row:hover,.row[aria-pressed=true]{background:var(--raise)}
  .num{flex:none;min-width:3.4em;font-variant-numeric:tabular-nums}
  .name{flex:1;min-width:0;overflow-wrap:anywhere}
  .name small{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .day{flex:none;font-size:.86em}

  .count{display:flex;flex-wrap:wrap;align-items:end;gap:8px 12px;margin-top:14px}
  .count label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  .count input{width:9em}
  .err{flex-basis:100%;margin:0;min-height:1.3em}

  @media (max-width:1000px){
    .body{grid-template-columns:minmax(0,1fr)}
    .side{position:static}
    .day{display:none}
  }
</style>
