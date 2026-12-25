import { tick } from "svelte";
import * as api from "./api";
import { closeNews, hiddenBy } from "./discover.svelte";
import { statusName } from "./library";
import { burst } from "./motion";
import { sourceName } from "./sources";
import { addResult, app, dropWork, fail, inOrder, keyOf, landing, notify, refreshWorks } from "./state.svelte";
import { t } from "./strings";
import type { Folder, Found, Status, WorkCard } from "./types";

// What the buttons over a cover do, in the search, in Discover and at home.

/** Whether the screen shows covers of what the Sources found. */
export const onCovers = () => ["search", "discover", "home", "calendar"].includes(app.route.screen);

/** Bookmark and Add as: the result becomes a work, which Undo deletes. One that was already in the list only says so, and keeps its status. */
async function addFound(f: Found, status: Status, said: string) {
  const mine = app.search.answers; // every search has its own, and so has every place, Discover too
  try {
    const { id, existing, missed } = await addResult(f, status);
    if (existing) return notify(t.found.already(f.title));
    burst(document.querySelector(`[data-found="${CSS.escape(keyOf(f))}"]`)?.closest("li,article")?.querySelector(".art,.cv"));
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

/** Does what takes away the cover with the focus, which then goes to the one that takes its place. */
async function away(act: () => Promise<unknown>) {
  const item = document.activeElement?.closest("li");
  const [list, at] = [item?.parentElement, item ? [...item.parentElement!.children].indexOf(item) : 0];
  await act();
  await tick();
  if (!onCovers() || (document.activeElement && !document.activeElement.matches("body, main"))) return;
  const covers = list?.isConnected ? [...list.children] : [];
  ((covers[at] ?? covers.at(-1))?.querySelector<HTMLElement>("[data-i]") ?? landing())?.focus();
}

/** Hide from Discover: the work goes to "Not interested", and leaves every row. */
export const hide = (f: Found) =>
  away(async () => {
    try {
      await inOrder(() => api.hideWork(f));
      app.hidden = new Set([...app.hidden, ...hiddenBy(f)]);
      notify(t.discover.hid(f.title), () => unhide(f));
    } catch (error) {
      fail(error);
    }
  });

/** Takes news out of "New for you" without opening it. */
export const dismiss = (news: number) => away(() => closeNews(news));

/** Takes it out of "Not interested". Answers whether it did. */
export async function unhide(f: Found) {
  try {
    await inOrder(() => api.unhideWork(f.source, f.code));
    const back = hiddenBy(f);
    app.hidden = new Set([...app.hidden].filter((key) => !back.includes(key)));
    notify(t.settings.shownAgain(f.title));
    return true;
  } catch (error) {
    fail(error);
    return false;
  }
}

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

/** Puts a work in a Folder, or takes it out. */
export async function putIn(folder: Folder, work: WorkCard, on = true) {
  try {
    await inOrder(() => api.putInFolder(folder.id, work.id, on));
    notify((on ? t.folders.put : t.folders.out)(work.title, folder.name), () => putIn(folder, work, !on));
  } catch (error) {
    fail(error);
  }
  await refreshWorks();
  await refocus(work.id);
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
  if (!onCovers() && app.route.screen !== "library") return; // the person went elsewhere meanwhile, and the focus went with them
  if (document.activeElement && !document.activeElement.matches("body, main")) return; // or put it somewhere meanwhile: it stays there
  const cover = [...document.querySelectorAll<HTMLElement>("[data-found],[data-work]")].find((e) => e.dataset.found === key || e.dataset.work === String(id));
  (cover?.closest("li,article")?.querySelector<HTMLElement>("[data-act=bookmark],[data-act=status]") ?? (onCovers() ? null : cover) ?? landing())?.focus({ preventScroll: true });
}
