<script lang="ts">
  import { coverUrl } from "../../lib/api";
  import { MONTHS } from "../../lib/dates";
  import Cover, { hueOf } from "../../lib/parts/Cover.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { app, go } from "../../lib/state.svelte";
  import { storyOf, type Chapter } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import { formatScore } from "../../lib/score";
  import type { Bucket, WorkCard } from "../../lib/types";
  import Covers from "./Covers.svelte";
  import Head from "./Head.svelte";

  // What stood out in each month: the one chosen is told large, and the others wait under it.
  let { months, works, byYear }: { months: Bucket[]; works: WorkCard[]; byYear: boolean } = $props();
  const id = $props.id();
  const x = t.stats.story;
  const chapters = $derived(storyOf(months, works));
  let choice = $state<string | null>(null);
  const now = $derived(chapters.find((c) => c.start === choice) ?? chapters[0]);
  let cur = $state<number | null>(null);
  const at = $derived(Math.min(cur ?? chapters.indexOf(now), chapters.length - 1)); // the one tab stop
  const month = (c: Chapter) => MONTHS[Number(c.start.slice(5, 7)) - 1];
  const when = (c: Chapter) => (byYear ? c.start.slice(0, 4) : `${month(c)} ${c.start.slice(0, 4)}`);
  const head = (c: Chapter) => x.heads[c.kind](c.kind === "back" ? t.types[c.name as "movie"].many.toLowerCase() : c.name, byYear);
  const said = (c: Chapter) => {
    const best = c.works[0];
    return [t.stats.finished(c.types, t.types), best.score !== null && c.n > 1 && x.best(best.title, formatScore(best.score, app.settings.score_format))].filter(Boolean).join(" ");
  };
</script>

{#if now}
  <section aria-labelledby={id}>
    <Head {id} icon="journal" hue={3} title={byYear ? x.titleYears : x.title} hint={byYear ? x.hintYears : x.hint} />
    <div class="now">
      <span class="blurback" style:--h={hueOf(now.works[0].title)} style:--img={now.works[0].cover && `url(${JSON.stringify(coverUrl(now.works[0].cover))})`}></span>
      <button class="art" aria-label={now.works[0].title} onclick={() => go({ screen: "work", id: now.works[0].id })}><Cover work={now.works[0]} /></button>
      <div class="text" aria-live="polite">
        <p class="when">{when(now)}</p>
        <h3>{head(now)}</h3>
        <p>{said(now)}</p>
        {#if now.works.length > 1}<Covers works={now.works.slice(1)} most={9} />{/if}
      </div>
    </div>
    {#if chapters.length > 1}
      <ul aria-label={byYear ? x.years : x.months} use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
        {#each chapters as c, i (c.start)}
          <li>
            <button data-i={i} tabindex={i === at ? 0 : -1} aria-pressed={c === now} aria-label={x.pick(when(c), head(c), c.n)} onclick={() => (choice = c.start)}>
              <Cover work={c.works[0]} thumb />
              <span class="label"><b>{byYear ? c.start.slice(0, 4) : month(c)}</b><span>{t.stats.works(c.n)}</span></span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .now{margin-top:14px;position:relative;isolation:isolate;overflow:hidden;display:grid;grid-template-columns:clamp(8em,18vw,12.5em) minmax(0,1fr);gap:clamp(16px,3vw,32px);align-items:center;padding:clamp(14px,2.4vw,26px);border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden;pointer-events:none}
  .art{display:block;aspect-ratio:2/3;padding:0;border:0;border-radius:calc(var(--r)*.8);overflow:hidden;background:var(--raise);box-shadow:var(--shade);transition:transform .16s var(--ease-out)}
  @media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference){.art:hover{transform:translateY(-3px)}}
  .text{display:grid;gap:12px;min-width:0}
  .when{justify-self:start;padding:3px 12px;border-radius:99px;background:color-mix(in srgb,var(--ink) 13%,transparent);font-size:.9em;font-weight:600}
  h3{font:600 clamp(1.5em,2.6vw,2.1em)/1.15 var(--num);overflow-wrap:anywhere;text-wrap:balance}
  ul{list-style:none;margin:12px 0 0;padding:4px;margin-inline:-4px;display:grid;grid-auto-flow:column;grid-auto-columns:minmax(8.2em,1fr);gap:10px;overflow-x:auto}
  li button{position:relative;display:block;width:100%;height:6.4em;padding:0;border:0;border-radius:calc(var(--r)*.7);overflow:hidden;background:var(--raise);text-align:left;opacity:.72;transition:opacity .14s}
  li button:hover,li button[aria-pressed=true]{opacity:1}
  li button[aria-pressed=true]{box-shadow:0 0 0 2px var(--ink)}
  li button:focus-visible{outline-offset:3px}
  /* White over a dark veil in every theme: the cover under it may be of any color. */
  .label{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:flex-end;padding:8px 10px;color:#fff;background:linear-gradient(#0003,#000d)}
  .label b{font:600 1.15em/1.2 var(--num)}
  .label span{font-size:max(12px,.82em)}
  @media (max-width:640px){.now{grid-template-columns:6.4em minmax(0,1fr);align-items:start}}
</style>
