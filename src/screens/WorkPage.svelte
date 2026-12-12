<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { formatDay } from "../lib/dates";
  import { KINDS, STATUSES, statusName } from "../lib/library";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Cover, { hueOf } from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PassDates from "../lib/parts/PassDates.svelte";
  import ScoreInput from "../lib/parts/ScoreInput.svelte";
  import Stub from "../lib/parts/Stub.svelte";
  import TopicPicker from "../lib/parts/TopicPicker.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import { numbersOf } from "../lib/progress";
  import { sourceName } from "../lib/sources";
  import { app, back, drafts, dropWork, fail, go, inOrder, notify, openTag, openTopic, refreshTags, refreshWorks, sentence, unsaved } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard, NewWork, Pass, Status, Work } from "../lib/types";
  import { sectionsOf, type SectionKey } from "../lib/work";
  import Cast from "./work/Cast.svelte";
  import Facts from "./work/Facts.svelte";
  import Scores from "./work/Scores.svelte";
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
  let statusField = $state<HTMLSelectElement>();
  let tags = $state<string[]>([]); // the tags as the person left them, before Rust has answered
  let sentTags = 0; // changes of tags sent so far
  let left = false; // the page was closed
  let gone = false; // the work was deleted

  const shownScore = $derived(live === undefined ? (work?.score ?? null) : live);
  const current = $derived(work?.passes.at(-1));
  const earlier = $derived(work?.passes.slice(0, -1).reverse() ?? []);
  // As large as the title allows: a long one must not push everything else out of the window.
  const size = $derived(Math.max(24, Math.min(42, 42 * Math.sqrt(44 / (work?.title.length || 1)))));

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

  async function chooseCover() {
    picking = true;
    try {
      // Outside the line, because it waits for the person. What came with it may be old by now.
      if (await api.pickCover(id)) await change(() => api.getWork(id));
    } catch (e) {
      fail(e);
    }
    picking = false;
    await tick();
    if (document.activeElement === document.body) chooseButton?.focus(); // a button that is off loses the focus
  }

  async function removeCover() {
    await tell(() => api.removeCover(id));
    await tick();
    if (document.activeElement === document.body) chooseButton?.focus(); // the button that was pressed is gone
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

  // The sections below the ticket, each drawn by its snippet. `parts` and `links` have nothing to draw yet.
  const DRAWN: Partial<Record<SectionKey, Snippet<[Work]>>> = { scores: scoresSection, story: storySection, facts: factsSection, watch: watchSection, people: peopleSection, mine: mineSection };
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

{#snippet scoresSection(w: Work)}
  <Scores work={w} score={shownScore} />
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
  <div class="cols">
    {#if w.cast?.data.length}<Cast cast={w.cast} />{/if}
    {#if w.trailer || earlier.length}
      <div class="stack">
        {#if w.trailer}
          {@const trailer = w.trailer}
          <div>
            <div class="head">
              <h2>{t.work.trailer}</h2>
              <span class="via">{t.work.ratingVia(sourceName(trailer.source))}</span>
            </div>
            <button class="trailer" onclick={() => api.openLink(trailer.data.url).catch(fail)}>
              <span class="play" aria-hidden="true"><Icon name="play" /></span>
              <span><b>{trailer.data.name || t.work.trailer}</b> <span class="dim">{t.work.inBrowser}</span></span>
            </button>
          </div>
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

{#if work}
  {@const { media_type, status } = work}
  {@const unit = KINDS[media_type].unit}
  <div class="back" style:--h={hueOf(work.title)} style:--img={work.cover && `url(${JSON.stringify(api.coverUrl(work.cover))})`}></div>
  <div class="wrap">
    <button class="btn ghost" onclick={back}><Icon name="back" />{t.back}</button>
    <div class="top">
      <div class="side">
        <div class="art"><Cover {work} /></div>
        <button class="btn" disabled={picking} bind:this={chooseButton} onclick={chooseCover}>{t.work.chooseCover}</button>
        {#if work.cover}<button class="quiet" onclick={removeCover}>{t.work.removeCover}</button>{/if}
        <button class="btn" bind:this={editButton} onclick={edit}><Icon name="edit" />{t.work.edit}</button>
      </div>

      <div class="about">
        {#if editing}
          <section class="panel" aria-label={t.work.edit}>
            <h1 class="sr">{work.title}</h1>
            <WorkForm {work} onsave={saveEdit} oncancel={endEdit} />
          </section>
        {:else}
          <h1 style:--size="{size}px">{work.title}</h1>
          <p class="dim meta">{[t.types[media_type].one, work.year, work.creator].filter(Boolean).join(" · ")}</p>
          {#if work.topics.length}
            <!-- The first three, as on the card: all of them are in Details. -->
            <div class="chips">
              {#each work.topics.slice(0, 3) as topic (topic)}<button class="chip" onclick={() => openTopic(topic)}>{topic}</button>{/each}
            </div>
          {/if}
        {/if}
      </div>

      <div class="mine">
        <div class="in">
          <div class="state">
            <label for="{uid}-status">{[t.work.status, work.passes.length > 1 && t.work.nth(work.passes.length)].filter(Boolean).join(" · ")}</label>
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
            {@const n = numbersOf({ ...work, done: current.done })}
            {@const amount = t.units[unit]}
            <div class="count" role="group" aria-labelledby="{uid}-progress">
              <b id="{uid}-progress">{t.work.progress}</b>
              <label>{t.work.done}<input class="field" type="number" min="0" max="1000000" step="1" value={current.done} bind:this={doneField} onchange={(e) => saveNumber(e.currentTarget, false)} /></label>
              <label>{t.work.total}<input class="field" type="number" min="1" max="1000000" step="1" placeholder={t.work.noTotal} value={work.total ?? ""} bind:this={totalField} onchange={(e) => saveNumber(e.currentTarget, true)} /></label>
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
              score={work.score}
              settings={app.settings}
              onlive={(v) => (live = v === work?.score ? undefined : v)}
              onsave={(v) => tell(() => api.setScore(id, v))} />
          </div>
          {#if work.source}
            <div class="sync">
              <button class="btn" disabled={syncing} bind:this={syncButton} onclick={sync}>{syncing ? t.work.syncing : t.work.sync}</button>
              <p class="dim">{#if work.fetched_on}{t.work.lastSynced(formatDay(work.fetched_on, app.settings), sourceName(work.source))}{" "}{/if}{t.work.syncHint}</p>
              <!-- Empty, it stays for the screen reader without showing its box. -->
              <p class="said" class:sr={!syncSaid} role="status"><Icon name="info" /><span>{syncSaid}</span></p>
            </div>
          {/if}
        </div>
        <Stub score={shownScore} settings={app.settings} />
      </div>
    </div>

    {#each sectionsOf(work, app.settings) as key (key)}
      {@const draw = DRAWN[key]}
      {#if draw}<section class="sec" aria-label={t.work.sections[key]}>{@render draw(work)}</section>{/if}
    {/each}

    <button class="quiet remove" onclick={() => sure?.show()}>{t.work.remove}</button>
    <Confirm bind:this={sure} title={t.work.removeTitle(work.title)} text={t.work.removeText} yes={t.work.removeYes} onyes={remove} />
  </div>
{:else}
  <!-- Keeps the height, so that Back can return to where this page was scrolled. -->
  <div style:height="{app.scroll + innerHeight}px"></div>
{/if}

<style>
  .back{position:absolute;inset:0 0 auto;height:460px;overflow:hidden;pointer-events:none;mask:linear-gradient(#000 20%,transparent)}
  /* Under the picture, the color of the cover that is drawn from the title: without a picture the top is not a hole. */
  .back::before{content:"";position:absolute;inset:-60px;background:var(--img,none) center 30%/cover,linear-gradient(165deg,oklch(.5 .07 var(--h)),oklch(.36 .06 calc(var(--h) + 24)));filter:blur(46px) contrast(.5) saturate(2.8) brightness(.7);opacity:.45}
  :global([data-theme=light]) .back::before{filter:blur(46px) contrast(.5) saturate(2.8) brightness(1.3);opacity:.4}
  /* The contrast above keeps a white cover dark enough, and a black one light enough, for the text over it. */
  .about .dim,.about .chip,.side .quiet{color:color-mix(in srgb,var(--ink) 55%,var(--dim))}
  .about .chip{border-color:color-mix(in srgb,var(--ink) 22%,transparent)}
  .about .chip:hover,.side .quiet:hover{color:var(--ink)}
  .about .chip:hover{border-color:var(--dim)}

  .ghost{margin:-8px 0 14px -10px;padding:5px 10px;border-color:transparent;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--raise) 70%,transparent)}
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}

  /* The top: the cover and its buttons on the left; the title, and below it the ticket, on the right. */
  .top{display:grid;grid-template-columns:200px minmax(0,1fr);grid-template-rows:auto 1fr;gap:0 30px}
  .side{grid-row:1/3;display:grid;gap:8px;align-content:start}
  .side .btn{white-space:normal}
  .art{position:relative;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);margin-bottom:4px}
  .about{padding-top:6px;min-width:0}
  .about>.panel{container-type:inline-size}
  h1{font-size:var(--size);margin:4px 0 6px;overflow-wrap:anywhere;text-wrap:balance}
  .about p{overflow-wrap:anywhere}
  .meta{margin-bottom:14px}

  /* The ticket: your part, with the score on its stub at the right edge. */
  .mine{align-self:start;margin-top:22px;display:grid;grid-template-columns:minmax(0,1fr) 128px;border-radius:var(--r);overflow:hidden;background:var(--panel);box-shadow:var(--shade)}
  .mine :global(.stub strong){font-size:50px}
  .mine :global(.stub span){font-size:13px}
  .in{display:grid;grid-template-columns:minmax(150px,.8fr) minmax(200px,1.1fr) minmax(220px,1.1fr);gap:14px 22px;padding:16px 18px;min-width:0}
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
  .mycollections li{display:flex;align-items:center;gap:8px}
  .mycollections form{display:flex;gap:8px;flex-wrap:wrap}
  .mycollections .err{margin:0}
  .stack{display:grid;gap:26px;align-content:start;min-width:0}
  .head{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 12px;margin-bottom:12px}
  .head h2{margin:0}
  .via{font-size:.86em;color:var(--dim)}
  .trailer{display:flex;align-items:center;gap:12px;width:100%;max-width:360px;padding:12px 14px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);text-align:left}
  .trailer:hover{border-color:var(--dim)}
  .trailer b{display:block;overflow-wrap:anywhere}
  .trailer .dim{font-size:.86em}
  .play{flex:none;display:grid;place-items:center;width:2.6em;height:2.6em;border-radius:50%;background:var(--raise)}
  .play :global(.ic){fill:currentColor;stroke:none;margin-left:2px}
  .passes{display:grid;gap:14px;padding:16px;max-width:640px}
  .pass{display:grid;grid-template-columns:repeat(2,minmax(0,190px));gap:6px 12px}
  .pass+.pass{border-top:1px solid var(--line);padding-top:14px}
  .pass b{grid-column:1/-1}

  .remove{margin:30px 0 0 -8px}
  .remove:hover{color:#e5604f}

  /* Without progress, the score takes its place. */
  @media (min-width:861px){
    .score.wide{grid-column:span 2}
  }
  @media (max-width:1100px){
    .top{grid-template-columns:170px minmax(0,1fr)}
    .side{grid-row:auto}
    .mine{grid-column:1/-1}
  }
  @media (max-width:860px){
    .cols{grid-template-columns:minmax(0,1fr)}
    .in{grid-template-columns:repeat(2,minmax(0,1fr))}
    .score{grid-column:1/-1}
  }
  @media (max-width:720px){
    .top{grid-template-columns:116px minmax(0,1fr);gap:0 16px}
    .mine{grid-template-columns:minmax(0,1fr) 96px}
    .in{gap:12px 14px;padding:14px}
    .sync{margin:2px -14px -14px;padding:12px 14px}
    .mine :global(.stub strong){font-size:36px}
    h1{font-size:min(var(--size),30px)}
  }
  @media (max-width:560px){
    .in{grid-template-columns:minmax(0,1fr)}
  }
</style>
