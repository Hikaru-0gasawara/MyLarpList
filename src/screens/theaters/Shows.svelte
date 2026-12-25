<script lang="ts">
  import { untrack } from "svelte";
  import { searchWorks } from "../../lib/library";
  import { shownWorks } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { OwnCinema } from "../../lib/types";

  // The movies of the list, to say which ones are in a cinema. `onpick`: gets the box, which it puts back when the change is refused. `onfind`: looks for one that is not in the list.
  let { cinema, onpick, onfind }: { cinema: OwnCinema; onpick: (work: number, box: HTMLInputElement) => unknown; onfind: (text: string) => unknown } = $props();
  const x = t.theaters;
  const MOST = 40; // at a time: a list may have thousands
  let text = $state("");
  // Those that are there come first, as they were when the list was drawn: a row does not run away from the mouse.
  let first = $state.raw(untrack(() => cinema.works));
  const movies = $derived.by(() => {
    const all = shownWorks().filter((w) => w.media_type === "movie" && (w.status !== "dropped" || first.includes(w.id)));
    const found = text.trim() ? searchWorks(all, text, "all") : all;
    return [...found.filter((w) => first.includes(w.id)), ...found.filter((w) => !first.includes(w.id))].slice(0, MOST);
  });
  const again = () => (first = cinema.works);
</script>

<details ontoggle={again}>
  <summary>{x.shows(cinema.works.length)}</summary>
  <input class="field" bind:value={text} oninput={again} placeholder={x.findMovie} aria-label={x.findMovie} maxlength="300" autocomplete="off" />
  <ul aria-label={x.moviesOf(cinema.name)}>
    {#each movies as w (w.id)}
      <li><label><input type="checkbox" checked={cinema.works.includes(w.id)} onchange={(e) => onpick(w.id, e.currentTarget)} /><span>{w.title}{#if w.year}<span class="dim">, {w.year}</span>{/if}</span></label></li>
    {:else}
      <li class="none"><span class="dim">{x.noMovie}</span>{#if text.trim()}<button class="btn" aria-label={x.findOf(text.trim())} onclick={() => onfind(text.trim())}>{x.find}</button>{/if}</li>
    {/each}
  </ul>
</details>

<style>
  summary{cursor:pointer;font-size:.93em;color:var(--dim)}
  summary:hover{color:var(--ink)}
  .field{width:100%;margin:8px 0 6px}
  ul{list-style:none;margin:0 -8px;padding:0;max-height:15em;overflow-y:auto;overscroll-behavior:contain}
  label{display:flex;align-items:center;gap:8px;min-height:2.15em;padding:3px 8px;border-radius:calc(var(--r)*.5)}
  label:hover{background:color-mix(in srgb,var(--ink) 8%,transparent)}
  label:has(:checked){background:color-mix(in srgb,var(--pop) 16%,transparent)}
  label>span{min-width:0;overflow-wrap:anywhere;line-height:1.2}
  input[type=checkbox]{flex:none;--check:var(--pop);--check-on:var(--on-pop)}
  .none{display:flex;flex-wrap:wrap;align-items:center;gap:8px 14px;padding:4px 8px}
</style>
