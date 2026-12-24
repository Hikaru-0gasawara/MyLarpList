import * as api from "./api";
import { app, fail, go, inOrder, refreshTags, refreshWorks, saveAll, say, sentence } from "./state.svelte";
import { t } from "./strings";
import type { ImportLine, ImportOptions, ImportPick, ImportReport, ImportState } from "./types";

// The import that is open. Kept here, so that the person can leave the page and come back to what they chose.

export type Group = "sure" | "doubt" | "none";
export const GROUPS: Group[] = ["sure", "doubt", "none"];
export const groupOf = (line: ImportLine): Group => (line.sure ? "sure" : line.found.length ? "doubt" : "none");
/** Only what is sure enters by itself. */
export const firstPick = (line: ImportLine): ImportPick => (line.sure ? { one: 0 } : "out");
export const matchOf = (line: ImportLine, pick: ImportPick) => (typeof pick === "object" ? line.found[pick.one] : undefined);

const blankOptions = (): ImportOptions => ({ lists: true, tags: true, plans: false, unsaid: "planned" });

class Importing {
  /** Null when none is open; undefined until Rust answered. */
  state = $state.raw<ImportState | null | undefined>(undefined);
  // Raw: there may be thousands, and they are only ever replaced.
  lines = $state.raw<ImportLine[]>([]);
  picks = $state.raw<ImportPick[]>([]);
  group = $state<Group>("sure");
  options = $state(blankOptions());
  report = $state.raw<ImportReport | null>(null);
  /** The report was on the screen: a write may end while the person is on another page. */
  seen = false;
  busy = $state<"files" | "server" | "write" | null>(null);
  /** Why the files, or the server, could not be read. */
  problem = $state("");
}
export const imp = new Importing();

function forget() {
  imp.lines = [];
  imp.picks = [];
  imp.group = "sure";
  imp.options = blankOptions();
}

/** Opens the page, at the steps of a service. What came of the import before is over, once it was seen. */
export function openImport(service?: string) {
  if (imp.seen) imp.report = null;
  go({ screen: "import", service });
}

let turn = 0; // an answer from before another import, a cancel or a write is of no use any more
let following = false;

/** Reads how the search goes and, at its end, what it found. `again`: also when nothing seems to have changed. */
export async function follow(again = false) {
  if (following || imp.busy === "write") return;
  following = true;
  try {
    await read(++turn, again);
  } finally {
    following = false;
  }
}

/** What the person chose for a line stays, unless the search found something else for it. */
async function read(mine: number, again: boolean) {
  const state = await api.importState();
  if (mine !== turn) return;
  if (state && !state.looking && (again || imp.state?.looking || imp.lines.length !== state.works)) {
    const lines = await api.importRows();
    if (mine !== turn) return;
    const before = imp.lines;
    const fresh = before.length !== lines.length;
    const same = (a: ImportLine, b: ImportLine) => a.sure === b.sure && JSON.stringify(a.found) === JSON.stringify(b.found);
    imp.picks = lines.map((line, i) => (!fresh && same(before[i], line) ? imp.picks[i] : firstPick(line)));
    imp.lines = lines;
    if (fresh) imp.group = GROUPS.find((group) => lines.some((line) => groupOf(line) === group)) ?? "sure";
    if (imp.state?.looking) say(t.import.over);
  }
  if (!state) forget();
  imp.state = state;
}

async function begin(busy: "files" | "server", ask: () => Promise<ImportState | null>) {
  if (imp.busy) return;
  turn++;
  [imp.busy, imp.problem] = [busy, ""];
  try {
    const state = await ask();
    if (state) {
      forget();
      imp.report = null;
      imp.state = state;
      await follow(); // a short list is over by now
    }
  } catch (e) {
    imp.problem = sentence(e);
  }
  imp.busy = null;
}
export const chooseFiles = () => begin("files", api.importPick);
export const readServer = (address: string, key: string) => begin("server", () => api.importServer(address, key));

export async function lookAgain() {
  if (imp.busy) return;
  turn++;
  imp.state = await api.importAgain();
  if (!imp.state?.looking) await follow(true); // over before it could be seen
}

export async function close() {
  turn++;
  await api.importClose();
  forget();
  imp.state = null;
}

export function pick(i: number, to: ImportPick) {
  imp.picks = imp.picks.map((old, at) => (at === i ? to : old));
}

/** The same choice for many lines; one that `to` has nothing for stays as it is. */
export function pickAll(places: number[], to: (line: ImportLine) => ImportPick | null) {
  const these = new Set(places);
  imp.picks = imp.lines.map((line, i) => (these.has(i) && to(line)) || imp.picks[i]);
}

/** Writes what was chosen. A review still being typed goes first: it is the person's, and the file only fills what is empty. */
export async function write() {
  if (imp.busy) return;
  turn++;
  imp.busy = "write";
  try {
    await saveAll();
    const options = $state.snapshot(imp.options);
    const report = await inOrder(() => api.importWrite(imp.picks, options));
    [imp.seen, imp.report] = [false, report];
    forget();
    imp.state = null;
    app.codes = {}; // of Discover, which reads them again when it opens
    await Promise.all([refreshWorks(), refreshTags()]);
  } catch (e) {
    fail(e);
  }
  imp.busy = null;
}
