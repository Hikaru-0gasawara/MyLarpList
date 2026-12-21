<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { formatDay } from "../lib/dates";
  import { KINDS, STATUSES, statusName } from "../lib/library";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import NoPictures from "../lib/parts/NoPictures.svelte";
  import PassDates from "../lib/parts/PassDates.svelte";
  import ScoreInput from "../lib/parts/ScoreInput.svelte";
  import Stub from "../lib/parts/Stub.svelte";
  import TopicPicker from "../lib/parts/TopicPicker.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import { partUnit } from "../lib/parts";
  import { numbersOf } from "../lib/progress";
  import { sourceName } from "../lib/sources";
  import { app, drafts, dropWork, fail, go, inOrder, notify, openTag, openTopic, refreshTags, refreshWorks, sentence, unsaved } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard, NewWork, Pass, Status, Work } from "../lib/types";
  import { sectionsOf, type SectionKey } from "../lib/work";
  import People from "./work/People.svelte";
  import Facts from "./work/Facts.svelte";
  import Frame from "./work/Frame.svelte";
  import Parts from "./work/Parts.svelte";
  import Scores from "./work/Scores.svelte";
  import Trailer from "./work/Trailer.svelte";
  import Watch from "./work/Watch.svelte";

  // One page is one work: App.svelte makes another for another work, so what is being saved here never changes owner.
  const { id: given }: { id: number } = $props();
  const id = untrack(() => given);

  const uid = $props.id();
  let work = $state.raw<Work | null>(null);
  let live = $state<number | null | undefined>(undefined); // the score being tried, when it is not the stored one
  let wanted = $state<Status | undefined>(undefined); // the status chosen and not answered yet
  let review = $state(""); // never written by an answer: it is the text of the person
  let note = $state("");
  let reviewError = $state("");
  let progressError = $state("");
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
  const earlier = $derived(work?.passes.slice(0, -1).reverse() ?? []);

  inOrder(() => api.getWork(id)).then(
    (found) => {
      work = found;
      tags = found.tags;
      review = drafts.get(id) ?? found.review;
      if (drafts.has(id)) onReview(); // it could not be saved the last time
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
    if (!collectionError) {
      creating = false;
      newName = "";
    }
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

  // Each field saves when the person leaves it or presses Enter, which is when the browser fires `change`.
  // True when what is typed is stored, or was not a change.
  async function saveNumber(field: HTMLInputElement, total: boolean) {
    const text = field.value.trim();
    // `type=number` reads "" for what it cannot read (4e) as well as for an empty field.
    if (field.validity.badInput) return (progressError = t.work.badProgress), false;
    if (text === "" && !total) {
      field.value = String(current?.done ?? 0); // a blank Done is no change
      progressError = "";
      return true;
    }
    const n = text === "" ? null : Number(text);
    if (n !== null && (!Number.isInteger(n) || n < 0)) return (progressError = t.work.badProgress), false;
    try {
      await change(() => (total ? api.setTotal(id, n) : api.setProgress(id, n!)));
      progressError = "";
      if (total && field.value.trim() === text) writeTotal(field); // 024 is 24
      return true;
    } catch (e) {
      progressError = sentence(e);
      // The field goes back to what is stored; the number typed is not.
      field.value = String((total ? work?.total : work?.passes.at(-1)?.done) ?? "");
      return false;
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
      if (!field || field.value.trim() === String((total ? work?.total : current?.done) ?? "")) return false;
      return !(await saveNumber(field, total));
    };
    unsaved.add(check);
    return () => void unsaved.delete(check);
  });

  async function again() {
    // By the second press of a double click the work is no longer finished.
    await tell(async () => (work!.status === "finished" ? api.startAgain(id) : work!));
    if (document.activeElement === document.body) statusField?.focus(); // the button went away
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

  async function sync() {
    syncing = true;
    const last = syncSaid;
    syncSaid = ""; // emptied first, so the same sentence again is still a change a screen reader reads
    let said: string | null = null;
    try {
      // Outside the line, because it can wait on a site; only reading the work again goes in it.
      said = await api.syncWork(id);
      if (said !== null) await change(() => api.getWork(id));
    } catch (e) {
      said = sentence(e);
    }
    await tick();
    syncSaid = said ?? last; // synced a moment ago: the last sentence stays
    syncing = false;
    await tick();
    if (document.activeElement === document.body) syncButton?.focus(); // a button that is off loses the focus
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

  // The sections below the ticket, each drawn by its snippet. `links` has nothing to draw yet.
  const DRAWN: Partial<Record<SectionKey, Snippet<[Work]>>> = { scores: scoresSection, story: storySection, facts: factsSection, watch: watchSection, parts: partsSection, people: peopleSection, mine: mineSection };
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

{#snippet scoresSection(w: Work)}
  <Scores work={w} score={shownScore} />
{/snippet}

{#snippet partsSection(w: Work)}
  {@const unit = partUnit(w.media_type, app.settings)}
  {#if unit}
    <!-- Another unit is another list, with another part chosen. -->
    {#key unit}
      <Parts
        work={w}
        {unit}
        onscore={({ season, number }, score) => change(() => api.setPartScore(id, { unit, season, number }, score))}
        onreview={async ({ season, number }, text) => void (gone || (await change(() => api.setPartReview(id, { unit, season, number }, text))))}
        oncount={(season, count) => change(() => api.setPartCount(id, unit, season, count))} />
    {/key}
  {/if}
{/snippet}

{#snippet storySection(w: Work)}
  <div class="cols story" class:solo={!w.synopsis}>
    {#if w.synopsis}
      <div>
        <h2>{t.form.synopsis}</h2>
        <p class="syn">{w.synopsis}</p>
      </div>
    {/if}
    <div>
      <h2><label for="{uid}-review">{t.work.review}</label></h2>
      <textarea
        id="{uid}-review"
        class="field"
        aria-describedby="{uid}-error"
        placeholder={t.work.reviewHint}
        bind:value={review}
        oninput={onReview}
        onblur={() => void saver.flush()}></textarea>
      <p class="note" role="status">{note}</p>
      <p class="err" role="alert" id="{uid}-error">{#if reviewError}{reviewError} {t.work.notSaved}{/if}</p>
    </div>
  </div>
{/snippet}

{#snippet factsSection(w: Work)}
  <Facts work={w} />
{/snippet}

{#snippet watchSection(w: Work)}
  <Watch watch={w.watch!} />
{/snippet}

{#snippet peopleSection(w: Work)}
  <div class="stack">
    {#if w.cast?.data.length}<People title={t.work.cast} people={w.cast} said={t.work.as} />{/if}
    {#if w.crew?.data.length}<People title={t.work.crew} people={w.crew} />{/if}
    {#if w.trailer || earlier.length}
      <div class="cols">
        {#if w.trailer}
          <Trailer trailer={w.trailer} />
        {/if}
        {#if earlier.length}
          <section aria-labelledby="{uid}-earlier">
            <h2 id="{uid}-earlier">{t.work.earlier}</h2>
            <div class="panel passes">
              {#each earlier as pass, i (pass.id)}
                <div class="pass" role="group" aria-label={t.work.nth(earlier.length - i)}>
                  <b>{t.work.nth(earlier.length - i)}</b>
                  <PassDates {pass} started finished onsave={(dates) => setDates(pass.id, dates)} />
                </div>
              {/each}
            </div>
          </section>
        {/if}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet mineSection()}
  <div class="cols">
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
              <li>
                <button class="chip" onclick={() => go({ screen: "collection", id: cid })}>{cname}</button>
                <button class="quiet" data-leave={cid} aria-label={t.collections.removeFrom(cname)} onclick={() => leave(cid)}>{t.collections.remove}</button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="dim">{t.collections.notIn}</p>
        {/if}
        {#if creating}
          <form onsubmit={createCollection} aria-label={t.collections.new}>
            <input class="field" bind:this={newField} bind:value={newName} maxlength="80" required aria-label={t.collections.name} />
            <button class="btn">{t.collections.create}</button>
            <button type="button" class="btn" onclick={() => ((creating = false), (collectionError = ""))}>{t.form.cancel}</button>
          </form>
        {:else}
          <select aria-label={t.collections.addTo} bind:value={pick} onchange={onPick}>
            <option value="">{t.collections.addTo}</option>
            {#each offered as c (c.id)}<option value={String(c.id)}>{c.name}</option>{/each}
            <option value="new">{t.collections.newOption}</option>
          </select>
        {/if}
        <p class="err" role="alert">{collectionError}</p>
      </div>
    </div>
  </div>
{/snippet}

{#snippet side()}
  {#if work?.source === "imdb" && work.media_type === "movie" && !(work.cover && work.cast?.data.length)}<NoPictures />{/if}
  <button class="btn" disabled={picking} bind:this={chooseButton} onclick={() => choosePicture(api.pickCover, () => chooseButton)}>{t.work.chooseCover}</button>
  {#if work?.cover}<button class="quiet" onclick={() => removePicture(api.removeCover, () => chooseButton)}>{t.work.removeCover}</button>{/if}
  <button class="btn" disabled={picking} bind:this={bannerButton} onclick={() => choosePicture(api.pickBanner, () => bannerButton)}>{t.work.chooseBanner}</button>
  {#if work?.banner}<button class="quiet" onclick={() => removePicture(api.removeBanner, () => bannerButton)}>{t.work.removeBanner}</button>{/if}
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
  <div class="mine">
    <div class="in">
      <div class="state">
        <label for="{uid}-status">{[t.work.status, w.passes.length > 1 && t.work.nth(w.passes.length)].filter(Boolean).join(" · ")}</label>
        <select id="{uid}-status" bind:this={statusField} bind:value={() => wanted ?? status, setStatus} onkeydown={onStatusKey}>
          {#each STATUSES as s (s)}<option value={s}>{statusName(s, media_type)}</option>{/each}
        </select>
        {#if current}
          {#key current.id}
            <PassDates
              pass={current}
              started={status !== "planned" || current.started_on !== null}
              finished={status === "finished" || current.finished_on !== null}
              onsave={(dates) => setDates(current.id, dates)} />
          {/key}
        {/if}
        {#if status === "finished"}
          <button class="btn again" onclick={again}>{t.verbs[KINDS[media_type].verb].again}</button>
          {#if earlier.length}<p class="dim times">{t.verbs[KINDS[media_type].verb].times(earlier.length + 1)}</p>{/if}
        {/if}
      </div>
      {#if unit && current}
        {@const n = numbersOf({ ...w, done: current.done })}
        {@const amount = t.units[unit]}
        <div class="count" role="group" aria-labelledby="{uid}-progress">
          <b id="{uid}-progress">{t.work.progress}</b>
          <label>{t.work.done}<input class="field" type="number" min="0" max="1000000" step="1" value={current.done} bind:this={doneField} onchange={(e) => saveNumber(e.currentTarget, false)} /></label>
          <label>{t.work.total}<input class="field" type="number" min="1" max="1000000" step="1" placeholder={t.work.noTotal} {@attach followTotal} bind:this={totalField} onchange={(e) => saveNumber(e.currentTarget, true)} onblur={(e) => e.currentTarget.value === shownTotal && writeTotal(e.currentTarget)} /></label>
          <!-- The +1 of stage C goes here. -->
          {#if n.percent !== null}<div class="bar" aria-hidden="true"><i style:width="{n.percent}%"></i></div>{/if}
          {#if n.total}<p class="dim">{n.soFar ? t.progress.ofSoFar(n.done, n.total) : t.work.progressOf(n.done, amount(n.total))}</p>{/if}
          <p class="err" role="alert">{progressError}</p>
          <p>{n.left ? t.progress.left(amount(n.left)) : n.left === 0 ? t.work.all(amount(n.total!)) : t.work.noTotalYet(amount(n.done))}</p>
        </div>
      {/if}
      <div class="score" class:wide={!(unit && current)}>
        <span class="lab">{t.score.label}</span>
        <ScoreInput
          solo
          score={w.score}
          settings={app.settings}
          onlive={(v) => (live = v === work?.score ? undefined : v)}
          onsave={(v) => tell(() => api.setScore(id, v))} />
      </div>
      {#if w.source}
        <div class="sync">
          <button class="btn" disabled={syncing} bind:this={syncButton} onclick={sync}>{syncing ? t.work.syncing : t.work.sync}</button>
          <p class="dim">{#if w.fetched_on}{t.work.lastSynced(formatDay(w.fetched_on, app.settings), sourceName(w.source))}{" "}{/if}{t.work.syncHint}</p>
          <!-- Empty, it stays for the screen reader without showing its box. -->
          <p class="said" class:sr={!syncSaid} role="status"><Icon name="info" /><span>{syncSaid}</span></p>
        </div>
      {/if}
    </div>
    <Stub score={shownScore} settings={app.settings} />
  </div>
{/snippet}

{#if work}
  <Frame {work} cover={work.cover && api.coverUrl(work.cover)} banner={work.banner && api.coverUrl(work.banner)} ontopic={openTopic} {side} {ticket} form={editing ? form : undefined}>
    {#each sectionsOf(work, app.settings) as key (key)}
      {@const draw = DRAWN[key]}
      {#if draw}<section class="sec" aria-label={t.work.sections[key]}>{@render draw(work)}</section>{/if}
    {/each}

    <button class="quiet remove" onclick={() => sure?.show()}>{t.work.remove}</button>
    <Confirm bind:this={sure} title={t.work.removeTitle(work.title)} text={t.work.removeText} yes={t.work.removeYes} onyes={remove} />
  </Frame>
{:else}
  <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
  <div style:height="{app.scroll + innerHeight}px"></div>
{/if}

<style>
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}

  /* The ticket: your part, with the score on its stub at the right edge. */
  .mine{container-type:inline-size;align-self:start;margin-top:22px;display:grid;grid-template-columns:minmax(0,1fr) 9.14em;border-radius:var(--r);overflow:clip;background:var(--panel);box-shadow:var(--shade)}
  .mine :global(.stub strong){font-size:3.57em}
  .mine :global(.stub span){font-size:.93em}
  .in{display:grid;grid-template-columns:minmax(0,1fr);gap:14px 22px;padding:16px 18px;min-width:0}
  .state,.score{display:grid;gap:5px;align-content:start;min-width:0}
  .state>label,.lab,.count b{font-size:.86em;font-weight:400;color:var(--dim)}
  .again{justify-self:start;margin-top:4px}
  .times{font-size:.86em}
  select{width:100%}
  .count{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px 10px;align-content:start}
  .count b,.count p,.bar{grid-column:1/-1}
  .count p{font-size:.86em;margin:0}
  .count label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  .count input{width:100%}
  .bar{height:5px;border-radius:9px;background:var(--raise);overflow:hidden;margin-top:3px}
  .bar i{display:block;height:100%;background:var(--dim)}
  .sync{grid-column:1/-1;display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;border-top:1px solid var(--line);margin:2px -18px -16px;padding:12px 18px 14px}
  .sync .dim{flex:1 1 300px;font-size:.86em}
  .said{flex-basis:100%;display:flex;gap:8px;align-items:start;background:var(--raise);border-radius:calc(var(--r)*.7);padding:8px 12px}
  .said :global(.ic){color:var(--accent);margin-top:1px}

  /* The sections the person hides and moves. */
  .sec{border-top:1px solid var(--line);padding-top:20px;margin-top:28px}
  .cols{display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,1fr);gap:22px 34px}
  .story.solo{grid-template-columns:minmax(0,640px)}
  .syn{max-width:68ch;white-space:pre-line;overflow-wrap:anywhere}
  textarea{width:100%;min-height:110px;field-sizing:content;resize:none;padding:8px 10px;line-height:1.5}
  .note{min-height:1.3em;margin-top:4px;font-size:.86em;color:var(--dim)}
  .mycollections{display:grid;gap:10px;padding:16px}
  .mycollections ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  .mycollections li{display:flex;flex-wrap:wrap;align-items:center;gap:2px 8px}
  .mycollections form{display:flex;gap:8px;flex-wrap:wrap}
  .mycollections .err{margin:0}
  .stack{display:grid;grid-template-columns:minmax(0,1fr);gap:26px;align-content:start;min-width:0}
  .passes{display:grid;gap:14px;padding:16px;max-width:424px}
  .pass{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,9.5em),1fr));gap:6px 12px}
  .pass+.pass{border-top:1px solid var(--line);padding-top:14px}
  .pass b{grid-column:1/-1}

  .remove{margin:30px 0 0 -8px}
  .remove:hover{color:#e5604f}

  /* By the width of the ticket, not of the window: the menu and the cover take their part of it, and the text has its size.
     In two columns the score is under the progress; without progress, it takes its place. */
  @container (min-width:40em){
    .in{grid-template-columns:minmax(0,.8fr) minmax(0,1.1fr)}
    .state,.score.wide{grid-row:span 2}
  }
  @container (min-width:62em){
    .in{grid-template-columns:minmax(0,.8fr) minmax(0,1.1fr) minmax(0,1.1fr)}
    .state,.score.wide{grid-row:auto}
    .score.wide{grid-column:span 2}
  }
  @media (max-width:1100px){
    .mine{grid-column:1/-1}
  }
  @media (max-width:860px){
    .cols{grid-template-columns:minmax(0,1fr)}
  }
  @media (max-width:720px){
    .mine{grid-template-columns:minmax(0,1fr) 6.86em}
    .in{gap:12px 14px;padding:14px}
    .sync{margin:2px -14px -14px;padding:12px 14px}
    .mine :global(.stub strong){font-size:2.57em}
  }
</style>
