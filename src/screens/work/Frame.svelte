<script lang="ts">
  import type { Snippet } from "svelte";
  import { typeName } from "../../lib/library";
  import Cover, { hueOf } from "../../lib/parts/Cover.svelte";
  import Icon from "../../lib/parts/Icon.svelte";
  import { back } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { Work } from "../../lib/types";

  type Shown = Pick<Work, "title" | "media_type" | "year" | "creator" | "topics"> & Partial<Pick<Work, "anime_film">>;
  // What the page of a work and the page of a result share: Back, the cover over its blurred copy, the title and the space for the ticket.
  // `cover` is the address of the picture; `banner`, of the wide one the person chose, which is drawn in place of the blurred copy, behind the whole top: clear above the title, and veiled under the text. `side` goes under it, `ticket` beside it, `form` in place of the title, and `children` below it all.
  // Without `ontopic` the topics are only words.
  const { work, cover, banner = null, ontopic, side, ticket, form, children }: { work: Shown; cover: string | null; banner?: string | null; ontopic?: (topic: string) => void; side?: Snippet; ticket: Snippet; form?: Snippet; children?: Snippet } = $props();

  // As large as the title allows: a long one must not push everything else out of the window.
  const size = $derived(Math.max(24, Math.min(42, 42 * Math.sqrt(44 / (work.title.length || 1)))));
</script>

{#if banner}
  <div class="banner" style:--h={hueOf(work.title)} style:--img={`url(${JSON.stringify(banner)})`}></div>
{:else}
  <div class="blurback" style:--h={hueOf(work.title)} style:--img={cover && `url(${JSON.stringify(cover)})`}></div>
{/if}
<div class="wrap" class:below={banner}>
  <button class="btn ghost" onclick={back}><Icon name="back" />{t.back}</button>
  <div class="top">
    <div class="side">
      <div class="art" data-cover class:square={["music", "podcast", "audiobook"].includes(work.media_type)}><Cover {work} src={cover} /></div>
      {@render side?.()}
    </div>

    <div class="about">
      {#if form}
        {@render form()}
      {:else}
        <h1 style:--size="{size}px">{work.title}</h1>
        <p class="dim meta">{[typeName(work), work.year, work.creator].filter(Boolean).join(" · ")}</p>
        {#if work.topics.length}
          <!-- The first three, as on the card: all of them are in Details. -->
          <div class="chips">
            {#each work.topics.slice(0, 3) as topic (topic)}
              {#if ontopic}<button class="chip" onclick={() => ontopic(topic)}>{topic}</button>{:else}<span class="chip">{topic}</span>{/if}
            {/each}
          </div>
        {/if}
      {/if}
    </div>

    {@render ticket()}
  </div>

  {@render children?.()}
</div>

<style>
  /* The blurred cover of app.css, faded out toward the bottom. */
  .blurback{position:absolute;inset:0 0 auto;height:460px;overflow:hidden;pointer-events:none;mask:linear-gradient(#000 20%,transparent)}
  /* The title's color shows while the file loads, or if it is missing. */
  .banner{position:absolute;inset:0 0 auto;height:clamp(420px,78vh,680px);pointer-events:none;background:var(--img) center 25%/cover,linear-gradient(165deg,oklch(.5 .07 var(--h)),oklch(.36 .06 calc(var(--h) + 24)));mask:linear-gradient(#000 45%,transparent)}
  /* Any picture may be under the text, a white one too: the veil is what keeps the text readable, whatever the theme. */
  .banner::after{content:"";position:absolute;inset:0;background:linear-gradient(color-mix(in srgb,var(--bg) 12%,transparent),color-mix(in srgb,var(--bg) var(--veil),transparent) var(--clear))}
  .banner,.below{--clear:clamp(90px,17vh,170px);--veil:74%}
  :global([data-theme=light]) .banner{--veil:84%}
  .below .ghost{background:var(--panel);border-color:var(--line);margin-left:0}
  .below .ghost:hover{background:var(--raise)}
  .below .top{margin-top:calc(var(--clear) - 60px)}
  .about :global(.dim),.about .chip,.side :global(.dim),.side :global(.quiet){color:color-mix(in srgb,var(--ink) 55%,var(--dim))}
  .below .about :global(.dim),.below .about .chip{color:color-mix(in srgb,var(--ink) 85%,var(--dim))}
  .about .chip{border-color:color-mix(in srgb,var(--ink) 22%,transparent)}
  .about button.chip:hover,.side :global(.quiet:hover){color:var(--ink)}
  .about button.chip:hover{border-color:var(--dim)}

  .ghost{margin:-8px 0 14px -10px;padding:5px 10px;background:none}
  .ghost:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}

  /* The top: the cover and its buttons on the left; the title, and below it the ticket, on the right. */
  .top{display:grid;grid-template-columns:200px minmax(0,1fr);grid-template-rows:auto 1fr;gap:0 30px}
  .side{grid-row:1/3;display:grid;gap:8px;align-content:start}
  .side :global(.btn){white-space:normal}
  .art{position:relative;aspect-ratio:2/3;border-radius:var(--r);overflow:hidden;background:var(--raise);box-shadow:var(--shade);margin-bottom:4px}
  .square{aspect-ratio:1}
  .about{padding-top:6px;min-width:0}
  .about>:global(.panel){container-type:inline-size}
  h1{font-size:var(--size);margin:4px 0 6px;overflow-wrap:anywhere;text-wrap:balance}
  .about :global(p){overflow-wrap:anywhere}
  .meta{margin-bottom:14px}

  @media (max-width:1100px){
    .top{grid-template-columns:170px minmax(0,1fr)}
    .side{grid-row:auto}
  }
  @media (max-width:720px){
    .top{grid-template-columns:116px minmax(0,1fr);gap:0 16px}
    h1{font-size:min(var(--size),30px)}
  }
</style>
