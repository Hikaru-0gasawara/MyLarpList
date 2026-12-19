<script lang="ts">
  import { tick, type Component } from "svelte";
  import { app, SETTINGS_TABS, setTab, type SettingsTab } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import AboutTab from "./settings/AboutTab.svelte";
  import AppearanceTab from "./settings/AppearanceTab.svelte";
  import DataTab from "./settings/DataTab.svelte";
  import DatesTab from "./settings/DatesTab.svelte";
  import HomeTab from "./settings/HomeTab.svelte";
  import MenuTab from "./settings/MenuTab.svelte";
  import ScoresTab from "./settings/ScoresTab.svelte";
  import SourcesTab from "./settings/SourcesTab.svelte";
  import WorkTab from "./settings/WorkTab.svelte";

  const uid = $props.id();
  // What each tab shows, from top to bottom: a part without a title is what the tab is named for.
  const TABS: Record<SettingsTab, [part: Component, title?: string][]> = {
    appearance: [[AppearanceTab], [DatesTab, t.settings.parts.dates]],
    menu: [[MenuTab, t.settings.parts.menu], [HomeTab, t.settings.parts.home], [WorkTab, t.settings.parts.work]],
    scores: [[ScoresTab]],
    sources: [[SourcesTab]],
    data: [[DataTab], [AboutTab, t.settings.parts.about]],
  };

  // The tab is in the route, so Back finds it. When the route has moved on (a restored list), the last one stays.
  const tab = $derived(app.route.screen === "settings" ? app.route.tab : app.settingsTab);
  $effect(() => {
    if (app.route.screen === "settings") app.settingsTab = app.route.tab;
  });

  // With the focus on a tab, it follows the open one, also when Back or Forward opened it. After App has put the scroll back: the focus would write over it.
  $effect(() => {
    const open = document.getElementById(`${uid}-${tab}`);
    if (document.activeElement?.getAttribute("role") === "tab") void tick().then(() => open?.focus({ preventScroll: true }));
  });

  /** Arrows, Home and End move between the tabs and open the one they land on. */
  function onKey(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return; // Alt and an arrow go back and forward
    const last = SETTINGS_TABS.length - 1;
    const at = SETTINGS_TABS.indexOf(tab);
    const to = ({ ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: last } as Record<string, number>)[e.key];
    if (to === undefined) return;
    e.preventDefault();
    setTab(SETTINGS_TABS[(to + last + 1) % (last + 1)]);
  }
</script>

<h1>{t.settings.title}</h1>

<div class="tabs" role="tablist" aria-label={t.settings.tabsLabel}>
  {#each SETTINGS_TABS as name (name)}
    <button
      role="tab"
      id="{uid}-{name}"
      aria-selected={tab === name}
      aria-controls="{uid}-panel"
      tabindex={tab === name ? 0 : -1}
      onclick={() => setTab(name)}
      onkeydown={onKey}>{t.settings.tabs[name]}</button>
  {/each}
</div>

<div role="tabpanel" id="{uid}-panel" aria-labelledby="{uid}-{tab}" tabindex="-1">
  {#each TABS[tab] as [Part, title] (Part)}
    {#if title}<h2>{title}</h2>{/if}
    <Part />
  {/each}
</div>

<style>
  h1{margin-bottom:16px}
  .tabs{display:flex;flex-wrap:wrap;gap:2px 4px;margin-bottom:16px;border-bottom:1px solid var(--line)}
  .tabs button{border:0;border-bottom:2px solid transparent;background:none;padding:6px 11px;color:var(--dim);border-radius:calc(var(--r)*.5) calc(var(--r)*.5) 0 0}
  .tabs button:hover{color:var(--ink)}
  .tabs button[aria-selected=true]{color:var(--ink);font-weight:600;border-bottom-color:var(--accent)}
  [role=tabpanel]{outline:0}
  h2:not(:first-child){margin-top:28px}
  @media (max-width:720px){.tabs button{padding:6px}}
</style>
