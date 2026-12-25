<script module lang="ts">
  type View = "grid" | "wrapped" | "timeline" | "list";
  type What = "mine" | "public" | "both";
  // Kept from one work to the next, until the program closes.
  const seen = $state<{ view: View; what: What }>({ view: "grid", what: "mine" });
</script>

<script lang="ts">
  import { tick } from "svelte";
  import { formatDay } from "../../lib/dates";
  import { colorOf, KINDS } from "../../lib/library";
  import { columnsOf, countOf, gridMove, keyOfPart, mean, partsOf, placesOf, publicScore, seasonsOf, type Column } from "../../lib/parts";
  import Icon from "../../lib/parts/Icon.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { formatScore } from "../../lib/score";
  import { sourceName } from "../../lib/sources";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { inkOn, scoreText, tierOf } from "../../lib/tier";
  import type { Part, PartUnit, Work } from "../../lib/types";
  import ScoreChart from "../stats/ScoreChart.svelte";
  import TipBubble from "../stats/TipBubble.svelte";
  import { tip, tipOf } from "../stats/tip.svelte";
  import CountForm from "./CountForm.svelte";
  import PartEditor from "./PartEditor.svelte";

  // The pieces of a work with a score of their own, in four views. `onscore` and the others send the change and show the work that comes back.
  // `units`: what this type can be scored by, and `unit` the one on screen.
  let { work, units, unit, onunit, ondone, onscore, onreview, oncount }: {
    work: Work;
    units: PartUnit[];
    unit: PartUnit;
    onunit: (unit: PartUnit) => void;
    ondone: (done: number) => unknown;
    onscore: (p: Part, score: number | null) => Promise<unknown>;
    onreview: (p: Part, text: string) => Promise<unknown>;
    oncount: (season: number, count: number) => Promise<unknown>;
  } = $props();
  const uid = $props.id();
  const x = t.work.part;
  const VIEWS: View[] = ["grid", "wrapped", "timeline", "list"];

  // The ratings of a site that the person turned off are not there.
  // Nor the name of an episode that was never seen, when they ask for that: one seen in an earlier time keeps it, and a time that ended with no number saw them all.
  // One with a score or a review was seen, whatever the progress says: the specials have no place in it.
  const parts = $derived.by(() => {
    const all = partsOf(work, unit);
    const order = placesOf(work, all);
    const seen = app.settings.hide_unseen && unit === "episode" ? Math.max(0, ...work.passes.map((p) => p.done || (p.finished_on || work.status === "finished" ? Infinity : 0))) : Infinity;
    return all.map((p) => ({ ...p, rating: p.source && app.settings.ratings_off.includes(p.source) ? null : p.rating, title: p.score === null && !p.review.trim() && (order.get(keyOfPart(p)) ?? Infinity) > seen ? "" : p.title }));
  });
  const seasons = $derived(seasonsOf(parts));
  const many = $derived(seasons.length > 1);
  const columns = $derived(columnsOf(seasons));
  const rows = $derived(columns.reduce((a, c) => Math.max(a, c.parts[c.parts.length - 1].number - c.first + 1), 0));
  // Who gave the public ratings. Without one, there is only the person's score to show.
  const source = $derived(parts.find((p) => p.rating !== null)?.source ?? null);
  const what = $derived<What>(source ? seen.what : "mine");

  // How far the person is, as the progress of the work says it.
  const places = $derived(placesOf(work, parts));
  const done = $derived(work.passes.at(-1)?.done ?? 0);
  const isDone = (p: Part) => (places.get(keyOfPart(p)) ?? Infinity) <= done;
  const verb = $derived(t.verbs[KINDS[work.media_type].verb].done);

  // One is always chosen: until the person does it, the first without a score.
  const picks = $state<Partial<Record<PartUnit, string>>>({});
  const chosen = $derived(parts.find((p) => keyOfPart(p) === picks[unit]) ?? parts.find((p) => p.score === null) ?? parts[0]);
  const picked = $derived(chosen && keyOfPart(chosen));
  const at = $derived(parts.indexOf(chosen));
  const choose = (i: number) => (picks[unit] = keyOfPart(parts[i]));
  const place = $derived(places.get(picked));
  const listed = $derived(units[0] === "chapter" ? [...units].reverse() : units); // as the title names them, whatever the settings say
  let cur = $state(0);
  const stop = $derived(Math.min(cur, parts.length - 1));
  let editor = $state<HTMLElement>();
  let view = $state<HTMLElement>();

  const valueOf = (p: Part) => (what === "public" ? publicScore(p) : p.score);
  // The public speaks in tens, as it was given.
  const written = (v: number | null) => formatScore(v, what === "public" ? "ten" : app.settings.score_format);
  const average = (list: Part[]) => {
    const v = mean(list.map(valueOf));
    return v === null ? "–" : written(Math.round(v));
  };
  const nameOf = (p: Part) => (many ? x.inSeason(x.season(p.season), x.one[unit], p.number) : x.nth(x.one[unit], p.number));
  const says = (p: Part) =>
    [nameOf(p) + (p.title ? `: ${p.title}` : ""), x.mine(p.score === null ? t.score.none : scoreText(p.score, app.settings)), p.rating !== null && p.source && x.theirs(sourceName(p.source), x.outOfTen(p.rating)), isDone(p) && verb].filter(Boolean).join(". ");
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
    picks[unit] = key;
    await rate();
    // Under the grid on a narrow page, the panel may be out of sight.
    editor?.scrollIntoView?.({ block: "nearest" });
  }
  /** The score of the chosen one is ready to be typed. */
  async function rate() {
    await tick();
    editor?.querySelector<HTMLElement>(".plate")?.focus({ preventScroll: true });
  }
  /** Enter in the big score, or Esc with nothing to undo, goes back to where the next one is chosen. */
  function toView(e: KeyboardEvent) {
    if ((e.key !== "Enter" && e.key !== "Escape") || e.repeat || !(e.target as Element).matches(".plate:not([aria-invalid])")) return;
    e.preventDefault(); // else this Enter also presses the cell that takes the focus
    view?.querySelector<HTMLElement>("input,[data-i][aria-pressed=true]")?.focus();
    tip.text = ""; // it would say the score of before
  }
  /** By the keyboard the focus stays on the button, for the next press. */
  const walk = (e: MouseEvent, to: number) => parts[to] && (choose(to), e.detail && rate());

  const bySeason = $derived(work.media_type === "series" || work.media_type === "podcast");
  // The work itself, or a Source, already says how many there are. The volumes are the person's to correct: a Source can be behind.
  const asks = $derived((unit === "volume" || countOf(work, unit) === null) && !parts.some((p) => p.source));
</script>

{#snippet cell(p: Part, i: number, numbered: boolean, row?: number)}
  {@const v = valueOf(p)}
  {@const tier = tierOf(v, app.settings)}
  <button class="cell" class:none={v === null} class:done={isDone(p)} style:--c={colorOf(tier?.color)} style:--k={tier && inkOn(tier.color)} style:grid-row={row} data-i={i} tabindex={i === stop ? 0 : -1} aria-label={says(p)} aria-pressed={picked === keyOfPart(p)} onclick={() => pick(keyOfPart(p))} {...tipOf(says(p))}>
    {#if numbered}<small>{p.number}</small>{/if}
    <span>{written(v)}</span>
    {#if what === "both"}<em>{formatScore(publicScore(p), "ten")}</em>{/if}
  </button>
{/snippet}

<div class="head">
  <h2>{units.length > 1 ? x.both[listed[0]] : x.title[many ? "seasons" : unit]}</h2>
  {#if units.length > 1}
    <div class="seg" role="group" aria-label={x.by}>
      {#each listed as u (u)}<button aria-pressed={unit === u} onclick={() => (onunit(u), (cur = 0))}>{x.title[u]}</button>{/each}
    </div>
  {/if}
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
    <!-- svelte-ignore a11y_no_static_element_interactions -- the Enter that left the score, still held, would press the cell -->
    <div class="view" bind:this={view} onkeydown={(e) => e.repeat && e.key === "Enter" && e.preventDefault()}>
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
        <ScoreChart label={x.views.timeline} {dots} {lines} {ticks} {picked} onpick={(key) => pick(String(key))} stops={{ count: parts.length, at, label: x.choose[unit], text: says(chosen), onmove: choose, onpress: () => pick(picked) }} />
        {#if !dots.length}
          <p class="dim small">{x.noScores}</p>
        {:else if what === "both" && source}
          <p class="dim small">{x.bothHint(sourceName(source))}</p>
        {/if}
      {:else}
        <div class="list" role="group" aria-label={x.views.list} use:rove={{ move: byStep(0, 1), set: (i) => (cur = i) }}>
          {#each parts as p, i (keyOfPart(p))}
            <button class="row" data-i={i} tabindex={i === stop ? 0 : -1} aria-label={says(p)} aria-pressed={picked === keyOfPart(p)} onclick={() => pick(keyOfPart(p))}>
              <span class="dim num">{many ? `${x.shortSeason(p.season)} ${x.letter[unit]}${p.number}` : p.number}</span>
              <span class="name">{p.title || nameOf(p)}{#if p.review.trim()}<small class="dim">{p.review}</small>{/if}</span>
              {#if isDone(p)}<Icon name="check" />{/if}
              <span class="dim day">{p.aired_on ? formatDay(p.aired_on, app.settings) : ""}</span>
              {#if source}<span class="dim num">{formatScore(publicScore(p), "ten")}</span>{/if}
              <Plate score={p.score} settings={app.settings} />
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -- the key reaches the box from the score inside it -->
    <div class="side" bind:this={editor} onkeydown={toView}>
      <div class="nav">
        <!-- Off at an end only by name: a button that is really off would lose the focus. -->
        <button class="btn" aria-label={x.previous(x.one[unit])} aria-disabled={at === 0} onclick={(e) => walk(e, at - 1)}><Icon name="earlier" /></button>
        <!-- Not on its change: the list takes the focus back as it closes, and a letter typed on it changes it too. -->
        <select aria-label={x.choose[unit]} bind:value={() => at, choose} onclick={(e) => e.target instanceof HTMLOptionElement && rate()}>
          {#each parts as p, i (keyOfPart(p))}<option value={i}>{nameOf(p)}</option>{/each}
        </select>
        <button class="btn" aria-label={x.next(x.one[unit])} aria-disabled={at === parts.length - 1} onclick={(e) => walk(e, at + 1)}><Icon name="right" /></button>
      </div>
      <!-- The button that marks turns into its opposite under the pointer: the second click of a double-click does not count. -->
      {#key unit + picked}
        <PartEditor
          part={chosen}
          name={nameOf(chosen)}
          {verb}
          done={isDone(chosen)}
          onmark={place === undefined ? undefined : (e) => e.detail < 2 && ondone(isDone(chosen) ? place - 1 : place)}
          onscore={(p, v) => {
            picks[unit] = picked; // with a score, it is no longer the first without one
            return onscore(p, v);
          }}
          {onreview} />
      {/key}
    </div>
  </div>
{/if}

{#if asks}<CountForm {unit} seasons={bySeason} hint={parts.length ? undefined : x.empty[unit]} {oncount} />{/if}
<TipBubble />

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:10px 14px;margin-bottom:14px}
  h2{margin:0 auto 0 0}
  .body{display:grid;grid-template-columns:minmax(0,1fr) 340px;gap:18px;align-items:start}
  .near{grid-template-columns:minmax(0,max-content) minmax(340px,1fr);gap:26px} /* a few narrow columns: the panel takes what they leave */
  /* The line of scores reads from left to right: it takes the whole width, and the panel goes below it. */
  .wide{grid-template-columns:minmax(0,1fr)}
  .wide .side{position:static}
  .view,.side{min-width:0}
  .side{position:sticky;top:12px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  .nav{display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:8px;padding:12px 16px;border-bottom:1px solid var(--line)}
  .nav .btn{padding:0 9px}
  .nav select{min-width:0;font-weight:600}
  .small{font-size:.86em;margin:12px 0 0}

  .cell{position:relative;display:grid;place-content:center;justify-items:center;min-height:32px;padding:2px 4px;border:0;border-radius:calc(var(--r)*.4);background:var(--c);color:var(--k);font:600 .95em/1.1 var(--num);font-variant-numeric:tabular-nums}
  .cell.none{background:var(--raise);color:var(--dim)}
  .cell.done::after{content:"";position:absolute;top:4px;right:4px;width:5px;height:5px;border-radius:50%;background:currentColor;opacity:.7}
  .cell:hover{filter:brightness(1.12)}
  .cell[aria-pressed=true]{outline:2px solid var(--ink);outline-offset:1px;z-index:1}
  .cell:focus-visible{outline:2px solid var(--accent);outline-offset:2px;z-index:1}
  .cell em{font:400 max(12px,.8em)/1.1 var(--num);opacity:.85}
  .cell small{font-size:max(12px,.72em);font-weight:400;opacity:.8}
  @media (forced-colors:active){.cell{forced-color-adjust:none}.cell[aria-pressed=true]{outline-color:CanvasText}.cell:focus-visible{outline:4px double CanvasText}}

  .scroll{overflow:auto;max-height:min(720px,80vh);padding:3px}
  .cols{display:flex;gap:4px;width:max-content}
  .col{min-width:3.1em;display:grid;gap:4px;grid-template-rows:1.7em repeat(var(--rows),minmax(32px,auto)) 1.9em;text-align:center}
  .names{min-width:0;position:sticky;left:-3px;z-index:2;padding:0 8px 0 3px;background:var(--bg);text-align:left;align-items:center}
  .names span{font-size:max(12px,.82em)}
  .top{font-size:.86em;white-space:nowrap}
  .avg{align-self:center;font:600 .95em/1 var(--num)}

  .wrapped{display:grid;gap:18px}
  .line{margin:0 0 6px}
  .tiles{display:grid;grid-template-columns:repeat(auto-fill,3.1em);gap:4px}
  .tiles .cell{min-height:44px}

  .list{display:grid;max-height:min(720px,80vh);overflow:auto;padding:3px}
  .row{display:flex;gap:14px;align-items:center;padding:8px 10px;border:0;border-bottom:1px solid var(--line);background:none;text-align:left}
  .row:hover,.row[aria-pressed=true]{background:var(--raise)}
  .row :global(.ic){color:var(--dim)}
  .num{flex:none;min-width:3.4em;font-variant-numeric:tabular-nums}
  .name{flex:1;min-width:0;overflow-wrap:anywhere}
  .name small{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .day{flex:none;font-size:.86em}

  @media (max-width:1000px){
    .body{grid-template-columns:minmax(0,1fr)}
    .side{position:static}
    .day{display:none}
  }
</style>
