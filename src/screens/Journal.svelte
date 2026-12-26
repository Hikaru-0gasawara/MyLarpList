<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../lib/api";
  import { dayBefore, formatDay, formatTime } from "../lib/dates";
  import { KINDS, onTypes } from "../lib/library";
  import { arrive, glide, leave } from "../lib/motion";
  import Confirm from "../lib/parts/Confirm.svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import Stub from "../lib/parts/Stub.svelte";
  import { app, fail, go, inOrder } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import type { JournalDay, JournalEntry } from "../lib/types";

  /** One day only, or null for all of them. */
  let { day }: { day: string | null } = $props();

  const AT_A_TIME = 30;
  let days = $state.raw<JournalDay[]>([]);
  let busy = false;
  let ended = $state(false);
  let failed = false; // after a refusal nothing more is asked until the screen is opened again
  let gen = 0; // each change of types or day starts over: an answer that comes late is dropped
  let heading = $state<HTMLElement>();
  let sure = $state<Confirm>();
  let pending = $state<{ entry: JournalEntry; day: string } | null>(null);

  const types = $derived(onTypes(app.settings));
  const key = $derived(types.join());

  async function ask(mine: number, until: string | null, count: number) {
    busy = true;
    try {
      const got = await inOrder(() => api.journalPage(untrack(() => types), until, count));
      if (mine !== gen) return;
      // Asking for one day gets the newest day before it too, when that day has nothing.
      const fresh = day ? got.filter((d) => d.day === day) : got;
      days = [...days, ...fresh];
      ended = !!day || got.length < count;
    } catch (e) {
      if (mine === gen) {
        failed = true;
        fail(e);
      }
    } finally {
      if (mine === gen) busy = false;
    }
  }

  $effect(() => {
    key; // the types that are on: another set is another Journal
    const mine = ++gen;
    days = [];
    ended = false;
    failed = false;
    void ask(mine, day, day ? 1 : AT_A_TIME);
    // App.svelte calls this when the person is near the end of the screen, by scroll or by Tab.
    const more = () => {
      const last = days.at(-1);
      if (!busy && !ended && !failed && last) void ask(mine, dayBefore(last.day), AT_A_TIME);
    };
    app.more = more;
    return () => {
      gen++;
      if (app.more === more) app.more = null; // a newer screen may already own it
    };
  });

  const what = (e: JournalEntry) => {
    if (e.ticket) return e.kinds.map((k) => t.journal.kinds[k]).join(" · ");
    if (e.kinds[0] === "planned") return t.journal.kinds.planned;
    const { verb, unit } = KINDS[e.media_type];
    return unit && e.done !== null ? t.journal.upTo(t.verbs[verb].done, t.unitNames[unit], e.done) : t.journal.counted(e.done ?? 0);
  };

  function askRemove(entry: JournalEntry, on: string) {
    pending = { entry, day: on };
    sure?.show();
  }

  async function remove() {
    const gone = pending;
    if (!gone) return;
    try {
      await inOrder(() => api.hideJournalEntry(gone.entry.work_id, gone.day));
    } catch (e) {
      sure?.close();
      return fail(e);
    }
    const list = days.find((d) => d.day === gone.day)?.entries ?? [];
    const at = list.findIndex((e) => e.work_id === gone.entry.work_id);
    const near = list[at + 1] ?? list[at - 1];
    days = days.map((d) => (d.day === gone.day ? { ...d, entries: d.entries.filter((e) => e.work_id !== gone.entry.work_id) } : d)).filter((d) => d.entries.length);
    pending = null;
    sure?.close();
    await tick(); // the button that was used went away
    // The neighbour's button, else the day's title, else the top.
    const next = near ? `[data-remove="${near.work_id}-${gone.day}"]` : `[data-day="${gone.day}"]`;
    (document.querySelector<HTMLElement>(next) ?? heading)?.focus();
  }
</script>

<PageTitle name={t.pages.journal} bind:heading />

{#if day}
  <button class="btn all" onclick={() => go({ screen: "journal", day: null })}><Icon name="back" />{t.journal.allDays}</button>
{/if}

{#each days as d (d.day)}
  {@const title = formatDay(d.day, app.settings)}
  <section>
    <h2>
      {#if day}
        {title}
      {:else}
        <button class="when" data-day={d.day} title={t.journal.openDay(title)} onclick={() => go({ screen: "journal", day: d.day })}>{title}</button>
      {/if}
    </h2>
    <ul>
      {#each d.entries as e (e.work_id)}
        <li class:ticket={e.ticket} in:arrive out:leave animate:glide>
          <div class="main">
            <span class="art"><Cover work={e} thumb /></span>
            <div class="text">
              <button class="name" data-work={e.work_id} onclick={() => go({ screen: "work", id: e.work_id })}>{e.title}</button>
              <p class="what">{what(e)}{#if e.at} <span class="at">{formatTime(e.at, app.settings)}</span>{/if}</p>
              {#if e.review}<p class="review">{e.review}</p>{/if}
            </div>
          </div>
          {#if e.ticket}<Stub score={e.score} settings={app.settings} />{/if}
          <button class="x" data-remove="{e.work_id}-{d.day}" aria-label={t.journal.removeFor(e.title)} title={t.journal.remove} onclick={() => askRemove(e, d.day)}><Icon name="close" /></button>
        </li>
      {/each}
    </ul>
  </section>
{:else}
  {#if ended && day}
    <p class="dim">{t.journal.emptyDay}</p>
  {:else if ended}
    <div class="empty">
      <Icon name="journal" />
      <p>{t.journal.empty}</p>
      {#if !app.works.length}<button class="btn main" onclick={() => go({ screen: "discover", type: "all" })}>{t.library.addFirst}</button>{/if}
    </div>
  {/if}
{/each}

<Confirm bind:this={sure} title={t.journal.removeTitle(pending?.entry.title ?? "")} text={t.journal.removeText} yes={t.journal.removeYes} onyes={remove} />

<style>
  .all{margin-bottom:12px}
  section{margin-top:22px}
  h2{font:600 15px/1.2 var(--num);color:var(--dim);margin-bottom:8px}
  .when{border:0;background:none;padding:2px 4px;margin:0 -4px;border-radius:calc(var(--r)*.5);font:inherit;color:inherit}
  .when:hover{background:var(--raise);color:var(--ink)}
  ul{list-style:none;margin:0;padding:0;display:grid;gap:8px}
  li{display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:start;padding:4px 0}
  li.ticket{grid-template-columns:minmax(0,1fr) 112px auto;padding:0;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);overflow:clip}
  li>.main{display:grid;grid-template-columns:48px minmax(0,1fr);gap:12px;align-items:start;padding:8px}
  li.ticket .main{padding:10px}
  li.ticket>:global(.stub){align-self:stretch}
  .art{aspect-ratio:2/3;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise)}
  .text{display:grid;gap:3px;min-width:0}
  .name{justify-self:start;max-width:100%;border:0;background:none;padding:0;text-align:left;font-weight:600;color:var(--ink);overflow-wrap:anywhere}
  .name:hover{text-decoration:underline}
  .what{color:var(--dim);font-size:.9em}
  .at{font-variant-numeric:tabular-nums;margin-left:6px}
  .review{white-space:pre-line;overflow-wrap:anywhere;font-size:.92em}
  .x{display:grid;align-self:start;margin:6px;border:0;background:none;padding:6px;border-radius:calc(var(--r)*.6);color:var(--dim)}
  .x:hover{background:var(--raise);color:var(--ink)}
  .dim{color:var(--dim)}
  @media (max-width:720px){li.ticket{grid-template-columns:minmax(0,1fr) 88px auto}}
</style>
