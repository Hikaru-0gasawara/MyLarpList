<script lang="ts">
  import { pageRoute } from "../home";
  import { app, go, openType, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { MediaType } from "../types";
  import Icon, { type IconName } from "./Icon.svelte";

  const pages = $derived(app.settings.menu_top.filter((x) => x.shown).map((x) => x.key));
  const slots = $derived(app.settings.menu_types.filter((x) => x.shown).map((x) => x.key as MediaType | "all"));
  const shown = $derived(shownWorks());
  const count = (type: MediaType) => shown.filter((w) => w.media_type === type).length;

  /** The page that is open is not another place, but one type, one part or a filter of Discover leads to all of it, and one Canvas to all of them. */
  function open(key: string) {
    const { route, picks } = app;
    const narrowed = picks.best || picks.types.length + picks.topics.length + picks.decades.length > 0;
    if (route.screen !== pageRoute(key).screen || (route.screen === "canvas" && route.id) || (route.screen === "discover" && (route.type !== "all" || route.view || narrowed))) go(pageRoute(key));
  }
</script>

<nav aria-label={t.menu}>
  {#if app.settings.brand !== "off"}
    <div class="brand">
      {#if app.settings.brand !== "name"}<Icon name="logo" />{/if}
      {#if app.settings.brand !== "logo"}{t.appName}{/if}
    </div>
  {/if}
  {#each pages as key (key)}
    <button title={t.pages[key]} aria-current={app.route.screen === pageRoute(key).screen ? "page" : undefined} onclick={() => open(key)}>
      <Icon name={key as IconName} />
      <span>{t.pages[key]}</span>
    </button>
  {/each}
  {#if pages.length}<hr />{/if}
  {#each slots as type (type)}
    <button title={t.types[type].many} aria-current={app.route.screen === "library" && app.filters.type === type ? "page" : undefined} onclick={() => openType(type)}>
      <Icon name={type} />
      <span>{t.types[type].many}</span>
      {#if type !== "all"}<i>{count(type)}</i>{/if}
    </button>
  {/each}
  <button class="end" title={t.settings.title} aria-current={app.route.screen === "settings" ? "page" : undefined} onclick={() => app.route.screen === "settings" || go({ screen: "settings", tab: app.settingsTab })}>
    <Icon name="settings" />
    <span>{t.settings.title}</span>
  </button>
</nav>

<style>
  nav{position:relative;display:flex;flex-direction:column;gap:2px;padding:0 12px 14px;background:var(--side);border-right:1px solid var(--line);overflow-y:auto;scroll-padding-bottom:4.5em} /* relative: it also clips the hidden names of the icon rail, which would make the window scroll */
  .brand{font:600 20px/1 var(--num);letter-spacing:-.01em;height:var(--top);display:flex;align-items:center;gap:9px;padding:0 10px;flex:none}
  .brand :global(.ic){width:26px;height:26px;flex:none;color:var(--accent)}
  hr{width:100%;border:0;border-top:1px solid var(--line);margin:8px 0}
  :global(.app[data-side=right]) nav{order:1;border-right:0;border-left:1px solid var(--line)}
  button{display:flex;gap:11px;align-items:center;border:0;background:transparent;text-align:left;padding:calc(8px*var(--space)) 10px;border-radius:calc(var(--r)*.7);color:var(--dim);transition:background .12s,color .12s}
  nav>:nth-last-child(2){margin-bottom:2px} /* room for its focus ring above Settings */
  .end{margin-top:auto;position:sticky;bottom:0;background:var(--side)} /* in sight also when a low window makes the menu scroll */
  .end::after{content:"";position:absolute;inset:100% 0 auto;z-index:-1;height:14px;background:var(--side)} /* under the ring of the focus */
  button:hover{color:var(--ink);background:var(--panel)}
  button:active{background:var(--raise)}
  [aria-current=page]{background:var(--raise);color:var(--ink);font-weight:600}
  [aria-current=page] :global(.ic){color:var(--accent)}
  i{font:400 .9em/1 var(--num);color:var(--dim);margin-left:auto;font-variant-numeric:tabular-nums}
  @media (max-width:900px){
    nav{width:56px;padding:8px 8px 14px}
    .brand,i{display:none}
    button{justify-content:center;padding:10px 0}
    span{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
  }
</style>
