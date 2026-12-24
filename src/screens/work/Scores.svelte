<script lang="ts">
  import { compare, CRITICS, CRITICS_AND_AUDIENCE, criticsSentence, fewVotes, moodOf, publicRating, toHundred } from "../../lib/compare";
  import { formatDay, today } from "../../lib/dates";
  import FilterButton from "../../lib/parts/FilterButton.svelte";
  import NeedsKey from "../../lib/parts/NeedsKey.svelte";
  import Plate from "../../lib/parts/Plate.svelte";
  import RatingMark from "../../lib/parts/RatingMark.svelte";
  import RatingsPicker from "../../lib/parts/RatingsPicker.svelte";
  import { formatScore } from "../../lib/score";
  import { sourceName } from "../../lib/sources";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { tierOf } from "../../lib/tier";
  import type { ExternalRating, Work } from "../../lib/types";

  /** `score`: the live score of the page, the one being tried while the bar is held. Without it the work is not in the list, and nothing here speaks of the person's score. */
  const { work, score: given }: { work: Work; score?: number | null } = $props();
  const listed = $derived(given !== undefined);
  const score = $derived(given ?? null);
  const s = t.work.scores;
  const name = (origin: string) => t.work.origins[origin] ?? origin;
  /** The day of a score that is no longer new: some come with the day someone wrote them down. */
  const aged = (r: ExternalRating) => (Date.parse(today()) - Date.parse(r.fetched_on) > 90 * 86_400_000 ? s.asOf(formatDay(r.fetched_on, app.settings)) : "");

  const tier = $derived(tierOf(score, app.settings));
  const off = $derived(app.settings.ratings_off);
  const pub = $derived(publicRating(work, off));
  const versus = $derived(pub && score !== null ? compare(score, pub, app.settings.score_format) : null);
  // The one that stands for most people first, then in the order of the names: the critics and the audience of a site are neighbors.
  const ORDER = Object.keys(t.work.origins);
  const place = (r: ExternalRating) => (r === pub ? -1 : ORDER.indexOf(r.origin) + 1 || ORDER.length + 1);
  const all = $derived([...work.ratings].sort((a, b) => place(a) - place(b)));
  // Its critics and its audience are one choice: with Rotten Tomatoes on, both are shown.
  const tomatoes = $derived(CRITICS_AND_AUDIENCE.some((o) => !off.includes(o)));
  const ratings = $derived(all.filter((r) => (CRITICS_AND_AUDIENCE.includes(r.origin) ? tomatoes : !off.includes(r.origin))));
  /** Whether Rotten Tomatoes rates it, so that its switch stays when it is off. A work made by hand has nobody to ask. */
  const rates = $derived((work.media_type === "movie" || work.media_type === "series") && (!!work.source || all.some((r) => CRITICS_AND_AUDIENCE.includes(r.origin))));
  /** Both of its scores, also the one that is missing. */
  const pair = $derived(tomatoes && rates ? CRITICS_AND_AUDIENCE.map((origin) => ({ origin, rating: ratings.find((r) => r.origin === origin) ?? null })) : null);
  const singles = $derived(pair ? ratings.filter((r) => !CRITICS_AND_AUDIENCE.includes(r.origin)) : ratings);
  const noMembers = $derived((work.media_type === "anime" || work.media_type === "manga") && !!work.source && !off.includes("myanimelist") && !all.some((r) => r.origin === "myanimelist"));
  const vias = $derived([...new Set(ratings.flatMap((r) => r.via ?? []))].map(sourceName));
  const rt = $derived(ratings.find((r) => r.origin === "rotten_tomatoes"));
  // Without a popularity from its Source, a movie or series shows the IMDb votes there, and they leave the rating card.
  const imdbVotes = $derived(!work.popularity && (work.media_type === "movie" || work.media_type === "series") ? ratings.find((r) => r.origin === "imdb" && r.votes !== null) : undefined);
  const popular = $derived.by(() => {
    if (!work.popularity) return imdbVotes && { big: s.number(imdbVotes.votes!), small: s.votes(imdbVotes.votes!), from: "imdb" };
    const { source, data: { rank, members } } = work.popularity;
    const what = source === "mangadex" ? s.follows : s.members;
    if (rank === null) return members === null ? undefined : { big: s.number(members), small: what(members), from: source };
    return { big: s.rank(rank), small: members === null ? "" : s.count(members, what), from: source };
  });
</script>

<div class="head">
  <h2>{s.title}</h2>
  {#if all.length || rates}
    <FilterButton icon="settings" title={s.choose}>
      <RatingsPicker origins={[...(rates ? CRITICS_AND_AUDIENCE : []), ...all.map((r) => r.origin)]} label={s.chooseLabel} />
      <p class="dim">{s.chooseHint}</p>
    </FilterButton>
  {/if}
</div>

{#snippet one(origin: string, r: ExternalRating | null)}
  {@const [value, of] = r?.shown.split("/") ?? []}
  <span class="val"><RatingMark rating={r} {origin} type={work.media_type} /><strong class:dim={!r}>{value ?? "–"}{#if of}<span class="of">/{of}</span>{/if}</strong></span>
  <span class="sub">
    <b>{CRITICS.includes(origin) ? s.criticsLabel : (s.crowd[origin] ?? s.audience)}</b>
    {#if !r}<span>{s.notYet}</span>
    {:else}
      {@const word = r.certified ? s.sealed[origin] : s.mood[origin]?.[moodOf(r, work.media_type)]}
      {#if word}<span>{word}</span>{/if}
      {#if r.votes !== null && r !== imdbVotes}<span>{s.count(r.votes, s.votes)}</span>{/if}
      {#if aged(r)}<span>{aged(r)}</span>{/if}
    {/if}
  </span>
{/snippet}

<div class="nums" class:listed>
  {#if listed}
    <div class="yours">
      <span class="lab">{s.yours}</span>
      <span class="val"><Plate {score} settings={app.settings} size="l" /></span>
      <span class="sub">{tier?.name ?? t.score.none}</span>
    </div>
  {/if}
  <div class="tiles">
    {#if pair}
      <div class="tile pair" role="group" aria-label={name(CRITICS_AND_AUDIENCE[0])}>
        <span class="lab">{name(CRITICS_AND_AUDIENCE[0])}</span>
        <div class="halves">
          {#each pair as { origin, rating } (origin)}<div class="half">{@render one(origin, rating)}</div>{/each}
        </div>
      </div>
    {/if}
    {#each singles as r (r.origin)}
      <div class="tile">
        <span class="lab">{name(r.origin)}</span>
        {@render one(r.origin, r)}
      </div>
    {/each}
    {#if popular}
      <div class="tile">
        <span class="lab">{s.popularity}</span>
        <span class="val"><strong>{popular.big}</strong></span>
        <span class="sub">
          {#if popular.small}<span>{popular.small}</span>{/if}
          <span>{t.work.via(sourceName(popular.from))}</span>
        </span>
      </div>
    {/if}
  </div>
</div>
{#if (all.length || rates) && !ratings.length && !pair}<p class="dim">{s.allHidden}</p>{/if}
{#if vias.length}<p class="dim via">{s.through(vias)}</p>{/if}
{#if pair?.some((x) => !x.rating)}<NeedsKey source="mdblist" what={pair[0].rating ? s.ofAudience : s.ofCritics} />{/if}
{#if noMembers}<NeedsKey source="myanimelist" what={s.ofMembers} />{/if}

{#if pub && score !== null && versus}
  {@const p = toHundred(pub)}
  <div class="versus">
    <p>{versus.sentence}</p>
    <div class="track" aria-hidden="true">
      <i class="gap" style:left="{Math.min(score, p)}%" style:right="{100 - Math.max(score, p)}%"></i>
      <i style:left="{p}%"></i>
      <i style:left="{score}%" style:--t={tier?.color}></i>
    </div>
    <p class="key">
      <span style:--t={tier?.color}>{s.you(formatScore(score, app.settings.score_format))}</span>
      <span>{s.them(name(pub.origin), pub.shown, versus.gap)}</span>
    </p>
  </div>
{:else if pub && !fewVotes(pub) && given === null}
  <p class="versus dim">{s.invite(s.who[pub.origin] ?? s.raters(name(pub.origin)))}</p>
{/if}
{#if rt}<p class="versus dim">{criticsSentence(score, toHundred(rt))}</p>{/if}

<style>
  /* The button is as high as the title: the line of this title stays level with the one of the review beside it. */
  .head{display:flex;align-items:center;justify-content:space-between;gap:14px;margin-bottom:12px}
  .head h2{margin:0}
  .head :global(.sq){height:1.62em;margin:0;background:none;color:var(--dim)}
  .head :global(.sq):is(:global(:hover),:global([aria-expanded=true])){background:var(--raise);color:var(--ink)}
  .head p{font-size:.86em}
  /* Your score at the start, and every rating of the others beside it, on the panel color: no title inside, so the h2 above keeps the accent. */
  .nums{display:grid;gap:8px}
  .nums.listed{grid-template-columns:auto minmax(0,1fr)}
  .tiles{display:grid;grid-template-columns:repeat(auto-fill,minmax(9.6em,1fr));gap:8px}
  .yours,.tile{display:grid;gap:3px;align-content:start;padding:11px 14px 12px;min-width:0;background:var(--panel);border:1px solid var(--line);border-radius:var(--r)}
  .pair{grid-column:1/-1}
  .halves{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,8em),1fr));gap:8px 14px}
  .half{display:grid;gap:3px;align-content:start;min-width:0}
  .yours{justify-items:center;align-content:center;min-width:8.6em}
  .lab{font-size:.9em;color:var(--dim)}
  .val{container-type:inline-size;display:flex;align-items:center;gap:8px;width:100%;padding:6px 0}
  .yours .val{justify-content:center}
  /* A number is never broken: "2,000,000" stays whole, and a smaller size makes it fit its card. */
  strong{font:600 min(1.86em,18cqi)/1 var(--num);font-variant-numeric:tabular-nums}
  strong:has(.of){font-size:min(1.86em,24cqi)} /* a rating is short */
  .of{color:var(--dim);font:500 .56em/1 var(--num);margin-left:2px}
  .sub{display:grid;font-size:.86em;color:var(--dim)}
  .sub b{color:var(--ink);font-weight:600}
  .via{margin-top:8px;font-size:.86em}

  .versus{margin-top:14px;max-width:66ch;display:grid;gap:8px}
  .versus>p:first-child{font-weight:600;font-size:1.05em}
  .track{position:relative;height:22px;margin:0 8px;max-width:520px}
  .track::before{content:"";position:absolute;left:0;right:0;top:9px;height:4px;border-radius:9px;background:var(--raise)}
  .track i{position:absolute;top:3px;width:16px;height:16px;border-radius:50%;transform:translateX(-50%);border:2px solid var(--bg);background:var(--t,var(--dim))}
  .track .gap{top:9px;height:4px;width:auto;border:0;border-radius:0;transform:none;background:var(--dim)}
  .key{display:flex;flex-wrap:wrap;gap:4px 18px;font-size:.86em}
  .key span::before{content:"";display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:6px;background:var(--t,var(--dim))}

  @media (max-width:560px){.nums.listed{grid-template-columns:minmax(0,1fr)}}
</style>
