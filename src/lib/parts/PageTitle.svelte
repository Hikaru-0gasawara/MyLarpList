<script lang="ts">
  // The title of a page: the largest thing on it, with at most one light fact beside it. `count` is as large as the name, and `of` says what it counts to a screen reader; `said` is a day or a year, under its size.
  let { name, id, count, of = "", said, heading = $bindable() }: { name: string; id?: string; count?: number; of?: string; said?: string; heading?: HTMLElement } = $props();
</script>

<header>
  <h1 {id} tabindex="-1" bind:this={heading}>{name}</h1>
  {#if count !== undefined}<p>{count.toLocaleString("en-US")}<span class="sr"> {of}</span></p>{/if}
  {#if said}<p class="said">{said}</p>{/if}
</header>

<style>
  header{position:relative;display:flex;flex-wrap:wrap;align-items:baseline;gap:0 .26em;margin:0 0 20px;font:700 clamp(2.86em,5.3vw,4.86em)/1.04 var(--num);letter-spacing:-.025em}
  h1{min-width:0;font:inherit;letter-spacing:inherit;outline:0;overflow-wrap:anywhere}
  p{font-weight:300;color:var(--dim);font-variant-numeric:lining-nums}
  .said{font-size:.5em;letter-spacing:-.01em}
</style>
