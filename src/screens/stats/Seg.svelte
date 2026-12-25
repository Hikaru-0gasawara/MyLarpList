<script lang="ts" generics="K extends string">
  // A choice of a few, always in sight.
  let { label, options, value = $bindable() }: { label: string; options: [K, string][]; value: K } = $props();
</script>

<div class="seg" role="group" aria-label={label}>
  {#each options as [key, name] (key)}<button aria-pressed={value === key} onclick={() => (value = key)}>{name}</button>{/each}
</div>
