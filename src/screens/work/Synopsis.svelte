<script lang="ts">
  import { openLink } from "../../lib/api";
  import { fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";

  // The synopsis, from one edge of the page to the other. A long one goes in two columns: a line that wide is hard to follow.
  // `article`: the page it was taken from, which its license asks to link.
  const { text, article }: { text: string; article?: string | null } = $props();
  const LONG = 500;
  const LICENSE = "https://creativecommons.org/licenses/by-sa/4.0/";
  const title = $derived(decodeURIComponent(article?.split("/wiki/")[1] ?? "").replaceAll("_", " "));
</script>

<h2>{t.form.synopsis}</h2>
<div class="syn" class:long={text.length > LONG}>
  {#each text.split(/\n+/) as line, i (i)}<p>{line}</p>{/each}
</div>
{#if article}
  <p class="credit">
    {t.work.article.from} <button onclick={() => openLink(article).catch(fail)}>{title}</button> {t.work.article.by}
    <button onclick={() => openLink(LICENSE).catch(fail)}>{t.work.article.license}</button>.
  </p>
{/if}

<style>
  .syn{line-height:1.6;overflow-wrap:anywhere}
  .long{columns:2 26em;column-gap:34px}
  p+p{margin-top:.7em}
  .credit{margin-top:10px;font-size:.86em;color:var(--dim)}
  button{border:0;padding:0;background:none;color:inherit;text-decoration:underline;text-underline-offset:3px}
  button:hover{color:var(--ink)}
  p{orphans:2;widows:2}
</style>
