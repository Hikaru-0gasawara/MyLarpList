<script lang="ts">
  import { onTypes } from "../lib/library";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { progressLines, type Order } from "../lib/progress";
  import { app, go, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { MediaType } from "../lib/types";

  let type = $state<MediaType | "all">("all");
  let order = $state<Order>("closest");

  const types = $derived(onTypes(app.settings));
  // A type turned off while this page is open cannot stay chosen.
  const chosen = $derived(type === "all" || types.includes(type) ? type : "all");
  const lines = $derived(progressLines(shownWorks(), chosen, order));
  const ORDERS = Object.entries(t.progress.orders) as [Order, string][];
</script>

<h1>{t.pages.progress}</h1>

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
    <select bind:value={order}>
      {#each ORDERS as [key, name] (key)}<option value={key}>{name}</option>{/each}
    </select>
  </label>
</div>

{#if lines.length}
  <ul>
    {#each lines as { work, unit, done, total, soFar, percent, left } (work.id)}
      <li>
        <button data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
          <span class="art"><Cover {work} thumb /></span>
          <b>{work.title}</b>
          {#if total !== null && percent !== null && left !== null}
            <span class="nums">{soFar ? t.progress.ofSoFar(done, total) : t.progress.of(done, total)}</span>
            <span class="pct">{t.progress.percent(percent)}</span>
            <span class="bar" aria-hidden="true"><i style:width="{percent}%"></i></span>
            <span class="dim">{unit ? t.progress.left(t.units[unit](left)) : ""}</span>
          {:else}
            <span class="nums">{soFar && total !== null ? t.progress.ofSoFar(done, total) : unit ? t.units[unit](done) : done}</span>
            <span class="dim">{t.progress.noTotal}</span>
          {/if}
        </button>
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
  button{display:grid;grid-template-columns:44px minmax(0,1fr) auto auto;grid-template-areas:"art title nums pct" "art bar bar left";gap:2px 14px;align-items:center;width:100%;text-align:left;padding:8px 12px 8px 8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink)}
  button:hover{background:var(--raise)}
  .art{grid-area:art;aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  b{grid-area:title;overflow-wrap:anywhere}
  .nums{grid-area:nums;font-variant-numeric:tabular-nums}
  .pct{grid-area:pct;font-variant-numeric:tabular-nums;color:var(--accent);min-width:3ch;text-align:right}
  .bar{grid-area:bar;height:4px;border-radius:2px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;background:var(--accent)}
  .dim{grid-area:left;text-align:right;font-size:.86em}
  /* No total: the number and the sentence sit on the two lines of the right side. */
  button:not(:has(.bar)) .nums{grid-column:3/-1;grid-row:1;text-align:right}
  button:not(:has(.bar)) .dim{grid-column:3/-1;grid-row:2}
  @media (max-width:720px){
    button{grid-template-columns:44px minmax(0,1fr) auto;grid-template-areas:"art title pct" "art bar bar" "art nums left"}
  }
</style>
