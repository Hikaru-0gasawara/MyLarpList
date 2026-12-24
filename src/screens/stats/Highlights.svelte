<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import { KINDS } from "../../lib/library";
  import Cover from "../../lib/parts/Cover.svelte";
  import PersonSheet from "../../lib/parts/PersonSheet.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { app, go, openGroup } from "../../lib/state.svelte";
  import { featuredOf, topInterests, type Entry } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import Head from "./Head.svelte";
  import type { MediaType, Stats, WorkCard } from "../../lib/types";

  // The works, and what they have in common, that stand out: one tall cover for each, with what it is for.
  let { stats, list }: { stats: Stats; list: Entry[] } = $props();
  const id = $props.id();
  const h = t.stats.highlights;
  type Card = { key: string; name: string; title: string; note: string; work: WorkCard; score?: number | null; photo?: { source: string | null; url: string }; open: () => unknown };

  const cards = $derived.by(() => {
    const out: Card[] = [];
    for (const [key, name] of [["highest", h.highest], ["first", h.first], ["last", h.last], ["most_times", h.mostTimes], ["year_ago", h.yearAgo], ["lowest", h.lowest]] as const) {
      const x = stats.highlights[key];
      if (!x) continue;
      const note = x.times ? t.verbs[KINDS[x.work.media_type].verb].times(x.times) : x.on ? formatDay(x.on, app.settings) : "";
      out.push({ key, name, title: x.work.title, note, work: x.work, score: key === "highest" || key === "lowest" ? x.work.score : null, open: () => go({ screen: "work", id: x.work.id }) });
    }
    // One that is about several works shows a cover that is not here yet, when there is one.
    const shown = new Set(out.map((x) => x.work.id));
    const face = (works: WorkCard[]) => {
      const w = works.find((x) => !shown.has(x.id)) ?? works[0];
      shown.add(w.id);
      return w;
    };
    // What leads needs two works: one alone leads nothing.
    const lead = (by: "topics" | "makers" | "types") => topInterests(list, by, 2).filter((x) => x.works.length > 1);
    const [topic] = lead("topics");
    if (topic) out.push({ key: "topic", name: h.topic, title: topic.name, note: t.stats.works(topic.works.length), work: face(topic.works), open: () => openGroup({ topics: [topic.name] }) });
    const person = featuredOf(stats.people, list);
    if (person && person.cards.length > 1)
      out.push({ key: "person", name: t.stats.people.top(t.stats.people.one[person.job]), title: person.name, note: t.stats.works(person.cards.length), work: face(person.cards), photo: person.photo ? { source: person.source, url: person.photo } : undefined, open: () => sheet.show({ name: person.name, role: t.stats.people.one[person.job], source: person.source, photo: person.photo }) });
    const [maker] = lead("makers");
    if (maker && maker.name !== person?.name) out.push({ key: "maker", name: h.maker, title: maker.name, note: t.stats.works(maker.works.length), work: face(maker.works), open: () => sheet.show({ name: maker.name, source: null, photo: null }) });
    const types = topInterests(list, "types", 2);
    if (types.length > 1) out.push({ key: "type", name: h.type, title: t.types[types[0].name as MediaType].many, note: t.stats.works(types[0].works.length), work: face(types[0].works), open: () => openGroup({ type: types[0].name as MediaType }) });
    return out;
  });
  let sheet: PersonSheet;
</script>

{#if cards.length}
  <section aria-labelledby={id}>
    <Head {id} icon="sparkle" hue={5} title={h.title} hint={h.hint} />
    <PosterRow label={h.title} items={cards} key={(x) => x.key}>
      {#snippet item(x, i, tab)}
        <button data-i={i} tabindex={tab} onclick={x.open}>
          {#if x.photo}<Thumb source={x.photo.source ?? ""} url={x.photo.url}><Cover work={x.work} thumb /></Thumb>{:else}<Cover work={x.work} thumb />{/if}
          <span class="over">
            <span class="pill">{x.name}</span>
            <b>{x.title}</b>
            {#if x.note}<span class="note">{x.note}</span>{/if}
          </span>
          {#if x.score != null}<Plate score={x.score} settings={app.settings} />{/if}
        </button>
      {/snippet}
    </PosterRow>
  </section>
{/if}
<PersonSheet bind:this={sheet!} />

<style>
  section{--cover:clamp(158px,15.4vw,190px);display:grid;grid-template-columns:minmax(0,1fr);gap:14px}
  button{position:relative;display:block;width:100%;aspect-ratio:2/3;padding:0;border:0;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);text-align:left;transition:transform .16s var(--ease-out)}
  @media (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference){button:hover{transform:translateY(-3px)}}
  /* White over a dark veil in every theme: the cover under it may be of any color. */
  .over{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:flex-end;gap:3px;padding:12px;color:#fff;background:linear-gradient(#0000 34%,#000c 72%,#000e)}
  .pill{position:absolute;left:10px;top:10px;max-width:calc(100% - 20px);padding:3px 10px;border-radius:99px;background:#000b;font-size:max(12px,.82em);font-weight:600}
  b{font:600 1.15em/1.2 var(--num);display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;line-clamp:3;overflow:hidden;overflow-wrap:anywhere}
  .note{font-size:.86em}
  button :global(.plate){position:absolute;right:10px;top:44px;box-shadow:0 2px 8px #0009}
</style>
