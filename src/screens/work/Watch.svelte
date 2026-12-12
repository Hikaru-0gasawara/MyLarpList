<script lang="ts">
  import { formatDay } from "../../lib/dates";
  import Thumb from "../../lib/parts/Thumb.svelte";
  import { countryName, sourceName } from "../../lib/sources";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/strings";
  import type { OfferKind, Shown, Watch } from "../../lib/types";

  const { watch }: { watch: Shown<Watch> } = $props();
  const KINDS = Object.keys(t.work.watch.kinds) as OfferKind[];
</script>

<div class="head">
  <h2>{t.work.sections.watch}</h2>
  <span class="via">{t.work.watch.line(countryName(watch.data.country), sourceName(watch.source), formatDay(watch.fetched_on, app.settings))}</span>
</div>
<div class="where">
  {#each KINDS as kind (kind)}
    {@const offers = watch.data.offers.filter((o) => o.kind === kind)}
    {#if offers.length}
      <div>
        <h3>{t.work.watch.kinds[kind]}</h3>
        <ul>
          <!-- A service can be listed twice, for two prices. -->
          {#each offers as offer, i (i)}
            <li>
              <span class="logo"><Thumb source={watch.source} url={offer.logo}><span class="mark" aria-hidden="true">{offer.name.slice(0, 2)}</span></Thumb></span>
              {offer.name}
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/each}
</div>

<style>
  .head{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 12px;margin-bottom:12px}
  .head h2{margin:0}
  .via{font-size:.86em;color:var(--dim)}
  .where{display:flex;flex-wrap:wrap;gap:16px 44px}
  .where>div{min-width:0}
  h3{font-size:.86em;font-weight:400;color:var(--dim);margin-bottom:8px}
  ul{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:10px 18px}
  li{display:flex;align-items:center;gap:10px;min-width:0;overflow-wrap:anywhere}
  .logo{flex:none;width:40px;height:40px;border-radius:calc(var(--r)*.7);overflow:hidden;background:var(--raise)}
  .mark{display:grid;place-items:center;height:100%;font:600 .95em/1 var(--num);color:var(--dim)}
</style>
