import { tick } from "svelte";
import * as api from "./api";
import { statusName } from "./library";
import { sourceName } from "./sources";
import { addResult, app, dropWork, fail, inOrder, keyOf, landing, notify, refreshWorks } from "./state.svelte";
import { t } from "./strings";
import type { Found, Status, WorkCard } from "./types";

// What the buttons over a cover do, in the search and in Discover.

/** Whether the screen shows covers of what the Sources found. */
export const onCovers = () => app.route.screen === "search" || app.route.screen === "discover";

/** Bookmark and Add as: the result becomes a work, which Undo deletes. One that was already in the list only says so, and keeps its status. */
async function addFound(f: Found, status: Status, said: string) {
  const mine = app.search.answers; // every search has its own, and so has every place, Discover too
  try {
    const { id, existing, missed } = await addResult(f, status);
    if (existing) return notify(t.found.already(f.title));
    // Once the person left, even if they came back, or searched again, no Undo.
    notify(missed.length ? t.found.missed(missed.map(sourceName).join(", ")) : said, mine === app.search.answers ? () => undo(keyOf(f), id) : undefined);
  } catch (error) {
    fail(error);
  } finally {
    await refreshWorks();
  }
}
export const bookmark = (f: Found) => addFound(f, "planned", t.found.bookmarked(f.title));
export const addAs = (f: Found, status: Status) => addFound(f, status, t.found.addedAs(f.title, statusName(status, f.media_type)));

/** No Undo: going back would not undo the dates the change wrote. The same menu changes it again. */
export async function changeStatus(work: WorkCard, status: Status) {
  try {
    await inOrder(() => api.setStatus(work.id, status));
    notify(t.found.changed(work.title, statusName(status, work.media_type)));
  } catch (error) {
    fail(error);
  }
  await refreshWorks();
  await refocus(work.id); // what changed last comes first in the list: its cover may have moved, and the focus in it was lost
}

/** Deletes the work just added. Its Undo button went with the notice, so the focus goes to the Bookmark of its cover, or to its Change status when the work is still there. */
async function undo(key: string, id: number) {
  try {
    await inOrder(() => api.deleteWork(id));
    await refreshWorks();
    dropWork(id); // only now: with the list not read yet, the work would show in your list for a moment
    notify(t.found.undone);
  } catch (error) {
    fail(error);
  }
  await refocus(id, key);
}

/** Puts a focus that was lost on the Bookmark or the Change status of the cover of this work, or of this result (its key); in the search field, or on the page in Discover, when the cover is gone. */
async function refocus(id: number, key = "") {
  await tick();
  if (!onCovers()) return; // the person went elsewhere meanwhile, and the focus went with them
  if (document.activeElement && !document.activeElement.matches("body, main")) return; // or put it somewhere meanwhile: it stays there
  const cover = [...document.querySelectorAll<HTMLElement>("[data-found],[data-work]")].find((e) => e.dataset.found === key || e.dataset.work === String(id));
  (cover?.parentElement?.querySelector<HTMLElement>("[data-act=bookmark],[data-act=status]") ?? landing())?.focus();
}
