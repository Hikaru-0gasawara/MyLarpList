<script lang="ts">
  import Icon from "../lib/parts/Icon.svelte";
  import { t } from "../lib/strings";

  let { text }: { text: string } = $props();
</script>

<main>
  <section class="panel">
    <Icon name="warning" />
    <h1>{t.problem.title}</h1>
    <p>{text}</p>
    <p><b>{t.problem.unchanged}</b></p>
  </section>
</main>

<style>
  main{height:100%;overflow:auto;display:grid;place-items:center;padding:24px}
  .panel{display:grid;gap:14px;max-width:620px;padding:28px 30px 30px;overflow-wrap:anywhere}
  .panel :global(.ic){width:34px;height:34px;color:var(--accent)}
  h1{font-size:26px}
</style>
