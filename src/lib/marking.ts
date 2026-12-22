import { tick } from "svelte";
import * as api from "./api";
import { amountOf, numbersOf } from "./progress";
import { fail, inOrder, landing, notify, patchWork, refreshWorks } from "./state.svelte";
import { t } from "./strings";
import type { Pass, WorkCard } from "./types";

// What the +1 of a work does, on the Home and in Progress. The screen shows each change before Rust answers, so that a second press counts from it.

const lost = () => document.activeElement === document.body || document.activeElement === landing();

/** Sends a change and says it. When it is refused, the list is read again. */
async function send(change: () => Promise<unknown>, said: string, undo?: () => unknown) {
  try {
    await inOrder(change);
    notify(said, undo);
  } catch (error) {
    fail(error);
    await refreshWorks();
  }
}

const buttons = (id: number) => [...document.querySelectorAll<HTMLElement>(`[data-plus="${id}"]`)];
/** Which +1 of the work was pressed: the Home has two of them. */
const pressed = (id: number) => Math.max(0, buttons(id).indexOf(document.activeElement as HTMLElement));

/** Undo went away with its notice, and the focus with it: back to the +1 that was pressed. */
async function refocus(id: number, at: number) {
  await tick();
  if (lost()) (buttons(id)[at] ?? buttons(id)[0])?.focus();
}

async function setDone(work: WorkCard, done: number, undo?: () => unknown) {
  patchWork(work.id, { done });
  await send(() => api.setProgress(work.id, done), t.progress.marked(work.title, amountOf(numbersOf({ ...work, done }))), undo);
}

/** One more episode, chapter or issue. */
export async function markOne(work: WorkCard) {
  const at = pressed(work.id);
  const item = document.activeElement?.closest("li");
  const sent = setDone(work, work.done + 1, async () => {
    await setDone(work, work.done);
    await refocus(work.id, at);
  });
  await tick();
  // The last one that is out takes the button away: its title takes the focus.
  if (lost() && !buttons(work.id).length) (item ?? document).querySelector<HTMLElement>(`[data-work="${work.id}"]`)?.focus();
  await sent;
}

/** Finishes a work with nothing left. Undo gives its dates back too. */
export async function finish({ id, title, finished_on }: WorkCard) {
  let pass: Pass | undefined; // as it was before
  const at = pressed(id);
  patchWork(id, { status: "finished" });
  await tick();
  if (lost()) landing()?.focus(); // its card left the screen with the button
  await send(
    async () => {
      pass = (await api.getWork(id)).passes.at(-1);
      const { passes } = await api.setStatus(id, "finished");
      patchWork(id, { finished_on: passes.at(-1)?.finished_on ?? finished_on });
    },
    t.progress.finishedIt(title),
    async () => {
      patchWork(id, { status: "in_progress", finished_on });
      await send(async () => {
        await api.setStatus(id, "in_progress");
        if (pass) await api.setPassDates(id, pass.id, pass.started_on, pass.finished_on);
      }, t.progress.reopened(title));
      await refocus(id, at);
    },
  );
}
