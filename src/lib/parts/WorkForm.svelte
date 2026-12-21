<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../api";
  import { isPastDay } from "../dates";
  import { onTypes, sameText, STATUSES, statusName, workMeta } from "../library";
  import { app, fail, go, sentence, shownWorks, type AddFields } from "../state.svelte";
  import { t } from "../strings";
  import type { MediaType, NewWork, Work } from "../types";
  import DateInput from "./DateInput.svelte";
  import TopicPicker from "./TopicPicker.svelte";

  // With `work` it edits that work. Without it, it adds one into `fields`: `title` and `type` come from the search,
  // and are followed until the person changes them here.
  let { work, title = "", type = "all", fields, onsave, oncancel }: {
    work?: Work;
    title?: string;
    type?: MediaType | "all";
    fields?: AddFields;
    onsave: (fields: NewWork) => Promise<unknown>;
    oncancel?: () => void;
  } = $props();

  type Field = "title" | "year" | "date";

  const uid = $props.id();
  const start = untrack(() => work);
  let form: HTMLFormElement | null;
  let refusal: HTMLElement | null;
  // An edit ends with the page, as Cancel would end it.
  const edited = $state<AddFields>({ title: start?.title, type: start?.media_type, year: `${start?.year ?? ""}`, creator: start?.creator ?? "", synopsis: start?.synopsis ?? "", topics: start?.topics ?? [], status: "planned", when: "unknown", date: "" });
  const f = untrack(() => fields) ?? edited;
  let all = $state.raw<string[]>([]);
  let error = $state.raw<{ text: string; field?: Field } | null>(null);
  let saving = false;

  const titleNow = $derived(f.title ?? title.trim());
  const types = $derived(onTypes(app.settings));
  const typeNow = $derived(f.type ?? (type === "all" ? (types[0] ?? "movie") : type));
  const twins = $derived(work ? [] : shownWorks().filter((w) => w.media_type === typeNow && sameText(w.title, titleNow)));
  const twin = $derived(twins.find((w) => `${w.year}` === f.year.trim()) ?? twins[0]);

  api.listTopics().then((topics) => (all = topics), fail);

  const written = () => JSON.stringify([f.title, f.year, f.creator, f.synopsis, f.topics]);
  const before = written();

  function problem(): typeof error {
    if (!titleNow.trim()) return { text: t.form.noTitle, field: "title" };
    if (f.year.trim() && !(/^\d{1,4}$/.test(f.year.trim()) && +f.year > 0)) return { text: t.form.badYear, field: "year" };
    if (f.status === "finished" && f.when === "another" && !isPastDay(f.date)) return { text: t.badDate, field: "date" };
    return null;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (saving) return;
    error = problem();
    if (error) return form?.querySelector<HTMLElement>(`#${uid}-${error.field}`)?.focus();
    const { topics, status, when, date } = f;
    const finished = status === "finished";
    saving = true;
    try {
      // In an edit, what the person left as it was goes as the list has it now: a check may have filled it while the form was open.
      const list = start && (await api.getWork(start.id));
      const now = (field: "year" | "creator" | "synopsis") => `${(list && f[field] === `${start![field] ?? ""}` ? list : f)[field] ?? ""}`.trim();
      const year = now("year");
      await onsave({ media_type: typeNow, title: titleNow, year: year ? +year : null, creator: now("creator"), synopsis: now("synopsis"), topics: [...topics], status, finished_on: finished && when === "another" ? date : null, finished_now: finished && when === "today" });
    } catch (e) {
      if (!form?.isConnected) return fail(e); // the person left the form, and would never see it there
      error = { text: sentence(e) };
      await tick();
      refusal?.scrollIntoView?.({ block: "nearest" }); // Enter in the title may have been pressed far from it
    } finally {
      saving = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Escape" || !oncancel || written() !== before) return;
    e.preventDefault();
    oncancel();
  }

  /** What ties a field to the sentence that refuses it. */
  const wrong = (field: Field) => (error?.field === field ? ({ "aria-invalid": "true", "aria-describedby": `${uid}-error` } as const) : {});
</script>

{#snippet refused(field: Field)}
  {#if error?.field === field}<p class="err" role="alert" id="{uid}-error">{error.text}</p>{/if}
{/snippet}

<!-- novalidate: the sentences of the browser are in the language of the system. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form novalidate bind:this={form} onsubmit={submit} oninput={() => (error = null)} onkeydown={onKey}>
  {#if !work}
    <label for="{uid}-type">{t.form.type}</label>
    <select id="{uid}-type" bind:value={() => typeNow, (v) => (f.type = v)}>
      {#each types as type (type)}<option value={type}>{t.types[type].one}</option>{/each}
    </select>
  {/if}

  <label for="{uid}-title">{t.form.title}</label>
  <div class="stack">
    <input class="field" id="{uid}-title" name="title" bind:value={() => titleNow, (v) => (f.title = v)} autocomplete="off" {...wrong("title")} />
    {@render refused("title")}
    <!-- Always there: a screen reader only announces what changes inside a region it already knows. -->
    <div role="status">
      {#if twin}
        <p class="twin">
          <span>{t.form.have} <span class="dim">{workMeta(twin)}</span></span>
          <button type="button" class="btn" onclick={() => go({ screen: "work", id: twin.id })}>{t.form.open}</button>
        </p>
      {/if}
    </div>
  </div>

  <label for="{uid}-year">{t.form.year}</label>
  <div class="stack">
    <input class="field year" id="{uid}-year" bind:value={f.year} inputmode="numeric" autocomplete="off" {...wrong("year")} />
    {@render refused("year")}
  </div>

  <label for="{uid}-creator">{t.form.creator}</label>
  <input class="field" id="{uid}-creator" bind:value={f.creator} autocomplete="off" />

  <label for="{uid}-topics">{t.topics.label}</label>
  <TopicPicker id="{uid}-topics" topics={f.topics} {all} onchange={(next) => (f.topics = next)} />

  <label for="{uid}-synopsis">{t.form.synopsis}</label>
  <textarea class="field" id="{uid}-synopsis" bind:value={f.synopsis}></textarea>

  {#if !work}
    <label for="{uid}-status">{t.form.status}</label>
    <select id="{uid}-status" bind:value={f.status}>
      {#each STATUSES as s (s)}<option value={s}>{statusName(s, typeNow)}</option>{/each}
    </select>
    {#if f.status === "finished"}
      <fieldset>
        <legend>{t.form.when}</legend>
        <div class="when">
          {#each ["unknown", "today", "another"] as const as option (option)}
            <label><input type="radio" name="{uid}-when" value={option} bind:group={f.when} />{t.form[option]}</label>
          {/each}
        </div>
        {#if f.when === "another"}
          <div class="date"><DateInput id="{uid}-date" label={t.form.date} value={f.date} invalid={error?.field === "date"} describedby={error?.field === "date" ? `${uid}-error` : undefined} oninput={(day) => (f.date = day ?? "")} /></div>
          {@render refused("date")}
        {/if}
      </fieldset>
    {/if}
  {/if}

  <div class="acts">
    <p class="err" role="alert" bind:this={refusal}>{error && !error.field ? error.text : ""}</p>
    <button class="btn">{t.form.save}</button>
    {#if oncancel}<button type="button" class="btn" onclick={oncancel}>{t.form.cancel}</button>{/if}
  </div>
</form>

<style>
  form{display:grid;grid-template-columns:130px minmax(0,1fr);gap:12px 16px;align-items:start}
  form>label{padding-top:7px;line-height:1.3}
  .stack{display:grid;min-width:0}
  .stack .err{margin-top:4px}
  .field{width:100%}
  select{justify-self:start;min-width:150px}
  .year{max-width:110px}
  textarea{field-sizing:content;min-height:84px;resize:none}
  .twin{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:6px 12px;margin-top:8px;padding:6px 6px 6px 12px;border-radius:calc(var(--r)*.75);background:color-mix(in srgb,var(--accent) 14%,transparent)}
  .twin .btn{padding:4px 11px}
  fieldset{grid-column:2;display:grid;gap:8px;margin:0;padding:0;border:0;min-width:0}
  legend{padding:0;margin-bottom:8px}
  .when{display:flex;flex-wrap:wrap;gap:6px 18px}
  .when label{display:flex;align-items:center;gap:7px}
  .when input{accent-color:var(--ink);width:16px;height:16px;margin:0}
  .date{max-width:170px}
  .acts{grid-column:2;display:flex;flex-wrap:wrap;gap:8px;margin-top:4px}
  .acts .err{flex-basis:100%}
  @container (max-width:470px){
    form{grid-template-columns:minmax(0,1fr);gap:4px}
    form>label{padding-top:10px}
    form>label:first-child{padding-top:0}
    fieldset,.acts{grid-column:1;margin-top:10px}
  }
</style>
