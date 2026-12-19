<script lang="ts">
  import * as api from "../../lib/api";
  import { SOURCE_CATALOG } from "../../lib/sources";
  import { app, fail } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";

  // Only a Source that is in use and on is credited; until Rust answers, none is.
  let on = $state.raw<string[] | null>(null);
  let failed = $state(false);
  api.sourcesState().then((x) => void (on = x.filter((s) => s.on).map((s) => s.id)), () => void (failed = true));

  // A Source credited through another follows right after that one.
  const credited = $derived(
    SOURCE_CATALOG.filter((x) => x.credit && !x.creditVia && on?.includes(x.id)).flatMap((x) => [x, ...SOURCE_CATALOG.filter((y) => y.credit && y.creditVia === x.id)]),
  );
</script>

<section class="panel">
  <p><b>{t.appName}</b></p>
  <p class="dim">{t.settings.version(app.version)}</p>
  <h3>{t.settings.credits}</h3>
  <p>{t.settings.creditsText}</p>
  {#each credited as info (info.id)}
    <p data-credit={info.id}>
      {#if info.credit!.logo}<img class="logo" src={info.credit!.logo} alt={info.name} />{/if}
      {info.credit!.text}
      {#if info.credit!.link}
        <button class="link" onclick={() => api.openLink(info.credit!.link!).catch(fail)}>{t.settings.openSite(info.name)}</button>
      {/if}
    </p>
  {/each}
  <!-- Until Rust answers, room for the place that Back returns to. -->
  {#if failed}<p class="dim" role="status">{t.settings.creditsFailed}</p>
  {:else if !on}<div style:height="{app.scroll + innerHeight}px"></div>{/if}
</section>

<style>
  h3{font:600 1.05em/1.2 var(--num);margin:20px 0 8px}
  p{max-width:60ch}
  .logo{display:block;height:16px;width:auto;margin-bottom:6px}
  .link{border:0;background:none;padding:0;color:var(--ink);text-decoration:underline;text-underline-offset:3px}
  .link:focus-visible{outline:2px solid var(--accent);outline-offset:2px;border-radius:var(--r)}
</style>
