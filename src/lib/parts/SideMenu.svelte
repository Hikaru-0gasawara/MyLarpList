<script lang="ts">
  import { app, go, openType, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { MediaType } from "../types";
  import Icon from "./Icon.svelte";

  const slots = $derived(app.settings.menu_types.filter((x) => x.shown).map((x) => x.key as MediaType | "all"));
  const shown = $derived(shownWorks());
  const count = (type: MediaType) => shown.filter((w) => w.media_type === type).length;
</script>

<nav aria-label={t.menu}>
  <div class="brand">{t.appName}</div>
  {#each slots as type (type)}
    <button aria-current={app.route.screen === "library" && app.filters.type === type ? "page" : undefined} onclick={() => openType(type)}>
      <Icon name={type} />
      <span>{t.types[type].many}</span>
      {#if type !== "all"}<i>{count(type)}</i>{/if}
    </button>
  {/each}
  <button class="end" aria-current={app.route.screen === "settings" ? "page" : undefined} onclick={() => app.route.screen === "settings" || go({ screen: "settings" })}>
    <Icon name="settings" />
    <span>{t.settings.title}</span>
  </button>
</nav>

<style>
  nav{display:flex;flex-direction:column;gap:2px;padding:0 12px 14px;background:var(--side);border-right:1px solid var(--line);overflow-y:auto}
  .brand{font:600 20px/1 var(--num);letter-spacing:-.01em;height:64px;display:flex;align-items:center;padding:0 10px;flex:none}
  button{display:flex;gap:11px;align-items:center;border:0;background:transparent;text-align:left;padding:8px 10px;border-radius:calc(var(--r)*.7);color:var(--dim);transition:background .12s,color .12s}
  button:hover{color:var(--ink);background:var(--panel)}
  [aria-current=page]{background:var(--raise);color:var(--ink);font-weight:600}
  [aria-current=page] :global(.ic){color:var(--accent)}
  i{font:400 .9em/1 var(--num);color:var(--dim);margin-left:auto;font-variant-numeric:tabular-nums}
  .end{margin-top:auto}
  @media (max-width:720px){
    nav{flex-direction:row;border-right:0;border-bottom:1px solid var(--line);padding:6px 8px}
    .brand,i{display:none}
    button{flex:1;justify-content:center;gap:7px;padding:7px 4px;min-width:0}
    .end{margin-top:0}
  }
  @media (max-width:660px){
    button{flex-direction:column;gap:3px;font-size:12px;line-height:1.2}
  }
</style>
