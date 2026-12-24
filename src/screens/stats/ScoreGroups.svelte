<script lang="ts">
  import { formatScore } from "../../lib/score";
  import { groupRows, type Order } from "../../lib/stats";
  import { app } from "../../lib/state.svelte";
  import { rove, type Move } from "../../lib/roving";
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
  // A decade is a number from Rust; the others already have their name.
  const source = $derived(kind === "decades" ? stats.groups.decades.map((d) => ({ name: String(d.decade), scores: d.scores })) : stats.groups[kind]);
  const rows = $derived(groupRows(source, order).map((r) => ({ ...r, scores: [...r.scores].sort((a, b) => a - b) })));
  const fmt = (v: number) => formatScore(Math.round(v), app.settings.score_format);
  const label = (name: string) => (kind === "types" ? ((t.types as Record<string, { many: string }>)[name]?.many ?? name) : kind === "decades" ? x.decade(Number(name)) : name);
  // Every dot is a mark, row after row. Left and right go along a row, up and down to the same place of another one.
  let cur = $state(0);
  const starts = $derived(rows.map((_, i) => rows.slice(0, i).reduce((a, r) => a + r.scores.length, 0)));
  const total = $derived(rows.reduce((a, r) => a + r.scores.length, 0));
  const move: Move = (key, from, n) => {
    const row = starts.filter((s) => s <= from).length - 1;
    const col = from - starts[row];
    const to = {
      ArrowLeft: col > 0 ? from - 1 : undefined,
      ArrowRight: col < rows[row].scores.length - 1 ? from + 1 : undefined,
      ArrowUp: row > 0 ? starts[row - 1] + Math.min(col, rows[row - 1].scores.length - 1) : undefined,
      ArrowDown: row < rows.length - 1 ? starts[row + 1] + Math.min(col, rows[row + 1].scores.length - 1) : undefined,
      Home: 0,
      End: n - 1,
    }[key as "Home"];
    return to === undefined || to === from ? null : to;
  };
</script>

<Panel icon="star" hue={4} title={x.title} hint={x.hint} summary={rows.length ? x.summary(rows.length, label(rows[0].name), fmt(rows[0].average)) : x.none}>
  <div class="tools">
    <label><span class="dim">{x.by}</span>
      <select bind:value={kind}>{#each KINDS as [key, name] (key)}<option value={key}>{name}</option>{/each}</select>
    </label>
    <label><span class="dim">{x.order}</span>
      <select bind:value={order}>{#each ORDERS as [key, name] (key)}<option value={key}>{name}</option>{/each}</select>
    </label>
  </div>
  {#if rows.length}
    <div role="group" aria-label={x.title} use:rove={{ move, set: (i) => (cur = i) }}>
    <ul>
      {#each rows as r, row (r.name)}
        <li>
          <span class="name">{label(r.name)}</span>
          <span class="axis">
            {#each r.scores as score, k (k)}
              <Mark label={x.mark(label(r.name), formatScore(score, app.settings.score_format) + (tierOf(score, app.settings) ? `, ${tierOf(score, app.settings)?.name}` : ""))} tab={starts[row] + k === Math.min(cur, total - 1) ? 0 : -1} i={starts[row] + k} color={tierOf(score, app.settings)?.color} at={score} class="dot" />
            {/each}
          </span>
          <b>{fmt(r.average)}</b>
        </li>
      {/each}
    </ul>
    </div>
  {:else}
    <p class="dim">{x.none}</p>
  {/if}
</Panel>

<style>
  .tools{display:flex;gap:16px;flex-wrap:wrap;margin-bottom:12px}
  label{display:grid;gap:3px;font-size:.86em}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  li{display:grid;grid-template-columns:minmax(90px,170px) minmax(0,1fr) 6ch;gap:12px;align-items:center}
  .name{overflow-wrap:anywhere}
  .axis{position:relative;height:16px;border-bottom:1px solid var(--line)}
  .axis :global(.dot){position:absolute;top:3px;width:10px;height:10px;margin-left:-5px;border-radius:50%;background:var(--c,var(--dim));box-shadow:0 0 0 2px var(--panel)}
  b{text-align:right;font-variant-numeric:tabular-nums}
</style>
