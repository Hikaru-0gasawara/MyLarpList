<script lang="ts">
  // The title of a section of the work page with, beside it, where its data came from.
  const { title, via }: { title: string; via: string } = $props();
</script>

<div>
  <h2>{title}</h2>
  <span>{via}</span>
</div>

<style>
  div{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 12px;margin-bottom:12px}
  h2{margin:0}
  span{font-size:.86em;color:var(--dim)}
</style>
