<script lang="ts">
  import { coverUrl } from "../../lib/api";
  import { hueOf } from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import PersonSheet from "../../lib/parts/PersonSheet.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import Poster from "../../lib/parts/Poster.svelte";
  import PosterRow from "../../lib/parts/PosterRow.svelte";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { app } from "../../lib/state.svelte";
  import { featuredOf, leadersOf, type Entry, type Leader, type LeaderBy } from "../../lib/stats";
  import { t } from "../../lib/strings";
  import { formatScore } from "../../lib/score";
  import type { Job, Talent } from "../../lib/types";
  import Head from "./Head.svelte";
  import Panel from "./Panel.svelte";
  import Ranks from "./Ranks.svelte";
  import Seg from "./Seg.svelte";

  // Who made and who is in what the person saw, read and played: the leaders of each job, one of them large, and the works with that one.
  let { people, list }: { people: Talent[]; list: Entry[] } = $props();
  const id = $props.id();
  const x = t.stats.people;
  const keyOf = (p: Pick<Talent, "job" | "name">) => `${p.job}/${p.name}`;
  const first = $derived(featuredOf(people, list));
  const jobs = $derived((Object.entries(x.jobs) as [Job, string][]).filter(([job]) => leadersOf(people, list, job, "works", 1).length));
  let jobChoice = $state<Job | null>(null);
  let by = $state<LeaderBy>("works");
  let choice = $state<string | null>(null);
  const job = $derived(jobs.some(([key]) => key === jobChoice) ? jobChoice! : (first?.job ?? jobs[0]?.[0]));
  const leaders = $derived(job ? leadersOf(people, list, job, by) : []);
  // One chosen in a job stays while that job is on screen. With no score in the whole job the list is empty, and the one with most works stays large.
  const who = $derived(leaders.find((p) => keyOf(p) === choice) ?? (first && (!jobChoice || first.job === job) ? first : leaders[0]) ?? (job ? leadersOf(people, list, job, "works", 1)[0] : null) ?? null);
  const most = $derived(Math.max(1, ...leaders.map((p) => p.cards.length)));
  const ranks = $derived(
    leaders.map((p) => ({ key: keyOf(p), title: p.name, note: by === "works" ? (p.cards[0]?.title ?? "") : t.stats.works(p.cards.length), value: by === "works" ? t.stats.works(p.cards.length) : formatScore(Math.round(p.mean!), app.settings.score_format), part: by === "works" ? (100 * p.cards.length) / most : p.mean!, item: p })),
  );
  let sheet: PersonSheet;
</script>

{#snippet face(p: Leader)}<Thumb source={p.source ?? ""} url={p.photo}><span class="mark" aria-hidden="true">{t.person.initials(p.name)}</span></Thumb>{/snippet}

{#if who}
  <section aria-labelledby={id}>
    <Head {id} icon="person" hue={1} title={x.title} hint={x.about} />
    <div class="pair">
      <div class="panel star">
        <span class="photo">
          {#if !who.photo}<span class="blurback" style:--h={hueOf(who.cards[0].title)} style:--img={who.cards[0].cover && `url(${JSON.stringify(coverUrl(who.cards[0].cover))})`}></span>{/if}
          {@render face(who)}
        </span>
        <div class="text">
          <span class="dim">{x.one[who.job]}</span>
          <h3>{who.name}</h3>
          <p>{x.said(who.cards.length, who.cards[0].title)}</p>
          {#if who.mean !== null}<p class="mean"><Plate score={Math.round(who.mean)} settings={app.settings} /> {x.mean}</p>{/if}
          <button class="btn" aria-haspopup="dialog" onclick={() => sheet.show({ name: who.name, role: x.one[who.job], source: who.source, photo: who.photo })}><Icon name="person" />{x.open}</button>
        </div>
      </div>
      <Panel icon="trophy" hue={4} title={x.leaders} hint={x.hint[by]}>
        {#snippet tools()}<Seg label={x.order} options={Object.entries(x.by) as [LeaderBy, string][]} bind:value={by} />{/snippet}
        {#if jobs.length > 1}<div class="jobs"><Seg label={x.job} options={jobs} bind:value={() => job, (v) => ((jobChoice = v), (choice = null))} /></div>{/if}
        {#if ranks.length}
          <div class="two"><Ranks {ranks} pic={face} round current={keyOf(who)} onpick={(r) => (choice = r.key)} /></div>
        {:else}
          <p class="dim">{x.none}</p>
        {/if}
      </Panel>
    </div>
    <h3 class="sub">{x.works(who.name)}</h3>
    <PosterRow label={x.works(who.name)} items={who.cards} key={(w) => w.id}>
      {#snippet item(w, i, tab)}<Poster work={w} {i} {tab} />{/snippet}
    </PosterRow>
  </section>
{/if}
<PersonSheet bind:this={sheet!} />

<style>
  .pair{margin-top:14px;display:grid;grid-template-columns:minmax(260px,4fr) minmax(0,7fr);gap:12px}
  .star{display:grid;align-content:start;gap:16px}
  .photo{position:relative;isolation:isolate;display:block;aspect-ratio:4/5;max-height:19em;width:100%;border-radius:calc(var(--r)*.8);overflow:hidden;background:var(--raise)}
  .photo :global(img){object-position:50% 22%} /* a tall photo keeps its face */
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden}
  .photo .mark{font-size:4em;color:var(--ink)}
  .mark{display:grid;place-items:center;height:100%;font:600 1.05em/1 var(--num);color:var(--dim)}
  .text{display:grid;justify-items:start;gap:6px}
  h3{font:600 1.7em/1.15 var(--num);overflow-wrap:anywhere}
  .mean{display:flex;align-items:center;gap:9px}
  .text .btn{margin-top:6px}
  .jobs{margin-bottom:12px}
  .sub{margin:20px 0 10px;font-size:1.2em}
  .two :global(ol){grid-template-columns:repeat(auto-fit,minmax(min(100%,19em),1fr));column-gap:16px}
  @media (max-width:820px){.pair{grid-template-columns:minmax(0,1fr)}.star{grid-template-columns:9em minmax(0,1fr)}}
</style>
