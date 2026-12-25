import { flushSync, tick } from "svelte";
import type { Filters } from "./library";
import { app, changeSettings, fail, landing, openAdd, openPage, openSettings, openType, say } from "./state.svelte";
import { t } from "./strings";

/** The pages and the types that the menu shows, in its order, which the numbers of the keyboard follow. */
export const menuPages = () => app.settings.menu_top.filter((x) => x.shown).map((x) => x.key);
export const menuTypes = () => app.settings.menu_types.filter((x) => x.shown).map((x) => x.key as Filters["type"]);

/** Hides the menu, or shows it again. What had the focus may go away with it: the menu takes the focus when it comes, and the page when it goes. */
export async function toggleMenu() {
  await changeSettings((s) => ({ ...s, menu_hidden: !s.menu_hidden })).then(() => say(app.settings.menu_hidden ? t.menuHidden : t.menuShown), fail);
  await tick();
  const at = document.activeElement; // not what had it at the press: another key may have opened a page by now
  if (!at || at === document.body || at.checkVisibility?.() === false) (document.querySelector<HTMLElement>("nav [aria-current=page]") ?? landing())?.focus({ preventScroll: true });
}

/** Leaves the field in use first, as a click on the menu does: that saves what was typed in it. */
const leaving = (open: () => unknown) => () => {
  const from = document.activeElement as HTMLElement | null;
  const { route } = app;
  from?.blur();
  flushSync(); // a field says what it refused as it goes away with its page (onDestroy), and has to know it by then
  void open();
  if (app.route === route) from?.focus({ preventScroll: true }); // it was open already
};

/** What a key does wherever the focus is, with Ctrl or with Alt. The search field has its own, and so have Back and Forward. */
export function shortcut(e: KeyboardEvent): (() => unknown) | undefined {
  if (e.ctrlKey === e.altKey || e.shiftKey || e.metaKey) return; // AltGr arrives as Ctrl+Alt, and is how some keyboards type a letter
  const at = /^[1-9]$/.test(e.key) ? Number(e.key) - 1 : -1;
  if (e.altKey) {
    const type = e.location === KeyboardEvent.DOM_KEY_LOCATION_NUMPAD ? undefined : menuTypes()[at]; // there, Alt and a number type a character by its code
    return type && leaving(() => openType(type));
  }
  const page = menuPages()[at];
  if (page) return leaving(() => openPage(page));
  const { route } = app;
  return { s: toggleMenu, n: leaving(() => openAdd(route.screen === "library" ? app.filters.type : route.screen === "discover" ? route.type : "all")), ",": leaving(openSettings) }[e.key.toLowerCase()];
}
