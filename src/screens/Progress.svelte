<script lang="ts">
  import { untrack } from "svelte";
  import { onTypes } from "../lib/library";
  import { arrive, glide, leave, roll, when } from "../lib/motion";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import PlusOne from "../lib/parts/PlusOne.svelte";
  import { progressLines, timeLeft, type Line, type Order } from "../lib/progress";
  import { spentText } from "../lib/spent";
  import { app, freshOrder, go, openType, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType } from "../lib/types";

  let type = $state<MediaType | "all">("all");
  let order = $state<Order>("closest");

  const types = $derived(onTypes(app.settings));
  // A type turned off while this page is open cannot stay chosen.
  const chosen = $derived(type === "all" || types.includes(type) ? type : "all");
  // The place of each work is taken when the order is chosen: with a +1 its line must not move from under the pointer.
  const place = $derived.by(() => {
    const by = order;
    return untrack(() => new Map(progressLines(shownWorks(), "all", by, app.settings).map((l, i) => [l.work.id, i])));
  });
  const lines = $derived(progressLines(shownWorks(), chosen, order, app.settings).sort((a, b) => (place.get(a.work.id) ?? Infinity) - (place.get(b.work.id) ?? Infinity) || 0));
  /** "12 chapters left, about 60–90 min". Fewer than 60 minutes are already told by the unit of a movie. */
  const leftOf = (line: Line) => {
    if (!line.left) return t.home.allDone;
    const left = t.progress.left(t.units[line.unit!](line.left!));
    const time = line.unit === "minute" && line.left! < 60 ? null : timeLeft(line, app.settings);
    return time ? t.progress.timeLeft(left, spentText(time, app.settings)) : left;
  };
  const ORDERS = Object.entries(t.progress.orders) as [Order, string][];
</script>

<PageTitle name={t.pages.progress} />

<div class="tools">
  <label>
    <span>{t.progress.type}</span>
    <select bind:value={type}>
      <option value="all">{t.types.all.many}</option>
      {#each types as x (x)}<option value={x}>{t.types[x].many}</option>{/each}
    </select>
  </label>
  <label>
    <span>{t.progress.order}</span>
    <select bind:value={() => order, (by) => void freshOrder().then(() => (order = by))}>
      {#each ORDERS as [key, name] (key)}<option value={key}>{name}</option>{/each}
    </select>
  </label>
</div>

{#if lines.length}
  <ul>
    {#each lines as line (line.work.id)}
      {@const { work, unit, done, total, soFar, caught, percent, left } = line}
      <li in:arrive out:leave animate:glide>
        <button class="row" data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
          <span class="art"><Cover {work} thumb /></span>
          <b>{work.title}</b>
          {#if total !== null && percent !== null && left !== null}
            <span class="nums" {@attach when(done, roll)}>{soFar ? t.progress.ofSoFar(done, total) : t.progress.of(done, total)}</span>
            <span class="pct" {@attach when(percent, roll)}>{t.progress.percent(percent)}</span>
            <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
            <span class="dim">{unit ? leftOf(line) : ""}</span>
          {:else}
            <span class="nums" {@attach when(done, roll)}>{soFar && total !== null ? t.progress.ofSoFar(done, total) : unit ? t.units[unit](done) : ""}</span>
            <span class="dim">{caught ? t.progress.caughtUp : unit && work.media_type !== "game" ? t.progress.noTotal : ""}</span>
          {/if}
        </button>
        <PlusOne {work} />
      </li>
    {/each}
  </ul>
{:else}
  <div class="empty">
    <Icon name="progress" />
    <p>{chosen === "all" ? t.progress.empty : t.progress.emptyType}</p>
    {#if shownWorks().some((w) => chosen === "all" || w.media_type === chosen)}
      <button class="btn main" onclick={() => openType(chosen)}>{t.progress.fromList}</button>
    {:else}
      <button class="btn main" onclick={() => go({ screen: "discover", type: chosen })}>{t.library.addFirst}</button>
    {/if}
  </div>
{/if}

<style>
  .tools{display:flex;gap:16px;flex-wrap:wrap;margin-bottom:16px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  /* The last column is the room of the +1, kept in the lines without one too, so that the numbers line up: there it belongs to the button of the line. */
  li{display:grid;grid-template-columns:minmax(0,1fr) 5.9em;align-items:center;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  li:hover{background:var(--raise)}
  /* The right side has the same width in every line: the bars are to one scale, and the numbers under each other. */
  .row{display:grid;grid-template-columns:44px minmax(0,1fr) 12em 3.2em;grid-template-areas:"art title nums pct" "art bar left left";gap:2px 14px;align-items:center;width:100%;text-align:left;padding:8px 12px 8px 8px;border:0;border-radius:inherit;background:none;color:var(--ink)}
  .row:only-child{grid-column:1/-1;padding-right:calc(5.9em + 12px)}
  li>:global(.plus){justify-self:center}
  .art{grid-area:art;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  b{grid-area:title;overflow-wrap:anywhere}
  .nums{grid-area:nums;text-align:right;font-variant-numeric:tabular-nums}
  .pct{grid-area:pct;font-variant-numeric:tabular-nums;color:var(--ink);min-width:3ch;text-align:right}
  .bar{grid-area:bar;height:4px;border-radius:2px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;background:var(--dim)}
  .dim{grid-area:left;text-align:right;text-wrap:balance;font-size:.86em}
  /* The numbers and what is left have a width of their own, and never take it from the title. */
  @media (max-width:720px){
    .row{grid-template-columns:44px auto minmax(0,1fr) auto;grid-template-areas:"art title title pct" "art bar bar bar" "art nums left left"}
    .nums{white-space:nowrap;text-align:left}
  }
  /* No total: the number and the sentence sit on the two lines of the right side. */
  .row:not(:has(.bar)){grid-template-columns:44px minmax(0,1fr) auto;grid-template-areas:"art title nums" "art title left"}
  .row:not(:has(.bar)) .nums{text-align:right}
</style>
