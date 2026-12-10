<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { autosave } from "../lib/autosave";
  import { colorOf, KINDS, STATUSES, statusName, workMeta } from "../lib/library";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Cover, { hueOf } from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PassDates from "../lib/parts/PassDates.svelte";
  import ScoreInput from "../lib/parts/ScoreInput.svelte";
  import Stub from "../lib/parts/Stub.svelte";
  import TopicPicker from "../lib/parts/TopicPicker.svelte";
  import WorkForm from "../lib/parts/WorkForm.svelte";
  import { sourceName } from "../lib/sources";
  import { app, back, drafts, dropWork, fail, go, inOrder, notify, openTag, openTopic, refreshTags, refreshWorks, sentence, unsaved } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { CollectionCard, NewWork, Pass, Status, Work } from "../lib/types";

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
  const colorOfTag = (name: string) => colorOf(app.tags.find((x) => x.name === name)?.color);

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
</script>

<svelte:document onvisibilitychange={() => void saver.flush()} />

{#if work}
  {@const { media_type, status } = work}
  {@const unit = KINDS[media_type].unit}
  <div class="back" style:--h={hueOf(work.title)} style:--img={work.cover && `url(${JSON.stringify(api.coverUrl(work.cover))})`}></div>
  <div class="wrap">
    <button class="btn ghost" onclick={back}><Icon name="back" />{t.back}</button>
    <div class="work">
      <div class="side">
        <div class="art"><Cover {work} /></div>
        <button class="btn" disabled={picking} bind:this={chooseButton} onclick={chooseCover}>{t.work.chooseCover}</button>
        {#if work.cover}<button class="quiet" onclick={() => tell(() => api.removeCover(id))}>{t.work.removeCover}</button>{/if}
      </div>

      {#if editing}
        <section class="panel" aria-label={t.work.edit}>
          <h1 class="sr">{work.title}</h1>
          <WorkForm {work} onsave={saveEdit} oncancel={endEdit} />
        </section>
      {:else}
        <div class="about">
          <p class="dim">{[workMeta(work), work.creator].filter(Boolean).join(". ")}</p>
          <h1 style:--size="{size}px">{work.title}</h1>
          {#if work.topics.length}
            <div class="chips">
              {#each work.topics as topic (topic)}<button class="chip" onclick={() => openTopic(topic)}>{topic}</button>{/each}
            </div>
          {/if}
          {#if work.tags.length}
            <div class="chips">
              {#each work.tags as tag (tag)}<button class="chip" onclick={() => openTag(tag)}><i class="dot" style:background={colorOfTag(tag)}></i>{tag}</button>{/each}
            </div>
          {/if}
          {#if work.synopsis}<p class="syn">{work.synopsis}</p>{/if}
          {#if work.ratings.length}
            <ul class="ext" aria-label={t.work.externalRatings}>
              {#each work.ratings as r (r.origin)}
                <li><b>{t.work.origins[r.origin] ?? r.origin}</b> {r.shown}{#if r.via}{" "}<span class="dim">{t.work.ratingVia(sourceName(r.via))}</span>{/if}</li>
              {/each}
            </ul>
          {/if}
          {#if work.source}
            <div class="sync">
              <p class="dim from">{t.work.dataFrom(sourceName(work.source))}</p>
              <button class="btn" disabled={syncing} bind:this={syncButton} onclick={sync}>{syncing ? t.work.syncing : t.work.sync}</button>
              <p class="dim" role="status">{syncSaid}</p>
            </div>
          {/if}
          <button class="btn" bind:this={editButton} onclick={edit}><Icon name="edit" />{t.work.edit}</button>
        </div>
      {/if}

      <div class="mine">
        <Stub score={shownScore} settings={app.settings} />
        <div class="in">
          <div class="state">
            <label for="{uid}-status">{t.work.status}</label>
            <select id="{uid}-status" bind:this={statusField} bind:value={() => wanted ?? status, setStatus} onkeydown={onStatusKey}>
              {#each STATUSES as s (s)}<option value={s}>{statusName(s, media_type)}</option>{/each}
            </select>
          </div>
          {#if current}
            {#key current.id}
              <PassDates
                pass={current}
                started={status !== "planned" || current.started_on !== null}
                finished={status === "finished" || current.finished_on !== null}
                onsave={(dates) => setDates(current.id, dates)} />
            {/key}
          {/if}
          {#if unit && current}
            <div class="count" role="group" aria-labelledby="{uid}-progress">
              <b id="{uid}-progress">{t.work.progress}</b>
              <label>{t.work.done}<input class="field" type="number" min="0" max="1000000" step="1" value={current.done} bind:this={doneField} onchange={(e) => saveNumber(e.currentTarget, false)} /></label>
              <label>{t.work.total}<input class="field" type="number" min="1" max="1000000" step="1" placeholder={t.work.noTotal} value={work.total ?? ""} bind:this={totalField} onchange={(e) => saveNumber(e.currentTarget, true)} /></label>
              <p class="dim">{work.total ? t.work.progressOf(current.done, t.units[unit](work.total)) : t.units[unit](current.done)}</p>
              <p class="err" role="alert">{progressError}</p>
            </div>
          {/if}
          {#if status === "finished"}
            <div class="again">
              <button class="btn" onclick={again}>{t.verbs[KINDS[media_type].verb].again}</button>
              {#if earlier.length}
                <p class="dim">{t.verbs[KINDS[media_type].verb].times(earlier.length + 1)}</p>
              {/if}
            </div>
          {/if}
        </div>
      </div>
    </div>

    <div class="below">
      <section aria-labelledby="{uid}-opinion">
        <h2 id="{uid}-opinion">{t.work.opinion}</h2>
        <div class="panel opinion">
          <ScoreInput
            solo
            score={work.score}
            settings={app.settings}
            onlive={(v) => (live = v === work?.score ? undefined : v)}
            onsave={(v) => tell(() => api.setScore(id, v))} />
          <textarea
            class="field"
            aria-label={t.work.review}
            aria-describedby="{uid}-error"
            placeholder={t.work.reviewHint}
            bind:value={review}
            oninput={onReview}
            onblur={() => void saver.flush()}></textarea>
          <div>
            <p class="note" role="status">{note}</p>
            <p class="err" role="alert" id="{uid}-error">{#if reviewError}{reviewError} {t.work.notSaved}{/if}</p>
          </div>
        </div>
      </section>

      <section aria-labelledby="{uid}-tags">
        <h2 id="{uid}-tags">{t.tags.label}</h2>
        <div class="panel">
          <TopicPicker topics={tags} all={tagNames} words={t.tags} ordered={false} onchange={setTags} />
        </div>
      </section>

      <section aria-labelledby="{uid}-collections">
        <h2 id="{uid}-collections" tabindex="-1" bind:this={collectionsHeading}>{t.collections.ofWork}</h2>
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
              <button class="btn main">{t.collections.create}</button>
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
      </section>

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
  .about .chips+.chips{margin-top:8px}
  .about .chip:hover,.side .quiet:hover{color:var(--ink)}
  .about .chip:hover{border-color:var(--dim)}

  .ghost{margin:-8px 0 14px -10px;padding:5px 10px;border-color:transparent;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--raise) 70%,transparent)}
  .quiet{border:0;background:none;padding:4px 8px;border-radius:calc(var(--r)*.5);font-size:.9em;color:var(--dim)}
  .quiet:hover{color:var(--ink);text-decoration:underline}

  .work{display:grid;grid-template-columns:220px minmax(0,1fr) 208px;gap:30px;align-items:start;margin-bottom:26px}
  .side{display:grid;gap:8px;justify-items:stretch}
  .art{position:relative;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);margin-bottom:4px}
  h1{font-size:var(--size);margin:4px 0 12px;overflow-wrap:anywhere;text-wrap:balance}
  .about p{overflow-wrap:anywhere}
  .syn{max-width:66ch;margin:14px 0 0;white-space:pre-line}
  .ext{list-style:none;margin:14px 0 0;padding:0;display:flex;flex-wrap:wrap;gap:4px 18px}
  .sync{display:flex;flex-wrap:wrap;align-items:center;gap:6px 12px;margin-top:10px}
  .sync p{margin:0;font-size:.86em}
  .sync [role=status]{flex-basis:100%}
  .about>.btn{margin-top:18px}
  .work>.panel{container-type:inline-size}

  .mine{border-radius:var(--r);overflow:hidden;background:var(--panel);box-shadow:var(--shade)}
  .mine :global(.stub){border:0;border-bottom:2px dashed var(--bg);padding:18px 8px 16px}
  .mine :global(.stub)::before{top:auto;bottom:-8px;left:-8px}
  .mine :global(.stub)::after{left:auto;right:-8px;bottom:-8px}
  .mine :global(.stub strong){font-size:62px}
  .mine :global(.stub span){font-size:14px}
  .in{padding:14px;display:grid;gap:10px}
  .state,.again{display:grid;gap:3px}
  .count{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px 10px}
  .count b,.count p{grid-column:1/-1}
  .count p{font-size:.86em;margin:0}
  .count label{display:grid;gap:3px;font-size:.86em;color:var(--dim)}
  .count input{width:100%}
  .again{gap:8px;margin-top:2px}
  .again p{font-size:.86em;text-align:center}
  .state label{font-size:.86em;color:var(--dim)}
  select{width:100%}

  .below{display:grid;grid-template-columns:minmax(0,640px) minmax(0,1fr);gap:26px 30px;align-items:start;border-top:1px solid var(--line);padding-top:18px}
  .opinion{display:grid;gap:12px;padding:16px}
  textarea{width:100%;min-height:96px;field-sizing:content;resize:none;padding:8px 10px}
  .note{min-height:1.4em;margin:-6px 0 -8px;font-size:.86em;color:var(--dim)}
  .mycollections{display:grid;gap:10px;padding:16px}
  .mycollections ul{list-style:none;margin:0;padding:0;display:grid;gap:6px}
  .mycollections li{display:flex;align-items:center;gap:8px}
  .mycollections form{display:flex;gap:8px;flex-wrap:wrap}
  .mycollections .err{margin:0}
  .passes{display:grid;gap:14px;padding:16px}
  .pass{display:grid;grid-template-columns:repeat(2,minmax(0,190px));gap:6px 12px}
  .pass+.pass{border-top:1px solid var(--line);padding-top:14px}
  .pass b{grid-column:1/-1}

  .remove{margin:30px 0 0 -8px}
  .remove:hover{color:#e5604f}

  @media (max-width:1040px){
    .work{grid-template-columns:150px minmax(0,1fr)}
    .mine{grid-column:1/-1}
    .in{grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px 14px;align-content:center}
    .again{align-content:end}
    .below{grid-template-columns:minmax(0,1fr)}
  }
  @media (min-width:721px) and (max-width:1040px){
    .mine{display:grid;grid-template-columns:208px minmax(0,1fr)}
    .mine :global(.stub){border-bottom:0;border-right:2px dashed var(--bg)}
    .mine :global(.stub)::before{top:-8px;left:auto;right:-8px}
  }
  @media (max-width:720px){
    .work{grid-template-columns:minmax(0,1fr)}
    .side{grid-template:1fr auto auto/150px auto;gap:8px 16px;justify-items:start}
    .art{grid-row:1/-1;width:100%;margin:0}
    .side .btn{grid-row:2}
    .side .quiet{grid-row:3;margin-left:-8px}
    h1{font-size:min(var(--size),32px)}
  }
</style>
