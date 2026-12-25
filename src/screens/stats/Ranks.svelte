<script lang="ts" generics="T">
  import type { Snippet } from "svelte";

  // What leads, from the first: a picture, a name, how much, and a bar for its part. `open`: the key of the one that `more` is drawn under, for a list whose lines open.
  type Rank = { key: string; title: string; note: string; value: string; part: number; item: T };
  let { ranks, pic, round = false, more, open, current, onpick }: { ranks: Rank[]; pic: Snippet<[T]>; round?: boolean; more?: Snippet<[T]>; open?: string | null; current?: string | null; onpick: (rank: Rank) => unknown } = $props();
</script>

<ol>
  {#each ranks as r, i (r.key)}
    <li>
      <button aria-expanded={more ? open === r.key : undefined} aria-pressed={current === undefined ? undefined : current === r.key} title={[r.title, r.note].filter(Boolean).join(" · ")} onclick={() => onpick(r)}>
        <span class="n dim">{i + 1}</span>
        <span class="pic" class:round>{@render pic(r.item)}</span>
        <span class="text"><b>{r.title}</b>{#if r.note}<small class="dim">{r.note}</small>{/if}</span>
        <span class="value">{r.value}</span>
        <span class="bar" aria-hidden="true"><i style:width="{Math.max(1, Math.min(100, r.part))}%"></i></span>
      </button>
      {#if more && open === r.key}<div class="more">{@render more(r.item)}</div>{/if}
    </li>
  {/each}
</ol>

<style>
  ol{list-style:none;margin:0 -8px;padding:0;display:grid;gap:2px}
  button{display:grid;grid-template-columns:1.2em 2.7em minmax(0,1fr) auto;grid-template-areas:"n pic text value" "n pic bar bar";gap:5px 12px;align-items:center;width:100%;padding:7px 8px;border:0;border-radius:calc(var(--r)*.6);background:none;text-align:left}
  button:hover,button[aria-pressed=true]{background:var(--raise)}
  .n{grid-area:n;font:600 1em/1 var(--num);text-align:right}
  .pic{grid-area:pic;display:block;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden;background:var(--raise)}
  .pic.round{aspect-ratio:1;border-radius:50%}
  .text{grid-area:text;align-self:end;display:grid;min-width:0}
  .text>*{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  small{font-size:.86em}
  .value{grid-area:value;align-self:end;font-weight:600;font-variant-numeric:tabular-nums}
  .bar{grid-area:bar;align-self:start;height:5px;border-radius:9px;background:color-mix(in srgb,var(--ink) 11%,transparent);overflow:hidden}
  .bar i{display:block;height:100%;border-radius:inherit;background:var(--ramp-3)}
  .more{padding:8px 8px 12px calc(1.2em + 20px)}
</style>
