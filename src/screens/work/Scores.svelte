<script lang="ts">
  import { compare, CRITICS, criticsSentence, fewVotes, publicRating, toHundred } from "../../lib/compare";
  import { formatDay, today } from "../../lib/dates";
  import Plate from "../../lib/parts/Plate.svelte";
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
  const via = (id: string) => t.work.via(sourceName(id));
  /** The day of a score that is no longer new: some come with the day someone wrote them down. */
  const aged = (r: ExternalRating) => (Date.parse(today()) - Date.parse(r.fetched_on) > 90 * 86_400_000 ? s.asOf(formatDay(r.fetched_on, app.settings)) : "");

  const tier = $derived(tierOf(score, app.settings));
  const pub = $derived(publicRating(work));
  const versus = $derived(pub && score !== null ? compare(score, pub, app.settings.score_format) : null);
  // Whether the comparison, or the invite to one, is drawn.
  const compared = $derived(!!pub && !fewVotes(pub));
  // The one that stands for most people has its own number above.
  const critics = $derived(work.ratings.filter((r) => r !== pub && CRITICS.includes(r.origin)));
  const rt = $derived(critics.find((r) => r.origin === "rotten_tomatoes"));
  const others = $derived(work.ratings.filter((r) => r !== pub && !CRITICS.includes(r.origin)));
  // Without a popularity from its Source, a movie or series shows the IMDb votes there, and they leave the rating card.
  const imdbVotes = $derived(!work.popularity && (work.media_type === "movie" || work.media_type === "series") ? work.ratings.find((r) => r.origin === "imdb" && r.votes !== null) : undefined);
  const popular = $derived.by(() => {
    if (!work.popularity) return imdbVotes && { big: s.number(imdbVotes.votes!), small: s.votes(imdbVotes.votes!), from: "imdb" };
    const { source, data: { rank, members } } = work.popularity;
    const what = source === "mangadex" ? s.follows : s.members;
    if (rank === null) return members === null ? undefined : { big: s.number(members), small: what(members), from: source };
    return { big: s.rank(rank), small: members === null ? "" : s.count(members, what), from: source };
  });
</script>

<h2>{s.title}</h2>
{#if listed || pub || popular}
  <div class="nums" class:listed>
    {#if listed}
      <div>
        <span class="lab">{s.yours}</span>
        <span class="val"><Plate {score} settings={app.settings} size="l" /></span>
        <span class="sub">{tier?.name ?? t.score.none}</span>
      </div>
    {/if}
    {#if pub}
      {@const [value, of] = pub.shown.split("/")}
      <div>
        <span class="lab">{s.rating(name(pub.origin))}</span>
        <span class="val"><strong>{value}{#if of}<span class="of">/{of}</span>{/if}</strong></span>
        <span class="sub">
          {#if pub.votes !== null && pub !== imdbVotes}<span>{s.count(pub.votes, s.votes)}</span>{/if}
          {#if pub.via}<span class="via">{via(pub.via)}</span>{/if}
          {#if aged(pub)}<span class="via">{aged(pub)}</span>{/if}
        </span>
      </div>
    {/if}
    {#if popular}
      <div>
        <span class="lab">{s.popularity}</span>
        <span class="val"><strong>{popular.big}</strong></span>
        <span class="sub">
          {#if popular.small}<span>{popular.small}</span>{/if}
          <span class="via">{via(popular.from)}</span>
        </span>
      </div>
    {/if}
  </div>
{/if}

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
{:else if pub && compared && given === null}
  <p class="versus dim">{s.invite(s.who[pub.origin] ?? s.raters(name(pub.origin)))}</p>
{/if}

{#if critics.length}
  <p class="line">
    <span class="dim">{s.criticsLabel}</span>
    {#each critics as r (r.origin)}<span>{name(r.origin)} <b>{r.shown}</b>{#if aged(r)}{" "}<span class="via">{aged(r)}</span>{/if}</span>{" "}{/each}
    {#each [...new Set(critics.flatMap((r) => r.via ?? []))] as v (v)}<span class="via">{via(v)}</span>{" "}{/each}
    {#if rt}<span>{criticsSentence(score, toHundred(rt))}</span>{/if}
    {#if listed && compared}<span class="dim">{s.apart}</span>{/if}
  </p>
{/if}

{#if others.length}
  <p class="line">
    <span class="dim">{s.others}</span>
    {#each others as r (r.origin)}<span>{name(r.origin)} <b>{r.shown}</b>{#if r.via}{" "}<span class="via">{via(r.via)}</span>{/if}{#if aged(r)}{" "}<span class="via">{aged(r)}</span>{/if}</span>{" "}{/each}
  </p>
{/if}

<style>
  /* Three numbers side by side, on the panel color: no title inside, so the h2 above keeps the accent. */
  .nums{display:inline-grid;grid-auto-flow:column;grid-auto-columns:minmax(0,236px);background:var(--panel);border:1px solid var(--line);border-radius:var(--r);max-width:100%}
  .nums>div{display:grid;gap:3px;align-content:start;padding:13px 18px 14px;min-width:0}
  .nums>div+div{border-left:1px solid var(--line)}
  .lab{font-size:.9em;color:var(--dim)}
  .val{container-type:inline-size;display:flex;align-items:center;padding:8px 0}
  .listed .val{min-height:72px;padding:0} /* as high as the plate */
  /* A number is never broken: "2,000,000" stays whole, and a smaller size makes it fit its card. */
  strong{font:600 min(2.29em,19cqi)/1 var(--num);font-variant-numeric:tabular-nums}
  strong:has(.of){font-size:min(2.29em,25cqi)} /* a rating is short */
  .of{color:var(--dim);font:500 .5em/1 var(--num);margin-left:3px}
  .sub{display:grid;font-size:.86em;color:var(--dim)}
  .via{color:var(--dim);white-space:nowrap}
  .sub .via{white-space:normal}

  .versus{margin-top:14px;max-width:66ch;display:grid;gap:8px}
  .versus>p:first-child{font-weight:600;font-size:1.05em}
  .track{position:relative;height:22px;margin:0 8px;max-width:520px}
  .track::before{content:"";position:absolute;left:0;right:0;top:9px;height:4px;border-radius:9px;background:var(--raise)}
  .track i{position:absolute;top:3px;width:16px;height:16px;border-radius:50%;transform:translateX(-50%);border:2px solid var(--bg);background:var(--t,var(--dim))}
  .track .gap{top:9px;height:4px;width:auto;border:0;border-radius:0;transform:none;background:var(--dim)}
  .key{display:flex;flex-wrap:wrap;gap:4px 18px;font-size:.86em}
  .key span::before{content:"";display:inline-block;width:9px;height:9px;border-radius:50%;margin-right:6px;background:var(--t,var(--dim))}

  /* The critics, and the ratings that are neither the public nor the critics, each on a line of its own. */
  .line{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 18px;margin-top:16px;padding-top:12px;border-top:1px dashed var(--line);max-width:820px}
  .line .via{font-size:.86em}
  .line b{font:600 1.29em/1 var(--num);margin-left:2px;font-variant-numeric:tabular-nums}

  @media (max-width:720px){
    .nums{display:grid;grid-auto-columns:minmax(0,1fr);width:100%}
    .nums>div{padding:11px 12px}
    .line{gap:4px 14px}
  }
</style>
