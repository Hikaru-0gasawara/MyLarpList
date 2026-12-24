<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { onCovers } from "../lib/adding";
  import * as api from "../lib/api";
  import { STATUSES, statusName } from "../lib/library";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import { sourceName } from "../lib/sources";
  import { addResult, app, fail, joinListed, keyOf, landing, notify, openAdded, refreshWorks, sentence } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { Found, Preview, Status, Work } from "../lib/types";
  import { castTitle, hasRatings, sectionsOf, trailerTitle, type SectionKey } from "../lib/work";
  import People from "./work/People.svelte";
  import Facts from "./work/Facts.svelte";
  import Frame from "./work/Frame.svelte";
  import Scores from "./work/Scores.svelte";
  import Synopsis from "./work/Synopsis.svelte";
  import Trailer from "./work/Trailer.svelte";
  import Watch from "./work/Watch.svelte";

  // The page of a result that is not in the list: to look, and then to choose a status, which adds it.
  // One page is one result: App.svelte makes another for another one.
  const { found: given }: { found: Found } = $props();
  const found = untrack(() => given);

  const uid = $props.id();
  let seen = $state.raw<Preview | null>(null); // until it is here, the page shows what the search already knew
  let picture = $state<string | null>(null);
  let busy = $state(true);
  let error = $state("");
  let adding = $state(false);
  let left = false; // the page was closed
  let told: HTMLElement; // where the page says how the details go

  const shown = $derived(seen?.work ?? { ...found, topics: [] });

  // The small cover of the results, until the large one is here, and when there is none.
  if (found.thumb) api.searchThumb(found.source, found.thumb).then((name) => (picture ??= api.thumbUrl(name)), () => {});

  async function load() {
    busy = true;
    error = "";
    try {
      const reply = await api.previewFromSource(found.media_type, found.source, found.code);
      if (left) return;
      if (reply.listed === null) {
        seen = reply;
        if (reply.cover) picture = api.thumbUrl(reply.cover);
      } else if (!adding) {
        joinListed(found, reply.listed);
        openAdded(reply.listed);
        notify(t.found.already(found.title));
      }
    } catch (e) {
      error = sentence(e);
    }
    busy = false;
  }
  load();

  $effect(() => () => void (left = true));
  // It got into the list meanwhile, from a Bookmark that was still running: this page would go on saying that it did not.
  $effect(() => {
    const id = app.added[keyOf(found)];
    if (id !== undefined && !adding) openAdded(id);
  });

  /** Adds it with this status and turns into the page of the work, where Back leads to the results. */
  async function add(status: Status, button: HTMLButtonElement) {
    adding = true;
    let id: number | undefined;
    let said = "";
    try {
      const added = await addResult(found, status);
      id = added.id;
      if (added.existing) joinListed(found, id);
      said = added.existing ? t.found.already(found.title) : added.missed.length ? t.found.missed(added.missed.map(sourceName).join(", ")) : t.found.addedAs(found.title, statusName(status, found.media_type));
    } catch (e) {
      fail(e);
      id = app.added[keyOf(found)]; // only its status was refused: the work is in the list
    }
    await refreshWorks();
    if (id !== undefined && !left) openAdded(id);
    if (said) notify(said);
    adding = false;
    await tick();
    if (document.activeElement !== document.body) return;
    if (!left) button.focus(); // a button that is off loses the focus
    // The person went back to the results, and the cover with the focus is now another one, of the work.
    else if (id !== undefined && onCovers()) (document.querySelector<HTMLElement>(`[data-work="${id}"]`) ?? landing())?.focus();
  }

  // Why there is no picture is said beside where it would be, and only once.
  const bare = $derived(found.source === "imdb" && found.media_type === "movie" && !picture);

  const DRAWN: Partial<Record<SectionKey, Snippet<[Work]>>> = { scores, story, facts, watch, people };
</script>

{#snippet scores(w: Work)}<Scores work={w} alone />{/snippet}
{#snippet story(w: Work)}<Synopsis text={w.synopsis} article={w.article} />{/snippet}
{#snippet facts(w: Work)}<Facts work={w} />{/snippet}
{#snippet watch(w: Work)}<Watch watch={w.watch!} />{/snippet}
{#snippet people(w: Work)}
  <div class="people">
    {#if w.cast?.data.length}<People title={castTitle(w.media_type)} people={w.cast} said={t.work.as} lack={(w.media_type === "movie" || w.media_type === "series") && !bare && t.person.noPhotos} />{/if}
    {#if w.crew?.data.length}<People title={t.work.crew} people={w.crew} />{/if}
    {#if w.trailer}<Trailer trailer={w.trailer} title={trailerTitle(w.media_type)} />{/if}
  </div>
{/snippet}

{#snippet side()}
  {#if bare}<NoPictures />{/if}
{/snippet}

{#snippet ticket()}
  <section class="panel add" aria-labelledby="{uid}-as">
    <h2 id="{uid}-as">{t.found.asTitle}</h2>
    <div class="as">
      {#each STATUSES as s (s)}
        <button class="btn" disabled={adding} onclick={(e) => add(s, e.currentTarget)}>{statusName(s, found.media_type)}</button>
      {/each}
    </div>
    <p class="dim">{t.found.asHint}</p>
  </section>
{/snippet}

<Frame work={shown} cover={picture} {side} {ticket}>
  <!-- Always there, so that what arrives in it is read out. -->
  <div class="state" role="status" tabindex="-1" bind:this={told}>
    {#if busy}<p class="dim">{t.found.details}</p>
    {:else if error}<p>{error}</p>
    {:else if seen?.missed.length}<p class="dim">{t.found.lacking(seen.missed.map(sourceName).join(", "))}</p>{/if}
  </div>
  {#if error}<button class="btn" onclick={() => (told.focus(), load())}>{t.found.retry}</button>{/if}
  {#if seen?.work}
    {@const w = seen.work}
    {#each sectionsOf(w, app.settings).filter((key) => key !== "scores" || hasRatings(w)) as key (key)}
      {@const draw = DRAWN[key]}
      {#if draw}<div class="sec">{@render draw(w)}</div>{/if}
    {/each}
  {/if}
</Frame>

<style>
  .add{align-self:start;margin-top:22px}
  .as{display:flex;flex-wrap:wrap;gap:8px;margin:12px 0}
  .add .dim{font-size:.86em}
  .state:not(:empty){margin-top:22px}
  .state+.btn{margin-top:10px}
  .sec{border-top:1px solid var(--line);padding-top:20px;margin-top:28px}
  .people{display:grid;grid-template-columns:minmax(0,1fr);gap:26px}
  @media (max-width:1100px){
    .add{grid-column:1/-1}
  }
</style>
