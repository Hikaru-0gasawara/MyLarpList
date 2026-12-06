<script lang="ts">
  import { formatScore } from "../../lib/score";
  import { groupRows, type Order } from "../../lib/stats";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { tierOf } from "../../lib/tier";
  import type { Stats } from "../../lib/types";
  import Mark from "./Mark.svelte";
  import Panel from "./Panel.svelte";

  let { stats }: { stats: Stats } = $props();
  const x = t.stats.scores;
  const KINDS = Object.entries(x.groups) as [keyof Stats["groups"], string][];
  const ORDERS = Object.entries(x.orders) as [Order, string][];
  let kind = $state<keyof Stats["groups"]>("topics");
  let order = $state<Order>("high");
  const rows = $derived(groupRows(stats.groups[kind], order));
  const fmt = (v: number) => formatScore(Math.round(v), app.settings.score_format);
  const label = (name: string) => (kind === "types" ? ((t.types as Record<string, { many: string }>)[name]?.many ?? name) : name);
</script>

<Panel title={x.title} hint={x.hint} summary={rows.length ? x.summary(rows.length, label(rows[0].name), fmt(rows[0].average)) : x.none}>
  <div class="tools">
    <label><span class="dim">{x.by}</span>
      <select bind:value={kind}>{#each KINDS as [key, name] (key)}<option value={key}>{name}</option>{/each}</select>
    </label>
    <label><span class="dim">{x.order}</span>
      <select bind:value={order}>{#each ORDERS as [key, name] (key)}<option value={key}>{name}</option>{/each}</select>
    </label>
  </div>
  {#if rows.length}
    <ul>
      {#each rows as r (r.name)}
        <li>
          <Mark label={x.tip(label(r.name), r.scores.length, fmt(r.average))} class="row"><span class="name">{label(r.name)}</span></Mark>
          <span class="axis">
            {#each r.scores as score, i (i)}
              <Mark label={x.mark(label(r.name), formatScore(score, app.settings.score_format) + (tierOf(score, app.settings) ? `, ${tierOf(score, app.settings)?.name}` : ""))} focusable={false} color={tierOf(score, app.settings)?.color} at={score} class="dot" />
            {/each}
          </span>
          <b>{fmt(r.average)}</b>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="dim">{x.none}</p>
  {/if}
</Panel>

<style>
  .tools{display:flex;gap:16px;flex-wrap:wrap;margin-bottom:12px}
  label{display:grid;gap:3px;font-size:.86em}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  li{display:grid;grid-template-columns:minmax(90px,170px) minmax(0,1fr) 5ch;gap:12px;align-items:center}
  li :global(.row){display:block;border-radius:4px}
  .name{overflow-wrap:anywhere}
  .axis{position:relative;height:16px;border-bottom:1px solid var(--line)}
  .axis :global(.dot){position:absolute;top:3px;width:10px;height:10px;margin-left:-5px;border-radius:50%;background:var(--c,var(--dim));box-shadow:0 0 0 2px var(--panel)}
  b{text-align:right;font-variant-numeric:tabular-nums}
</style>
