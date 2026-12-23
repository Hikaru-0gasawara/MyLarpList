<script lang="ts">
  import { tick, untrack } from "svelte";
  import * as api from "../../lib/api";
  import { formatDay, today } from "../../lib/dates";
  import { visible, workOf } from "../../lib/discover.svelte";
  import { onTypes } from "../../lib/library";
  import Icon from "../../lib/parts/Icon.svelte";
  import SuggestionCard from "../../lib/parts/SuggestionCard.svelte";
  import { backOf, isOver, makeQueue, nextOf, renewsOn } from "../../lib/queue";
  import { app, fail, inOrder, keyOf, say, shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import { suggest, tastes, type Suggestion } from "../../lib/suggest";
  import type { Candidate, Queue } from "../../lib/types";

  // The queue: a few of the suggestions, one at a time, the best first. Next passes one over without hiding it. At its end another one can be made at once.
  // `from`: what there is to suggest now, the best first. `oncurrent`: told of the work that is shown, so that no row below repeats it.
  let { from, onall, oncurrent }: { from: Suggestion[]; onall: () => unknown; oncurrent: (key: string | null) => unknown } = $props();
  const q = $derived(app.queue ?? null);
  const fresh = $derived(from.map((s) => s.found).filter((f) => !workOf(f))); // one added from here is still among the suggestions

  // The reasons are made again from the scores of now. One that lost its reason, that the person hid, scored or turned off since, or that entered the list another way, is passed by.
  const now = $derived.by(() => {
    const on = onTypes(app.settings);
    const items = visible(q?.items ?? [], true).filter((f) => on.includes(f.media_type) && (app.settings.show_adult || !f.adult) && (workOf(f)?.score ?? null) === null);
    const works = shownWorks();
    return new Map(suggest(items, works, tastes(works, today()), true).map((s) => [keyOf(s.found), s]));
  });
  const shows = $derived((f: Candidate) => now.has(keyOf(f)));
  const at = $derived(q ? nextOf(q, q.at, shows) : 0);
  const current = $derived(q && at < q.items.length ? now.get(keyOf(q.items[at]))! : null);
  const before = $derived(q ? backOf(q, at, shows) : null);
  const added = $derived(q ? q.items.filter((f) => workOf(f)).length : 0);
  $effect(() => {
    oncurrent(current ? keyOf(current.found) : null);
  });

  function keep(next: Queue) {
    app.queue = next;
    inOrder(() => api.keepQueue(next)).catch(fail);
  }

  $effect(() => {
    if (app.queue === undefined) untrack(() => void read());
  });
  async function read() {
    let kept: Queue | null = null;
    try {
      kept = await api.getQueue();
    } catch {
      // One that cannot be read is made again.
    }
    app.queue ??= kept ?? null;
  }
  // Made when there is none, and again when the one there is had its time.
  $effect(() => {
    if (app.queue === undefined || !fresh.length) return;
    untrack(() => {
      if (!q || !q.items.length || renewsOn(q) <= today()) start();
    });
  });

  function start() {
    keep(makeQueue(fresh, q, today()));
  }

  let ahead = $state<HTMLButtonElement>();
  let ends = $state<HTMLElement>();

  async function to(place: number) {
    if (!q) return;
    // Only the one on screen is passed over, and one that went to the list was not.
    const skipped = place > at && current && !workOf(current.found) ? { ...q.skipped, [keyOf(current.found)]: today() } : q.skipped;
    // A finished one gives way on the day after it was finished, and not after it was made.
    keep({ ...q, at: place, skipped, made_on: place >= q.items.length ? today() : q.made_on });
    await tick();
    say(current ? t.discover.queue.now(current.found.title, at + 1, q.items.length) : t.discover.queue.over);
    if (document.activeElement === document.body) (current ? ahead : ends?.querySelector("button"))?.focus();
  }

  async function another() {
    start();
    await tick();
    if (current) say(t.discover.queue.now(current.found.title, at + 1, q!.items.length));
    ahead?.focus();
  }
</script>

{#snippet steps()}
  <span class="steps">
    <!-- Not `disabled` on the first one: a button that is off loses the focus. -->
    <button class="btn" aria-disabled={before === null} aria-label={t.discover.queue.back} title={t.discover.queue.back} onclick={() => before !== null && to(before)}><Icon name="earlier" /></button>
    <button class="btn solid" bind:this={ahead} title={t.discover.queue.nextTip} onclick={() => to(nextOf(q!, at + 1, shows))}>{t.discover.queue.next}<Icon name="right" /></button>
  </span>
{/snippet}

{#if q?.items.length}
  <section aria-labelledby="queue">
    <div class="line">
      <h2 id="queue">{t.discover.queue.title}</h2>
      {#if current}<span class="dim">{t.discover.queue.place(at + 1, q.items.length)}</span>{/if}
      <span class="marks" aria-hidden="true">{#each q.items as f, i (keyOf(f))}<i class:seen={i < at} class:now={i === at} class:mine={!!workOf(f)}></i>{/each}</span>
      {#if !isOver(q)}<span class="dim until">{t.discover.queue.until(formatDay(renewsOn(q), app.settings))}</span>{/if}
    </div>
    {#if current}
      <SuggestionCard suggestion={current} work={workOf(current.found)} big more={steps} />
    {:else}
      <div class="end">
        <Icon name="check" />
        <p><b>{t.discover.queue.over}</b> {added ? t.discover.queue.added(added) : t.discover.queue.none}</p>
        <div class="acts" bind:this={ends}>
          {#if fresh.length}<button class="btn main" onclick={another}><Icon name="sync" />{t.discover.queue.another}</button>{/if}
          <button class="btn" onclick={onall}>{t.discover.queue.all}</button>
          {#if before !== null}<button class="btn" onclick={() => to(before!)}><Icon name="earlier" />{t.discover.queue.last}</button>{/if}
        </div>
        <p class="dim">{t.discover.queue.rest}</p>
      </div>
    {/if}
  </section>
{/if}

<style>
  section{margin-bottom:28px}
  .line{display:flex;flex-wrap:wrap;align-items:center;gap:6px 14px;margin-bottom:10px}
  h2{margin:0}
  .marks{display:flex;gap:4px}
  .marks i{width:18px;height:5px;border-radius:9px;background:color-mix(in srgb,var(--ink) 16%,transparent);transition:background .16s}
  .marks .seen{background:var(--ramp-2)}
  .marks .now{background:var(--ink)}
  .marks .mine{background:var(--accent)}
  .until{margin-left:auto;font-size:.86em}
  .steps{display:flex;gap:8px;margin-left:auto}
  .solid{background:var(--ink);border-color:var(--ink);color:var(--bg);font-weight:600}
  .solid:hover{background:color-mix(in srgb,var(--ink) 84%,var(--bg))}
  .end{display:grid;justify-items:center;gap:12px;padding:44px 24px;border:1px solid var(--line);border-radius:var(--r);background:var(--panel);text-align:center}
  .end>:global(svg.ic){width:2.6em;height:2.6em;stroke-width:1.6;color:var(--accent)}
  .end p b{display:block;font:600 1.45em/1.3 var(--num)}
  .acts{display:flex;flex-wrap:wrap;justify-content:center;gap:8px}
  .end .dim{font-size:.9em;max-width:60ch}
</style>
