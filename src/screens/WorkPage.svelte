<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { formatDay } from "../lib/dates";
  import { AT_ONCE, KINDS, STATUSES, statusName } from "../lib/library";
  import { arrive, cheer, glide, leave as fade, roll, unfold, when } from "../lib/motion";
  import Brief from "../lib/parts/Brief.svelte";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import PassDates from "../lib/parts/PassDates.svelte";
  import ScoreInput from "../lib/parts/ScoreInput.svelte";
  import Stub from "../lib/parts/Stub.svelte";
  import TopicPicker from "../lib/parts/TopicPicker.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import { firstUnit, partsOf, partUnits } from "../lib/parts";
  import { numbersOf } from "../lib/progress";
  import { sourceName } from "../lib/sources";
  import { spentText } from "../lib/spent";
  import { app, drafts, dropWork, fail, go, inOrder, notify, openTag, openTopic, refreshTags, refreshWorks, sentence, unsaved } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard, NewWork, PartUnit, Pass, Scorer, Status, Work } from "../lib/types";
  import { castTitle, hasRatings, sectionsOf, trailerTitle, type SectionKey } from "../lib/work";
  import People from "./work/People.svelte";
  import Dates from "./work/Dates.svelte";
  import Facts from "./work/Facts.svelte";
  import Frame from "./work/Frame.svelte";
  import Owned from "./work/Owned.svelte";
  import Parts from "./work/Parts.svelte";
  import Related from "./work/Related.svelte";
  import Scores from "./work/Scores.svelte";
  import Yours from "./work/Yours.svelte";
  import Synopsis from "./work/Synopsis.svelte";
  import Trailer from "./work/Trailer.svelte";
  import Watch from "./work/Watch.svelte";

  // One page is one work: App.svelte makes another for another work, so what is being saved here never changes owner.
  /** `onread`: called once the work was read and drawn. */
  const { id: given, onread }: { id: number; onread?: () => void } = $props();
  const id = untrack(() => given);

  const uid = $props.id();
  let work = $state.raw<Work | null>(null);
  let live = $state<number | null | undefined>(undefined); // the score being tried, when it is not the stored one
  let wanted = $state<Status | undefined>(undefined); // the status chosen and not answered yet
  let review = $state(""); // never written by an answer: it is the text of the person
  let note = $state("");
  let reviewError = $state("");
  let progressError = $state("");
  let by = $state<PartUnit>(); // what the parts are scored by: found once, so that a score or a check does not change the list under the person
  let editing = $state(false);
  let picking = $state(false);
  let sure = $state<Confirm>();
  let editButton = $state<HTMLButtonElement>();
  let chooseButton = $state<HTMLButtonElement>();
  let bannerButton = $state<HTMLButtonElement>();
  let statusField = $state<HTMLSelectElement>();
  let tags = $state<string[]>([]); // the tags as the person left them, before Rust has answered
  let sentTags = 0; // changes of tags sent so far
  let left = false; // the page was closed
  let gone = false; // the work was deleted

  const shownScore = $derived(live === undefined ? (work?.score ?? null) : live);
  const current = $derived(work?.passes.at(-1));
  /** Written only if the person wants to, not counted to an end: the hours of a game, and the minute where a movie was left. */
  const written = $derived(!!work && (work.media_type === "game" || AT_ONCE.includes(work.media_type)));
  const hasStart = $derived(!!current && (work!.status !== "planned" || current.started_on !== null));
  const hasEnd = $derived(!!current && (work!.status === "finished" || current.finished_on !== null));
  const earlier = $derived(work?.passes.slice(0, -1).reverse() ?? []);

  inOrder(() => api.getWork(id)).then(
    (found) => {
      work = found;
      tags = found.tags;
      by = firstUnit(found, app.settings);
      review = drafts.get(id) ?? found.review;
      if (drafts.has(id)) onReview(); // it could not be saved the last time
      void tick().then(() => left || onread?.()); // not for the page that the person went back to meanwhile
    },
    (e) => {
      if (!left) fail(e);
      dropWork(id);
      refreshWorks();
    },
  );

  /** Sends a change, shows the work that Rust answers and reads the list again, for when the person goes back to it. */
  const change = (send: () => Promise<Work>) =>
    inOrder(async () => {
      work = await send();
    }).then(
      () => void refreshWorks(),
      (e) => {
        if (left) fail(e); // whoever would show it is no longer on screen
        throw e;
      },
    );
  const tell = (send: () => Promise<Work>) => change(send).catch(fail);

  const saver = autosave(async (text) => {
    if (gone) return;
    try {
      await change(() => api.setReview(id, text));
    } catch (e) {
      reviewError = sentence(e);
      note = "";
      throw e;
    }
    reviewError = "";
    if (drafts.has(id) && drafts.get(id) !== text) return; // the person went on typing (no draft: the closing window saved it)
    drafts.delete(id);
    note = t.work.saved;
  });

  // The check in the background may have brought this work its cover and its cast.
  const checks = app.checks;
  $effect(() => {
    if (app.checks !== checks) untrack(() => inOrder(readAgain).catch(() => {}));
  });

  /** What had the focus may be gone after it, such as a person of a cast that is shorter now: the last one of that row takes it, or the page. */
  async function readAgain() {
    const now = await api.getWork(id);
    const had = document.activeElement;
    const row = had?.closest("ul");
    work = now;
    await tick();
    if (had === document.body || document.activeElement !== document.body) return;
    ((row?.isConnected && row.querySelector<HTMLElement>("li:last-child [data-i]")) || document.querySelector("main"))?.focus({ preventScroll: true });
  }

  function onReview() {
    drafts.set(id, review);
    note = t.work.saving;
    saver.input(review);
  }

  let mine = $state.raw<[number, string][]>([]); // the collections this work is in
  let every = $state.raw<CollectionCard[]>([]);
  let pick = $state(""); // the option of the selector: "", "new" or the id of a collection
  let creating = $state(false);
  let newName = $state("");
  let collectionError = $state("");
  let newField = $state<HTMLInputElement>();
  let picker = $state<HTMLSelectElement>();
  let collectionsHeading = $state<HTMLElement>();
  const offered = $derived(every.filter((c) => !mine.some(([cid]) => cid === c.id)));

  async function readCollections() {
    [mine, every] = await inOrder(() => Promise.all([api.collectionsOfWork(id), api.listCollections()]));
  }
  readCollections().catch(fail);

  async function inCollection(change: () => Promise<unknown>, said?: string) {
    try {
      await inOrder(async () => void (await change()));
      await readCollections();
      collectionError = "";
      if (said) notify(said);
    } catch (e) {
      collectionError = sentence(e);
    }
  }

  async function leave(cid: number) {
    const near = mine[mine.findIndex(([x]) => x === cid) + 1] ?? mine.at(-2);
    await inCollection(() => api.removeFromCollection(cid, id));
    await tick(); // the button that was used went away: the keyboard goes to its neighbour
    ((near && document.querySelector<HTMLElement>(`[data-leave="${near[0]}"]`)) || collectionsHeading)?.focus();
  }

  async function onPick() {
    const chosen = pick;
    pick = "";
    if (chosen === "new") {
      creating = true;
      await tick();
      newField?.focus();
    } else if (chosen) {
      await inCollection(() => api.addToCollection(Number(chosen), id), t.collections.added(every.find((c) => c.id === Number(chosen))?.name ?? ""));
    }
  }

  async function createCollection(e: SubmitEvent) {
    e.preventDefault();
    const name = newName.trim();
    await inCollection(async () => api.addToCollection(await api.createCollection(name, ""), id), t.collections.added(name));
    if (collectionError) return;
    newName = "";
    await closeNew();
  }

  /** The button that was used goes away with the form: the keyboard goes to the list that comes back. */
  async function closeNew() {
    creating = false;
    collectionError = "";
    await tick();
    picker?.focus();
  }

  const tagNames = $derived(app.tags.map((x) => x.name));

  /** Shows the tags at once and saves them in order. Rust answers with the spelling it keeps. */
  async function setTags(next: string[]) {
    tags = next;
    const seq = ++sentTags;
    await tell(() => api.setTags(id, next));
    if (seq === sentTags) tags = work?.tags ?? tags; // the newest change decides what is shown
    await refreshTags();
  }

  // What is still unsaved when the window closes, App.svelte sends from `drafts`.
  $effect(() => () => {
    left = true;
    void saver.flush();
  });

  async function setStatus(status: Status) {
    wanted = status;
    await tell(() => api.setStatus(id, status));
    if (wanted === status) wanted = undefined;
  }

  // In a closed list each arrow already chooses. From Planned to Finished it would pass through Watching,
  // and the work would get a start date that is not true.
  function onStatusKey(e: KeyboardEvent & { currentTarget: HTMLSelectElement }) {
    if ((e.key !== "ArrowDown" && e.key !== "ArrowUp") || e.altKey) return;
    e.preventDefault();
    e.currentTarget.showPicker();
  }

  // Both dates go together, so the other one is read only when this change is sent.
  const setDates = (pass: number, dates: Partial<Pass>) =>
    change(() => {
      const { started_on, finished_on } = { ...work!.passes.find((p) => p.id === pass)!, ...dates };
      return api.setPassDates(id, pass, started_on, finished_on);
    });

  // A game has its hours in place of it.
  const setTime = (pass: number) =>
    work!.media_type === "game"
      ? undefined
      : async (minutes: number | null) => {
          const field = document.activeElement;
          await change(() => api.setPassMinutes(id, pass, minutes));
          await tick();
          if (!field?.isConnected && document.activeElement === document.body) statusField?.focus(); // of a work that goes on again, the field goes away once it is empty
        };

  // Each field saves when the person leaves it or presses Enter, which is when the browser fires `change`.
  // True when what is typed is stored, or was not a change.
  async function saveNumber(field: HTMLInputElement, total: boolean) {
    const text = field.value.trim();
    // `type=number` reads "" for what it cannot read (4e) as well as for an empty field.
    if (field.validity.badInput) return (progressError = t.work.badProgress), false;
    if (text === "" && !total && !written) {
      field.value = String(current?.done ?? 0); // a blank Done is no change
      progressError = "";
      return true;
    }
    const n = text === "" ? (total ? null : 0) : Number(text);
    if (n !== null && (!Number.isInteger(n) || n < 0)) return (progressError = t.work.badProgress), false;
    try {
      await change(() => (total ? api.setTotal(id, n) : api.setProgress(id, n!)));
      progressError = "";
      if (total && field.value.trim() === text) writeTotal(field); // 024 is 24
      return true;
    } catch (e) {
      progressError = sentence(e);
      // The field goes back to what is stored; the number typed is not.
      field.value = String((total ? work?.total : work?.passes.at(-1)?.done || (written ? "" : 0)) ?? "");
      return false;
    }
  }

  /** − and + beside Done. The number is read when the change is sent, so that fast presses all count. */
  let stepError = ""; // the only one it may clear: another is about what was typed
  async function step(by: 1 | -1) {
    try {
      await change(async () => {
        const done = work!.passes.at(-1)!.done + by;
        return done < 0 || done > (work!.total ?? Infinity) ? work! : api.setProgress(id, done);
      });
      if (progressError === stepError) progressError = "";
    } catch (e) {
      progressError = stepError = sentence(e);
    }
  }

  // Closing the window while a progress field has focus fires no `change`: the close sends it.
  let doneField = $state<HTMLInputElement>();
  let totalField = $state<HTMLInputElement>();
  let shownTotal: string | undefined; // the last stored total that the field got
  const writeTotal = (field: HTMLInputElement) => (field.value = shownTotal = String(work?.total ?? ""));
  // Only a new total is written, so that a refused one stays there to be corrected. One that a check brings is not written over one being typed.
  const followTotal = (field: HTMLInputElement) => {
    shownTotal = undefined; // a new field is empty
    $effect(() => {
      if (String(work?.total ?? "") === shownTotal) return;
      if (shownTotal === undefined || document.activeElement !== field || field.value === shownTotal) writeTotal(field);
    });
  };
  $effect(() => {
    const check = async () => {
      const total = document.activeElement === totalField;
      const field = total ? totalField : document.activeElement === doneField ? doneField : undefined;
      if (!field || field.value.trim() === String((total ? work?.total : current?.done || (written ? "" : 0)) ?? "")) return false;
      return !(await saveNumber(field, total));
    };
    unsaved.add(check);
    return () => void unsaved.delete(check);
  });

  let scoreBox = $state<HTMLElement>();
  let scorer = $state<ScoreInput>();
  /** What is typed on a big score goes through the control of the ticket, so that the whole page says the same. */
  const to: Scorer = { trying: (v) => scorer?.trying(v), back: () => scorer?.back(), save: (v) => scorer?.save(v) };
  /** "I finished it": then only the score is left to give. */
  async function finishIt() {
    // It may keep the day it was finished once, before it was taken up again: now it is today.
    if (current?.finished_on) await setDates(current.id, { finished_on: null }).catch(fail);
    await setStatus("finished");
    if (work?.status === "finished") scoreBox?.querySelector<HTMLElement>("input,button")?.focus({ preventScroll: true });
    else if (document.activeElement === document.body) statusField?.focus();
  }

  async function again() {
    // By the second press of a double click the work is no longer finished.
    await tell(async () => (work!.status === "finished" ? api.startAgain(id) : work!));
    if (document.activeElement === document.body) statusField?.focus(); // the button went away
  }

  /** A play of a board game is over the day it happens. */
  async function logPlay() {
    await tell(async () => {
      const now = await api.startAgain(id);
      // With only the first of the two saved, the page shows the work as it is: being played.
      return api.setStatus(id, "finished").then((done) => (notify(t.work.playLogged(done.title)), done), (e) => (fail(e), now));
    });
    if (document.activeElement === document.body) statusField?.focus(); // then the button went away
  }

  async function choosePicture(pick: (id: number) => Promise<Work | null>, button: () => HTMLElement | undefined) {
    picking = true;
    try {
      // Outside the line, because it waits for the person. What came with it may be old by now.
      if (await pick(id)) await change(() => api.getWork(id));
    } catch (e) {
      fail(e);
    }
    picking = false;
    await tick();
    if (document.activeElement === document.body) button()?.focus(); // a button that is off loses the focus
  }

  async function removePicture(send: (id: number) => Promise<Work>, button: () => HTMLElement | undefined) {
    await tell(() => send(id));
    await tick();
    if (document.activeElement === document.body) button()?.focus(); // the button that was pressed is gone
  }

  let syncing = $state(false);
  let syncSaid = $state(""); // the last answer: a refused Sync is shown the same way
  let syncButton = $state<HTMLButtonElement>();

  /** Answers what was said, or null when it was done a moment ago. A refusal is shown here, and thrown for who asked. */
  async function sync(): Promise<string | null> {
    syncing = true;
    const last = syncSaid;
    syncSaid = ""; // emptied first, so the same sentence again is still a change a screen reader reads
    let said: string | null = null;
    let refused: unknown;
    try {
      // Outside the line, because it can wait on a site; only reading the work again goes in it.
      said = await api.syncWork(id);
      if (said !== null) await change(() => api.getWork(id));
    } catch (e) {
      said = sentence((refused = e));
    }
    await tick();
    syncSaid = said ?? last; // synced a moment ago: the last sentence stays
    syncing = false;
    await tick();
    if (document.activeElement === document.body) syncButton?.focus(); // a button that is off loses the focus
    if (refused !== undefined) throw refused;
    return said;
  }

  async function edit() {
    editing = true;
    await tick();
    document.querySelector<HTMLElement>("form [name=title]")?.focus();
  }

  async function endEdit() {
    editing = false;
    await tick();
    editButton?.focus();
  }

  async function saveEdit({ title, year, creator, synopsis, topics }: NewWork) {
    await change(() => api.editWork(id, { title, year, creator, synopsis, topics }));
    await endEdit();
  }

  async function remove() {
    if (gone) return;
    gone = true;
    try {
      await inOrder(() => api.deleteWork(id));
    } catch (e) {
      gone = false;
      sure?.close();
      return fail(e);
    }
    drafts.delete(id); // the number may be given to another work
    await refreshWorks();
    dropWork(id);
    notify(t.work.removed(work!.title));
  }

  /** The line at the top already says that a key brings the pictures. */
  const noPictures = (w: Work) => w.source === "imdb" && w.media_type === "movie" && !(w.cover && w.cast?.data.length);
  const lacks = (w: Work) => (w.media_type === "movie" || w.media_type === "series") && !noPictures(w);

  // The sections below the ticket, each drawn by its snippet.
  const DRAWN: Record<SectionKey, Snippet<[Work]>> = { scores: scoresSection, story: storySection, facts: factsSection, watch: watchSection, parts: partsSection, people: peopleSection, links: linksSection, mine: mineSection };
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

{#snippet scoresSection(w: Work)}
  {@const rated = hasRatings(w)}
  <!-- What is yours first, the score as high as the review beside it; then what the others gave, in whole rows. -->
  <div class="cols" class:solo={!rated}>
    {#if rated}<div class="say"><h2>{t.work.scores.yours}</h2><Yours work={w} score={shownScore} {to} /></div>{/if}
    <div class="say">
      <h2><label for="{uid}-review">{t.work.review}</label></h2>
      <Brief id="{uid}-review" placeholder={t.work.reviewHint} bind:value={review} said={note} error={reviewError && `${reviewError} ${t.work.notSaved}`} oninput={onReview} onblur={() => void saver.flush()} />
    </div>
  </div>
  {#if rated}<div class="others"><Scores work={w} /></div>{/if}
{/snippet}

{#snippet partsSection(w: Work)}
  {@const unit = by!}
  {@const asked = unit === "volume" && !partsOf(w, unit).length}
  <div class="stack">
    <div>
      <Parts
        work={w}
        units={partUnits(w.media_type, app.settings)}
        {unit}
        onunit={(u) => (by = u)}
        ondone={(done) => tell(() => api.setProgress(id, done))}
        onscore={({ unit, season, number }, score) => change(() => api.setPartScore(id, { unit, season, number }, score))}
        onreview={async ({ unit, season, number }, text) => void (gone || (await change(() => api.setPartReview(id, { unit, season, number }, text))))}
        oncount={(season, count) => change(() => api.setPartCount(id, unit, season, count))} />
    </div>
    <!-- Without any volume, the list of volumes already asks how many there are. A Source may still tell of the editions, and of the first volume to come. -->
    {#if w.media_type === "manga" && (w.source || !asked)}
      <Owned work={w} {asked} onown={(numbers, owned) => tell(() => api.setOwned(id, numbers, owned))} oncount={(season, count) => change(() => api.setPartCount(id, "volume", season, count))} onfollow={(edition, count) => change(() => api.followEdition(id, edition, count))} onupdate={w.source ? sync : undefined} />
    {/if}
  </div>
{/snippet}

{#snippet storySection(w: Work)}
  <Synopsis text={w.synopsis} article={w.article} />
{/snippet}

{#snippet factsSection(w: Work)}
  <Facts work={w} />
{/snippet}

{#snippet watchSection(w: Work)}
  <Watch watch={w.watch!} />
{/snippet}

{#snippet peopleSection(w: Work)}
  <div class="stack">
    {#if w.cast?.data.length}<People title={castTitle(w.media_type)} people={w.cast} said={t.work.as} lack={lacks(w) && t.person.noPhotos + t.person.thenSync} />{/if}
    {#if w.crew?.data.length}<People title={t.work.crew} people={w.crew} lack={lacks(w) && !w.cast?.data.length && t.person.noPhotos + t.person.thenSync} />{/if}
    {#if w.trailer || earlier.length}
      <div class="cols">
        {#if w.trailer}
          <Trailer trailer={w.trailer} title={trailerTitle(w.media_type)} />
        {/if}
        {#if earlier.length}
          <section aria-labelledby="{uid}-earlier">
            <h2 id="{uid}-earlier">{t.work.earlier}</h2>
            <div class="panel passes">
              {#each earlier as pass, i (pass.id)}
                <div class="pass" role="group" aria-label={t.work.nth(earlier.length - i)}>
                  <b>{t.work.nth(earlier.length - i)}</b>
                  <PassDates {pass} started finished onsave={(dates) => setDates(pass.id, dates)} ontime={setTime(pass.id)} />
                </div>
              {/each}
            </div>
          </section>
        {/if}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet linksSection(w: Work)}
  <Related work={w} onlink={(other, linked) => change(() => api.setLink(id, other, linked))} />
{/snippet}

{#snippet toNotes(name: string)}<button class="btn" data-notes onclick={() => go({ screen: "notes", id })}><Icon name="notes" />{name}</button>{/snippet}

{#snippet mineSection(w: Work)}
  <div class="four">
    <div>
      <h2>{t.tags.label}</h2>
      <div class="panel">
        <TopicPicker topics={tags} all={tagNames} words={t.tags} ordered={false} onchange={setTags} onopen={openTag} />
      </div>
    </div>
    <div>
      <h2 tabindex="-1" bind:this={collectionsHeading}>{t.collections.ofWork}</h2>
      <div class="panel mycollections">
        {#if mine.length}
          <ul>
            {#each mine as [cid, cname] (cid)}
              <li in:arrive out:fade animate:glide>
                <button class="chip" onclick={() => go({ screen: "collection", id: cid })}>{cname}</button>
                <button class="quiet" data-leave={cid} aria-label={t.collections.removeFrom(cname)} onclick={() => leave(cid)}>{t.collections.remove}</button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="dim">{t.collections.notIn}</p>
        {/if}
        {#if creating}
          <form in:unfold onsubmit={createCollection} aria-label={t.collections.new}>
            <input class="field" bind:this={newField} bind:value={newName} maxlength="80" required aria-label={t.collections.name} />
            <button class="btn">{t.collections.create}</button>
            <button type="button" class="btn" onclick={closeNew}>{t.form.cancel}</button>
          </form>
        {:else}
          <select aria-label={t.collections.addTo} bind:this={picker} bind:value={pick} onchange={onPick}>
            <!-- Only the name of the closed list: it is not one of the choices. -->
            <option value="" disabled hidden>{t.collections.addTo}</option>
            {#each offered as c (c.id)}<option value={String(c.id)}>{c.name}</option>{/each}
            <option value="new">{t.collections.newOption}</option>
          </select>
        {/if}
        <p class="err" role="alert">{collectionError}</p>
      </div>
    </div>
    <div>
      <h2>{t.notes.title}</h2>
      <div class="panel notes">
        <p class:dim={!w.notes}>{w.notes ? t.notes.count(w.notes) : t.notes.about}</p>
        {@render toNotes(w.notes ? t.notes.open : t.notes.first)}
      </div>
    </div>
    <Dates work={w} onuntil={(day) => change(() => api.setTheatersUntil(id, day))} />
  </div>
{/snippet}

{#snippet side()}
  {#if work && noPictures(work)}<NoPictures />{/if}
  <div class="pic">
    <button class="btn" disabled={picking} bind:this={chooseButton} onclick={() => choosePicture(api.pickCover, () => chooseButton)}>{t.work.chooseCover}</button>
    {#if work?.cover}<button class="x" aria-label={t.work.removeCover} title={t.work.removeCover} onclick={() => removePicture(api.removeCover, () => chooseButton)}><Icon name="close" /></button>{/if}
  </div>
  <div class="pic">
    <button class="btn" disabled={picking} bind:this={bannerButton} onclick={() => choosePicture(api.pickBanner, () => bannerButton)}>{t.work.chooseBanner}</button>
    {#if work?.banner}<button class="x" aria-label={t.work.removeBanner} title={t.work.removeBanner} onclick={() => removePicture(api.removeBanner, () => bannerButton)}><Icon name="close" /></button>{/if}
  </div>
  <!-- The way to the Notes stays when the person hid the section that has it. -->
  {#if work && !sectionsOf(work, app.settings).includes("mine")}{@render toNotes(t.notes.title)}{/if}
  <button class="btn" bind:this={editButton} onclick={edit}><Icon name="edit" />{t.work.edit}</button>
{/snippet}

{#snippet form()}
  <section class="panel" aria-label={t.work.edit}>
    <h1 class="sr">{work!.title}</h1>
    <WorkForm work={work!} onsave={saveEdit} oncancel={endEdit} />
  </section>
{/snippet}

{#snippet ticket()}
  {@const w = work!}
  {@const { media_type, status } = w}
  {@const unit = KINDS[media_type].unit}
  {@const verb = t.verbs[KINDS[media_type].verb]}
  {@const amount = unit && current && written && (media_type === "game" ? status !== "planned" || !!current.done : status === "in_progress")}
  <!-- While it is being played or watched, the button to finish it stands where the day it was finished will be: what is only written is always in one line. -->
  {@const ends = written && status === "in_progress"}
  {@const ended = hasEnd && !ends}
  <!-- How long it took is asked when it is over. -->
  {@const timed = media_type !== "game" && !!current && (status === "finished" || status === "dropped" || (current.minutes !== null && !ends))}
  {@const fields = [true, hasStart, ended, amount, ends, timed].filter(Boolean).length}
  <!-- The hours of a game are already in its field: only several times are added up. -->
  {@const spent = media_type === "game" ? { minutes: earlier.length ? w.spent.minutes : 0, estimated: 0 } : w.spent}
  <!-- And what the field already says is not said again. -->
  {@const total = spent.minutes + spent.estimated > 0 && !(timed && !spent.estimated && spent.minutes === current?.minutes)}
  <div class="mine">
    <div class="in">
      <!-- One row of fields of the same width. When it is too narrow, the progress goes to a row of its own. -->
      <div class="fields">
        <div class="row" class:one={written} class:even={fields === 4} style:--n={fields}>
          <div class="item" {@attach when(status === "finished", cheer)}>
            <label for="{uid}-status">{[t.work.status, w.passes.length > 1 && t.work.nth(w.passes.length)].filter(Boolean).join(" · ")}</label>
            <select id="{uid}-status" bind:this={statusField} bind:value={() => wanted ?? status, setStatus} onkeydown={onStatusKey}>
              {#each STATUSES as s (s)}<option value={s}>{statusName(s, media_type)}</option>{/each}
            </select>
          </div>
          {#if current}
            {#key current.id}<PassDates pass={current} started={hasStart} finished={ended} onsave={(dates) => setDates(current.id, ends && dates.started_on && current.finished_on && dates.started_on > current.finished_on ? { ...dates, finished_on: null } : dates)} ontime={timed ? setTime(current.id) : undefined} />{/key}
            {#if amount}
              <div class="item">
                <label for="{uid}-done">{media_type === "game" ? t.work.hours : t.work.stoppedAt}</label>
                <input id="{uid}-done" class="field" type="number" min="0" max="1000000" step="1" placeholder={t.work.optional} value={current.done || ""} bind:this={doneField} onchange={(e) => saveNumber(e.currentTarget, false)} />
              </div>
            {/if}
            {#if ends}<button class="btn over" out:fade onclick={finishIt}><Icon name="check" />{t.work.finishedIt}</button>{/if}
          {/if}
        </div>
        {#if unit && current && !written}
          <div class="row" style:--n={2} role="group" aria-label={t.work.progress}>
            <div class="item">
              <label for="{uid}-done">{t.work.done}</label>
              <!-- Off at an end only by name: a button that is really off would lose the focus. -->
              <span class="step">
                <button class="btn" aria-label={t.progress.unmark(t.unitNames[unit], current.done || 1)} aria-disabled={!current.done} onclick={() => step(-1)}><Icon name="dash" /></button>
                <input id="{uid}-done" class="field" type="number" min="0" max="1000000" step="1" value={current.done} bind:this={doneField} onchange={(e) => saveNumber(e.currentTarget, false)} />
                <button class="btn" aria-label={t.progress.mark(t.unitNames[unit], Math.min(current.done + 1, w.total ?? Infinity), verb.done)} aria-disabled={current.done >= (w.total ?? Infinity)} onclick={() => step(1)}><Icon name="plus" /></button>
              </span>
            </div>
            <div class="item">
              <label for="{uid}-total">{t.work.total}</label>
              <input id="{uid}-total" class="field" type="number" min="1" max="1000000" step="1" placeholder={t.work.noTotal} {@attach followTotal} bind:this={totalField} onchange={(e) => saveNumber(e.currentTarget, true)} onblur={(e) => e.currentTarget.value === shownTotal && writeTotal(e.currentTarget)} />
            </div>
          </div>
        {/if}
      </div>
      {#if current && (unit || total)}
        {@const n = numbersOf({ ...w, done: current.done })}
        <div class="line">
          <p class="err" role="alert">{progressError}</p>
          {#if n.unit && media_type !== "game"}<!-- Else there is nothing to measure it against. -->
            {@const amount = t.units[n.unit]}
            <div class="bar" aria-hidden="true"><i style:width="{n.caught ? 100 : (n.percent ?? 0)}%"></i></div>
            {#if n.total}<p {@attach when(n.done, roll)}>{n.soFar ? t.progress.ofSoFar(n.done, n.total) : t.work.progressOf(n.done, amount(n.total))}</p>{/if}
            <!-- A work marked as finished without its progress has nothing left. -->
            <p {@attach when(n.done, roll)}>{n.caught ? t.progress.caughtUp : n.left ? (status === "finished" ? "" : t.progress.left(amount(n.left))) : n.left === 0 ? t.work.all(amount(n.total!)) : t.work.noTotalYet(amount(n.done))}</p>
          {/if}
          {#if total}<p>{t.work.timeSpent(spentText(spent, app.settings))}</p>{/if}
        </div>
      {/if}
      <div class="score" bind:this={scoreBox}>
        <span class="lab">{t.score.label}</span>
        <ScoreInput
          solo
          bind:this={scorer}
          score={w.score}
          settings={app.settings}
          onlive={(v) => (live = v === work?.score ? undefined : v)}
          onsave={(v) => tell(() => api.setScore(id, v))} />
      </div>
      {#if w.source || status === "finished"}
        <div class="foot">
          <div class="dim">
            {#if status === "finished" && earlier.length}<p>{verb.times(earlier.length + 1)}</p>{/if}
            {#if w.source}<p>{#if w.fetched_on}{t.work.lastSynced(formatDay(w.fetched_on, app.settings), sourceName(w.source))}{" "}{/if}{t.work.syncHint}</p>{/if}
          </div>
          {#if status === "finished"}
            <!-- Once for a double click, and for Enter held down. -->
            {#if media_type === "board_game"}<button class="btn" onclick={(e) => e.detail < 2 && logPlay()} onkeydown={(e) => e.repeat && e.key === "Enter" && e.preventDefault()}>{t.work.logPlay}</button>
            {:else}<button class="btn" onclick={again}>{verb.again}</button>{/if}
          {/if}
          {#if w.source}
            <button class="btn" disabled={syncing} bind:this={syncButton} onclick={() => sync().catch(() => {})}>{syncing ? t.work.syncing : t.work.sync}</button>
            <!-- Empty, it stays for the screen reader without showing its box. -->
            <p class="said" class:sr={!syncSaid} role="status"><Icon name="info" /><span>{syncSaid}</span></p>
          {/if}
        </div>
      {/if}
    </div>
    <Stub score={shownScore} settings={app.settings} {to} />
  </div>
{/snippet}

{#if work}
  <Frame {work} cover={work.cover && api.coverUrl(work.cover)} banner={work.banner && api.coverUrl(work.banner)} ontopic={openTopic} {side} {ticket} form={editing ? form : undefined}>
    <div class="secs">
      {#each sectionsOf(work, app.settings) as key (key)}
        <section class="sec" aria-label={t.work.sections[key]}>{@render DRAWN[key](work)}</section>
      {/each}

      <button class="quiet remove" onclick={() => sure?.show()}>{t.work.remove}</button>
      <Confirm bind:this={sure} title={t.work.removeTitle(work.title)} text={t.work.removeText} yes={t.work.removeYes} onyes={remove} />
    </div>
  </Frame>
{:else}
  <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
  <div style:height="{app.scroll + innerHeight}px"></div>
{/if}

<style>
  /* The cross that takes a picture away stands inside the button that chooses it. */
  .pic{position:relative;display:grid}
  .pic:has(.x) .btn{padding-inline:32px}
  .x{position:absolute;top:50%;right:5px;transform:translateY(-50%);display:grid;place-items:center;width:26px;height:26px;padding:0;border:0;border-radius:calc(var(--r)*.5);background:none;color:var(--dim)}
  .x:hover{color:var(--ink);background:var(--raise)}
  .secs{margin-top:30px}
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}

  /* The ticket: your part, with the score on its stub at the right edge. */
  .mine{align-self:start;margin-top:22px;display:grid;grid-template-columns:minmax(0,1fr) 9.14em;border-radius:var(--r);overflow:clip;background:var(--panel);box-shadow:var(--shade)}
  .mine :global(.stub){--big:3.57em}
  .mine :global(.stub span){font-size:.93em}
  .in{display:grid;grid-template-columns:minmax(0,1fr);gap:16px;align-content:center;padding:18px 20px;min-width:0}
  .fields{container-type:inline-size;display:flex;flex-wrap:wrap;gap:12px 14px}
  .row{flex:var(--n) 1 calc(var(--n)*9.2em);display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,8.2em),1fr));gap:12px 14px;align-content:start;min-width:0}
  .row.one{flex:1 1 100%;grid-template-columns:repeat(var(--n),minmax(0,1fr))}
  /* Four stay in one line while a date fits in each, and then go two by two: never three and one. */
  @container (max-width:38em){.row.even{grid-template-columns:repeat(2,minmax(0,1fr))}}
  @container (max-width:27em){.row.one{grid-template-columns:repeat(min(var(--n),2),minmax(0,1fr))}}
  @container (max-width:17em){.row:is(.one,.even){grid-template-columns:minmax(0,1fr)}}
  .item{display:grid;gap:3px;align-content:start;min-width:0}
  .item label,.lab{font-size:.86em;color:var(--dim)}
  .item :is(select,input){width:100%;min-width:0}
  .item input{appearance:textfield;font-variant-numeric:tabular-nums}
  .item input::-webkit-inner-spin-button{appearance:none}
  .step{display:grid;grid-template-columns:auto minmax(0,1fr) auto}
  .step input{border-radius:0;text-align:center;padding-inline:4px}
  .step input:focus-visible{z-index:1}
  .step .btn{padding:0 9px;color:var(--ink)}
  .step .btn:first-child{border-right:0;border-radius:calc(var(--r)*.75) 0 0 calc(var(--r)*.75)}
  .step .btn:last-child{border-left:0;border-radius:0 calc(var(--r)*.75) calc(var(--r)*.75) 0}
  .line{display:flex;flex-wrap:wrap;justify-content:space-between;gap:6px 14px;font-size:.86em;color:var(--dim)}
  .line .err,.bar{flex-basis:100%}
  .bar{height:6px;border-radius:9px;background:var(--raise);overflow:hidden}
  .bar i{display:block;height:100%;border-radius:9px;background:var(--dim)}
  /* The way to take the score away is at the end of the line of its name. */
  .score{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:6px 14px;min-width:0}
  .score :global(.si){grid-column:1/-1;grid-row:2}
  .score :global(.remove){grid-column:2;grid-row:1}
  .score :global(.letters){grid-template-columns:repeat(auto-fit,minmax(2.9em,1fr))}
  .foot{display:flex;flex-wrap:wrap;align-items:center;gap:8px 10px;border-top:1px solid var(--line);margin:2px -20px -18px;padding:12px 20px 14px}
  .foot .dim{flex:1 1 300px;display:grid;gap:2px;font-size:.86em}
  .said{flex-basis:100%;display:flex;gap:8px;align-items:start;background:var(--raise);border-radius:calc(var(--r)*.7);padding:8px 12px}
  .said :global(.ic){color:var(--accent);margin-top:1px}

  /* The sections the person hides and moves. */
  .sec{padding-top:4px}
  .sec+.sec{border-top:1px solid var(--line);padding-top:20px;margin-top:28px}
  .cols{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:22px 34px}
  .say{display:grid;grid-template-rows:auto minmax(0,1fr)}
  .others{margin-top:24px}
  /* One line of up to four, two lines of two, or one under the other: never three and one. */
  .four{display:grid;grid-template-columns:repeat(auto-fit,minmax(calc((100% - 72px)/4),1fr));gap:22px 24px}
  @media (max-width:1200px){.four{grid-template-columns:repeat(2,minmax(0,1fr))}}
  @media (max-width:720px){.four{grid-template-columns:minmax(0,1fr)}}
  .notes{display:grid;gap:12px;justify-items:start;padding:16px}
  .over{align-self:start;justify-content:center;margin-top:calc(1.2em + 3px);min-height:2.57em;padding-inline:8px}
  .solo{grid-template-columns:minmax(0,1fr)}
  .solo :global(.brief){grid-template-rows:7.5em}
  .mycollections{display:grid;gap:10px;padding:16px}
  .mycollections ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  .mycollections li{display:flex;flex-wrap:wrap;align-items:center;gap:2px 8px}
  .mycollections form{display:flex;gap:8px;flex-wrap:wrap}
  .mycollections .err{margin:0}
  .stack{display:grid;grid-template-columns:minmax(0,1fr);gap:26px;align-content:start;min-width:0}
  .passes{display:grid;gap:14px;padding:16px;max-width:36em}
  .pass{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,9.5em),1fr));gap:6px 12px}
  .pass+.pass{border-top:1px solid var(--line);padding-top:14px}
  .pass b{grid-column:1/-1}

  .remove{margin:30px 0 0 -8px}
  .remove:hover{color:var(--bad)}

  @media (max-width:1100px){
    .mine{grid-column:1/-1}
  }
  @media (max-width:860px){
    .cols{grid-template-columns:minmax(0,1fr)}
  }
  @media (max-width:720px){
    .mine{grid-template-columns:minmax(0,1fr) 6.86em}
    .in{gap:14px;padding:14px}
    .foot{margin:2px -14px -14px;padding:12px 14px}
    .mine :global(.stub){--big:2.57em}
  }
</style>
