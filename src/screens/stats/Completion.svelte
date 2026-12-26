<script lang="ts">
  import { tick } from "svelte";
  import { ofType, STATUSES, statusName, TYPES, workMeta } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import StateMark from "../../lib/parts/StateMark.svelte";
  import { amountOf, numbersOf, percentOf, type Line } from "../../lib/progress";
  import { go } from "../../lib/state.svelte";
  import { hueOfType } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import type { MediaType, Stats, Status, WorkCard } from "../../lib/types";

  // How much of the list is over, and title by title what is left. It is how things are now: only the line about what was finished is of the time range.
  let { works, type, numbers, when, against }: { works: WorkCard[]; type: MediaType | "all"; numbers: Stats["numbers"]; when: string; against: string } = $props();
  const x = t.stats.completion;
  const n = t.stats.numbers;
  const of = (list: WorkCard[], s: Status) => list.filter((w) => w.status === s).length;
  const statuses = $derived(STATUSES.map((s) => ({ s, n: of(works, s) })).filter((r) => r.n));
  const finished = $derived(of(works, "finished"));
  const gap = $derived(numbers.finished_before === null ? null : numbers.finished - numbers.finished_before);
  const types = $derived(
    (type === "all" ? TYPES : [type]).map((type) => ({ type, list: ofType(works, type) }))
      .filter((r) => r.list.length)
      .map((r) => ({ ...r, done: of(r.list, "finished") }))
      .sort((a, b) => b.list.length - a.list.length),
  );

  const STEP = 50; // thousands of covers at once would hold the window
  let open = $state<MediaType | null>(null);
  let most = $state(STEP);
  let box = $state<HTMLElement>();
  const toggle = (type: MediaType) => ([open, most] = [open === type ? null : type, STEP]);
  /** The button may go away with the last of them: the focus goes to the first that came. */
  async function more() {
    const from = most;
    most += STEP;
    await tick();
    box?.querySelectorAll<HTMLElement>(".row")[from]?.focus();
  }

  // What is going on first, the closest to its end before; the rest as the list has them, the last changed first.
  const FIRST: Status[] = ["in_progress", "planned", "finished", "dropped"];
  const linesOf = (list: WorkCard[]) =>
    list
      .map((work): Line => ({ work, ...numbersOf(work) }))
      .sort((a, b) => FIRST.indexOf(a.work.status) - FIRST.indexOf(b.work.status) || (a.work.status === "in_progress" ? (b.percent ?? -1) - (a.percent ?? -1) : 0));
  const goes = (l: Line) => l.work.status === "in_progress" || l.work.status === "planned";
  const left = (l: Line) => (!goes(l) || !l.unit ? "" : l.caught ? t.progress.caughtUp : l.left === null ? (l.done ? t.progress.noTotal : "") : t.progress.left(t.units[l.unit](l.left)));
  const said = (l: Line) => [statusName(l.work.status, l.work.media_type), l.unit && l.work.status !== "finished" && l.done ? amountOf(l) : ""].filter(Boolean).join(" · ");
</script>

{#snippet titles(list: WorkCard[])}
  <ul class="titles" bind:this={box}>
    {#each linesOf(list).slice(0, most) as l (l.work.id)}
      <li>
        <button class="row" title={workMeta(l.work)} onclick={() => go({ screen: "work", id: l.work.id })}>
          <span class="cover"><Cover work={l.work} thumb /></span>
          <span class="text">
            <b>{l.work.title}</b>
            <span class="dim"><StateMark status={l.work.status} type={l.work.media_type} /> {said(l)}</span>
            {#if l.work.status === "in_progress" && l.percent !== null}<span class="bar" aria-hidden="true"><i style:width="{l.percent}%"></i></span>{/if}
          </span>
          <span class="left dim">{left(l)}</span>
        </button>
      </li>
    {/each}
  </ul>
  {#if list.length > most}<button class="btn" onclick={more}>{x.more(Math.min(STEP, list.length - most))}</button>{/if}
{/snippet}

<p class="big">{n.percent(percentOf(finished, works.length))}</p>
<p>{x.of(finished, works.length)}</p>
{#if numbers.finished}<p class="dim">{x.finished(numbers.finished, when)}{#if gap !== null}, {n.change(Math.sign(gap), Math.abs(gap).toLocaleString("en-US"), against)}{/if}</p>{/if}

<!-- The names and the counts under it say the same. -->
<div class="stack" aria-hidden="true">{#each statuses as r (r.s)}<i style:flex-grow={r.n} style:background="var(--st-{r.s.replace("_", "-")})"></i>{/each}</div>
<ul class="legend">{#each statuses as r (r.s)}<li><StateMark status={r.s} />{t.status[r.s]} <b>{r.n.toLocaleString("en-US")}</b></li>{/each}</ul>

{#if types.length === 1}
  {@render titles(types[0].list)}
{:else}
  <p class="dim how">{x.types}</p>
  <ul class="types">
    {#each types as r (r.type)}
      <li style:--h={hueOfType(r.type)}>
        <button class="type" aria-expanded={open === r.type} onclick={() => toggle(r.type)}>
          <Icon name={r.type} />
          <span class="name"><b>{t.types[r.type].many}</b><span class="dim">{x.of(r.done, r.list.length)}</span></span>
          <b class="percent">{n.percent(percentOf(r.done, r.list.length))}</b>
          <Icon name={open === r.type ? "up" : "down"} />
          <span class="bar" aria-hidden="true"><i style:width="{(100 * r.done) / r.list.length}%"></i></span>
        </button>
        {#if open === r.type}{@render titles(r.list)}{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul{list-style:none;margin:0;padding:0}
  .stack{display:flex;gap:2px;height:14px;margin:18px 0 10px;border-radius:4px;overflow:hidden}
  .stack i{flex:1 1 0;min-width:3px}
  .legend{display:flex;flex-wrap:wrap;gap:6px 18px}
  .legend li{display:inline-flex;align-items:center;gap:7px}
  .legend b,.percent,.left{font-variant-numeric:tabular-nums}
  .how{margin:24px 0 8px}
  .types{display:grid;gap:8px}
  .types>li{border:1px solid var(--line);border-radius:calc(var(--r)*.75)}
  .type{display:grid;grid-template-columns:auto minmax(0,1fr) auto auto;gap:8px 12px;align-items:center;width:100%;padding:10px 14px 12px;border:0;border-radius:inherit;background:none;text-align:left}
  .type:hover,.row:hover{background:var(--raise)}
  .type>:global(svg.ic:first-child){width:1.5em;height:1.5em;color:color-mix(in srgb,var(--h) 84%,var(--ink))}
  .name{display:grid}
  .name .dim,.text .dim,.left{font-size:.86em}
  .percent{font:700 1.2em/1 var(--num)}
  .bar{display:block;height:5px;border-radius:9px;background:color-mix(in srgb,var(--ink) 11%,transparent);overflow:hidden}
  .bar i{display:block;height:100%;border-radius:inherit;background:var(--h,var(--ramp-3))}
  .type .bar{grid-column:1/-1}
  .titles{margin-top:16px}
  .types .titles{margin:0;padding:4px 6px 6px}
  .types .btn{margin:0 14px 12px}
  .row{display:grid;grid-template-columns:2.7em minmax(0,1fr) auto;gap:12px;align-items:center;width:100%;padding:6px 8px;border:0;border-radius:calc(var(--r)*.6);background:none;text-align:left}
  .cover{display:block;aspect-ratio:2/3;border-radius:calc(var(--r)*.35);overflow:hidden;background:var(--raise)}
  .text{display:grid;gap:3px;min-width:0}
  .left{max-width:11em;text-align:right}
</style>
