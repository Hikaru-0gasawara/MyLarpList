<script lang="ts">
  import Cover from "../../lib/parts/Cover.svelte";
  import { app, go } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { scoreText } from "../../lib/tier";
  import type { WorkCard } from "../../lib/types";
  import { tipOf } from "./tip.svelte";

  // A few works, small, each opening its page. `say`: what is told of each, in place of its title and score.
  let { works, most = 12, say }: { works: WorkCard[]; most?: number; say?: (w: WorkCard) => string } = $props();
  const text = (w: WorkCard) => (say ? say(w) : w.score === null ? w.title : t.stats.scores.mark(w.title, scoreText(w.score, app.settings)));
</script>

<ul>
  {#each works.slice(0, most) as w (w.id)}<li><button aria-label={text(w)} onclick={() => go({ screen: "work", id: w.id })} {...tipOf(text(w))}><Cover work={w} thumb /></button></li>{/each}
  {#if works.length > most}<li class="dim">{t.stats.more(works.length - most)}</li>{/if}
</ul>

<style>
  ul{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:8px;align-items:center}
  button{display:block;width:3.6em;aspect-ratio:2/3;padding:0;border:0;border-radius:calc(var(--r)*.45);overflow:hidden;background:var(--raise);box-shadow:var(--shade);transition:transform .16s var(--ease-out)}
  @media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference){button:hover{transform:translateY(-3px)}}
</style>
