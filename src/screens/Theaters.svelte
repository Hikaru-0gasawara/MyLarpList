<script lang="ts">
  import { tick, untrack } from "svelte";
  import { bookmark } from "../lib/adding";
  import * as api from "../lib/api";
  import { daysBetween, plus } from "../lib/calendar";
  import { formatDay } from "../lib/dates";
  import { workOf } from "../lib/discover.svelte";
  import { collator, fold, statusName } from "../lib/library";
  import AskedLine from "../lib/parts/AskedLine.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import LastDay from "../lib/parts/LastDay.svelte";
  import Thumb from "../lib/parts/Thumb.svelte";
  import { askPlaying, askReleased, comingFrom, nobody, ownCinemas, ownHere, playingIn, releasedOf } from "../lib/released.svelte";
  import { countryName } from "../lib/sources";
  import { app, fail, go, inOrder, keyOf, notify, refreshWorks, setSearch, shownWorks } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CalendarDates, Cinema, Out, Playing, WorkCard } from "../lib/types";
  import Where, { chosen, type Place } from "./theaters/Where.svelte";

  // The view of the Calendar with the movies in theaters and until when each one stays. It has nothing else, and the filters of the other views do not reach it.
  // With a city, the cinemas themselves say what they show; without one, a movie counts for some weeks after it opened in the country.
  let { now }: { now: string } = $props();
  const x = t.theaters;
  const uid = $props.id();
  /** How long a movie counts as in theaters when nobody says until when. */
  // shortcut: a guess, as no Source says that a movie left. One that stays longer shows once it has a last day, or a city.
  const WEEKS = 6;

  let heading = $state<HTMLElement>();
  let dates = $state.raw<CalendarDates | null>(null);
  const from = $derived(plus(now, -7 * WEEKS));
  const country = $derived(countryName(app.settings.watch_country));
  const city = $derived(app.settings.watch_country === "BR" ? app.settings.cinema_city : null);
  const answer = $derived(releasedOf("movie", from, now));
  const cinemas = $derived(city ? playingIn(city) : undefined);
  const local = $derived(cinemas?.reply?.until ? { ...cinemas.reply, until: cinemas.reply.until } : null);

  const read = () => Promise.all([ownCinemas(), inOrder(() => api.getCalendar(from, "2999-12-31")).then((got) => (dates = got))]).catch(fail);
  $effect(() => {
    void [from, app.checks, app.works];
    untrack(() => void read());
  });
  $effect(() => {
    const [first, last] = [from, now];
    void app.released; // emptied when the country changes
    untrack(() => askReleased(["movie"], first, last));
  });
  $effect(() => {
    const of = city;
    if (of) untrack(() => askPlaying(of));
  });
  function again() {
    askReleased(["movie"], from, now, true);
    if (city) askPlaying(city, true);
  }

  const all = $derived<Place[]>([...ownHere().map((c) => ({ id: `own-${c.id}`, name: c.name, chain: null, city: "", district: "", told: now, works: c.works })), ...(local?.cinemas ?? [])]);
  /** What was chosen, without what is of another place, or of a cinema that is gone. */
  const picks = $derived(app.settings.cinemas.filter((key) => all.some((c) => c.id === key || c.chain === key)));
  const going = $derived(chosen(all, picks));
  /** Only cinemas that the person wrote: nothing is there but what the person said. */
  const onlyOwn = $derived(picks.length > 0 && going.every((c) => c.works));

  /** A movie of the cinemas that the person goes to: where it is, how many of them it left, and the last day it was shown in one. */
  type At = { at: Cinema[]; left: number; last: string };
  type Show = At & { movie: Playing["movies"][number] };
  const shows = $derived.by(() => {
    const mine = new Map(going.map((c) => [c.id, c]));
    return (local?.movies ?? []).map((movie): Show => {
      const runs = movie.at.filter((r) => mine.has(r.cinema));
      return { movie, at: runs.filter((r) => !r.left).map((r) => mine.get(r.cinema)!).sort((a, b) => collator.compare(a.name, b.name)), left: runs.filter((r) => r.left).length, last: runs.map((r) => r.last).sort().at(-1) ?? "" };
    });
  });
  const plain = (title: string) => fold(title).replace(/[^\p{L}\p{N}]+/gu, " ").trim();
  const byTitle = $derived.by(() => {
    const all = new Map<string, Show[]>();
    for (const show of shows) for (const title of new Set([show.movie.title, show.movie.original ?? show.movie.title].map(plain))) all.set(title, [...(all.get(title) ?? []), show]);
    return all;
  });
  /** The cinemas know a movie by its name in Brazil and by the one of where it is from. A remake is not the old one: a movie is never newer than its register. */
  const showOf = (year: number | null, ...titles: (string | null)[]) => titles.flatMap((title) => (title && byTitle.get(plain(title))) || []).find((s) => year === null || s.movie.year === null || year <= s.movie.year + 1);

  // Those that only opened abroad are not in the theaters of here.
  const open = $derived(comingFrom([answer], true)[0].filter(({ out }) => out.kind === "work" && !!out.on && out.on <= now).map((c) => ({ ...c, show: showOf(c.out.year, c.out.original, c.out.title) })));
  /** Too new for the cinemas to have told of it. */
  const isFresh = (c: (typeof open)[number]) => !!local && !c.show?.at.length && c.out.on! > local.until;
  const strangers = $derived(onlyOwn ? [] : open.filter((c) => !c.work));
  const others = $derived(strangers.filter((c) => !local || c.show?.at.length).sort((a, b) => (b.show?.at.length ?? 0) - (a.show?.at.length ?? 0)));
  const fresh = $derived(strangers.filter(isFresh));
  /** The ones of the list. What leaves first comes first, and the ones that nobody knows go by how long they have been there. */
  const mine = $derived.by(() => {
    const last = new Map(dates?.theaters.map((d) => [d.work_id, d.on]));
    const day = new Map(dates?.releases.map((d) => [d.work_id, d.on]));
    for (const { out, work } of open) if (work) day.set(work.id, out.on!); // the day of here, which the work itself may not have
    const opened = new Map(open.flatMap((c) => (c.work ? [[c.work.id, c]] : [])));
    return shownWorks()
      .filter((w) => w.media_type === "movie" && w.status !== "dropped")
      .map((work) => {
        const told: At = opened.get(work.id)?.show ?? showOf(work.year, work.original_title, work.title) ?? { at: [], left: 0, last: "" };
        const own = going.filter((c) => c.works?.includes(work.id));
        return { work, opened: day.get(work.id) ?? null, last: last.get(work.id) ?? null, own, show: { ...told, at: [...own, ...told.at] } };
      })
      .filter((m) => {
        if (m.own.length || onlyOwn) return m.own.length > 0;
        const came = opened.get(m.work.id);
        // A cinema that showed it after the day that was written knows better.
        const back = !!m.show.at.length && m.show.last > (m.last ?? "");
        if (m.last && m.last < now) return back;
        return back || ((!!m.last || (!!came && (!local || isFresh(came)))) && (m.opened ?? now) <= now);
      })
      .sort((a, b) => (a.last ?? "9").localeCompare(b.last ?? "9") || (a.opened ?? "").localeCompare(b.opened ?? "") || collator.compare(a.work.title, b.work.title));
  });
  /** What the cinemas show and no other part has: without a page to open here. What the person dropped or hid is not brought back. */
  const unknown = $derived.by(() => {
    const known = new Set([
      ...(answer?.reply?.out ?? []).map((o) => showOf(o.year, o.original, o.title)),
      ...app.works.filter((w) => w.media_type === "movie").map((w) => showOf(w.year, w.original_title, w.title)),
    ]);
    return shows.filter((s) => s.at.length && !known.has(s)).sort((a, b) => b.at.length - a.at.length);
  });

  /** A row that moved or went away lost the focus. */
  async function refocus(id: number | undefined) {
    await tick();
    if (document.activeElement === document.body) (document.getElementById(`${uid}-${id}`) ?? heading)?.focus();
  }
  async function save(work: WorkCard, day: string | null, was: string | null) {
    await inOrder(() => api.setTheatersUntil(work.id, day));
    await read(); // before the field shows its day again
    void refreshWorks();
    if (day && day < now && !mine.some((m) => m.work.id === work.id)) notify(x.gone(work.title), () => save(work, was, day).catch(fail));
    await refocus(work.id);
  }
  /** It goes to the ones of the list, where its last day is written. */
  async function add(out: Out) {
    await bookmark(out);
    await refocus(workOf(out)?.id);
  }
  /** Some cinemas tell weeks later than the others: what is only known from them may be over. */
  const isLate = (c: Cinema) => !!local && daysBetween(c.told, local.until) >= 7;
  const late = (at: Cinema[]) => {
    const days = at.filter(isLate).map((c) => c.told).sort();
    return days.length ? x.told(formatDay(days[days.length - 1], app.settings), days.length < at.length ? days.length : 0) : "";
  };
</script>

{#snippet where(show: At | undefined)}
  {#if show?.at.length || (local && !onlyOwn)}
    <div class="at">
      {#if !show?.at.length}<span class="dim">{x.noneTold(formatDay(local!.until, app.settings))}</span>
      {:else if show.at.length < 3}<span>{x.only(t.and(show.at.map((c) => c.name)))}</span>
      {:else}
        <details>
          <summary>{x.at(show.at.length)}</summary>
          <ul class="names">{#each show.at as c (c.id)}<li>{[c.name, c.district, late([c])].filter(Boolean).join(", ")}</li>{/each}</ul>
        </details>
      {/if}
      {#if late(show?.at ?? [])}<span class="dim">{late(show!.at)}</span>{/if}
      {#if show?.at.length && show.left}<span class="dim">{x.stopped(show.left)}</span>{/if}
    </div>
  {/if}
{/snippet}

{#snippet row({ out, show }: { out: Out; show: Show | undefined }, at = true)}
  <li class="movie">
    <button class="open" data-found={keyOf(out)} onclick={() => go({ screen: "found", found: $state.snapshot(out) })}>
      <span class="art"><Thumb source={out.source} url={out.thumb} cover><Cover work={out} thumb /></Thumb></span>
      <span class="text"><b>{out.title}</b><span class="dim">{x.opened(formatDay(out.on!, app.settings))}</span></span>
    </button>
    <button class="btn" data-act="bookmark" aria-label={t.found.bookmark(out.title)} title={t.found.bookmarkTip} onclick={() => add(out)}>{x.add}</button>
    {#if at}{@render where(show)}{/if}
  </li>
{/snippet}

<div class="head">
  <div>
    <h2 tabindex="-1" bind:this={heading}>{x.title}</h2>
    <p class="dim">{onlyOwn ? x.aboutOwn : local ? x.aboutCity(city!, formatDay(local.until, app.settings)) : x.about(country, WEEKS)}</p>
  </div>
  {#if !nobody(answer) || city}<div class="asked"><AskedLine answers={city ? [answer, cinemas] : [answer]} onagain={again} /></div>{/if}
</div>
<Where cinemas={all} {picks} onown={read} />
{#if nobody(answer)}
  <div class="needs">
    <p>{local ? x.needsCovers : x.needs}</p>
    <button class="btn" onclick={() => go({ screen: "settings", tab: "sources" })}>{t.found.openSources}</button>
  </div>
{/if}

{#if !dates}
  <p class="dim">{x.loading}</p>
{:else}
  {#if mine.length}
    <section aria-labelledby="{uid}-mine">
      <h3 id="{uid}-mine">{x.mine}</h3>
      <ul>
        {#each mine as { work, opened, last, show } (work.id)}
          <li class="movie">
            <button class="open" data-work={work.id} onclick={() => go({ screen: "work", id: work.id })}>
              <span class="art"><Cover {work} thumb /></span>
              <span class="text"><b>{work.title}</b><span class="dim">{[statusName(work.status, "movie"), opened && x.opened(formatDay(opened, app.settings))].filter(Boolean).join(", ")}</span></span>
            </button>
            {#if last && last >= now}{@const left = daysBetween(now, last)}<strong class:soon={left < 7}>{x.left(left)}</strong>{/if}
            <LastDay id="{uid}-{work.id}" value={last} of={work.title} onsave={(day) => save(work, day, last)} />
            {@render where(show)}
          </li>
        {/each}
      </ul>
      <p class="dim legend">{x.legend}</p>
    </section>
  {/if}
  {#if others.length || unknown.length}
    <section aria-labelledby="{uid}-others">
      <h3 id="{uid}-others">{mine.length ? x.others : x.allOthers}</h3>
      <p class="dim legend">{x.addFirst}</p>
      <ul class="many">
        {#each others as c (keyOf(c.out))}{@render row(c)}{/each}
        {#each unknown as show (show)}
          {@const { title, original } = show.movie}
          <li class="movie">
            <div class="open">
              <span class="art"><Cover work={{ title, media_type: "movie" }} thumb /></span>
              <span class="text"><b>{title}</b>{#if original}<span class="dim">{original}</span>{/if}</span>
            </div>
            <button class="btn" aria-label={x.findOf(title)} onclick={() => setSearch(original ?? title)}>{x.find}</button>
            {@render where(show)}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
  {#if fresh.length}
    <section aria-labelledby="{uid}-fresh">
      <h3 id="{uid}-fresh">{x.fresh(formatDay(local!.until, app.settings))}</h3>
      <p class="dim legend">{x.freshHint}</p>
      <ul class="many">{#each fresh as c (keyOf(c.out))}{@render row(c, false)}{/each}</ul>
    </section>
  {/if}
  {#if onlyOwn}
    {#if !mine.length}<p class="dim">{x.noneOwn}</p>{/if}
  {:else if city && !local}
    {#if cinemas?.busy}<p class="dim">{x.loading}</p>{/if}
  {:else if local && !others.length && !unknown.length && !mine.some((m) => m.show.at.length)}<p class="dim">{x.noneHere}</p>
  {:else if !local && !mine.length && !others.length && !nobody(answer)}<p class="dim">{!answer?.reply ? x.loading : answer.reply.problem ? "" : x.none(country)}</p>{/if}
  {#if local}<p class="dim legend">{x.silent}</p>{/if}
{/if}

<style>
  .head{display:flex;flex-wrap:wrap;align-items:flex-start;gap:8px 16px;margin:0 0 14px}
  .head>div:first-child{flex:1 1 20em}
  .head h2{margin:0 0 4px;outline:0}
  .head p{max-width:70ch}
  .asked{margin-left:auto}
  .asked:has(:global(.problem)){flex-basis:100%;margin:0}
  .needs{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin:0 0 18px}
  section{margin-bottom:30px}
  h3{margin:0 0 8px;font-size:1.14em;font-weight:600}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  .many{grid-template-columns:repeat(auto-fill,minmax(min(24em,100%),1fr));align-items:start}
  .movie{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;padding:8px 14px 8px 8px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel)}
  .open{flex:1 1 13em;display:flex;align-items:center;gap:14px;min-width:0;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--ink);text-align:left}
  button.open:hover b{text-decoration:underline}
  .art{flex:none;width:2.6em;aspect-ratio:2/3;border-radius:calc(var(--r)*.4);overflow:hidden}
  .text{display:grid;gap:1px;min-width:0;overflow-wrap:anywhere}
  .text .dim,.legend,.at{font-size:.86em}
  .legend{margin:8px 0}
  .at{flex-basis:100%;display:flex;flex-wrap:wrap;gap:2px 14px;padding-left:6px}
  summary{cursor:pointer}
  details[open]{flex-basis:100%}
  .names{grid-template-columns:repeat(auto-fill,minmax(min(17em,100%),1fr));gap:2px 14px;margin:6px 0 2px;color:var(--dim)}
  strong{font-weight:600;font-variant-numeric:tabular-nums}
  .soon{color:var(--accent)}
</style>
