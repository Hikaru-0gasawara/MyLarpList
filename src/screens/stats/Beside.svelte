<script lang="ts">
  import { formatScore } from "../../lib/score";
  import { app } from "../../lib/state.svelte";
  import { besidePublic, type Beside, type Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import Bars from "./Bars.svelte";
  import Covers from "./Covers.svelte";
  import Panel from "./Panel.svelte";

  // The scores of the person beside the public ones: how often they agree, and where they are furthest apart.
  let { list }: { list: Entry[] } = $props();
  const x = t.stats.beside;
  const got = $derived(besidePublic(list.map((e) => e.work), app.settings.ratings_off));
  const rows = $derived([["more", got.more.length], ["same", got.same], ["less", got.less.length]].map(([key, n]) => ({ key: key as string, label: x[key as "more"], value: n as number, tip: x.tip(x[key as "more"], n as number) })));
  const n = $derived(got.more.length + got.same + got.less.length);
  const sides = $derived<[string, Beside[]][]>([[x.more, got.more], [x.less, got.less]]);
  const fmt = (v: number) => formatScore(v, app.settings.score_format);
</script>

{#if n}
  <Panel icon="person" hue={2} title={x.title} hint={x.hint} summary={x.summary(n)}>
    <Bars {rows} />
    {#if got.more.length || got.less.length}
      <div class="sides">
        {#each sides as [name, all] (name)}
          {#if all.length}
            <div>
              <h3>{name}</h3>
              <Covers works={all.map((b) => b.work)} most={5} say={(w) => x.work(w.title, fmt(w.score!), fmt(all.find((b) => b.work === w)!.they))} />
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </Panel>
{/if}

<style>
  .sides{display:flex;flex-wrap:wrap;gap:16px 28px;margin-top:18px}
  .sides>div{flex:1 1 15em;display:grid;gap:8px;align-content:start}
  h3{margin:0;font-size:.92em}
</style>
