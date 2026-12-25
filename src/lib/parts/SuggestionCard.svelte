<script lang="ts">
  import { tick, untrack, type Snippet } from "svelte";
  import { addAs, bookmark, changeStatus, hide } from "../adding";
  import { fromCatalog, reasonOf, warningText } from "../discover.svelte";
  import { statusName, workMeta } from "../library";
  import { leave } from "../motion";
  import { app, go, keyOf } from "../state.svelte";
  import { t } from "../strings";
  import { highlights, type Suggestion } from "../suggest";
  import type { WorkCard } from "../types";
  import Cover, { hueOf } from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import StatusMenu from "./StatusMenu.svelte";
  import Thumb from "./Thumb.svelte";

  // A suggestion with why it is here. `big`: the one at the top of Discover. `work`: the work it became, when the person added it from here. `more`: buttons at the end of the others.
  let { suggestion, work, big = false, more }: { suggestion: Suggestion; work: WorkCard | null; big?: boolean; more?: Snippet } = $props();
  const found = $derived(suggestion.found);
  const first = untrack(() => keyOf(found)); // it comes with its page, which does not move; only the next ones take its place
  const topics = $derived(highlights(found.topics ?? []).join(", "));
  const open = () => go(work ? { screen: "work", id: work.id } : { screen: "found", found: $state.snapshot(found) });

  let picture = $state<string | null>(null);
  let menu = $state(false);
  let change = $state<HTMLButtonElement>();
  // One at a time for each work, as over a cover: in the queue the next one comes to this same card while an add is still on its way.
  const busy = new Set<string>();
  async function run(act: () => Promise<unknown>) {
    const key = keyOf(found);
    if (busy.has(key)) return;
    busy.add(key);
    await act();
    busy.delete(key);
    await tick();
    if (work && document.activeElement === document.body) change?.focus(); // the button that was pressed went away with the add
  }
</script>

<article class:big aria-label={found.title}>
  {#if big}<div class="blurback" style:--h={hueOf(found.title)} style:--img={picture && `url(${JSON.stringify(picture)})`}></div>{/if}
  <!-- For the mouse: the title is the button for everyone. -->
  {#key keyOf(found)}
    <button class="cv" out:leave={{ opacity: 0, translate: "-70px 0", rotate: "-6deg" }} class:next={keyOf(found) !== first} tabindex="-1" aria-hidden="true" onclick={open}>
      {#if work}<Cover {work} />{:else}<Thumb source={found.source} url={found.thumb} type={fromCatalog(found) ? found.media_type : undefined} code={found.code} cover onpicture={(src) => (picture = src)}><Cover work={found} /></Thumb>{/if}
    </button>
  {/key}
  <div class="tx">
    <div class="top">
      <h2><button class="tt" data-i data-found={keyOf(found)} data-work={work?.id} onclick={open}>{found.title}</button></h2>
      {#if !work}<button class="btn quiet" aria-label={t.discover.hide(found.title)} title={t.discover.hideTip} onclick={() => run(() => hide(found))}><Icon name="hide" /></button>{/if}
    </div>
    <p class="dim">{[workMeta(found), topics].filter(Boolean).join(" · ")}</p>
    <p class="why">{reasonOf(suggestion, app.settings)}</p>
    {#if suggestion.warning}<p class="warn"><Icon name="warning" /><span><span class="sr">{t.discover.warning}: </span>{warningText(suggestion.warning, app.settings)}</span></p>{/if}
    <div class="acts">
      {#if work}
        <span class="in"><Icon name="check" />{t.discover.inList(statusName(work.status, work.media_type))}</span>
      {:else}
        <button class="btn" class:main={big} data-act="bookmark" title={t.found.bookmarkTip} aria-label={t.found.bookmark(found.title)} onclick={() => run(() => bookmark(found))}><Icon name="bookmark" />{t.discover.bookmark}</button>
      {/if}
      <button bind:this={change} class="btn" data-act="status" aria-haspopup="menu" aria-expanded={menu} aria-label={work ? t.found.changeOf(found.title) : t.found.addTo(found.title)} onclick={() => (menu = !menu && !busy.has(keyOf(found)))}><Icon name={work ? "edit" : "plus"} />{work ? t.found.changeTip : t.found.addTip}</button>
      {#if menu}
        <StatusMenu
          label={work ? t.found.statusOf(found.title) : t.found.addAs(found.title)}
          header={work ? t.found.changeTip : t.found.addAsHead}
          type={found.media_type}
          current={work?.status ?? null}
          onpick={(s) => {
            menu = false;
            void run(() => (work ? changeStatus(work, s) : addAs(found, s)));
          }}
          onclose={() => (menu = false)} />
      {/if}
      {@render more?.()}
    </div>
  </div>
</article>

<style>
  article{position:relative;isolation:isolate;overflow:hidden;height:100%;display:grid;grid-template-columns:92px minmax(0,1fr);gap:0 16px;align-items:start;padding:12px;background:var(--panel);border:1px solid var(--line);border-radius:var(--r)}
  article:has(:global([role=menu])){z-index:10} /* over the cards that come after it */
  .cv{display:block;width:100%;aspect-ratio:2/3;padding:0;border:0;border-radius:calc(var(--r)*.6);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  .next{animation:next .42s var(--spring)}
  @keyframes next{from{opacity:0;translate:60px 0;rotate:5deg}} /* dealt from the right, as the one before goes to the left */
  .tx{min-width:0;display:grid;gap:6px;align-content:start}
  .top{display:flex;align-items:start;gap:8px}
  .top h2{flex:1;min-width:0;color:inherit}
  .top .btn{flex:none;margin:-4px -4px 0 0;padding:.45em}
  h2{margin:0;font-size:1.1em;line-height:1.25}
  .tt{max-width:100%;padding:0;border:0;border-radius:4px;background:none;font:inherit;color:inherit;text-align:left;overflow-wrap:anywhere}
  .tt:hover{text-decoration:underline;text-underline-offset:3px}
  p{max-width:62ch;overflow-wrap:anywhere}
  .dim{font-size:.9em}
  .warn{display:flex;gap:7px;color:color-mix(in srgb,var(--ink) 72%,var(--dim))}
  .warn :global(svg.ic){flex:none;width:1.2em;height:1.2em;margin-top:.12em}
  .acts{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-top:4px}
  .in{display:inline-flex;align-items:center;gap:5px;font-weight:600}
  .in :global(svg.ic){width:1.15em;height:1.15em}
  .big{grid-template-columns:clamp(110px,18vw,190px) minmax(0,1fr);gap:0 28px;align-items:center;padding:22px 24px}
  .big .tx{gap:9px}
  .big .top .btn{position:absolute;top:18px;right:18px}
  .big .top h2{padding-right:2em}
  .big h2{font:600 clamp(1.5em,2.6vw,2.1em)/1.15 var(--num);text-wrap:balance}
  .big .why{font-size:1.06em}
  .big .dim{color:color-mix(in srgb,var(--ink) 55%,var(--dim))} /* over the blurred cover, as on the Home */
  .big .acts{margin-top:8px}
  .blurback{position:absolute;inset:0;z-index:-1;overflow:hidden;pointer-events:none}
  @media (max-width:560px){.big{grid-template-columns:96px minmax(0,1fr);gap:0 16px;padding:14px}}
</style>
