<script lang="ts">
  import { tick } from "svelte";
  import * as api from "../api";
  import { workMeta } from "../library";
  import { app, fail, go, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { Credit } from "../types";
  import { photoPage } from "../work";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import Plate from "./Plate.svelte";
  import Thumb from "./Thumb.svelte";

  // Who someone is here: their photo, larger, and every work of the list with them. `show()` opens it.
  type Who = { name: string; role?: string; source: string | null; photo: string | null };

  const uid = $props.id();
  let dialog = $state<HTMLDialogElement>();
  let who = $state.raw<Who | null>(null);
  let credits = $state.raw<Credit[] | null>(null); // null: not known yet

  const works = $derived.by(() => {
    const of = new Map(shownWorks().map((w) => [w.id, w]));
    return (credits ?? []).flatMap(({ id, role, cast }) => (of.has(id) ? [{ work: of.get(id)!, role: role && cast ? t.work.as(role) : role }] : []));
  });
  const page = $derived(photoPage(who?.photo ?? null));

  export async function show(x: Who) {
    who = x;
    credits = null;
    await tick();
    dialog?.showModal();
    const all = await api.worksOfPerson(x.name).catch((e) => (fail(e), []));
    if (who === x) credits = all;
  }

  /** The window goes away first: the page that opens takes the focus. */
  function open(id: number) {
    dialog?.close();
    go({ screen: "work", id });
  }
  const look = (url: string) => api.openLink(url).catch(fail);
</script>

<dialog bind:this={dialog} aria-labelledby="{uid}-t" onclick={(e) => e.target === dialog && dialog?.close()}>
  {#if who}
    <div class="in">
      <div class="top">
        <span class="photo"><Thumb source={who.source ?? ""} url={who.photo}><span class="mark" aria-hidden="true">{t.person.initials(who.name)}</span></Thumb></span>
        <div class="who">
          <h2 id="{uid}-t">{who.name}</h2>
          {#if who.role}<p class="dim">{who.role}</p>{/if}
          <div class="links">
            {#each t.person.sites as { name, url } (name)}<button class="btn" title={t.work.inBrowser} onclick={() => look(url(who!.name))}><Icon name="out" />{t.person.lookUp(name)}</button>{/each}
          </div>
          {#if page}<button class="credit" title={t.work.inBrowser} onclick={() => look(page)}>{t.person.credit}</button>{/if}
        </div>
      </div>
      <h3>{t.person.inList}{#if works.length}<span class="n">{works.length.toLocaleString("en-US")}</span>{/if}</h3>
      {#if works.length}
        <ul>
          {#each works as { work, role } (work.id)}
            <li>
              <button class="row" onclick={() => open(work.id)}>
                <span class="cover"><Cover {work} thumb /></span>
                <span class="text"><b>{work.title}</b><span>{workMeta(work)}</span>{#if role}<span>{role}</span>{/if}</span>
                {#if work.score !== null}<Plate score={work.score} settings={app.settings} />{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="dim" role="status">{credits ? t.person.none : t.person.looking}</p>
      {/if}
      <button class="x" aria-label={t.person.close} title={t.person.close} onclick={() => dialog?.close()}><Icon name="close" /></button>
    </div>
  {/if}
</dialog>

<style>
  dialog{width:min(560px,calc(100vw - 40px));max-height:min(720px,calc(100vh - 60px));padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);color:var(--ink);box-shadow:var(--shade);overflow:auto;overflow-wrap:anywhere}
  dialog::backdrop{background:#0009}
  .in{position:relative;padding:22px 24px 20px}
  .top{display:grid;grid-template-columns:9.6em minmax(0,1fr);gap:20px;padding-right:24px}
  .photo{display:block;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .mark{display:grid;place-items:center;height:100%;font:600 2.6em/1 var(--num);color:var(--dim)}
  .who{display:grid;align-content:center;justify-items:start;gap:6px}
  .who h2{margin:0;font-size:1.7em}
  .links{display:flex;flex-wrap:wrap;gap:8px;margin-top:8px}
  .credit{border:0;background:none;padding:0;color:var(--dim);font-size:.86em;text-align:left;text-decoration:underline;text-underline-offset:3px}
  .credit:hover{color:var(--ink)}
  h3{margin:22px 0 8px;font:600 1.07em/1.2 var(--num)}
  .n{margin-left:7px;color:var(--dim);font-weight:400}
  ul{list-style:none;margin:0 -8px;padding:0;display:grid}
  .row{display:grid;grid-template-columns:2.9em minmax(0,1fr) auto;gap:12px;align-items:center;width:100%;padding:6px 8px;border:0;border-radius:calc(var(--r)*.6);background:none;text-align:left}
  .row:hover{background:var(--raise)}
  .cover{display:block;aspect-ratio:2/3;border-radius:calc(var(--r)*.35);overflow:hidden}
  .text{display:grid}
  .text span{font-size:.86em;color:var(--dim)}
  .x{position:absolute;right:12px;top:12px;display:grid;place-items:center;width:32px;height:32px;padding:0;border:0;border-radius:50%;background:none;color:var(--dim)}
  .x:hover{background:var(--raise);color:var(--ink)}
  @media (max-width:560px){.top{grid-template-columns:6.4em minmax(0,1fr);gap:14px}}
</style>
