<script lang="ts">
  import { tick } from "svelte";
  import { afterClose, roll, when as follow } from "../../lib/motion";
  import { percentOf } from "../../lib/progress";
  import { dailyText } from "../../lib/spent";
  import { app } from "../../lib/state.svelte";
  import { streakDays, timeOf, type Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { MediaType, Stats, WorkCard } from "../../lib/types";
  import Icon, { type IconName } from "../../lib/parts/Icon.svelte";
  import Average from "./Average.svelte";
  import Completion from "./Completion.svelte";
  import Daily from "./Daily.svelte";
  import Head from "./Head.svelte";
  import Streaks from "./Streaks.svelte";
  import TipBubble from "./TipBubble.svelte";

  // The numbers that are read first. Each is a button that opens a window with what is behind it, but the busiest day, which says all it has: the other days are in Activity trends.
  // `works`: every work of the `type` that is shown, whatever the time range. `range` is the name of the time range, `when` says it in a sentence, and `against` names the year before: "2025".
  let { stats, list, works, type, range, when, against }: { stats: Stats; list: Entry[]; works: WorkCard[]; type: MediaType | "all"; range: string; when: string; against: string } = $props();
  const id = $props.id();
  const n = $derived(stats.numbers);
  const s = t.stats.numbers;
  const dated = $derived(timeOf(list.filter((e) => e.days)));

  // `hue`: one of the colors of the charts, only to tell them apart at a glance. `hint`: what the window says under its name; without it, the number opens nothing.
  type Tile = { key: string; icon: IconName; hue: number; name: string; value: string; hint?: string };
  const tiles = $derived<Tile[]>([
    dated.minutes + dated.estimated ? { key: "daily", icon: "clock", hue: 6, name: s.daily, value: dailyText(dated, n.days, app.settings), hint: range } : { key: "daily", icon: "clock", hue: 6, name: s.daily, value: "–" },
    { key: "completion", icon: "check", hue: 3, name: s.completion, value: works.length ? s.percent(percentOf(works.filter((w) => w.status === "finished").length, works.length)) : "–", hint: works.length ? t.stats.completion.hint : undefined },
    { key: "average", icon: "star", hue: 4, name: s.average, value: n.average === null ? "–" : scoreText(Math.round(n.average), app.settings), hint: n.average === null ? undefined : range },
    { key: "busiest", icon: "calendar", hue: 1, name: s.busiest, value: n.busiest_weekday === null ? "–" : t.stats.when.weekdays[n.busiest_weekday] },
    { key: "streak", icon: "flame", hue: 2, name: s.streak, value: s.days(streakDays(n.streak.current)), hint: stats.streaks.length ? t.stats.streaks.hint : undefined },
  ]);

  let dialog = $state<HTMLDialogElement>();
  let open = $state<string | null>(null);
  const tile = $derived(tiles.find((x) => x.key === open));
  async function show(key: string) {
    open = key;
    await tick();
    dialog?.showModal();
  }
</script>

{#snippet inside(x: Tile)}
  <span class="badge" aria-hidden="true"><Icon name={x.icon} /></span>
  <span class="text"><span class="name dim">{x.name}{#if x.hint}<Icon name="right" />{/if}</span> <b {@attach follow(x.value, roll)}>{x.value}</b></span>
{/snippet}

<section aria-labelledby={id}>
  <h2 {id} class="sr">{s.title}</h2>
  <ul>
    {#each tiles as x (x.key)}
      <li style:--h="var(--s{x.hue})">
        {#if x.hint}<button class="tile" aria-haspopup="dialog" onclick={() => show(x.key)}>{@render inside(x)}</button>{:else}<div class="tile">{@render inside(x)}</div>{/if}
      </li>
    {/each}
  </ul>

  <dialog bind:this={dialog} aria-labelledby="{id}-t" onclose={(e) => afterClose(e, () => (open = null))} onclick={(e) => e.target === dialog && dialog?.close()}>
    {#if tile}
      <div class="in">
        <div class="top"><Head id="{id}-t" icon={tile.icon} hue={tile.hue} title={tile.name} hint={tile.hint ?? ""} /></div>
        {#if open === "daily"}<Daily {list} days={n.days} />
        {:else if open === "completion"}<Completion {works} {type} numbers={n} {when} {against} />
        {:else if open === "average"}<Average {stats} {works} {against} />
        {:else}<Streaks {stats} {range} />{/if}
        <button class="x" aria-label={s.close} title={s.close} onclick={() => dialog?.close()}><Icon name="close" /></button>
      </div>
      <!-- The one of the page is under this window. -->
      <TipBubble />
    {/if}
  </dialog>
</section>

<style>
  ul{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:12px}
  li{flex:1 1 190px;min-width:0;display:grid}
  .tile{display:grid;grid-template-columns:auto minmax(0,1fr);gap:12px;align-items:center;padding:12px 14px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);text-align:left}
  button.tile{transition:background .14s}
  button.tile:hover{background:color-mix(in srgb,var(--ink) 5%,var(--panel))}
  button.tile:active{background:color-mix(in srgb,var(--ink) 9%,var(--panel))}
  .badge{display:grid;place-items:center;width:2.7em;height:2.7em;border-radius:50%;color:color-mix(in srgb,var(--h) 84%,var(--ink));background:color-mix(in srgb,var(--h) 24%,transparent)}
  .badge :global(svg.ic){width:1.3em;height:1.3em;stroke-width:2}
  .text{display:grid;min-width:0}
  .name{display:flex;align-items:center;gap:2px;font-size:.93em}
  .name :global(svg.ic){width:1.1em;height:1.1em}
  b{font:700 1.3em/1.25 var(--num);letter-spacing:-.01em;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
  dialog{width:min(640px,calc(100vw - 40px));max-height:min(780px,calc(100vh - 60px));padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade);overflow:auto;overflow-wrap:anywhere}
  .in{position:relative;padding:22px 24px 24px}
  .top{padding-right:36px;margin-bottom:20px}
  /* What the four windows share: a number that is read first, what it says, and parts under it. */
  .in :global(.big){font:700 2.3em/1.1 var(--num);letter-spacing:-.02em;text-wrap:balance}
  .in :global(:is(.big,.big+p)+p){margin-top:6px}
  .in :global(h3){margin:26px 0 10px;font:600 1.07em/1.2 var(--num)}
  .x{position:absolute;right:12px;top:12px;display:grid;place-items:center;width:32px;height:32px;padding:0;border:0;border-radius:50%;background:none;color:var(--dim)}
  .x:hover{background:var(--raise);color:var(--ink)}
</style>
