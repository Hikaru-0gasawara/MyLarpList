<script lang="ts">
  import { tick } from "svelte";
  import { formatDay, today } from "../../lib/dates";
  import Icon from "../../lib/parts/Icon.svelte";
  import { byStep, rove } from "../../lib/roving";
  import { app, fail, notify, sentence } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Edition, Work } from "../../lib/types";
  import { EDITIONS, editionOf, outOf, shelfOf } from "../../lib/volumes";
  import CountForm from "./CountForm.svelte";

  // The volumes of a manga: which are out in the edition the person follows, and which of them are on the shelf, each a box to check.
  // `asked`: the list of volumes above already asks how many there are.
  // `onupdate` asks the Sources again and answers what the Sync said, or null when that was done a moment ago. Without it the work was made by hand, and there is no one to ask.
  let { work, asked = false, onown, oncount, onfollow, onupdate }: {
    work: Work;
    asked?: boolean;
    onown: (numbers: number[], owned: boolean) => Promise<unknown>;
    oncount: (season: number, count: number) => Promise<unknown>;
    onfollow: (edition: Edition, count: number | null) => Promise<unknown>;
    onupdate?: () => Promise<string | null>;
  } = $props();
  const uid = $props.id();
  const x = t.work.owned;
  const edition = $derived(editionOf(work, app.settings.watch_country));
  const out = $derived(outOf(work, edition));
  const volumes = $derived(shelfOf(work, edition));
  const owned = $derived(volumes.filter((v) => v.owned).length);
  const missing = $derived(volumes.filter((v) => v.number <= out.last && !v.owned));
  const place = $derived(x.places[edition]);
  let cur = $state(0);
  let busy = $state(false);
  let said = $state("");
  let box: HTMLElement;

  async function mark(numbers: number[], own: boolean) {
    await onown(numbers, own);
    await tick();
    // The last volume, or the button of them all, leaves the page when only its mark kept it there.
    if (document.activeElement === document.body) (box.querySelector<HTMLElement>(".shelf [tabindex='0']") ?? box.querySelector<HTMLElement>(".seg [aria-pressed=true]"))?.focus();
  }

  /** All that are out, at once. Which ones they were is easy to lose, so it can be undone. */
  function every(own: boolean) {
    const numbers = (own ? missing : volumes.filter((v) => v.owned)).map((v) => v.number);
    void mark(numbers, own);
    notify(own ? x.allMarked : x.allCleared, () => mark(numbers, !own));
  }

  async function update() {
    if (busy || !onupdate) return;
    busy = true;
    said = "";
    const before = out.last;
    try {
      const answer = await onupdate();
      const more = out.last - before;
      // The Sync works without the list of the volumes, so what it answers does not say that someone was asked. The original is also counted by the other Sources.
      const listed = edition === "original" || work.listed?.data.some((v) => v[edition]);
      const old = edition !== "original" && work.listed && work.listed.fetched_on < today();
      said = more > 0 ? x.more(more, place) : answer === null ? x.justNow : !listed ? x.unlisted(place) : old ? x.noAnswer(formatDay(work.listed!.fetched_on, app.settings)) : x.noMore(place);
    } catch (e) {
      said = sentence(e);
    }
    busy = false;
  }

  const follow = (e: Edition) => ((said = ""), onfollow(e, null).catch(fail));
  const nameOf = (v: { number: number; on: string | null }) =>
    [t.work.part.nth(t.work.part.one.volume, v.number), v.number > out.last && (v.on ? x.comes(formatDay(v.on, app.settings)) : x.notOut)].filter(Boolean).join(", ");
</script>

<section aria-labelledby="{uid}-t" bind:this={box}>
  <div class="head">
    <h2 id="{uid}-t">{x.title}</h2>
    {#if out.last || owned}<span class="dim">{x.count(owned, Math.max(out.last, owned))}</span>{/if}
    <span class="acts">
      <!-- Not `disabled` while it asks: a button that is off loses the focus. -->
      {#if onupdate}<button class="btn" aria-disabled={busy} title={x.updateTip} onclick={update}><Icon name="sync" />{busy ? x.updating : x.update}</button>{/if}
      {#if missing.length || owned}<button class="btn" onclick={() => every(missing.length > 0)}>{missing.length ? x.all : x.none}</button>{/if}
    </span>
  </div>
  <div class="follow">
    <div class="seg" role="group" aria-label={x.edition}>
      {#each EDITIONS as e (e)}<button aria-pressed={e === edition} onclick={() => e !== edition && follow(e)}>{x.editions[e]}</button>{/each}
    </div>
    <p>
      {#if out.last}{x.out(out.last, place)}{/if}
      {#if out.next}{x.next(out.next.number, formatDay(out.next.on, app.settings))}{:else if edition !== "original" && out.last && out.original > out.last}{x.behind(out.original)}{/if}
    </p>
  </div>
  <p class="said" role="status">{said}</p>
  {#if volumes.length}
    <div class="shelf" role="group" aria-labelledby="{uid}-t" use:rove={{ move: byStep(1, 0), set: (i) => (cur = i) }}>
      {#each volumes as v, i (v.number)}
        <button role="checkbox" class:later={v.number > out.last} aria-checked={v.owned} aria-label={nameOf(v)} title={nameOf(v)} data-i={i} tabindex={i === Math.min(cur, volumes.length - 1) ? 0 : -1} onclick={() => mark([v.number], !v.owned)}>
          {v.number}{#if v.owned}<Icon name="check" />{:else if v.number > out.last}<Icon name="clock" />{/if}
        </button>
      {/each}
    </div>
  {/if}
  {#if edition === "original"}
    {#if !volumes.length && !asked}<CountForm unit="volume" hint={x.empty} {oncount} />{/if}
  {:else}
    {#key edition}<CountForm unit="volume" hint={out.last ? undefined : x.noList(place)} oncount={(_, count) => onfollow(edition, count)} />{/key}
  {/if}
</section>

<style>
  .head{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;margin-bottom:10px}
  h2{margin:0}
  .acts{display:flex;flex-wrap:wrap;gap:8px;margin-left:auto}
  .follow{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;margin-bottom:12px}
  .follow p{font-size:.95em}
  .said:not(:empty){margin-bottom:12px;font-weight:600}
  .shelf{display:grid;grid-template-columns:repeat(auto-fill,minmax(3.4em,1fr));gap:6px}
  .shelf button{position:relative;display:grid;place-items:center;aspect-ratio:3/4;padding:0;border:1px solid var(--line);border-radius:calc(var(--r)*.4);background:var(--panel);color:var(--dim);font:600 1.05em/1 var(--num)}
  .shelf button:hover{border-color:var(--dim);color:var(--ink)}
  /* Not out yet: only its outline is there. */
  .shelf .later{border-style:dashed;background:none}
  .shelf [aria-checked=true]{border:1px solid var(--ramp-2);background:var(--raise);color:var(--ink)}
  .shelf :global(svg.ic){position:absolute;right:4px;bottom:4px;width:1em;height:1em;stroke-width:2.4}
  .shelf .later :global(svg.ic){stroke-width:1.8}
</style>
