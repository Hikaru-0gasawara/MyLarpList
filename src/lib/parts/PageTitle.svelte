<script lang="ts">
  // The name of a page, only for a screen reader: the menu already says where the person is. It takes the focus when what had it goes away.
  let { name, id, heading = $bindable() }: { name: string; id?: string; heading?: HTMLElement } = $props();
</script>

<h1 class="sr" {id} tabindex="-1" bind:this={heading}>{name}</h1>
