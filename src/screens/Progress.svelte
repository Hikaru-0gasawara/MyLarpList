<script lang="ts">
  import { untrack } from "svelte";
  import { onTypes } from "../lib/library";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import PlusOne from "../lib/parts/PlusOne.svelte";
  import { progressLines, type Order } from "../lib/progress";
  import { app, freshOrder, go, shownWorks } from "../lib/state.svelte";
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
    return untrack(() => new Map(progressLines(shownWorks(), "all", by).map((l, i) => [l.work.id, i])));
  });
  const lines = $derived(progressLines(shownWorks(), chosen, order).sort((a, b) => (place.get(a.work.id) ?? Infinity) - (place.get(b.work.id) ?? Infinity) || 0));
  const ORDERS = Object.entries(t.progress.orders) as [Order, string][];
</script>

<PageTitle name={t.pages.progress} count={lines.length || undefined} of={t.home.rows.in_progress.toLowerCase()} />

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
    {#each lines as { work, unit, done, total, soFar, percent, left } (work.id)}
      <li>
        <button class="row" data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
          <span class="art"><Cover {work} thumb /></span>
          <b>{work.title}</b>
          {#if total !== null && percent !== null && left !== null}
            <span class="nums">{soFar ? t.progress.ofSoFar(done, total) : t.progress.of(done, total)}</span>
            <span class="pct">{t.progress.percent(percent)}</span>
            <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
            <span class="dim">{unit ? t.progress.left(t.units[unit](left)) : ""}</span>
          {:else}
            <span class="nums">{soFar && total !== null ? t.progress.ofSoFar(done, total) : unit ? t.units[unit](done) : ""}</span>
            <span class="dim">{unit && work.media_type !== "game" ? t.progress.noTotal : ""}</span>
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
  </div>
{/if}

<style>
  .tools{display:flex;gap:16px;flex-wrap:wrap;margin-bottom:16px}
  label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  /* The last column is the room of the +1, kept in the lines without one too, so that the numbers line up: there it belongs to the button of the line. */
  li{display:grid;grid-template-columns:minmax(0,1fr) calc(2.5em + 10px);align-items:center;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  li:hover{background:var(--raise)}
  .row{display:grid;grid-template-columns:44px minmax(0,1fr) auto auto;grid-template-areas:"art title nums pct" "art bar bar left";gap:2px 14px;align-items:center;width:100%;text-align:left;padding:8px 12px 8px 8px;border:0;border-radius:inherit;background:none;color:var(--ink)}
  .row:only-child{grid-column:1/-1;padding-right:calc(2.5em + 22px)}
  .art{grid-area:art;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  b{grid-area:title;overflow-wrap:anywhere}
  .nums{grid-area:nums;font-variant-numeric:tabular-nums}
  .pct{grid-area:pct;font-variant-numeric:tabular-nums;color:var(--ink);min-width:3ch;text-align:right}
  .bar{grid-area:bar;height:4px;border-radius:2px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;background:var(--dim)}
  .dim{grid-area:left;text-align:right;font-size:.86em}
  /* No total: the number and the sentence sit on the two lines of the right side. */
  .row:not(:has(.bar)) .nums{grid-column:3/-1;grid-row:1;text-align:right}
  .row:not(:has(.bar)) .dim{grid-column:3/-1;grid-row:2}
  @media (max-width:720px){
    .row{grid-template-columns:44px minmax(0,1fr) auto;grid-template-areas:"art title pct" "art bar bar" "art nums left"}
  }
</style>
