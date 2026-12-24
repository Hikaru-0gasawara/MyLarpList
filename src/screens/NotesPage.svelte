<script lang="ts">
  import { untrack } from "svelte";
  import Cover from "../lib/parts/Cover.svelte";
  import Icon from "../lib/parts/Icon.svelte";
  import { app, toWork } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import Notes from "./work/Notes.svelte";

  // The Notes of one work, on a page of their own with all the room for the board. The side menu stays, for anywhere else.
  const { id: given }: { id: number } = $props();
  const id = untrack(() => given); // one of these is one work
  const work = $derived(app.works.find((w) => w.id === id));
</script>

{#if work}
  <div class="top">
    <button class="back" data-work={id} aria-label={t.notes.back(work.title)} title={t.notes.back(work.title)} onclick={() => toWork(id)}>
      <Icon name="earlier" /><span class="cv"><Cover {work} thumb /></span>
    </button>
    <h1 tabindex="-1">{work.title}{" "}<span>{t.notes.title}</span></h1>
  </div>
{/if}
<Notes {id} />

<style>
  .top{display:flex;align-items:center;gap:16px;margin-bottom:18px}
  .back{flex:none;display:flex;align-items:center;gap:8px;padding:5px 7px 5px 9px;border:0;border-radius:var(--r);background:none;color:var(--dim);transition:background .14s,color .14s}
  .back:hover{background:var(--raise);color:var(--ink)}
  .cv{width:40px;height:60px;border-radius:calc(var(--r)*.5);overflow:hidden;background:var(--raise);box-shadow:var(--shade)}
  h1{min-width:0;font:700 clamp(1.86em,3.1vw,2.86em)/1.08 var(--num);letter-spacing:-.02em;outline:0;overflow-wrap:anywhere}
  h1 span{margin-left:.35em;font-weight:300;color:var(--dim)}
</style>
