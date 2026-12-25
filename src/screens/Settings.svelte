<script lang="ts">
  import type { Component } from "svelte";
  import PageTitle from "../lib/parts/PageTitle.svelte";
  import Tabs from "../lib/parts/Tabs.svelte";
  import { app, SETTINGS_TABS, setTab, type SettingsTab } from "../lib/state.svelte";
  import { t } from "../lib/strings";
  import AboutTab from "./settings/AboutTab.svelte";
  import AppearanceTab from "./settings/AppearanceTab.svelte";
  import DataTab from "./settings/DataTab.svelte";
  import DatesTab from "./settings/DatesTab.svelte";
  import DiscoverTab from "./settings/DiscoverTab.svelte";
  import HomeTab from "./settings/HomeTab.svelte";
  import MenuTab from "./settings/MenuTab.svelte";
  import ScoresTab from "./settings/ScoresTab.svelte";
  import ShortcutsTab from "./settings/ShortcutsTab.svelte";
  import SourcesTab from "./settings/SourcesTab.svelte";
  import WorkTab from "./settings/WorkTab.svelte";

  const uid = $props.id();
  // What each tab shows, from top to bottom: a part without a title is what the tab is named for.
  const TABS: Record<SettingsTab, [part: Component, title?: string][]> = {
    appearance: [[AppearanceTab], [DatesTab, t.settings.parts.dates]],
    menu: [[MenuTab, t.settings.parts.menu], [ShortcutsTab, t.settings.parts.shortcuts], [HomeTab, t.settings.parts.home], [DiscoverTab, t.settings.parts.discover], [WorkTab, t.settings.parts.work]],
    scores: [[ScoresTab]],
    sources: [[SourcesTab]],
    data: [[DataTab], [AboutTab, t.settings.parts.about]],
  };

  // The tab is in the route, so Back finds it. When the route has moved on (a restored list), the last one stays.
  const tab = $derived(app.route.screen === "settings" ? app.route.tab : app.settingsTab);
  $effect(() => {
    if (app.route.screen === "settings") app.settingsTab = app.route.tab;
  });
</script>

<PageTitle name={t.settings.title} />

<Tabs {uid} label={t.settings.tabsLabel} tabs={SETTINGS_TABS.map((name) => ({ name, text: t.settings.tabs[name] }))} open={tab} onopen={setTab} />

<div role="tabpanel" id="{uid}-panel" aria-labelledby="{uid}-{tab}" tabindex="-1">
  {#each TABS[tab] as [Part, title] (Part)}
    {#if title}<h2>{title}</h2>{/if}
    <Part />
  {/each}
</div>

<style>
  [role=tabpanel]{outline:0}
  h2:not(:first-child){margin-top:28px}
</style>
