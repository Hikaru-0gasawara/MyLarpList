<script lang="ts">
  import { pageRoute } from "../home";
import { ofType } from "../library";
  import { arrive, leave } from "../motion";
  import { menuPages, menuTypes } from "../shortcuts";
  import { app, openPage, openSettings, openType, shownWorks } from "../state.svelte";
  import { t } from "../strings";
  import type { MediaType } from "../types";
  import Icon, { type IconName } from "./Icon.svelte";

  const pages = $derived(menuPages());
  const away = () => ({ translate: app.settings.menu_side === "right" ? "100% 0" : "-100% 0", easing: "cubic-bezier(.23,1,.32,1)" });
  const slots = $derived(menuTypes());
  const shown = $derived(shownWorks());
  const count = (type: MediaType) => ofType(shown, type).length;
  /** The name, and the key that opens the same place. Only the first nine of each part have one. */
  const tip = (name: string, key: string, i = 0) => (i < 9 ? t.withKey(name, key) : name);
</script>

<nav aria-label={t.menu} in:arrive={away()} out:leave={away()}>
  {#if app.settings.brand !== "off"}
    <div class="brand">
      {#if app.settings.brand !== "name"}<Icon name="logo" />{/if}
      {#if app.settings.brand !== "logo"}{t.appName}{/if}
    </div>
  {/if}
  {#each pages as key, i (key)}
    <button title={tip(t.pages[key], `Ctrl+${i + 1}`, i)} aria-current={app.route.screen === pageRoute(key).screen ? "page" : undefined} onclick={() => openPage(key)}>
      <Icon name={key as IconName} />
      <span>{t.pages[key]}</span>
    </button>
  {/each}
  {#if pages.length}<hr />{/if}
  {#each slots as type, i (type)}
    <button title={tip(t.types[type].many, `Alt+${i + 1}`, i)} aria-current={app.route.screen === "library" && app.filters.type === type ? "page" : undefined} onclick={() => openType(type)}>
      <Icon name={type} />
      <span>{t.types[type].many}</span>
      {#if type !== "all"}<i>{count(type)}</i>{/if}
    </button>
  {/each}
  <button class="end" title={tip(t.settings.title, "Ctrl+,")} aria-current={app.route.screen === "settings" ? "page" : undefined} onclick={openSettings}>
    <Icon name="settings" />
    <span>{t.settings.title}</span>
  </button>
</nav>

<style>
  nav{position:relative;flex:none;width:216px;display:flex;flex-direction:column;gap:2px;padding:0 12px 14px;background:var(--side);border-right:1px solid var(--line);overflow-y:auto;scroll-padding-bottom:4.5em} /* relative: it also clips the hidden names of the icon rail, which would make the window scroll */
  .brand{font:600 20px/1 var(--num);letter-spacing:-.01em;height:var(--top);display:flex;align-items:center;gap:9px;padding:0 10px;flex:none}
  .brand :global(.ic){width:26px;height:26px;flex:none;color:var(--accent)}
  hr{width:100%;border:0;border-top:1px solid var(--line);margin:8px 0}
  :global(.app[data-side=right]) nav{order:1;border-right:0;border-left:1px solid var(--line)}
  button{display:flex;gap:11px;align-items:center;border:0;background:transparent;text-align:left;padding:calc(8px*var(--space)) 10px;border-radius:calc(var(--r)*.7);color:var(--dim);transition:background .12s,color .12s}
  nav>:nth-last-child(2){margin-bottom:2px} /* room for its focus ring above Settings */
  /* One mark goes from the page that was open to the one that is. Settings has its own, as it stays in sight over the others. */
  nav{isolation:isolate;anchor-scope:--here}
  nav::before{content:"";position:absolute;z-index:-1;position-anchor:--here;inset:anchor(top) anchor(right) anchor(bottom) anchor(left);border-radius:calc(var(--r)*.7);background:var(--raise);transition:inset .38s var(--spring)}
  .end{margin-top:auto;position:sticky;bottom:0;background:var(--side)} /* in sight also when a low window makes the menu scroll */
  .end::after{content:"";position:absolute;inset:100% 0 auto;z-index:-1;height:14px;background:var(--side)} /* under the ring of the focus */
  button:hover{color:var(--ink);background:var(--panel)}
  button:active{background:var(--raise)}
  [aria-current=page]{background:var(--raise);color:var(--ink);font-weight:600}
  [aria-current=page]:not(.end){background:none;anchor-name:--here}
  button :global(svg.ic){transition:scale .3s var(--spring),color .16s}
  [aria-current=page] :global(svg.ic){scale:1.1}
  [aria-current=page] :global(.ic){color:var(--accent)}
  i{font:400 .9em/1 var(--num);color:var(--dim);margin-left:auto;font-variant-numeric:tabular-nums}
  @media (max-width:900px){
    nav{width:56px;padding:8px 8px 14px}
    .brand,i{display:none}
    button{justify-content:center;padding:10px 0}
    span{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
  }
</style>
