<script lang="ts">
  import { moodOf } from "../compare";
  import type { ExternalRating, MediaType } from "../types";
  import Icon from "./Icon.svelte";

  // A small picture beside a rating, so that it is told apart at a glance. The critics of Rotten Tomatoes: a tomato, a splat, or a tomato with a seal when the site certified it. Its audience: a full
  // bucket of popcorn, a tipped one, or a full one with a seal. A square with a sign for Metacritic, a star for the rest. `rating` null, with its `origin`: the site has none yet, and the picture is pale.
  // Drawn for this app: the pictures of those sites are theirs. The words beside it say the same, so it is hidden from a screen reader.
  // The colors are fixed, as those of a tomato: they mean the same in every theme.
  const { rating, origin = rating?.origin ?? "", type }: { rating: ExternalRating | null; origin?: string; type: MediaType } = $props();
  const mood = $derived(rating ? moodOf(rating, type) : "none");
</script>

{#snippet seal()}
  <circle cx="18.4" cy="17.9" r="5.4" fill="#f2c14e" stroke="#fff" stroke-width="1.1" />
  <path fill="none" stroke="#5a3d00" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" d="M16.2 18l1.6 1.6 2.9-3.2" />
{/snippet}

{#if origin === "rotten_tomatoes" && mood !== "bad"}
  <svg viewBox="0 0 24 24" aria-hidden="true" class:none={!rating}>
    <path fill="#e8452c" d="M12 6.6c-5.4 0-9 2.9-9 7.4 0 4.4 3.8 7.5 9 7.5s9-3.1 9-7.5c0-4.5-3.6-7.4-9-7.4z" />
    <path fill="#5fa034" d="M12 9.4l-4.6 1.7 1.3-3.4-4-1.2 4.5-.7L11 2.4l1.9 3.2 4.7-.6-3 2.8 2 3.3z" />
    {#if rating?.certified}{@render seal()}{/if}
  </svg>
{:else if origin === "rotten_tomatoes"}
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <path fill="#5fa034" stroke="#5fa034" stroke-width="1.8" stroke-linejoin="round" d="M12 3.5l2 4 4.2-1.5-.9 4.2 3.7 1.9-3.8 2 1.5 4.2-4.4-1-1.7 3.7-2.5-3.4-4 1.8.8-4.3-3.9-1.9 4-2-1.4-4.2 4.3 1z" />
  </svg>
{:else if origin === "rotten_tomatoes_audience"}
  <svg viewBox="0 0 24 24" aria-hidden="true" class:none={!rating}>
    {#if mood !== "bad"}
      <g fill="#f2c14e"><circle cx="7.6" cy="7.8" r="3" /><circle cx="12" cy="5.8" r="3.4" /><circle cx="16.4" cy="7.8" r="3" /></g>
      <path fill="#e8452c" d="M4.8 9.2h14.4l-1.9 12.3H6.7z" />
      <path fill="#fff" d="M8.6 9.2h2.2l.4 12.3H9.6zM13.2 9.2h2.2l-1 12.3h-1.6z" />
      {#if rating?.certified}{@render seal()}{/if}
    {:else}
      <g fill="#d3a93a"><circle cx="16" cy="12.6" r="2.3" /><circle cx="17.4" cy="17.4" r="2.8" /><circle cx="21.3" cy="19.2" r="1.9" /></g>
      <g transform="translate(8.6 14.4) rotate(82) scale(.9) translate(-12 -15.35)">
        <path fill="#5fa034" d="M4.8 9.2h14.4l-1.9 12.3H6.7z" />
        <path fill="#e9f3df" d="M8.6 9.2h2.2l.4 12.3H9.6zM13.2 9.2h2.2l-1 12.3h-1.6z" />
      </g>
    {/if}
  </svg>
{:else if (origin === "metacritic" || origin === "opencritic") && mood !== "none"}
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <rect x="3" y="3" width="18" height="18" rx="4" fill={{ good: "#3f8f2b", mixed: "#a87400", bad: "#cf3a29" }[mood]} />
    <path fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" d={{ good: "M7.5 12.5l3 3 6-7", mixed: "M8 12h8", bad: "M8.5 8.5l7 7M15.5 8.5l-7 7" }[mood]} />
  </svg>
{:else}
  <span class="star"><Icon name="star" /></span>
{/if}

<style>
  svg{display:block;flex:none;width:1.9em;height:1.9em}
  .none{filter:saturate(.4);opacity:.6}
  .star{display:block;flex:none;color:#d29a00}
  .star :global(svg.ic){display:block;width:1.6em;height:1.6em;fill:currentColor}
</style>
