import "./clock";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import App from "../src/App.svelte";
import api from "../src/lib/api.ts?raw";
import * as calls from "../src/lib/api";
import { today } from "../src/lib/dates";
import { app, go } from "../src/lib/state.svelte";
import { modals } from "../src/lib/test-dialog";
import type { Work } from "../src/lib/types";
import { backend, DESKTOP_ONLY, install, picture } from "./backend";
import page from "./index.html?raw";
import said from "./public.json";
import { MADE } from "./works";

/** What the app asked for and did not get. */
let refused: string[];

beforeEach(() => {
  modals();
  vi.stubGlobal("matchMedia", () => Object.assign(new EventTarget(), { matches: false }));
  install();
  refused = [];
  const bridge = (window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, ...rest: unknown[]) => Promise<unknown> } }).__TAURI_INTERNALS__;
  const invoke = bridge.invoke;
  bridge.invoke = (command, ...rest) => invoke(command, ...rest).catch((e) => {
    refused.push(`${command}: ${e}`);
    throw e;
  });
});

// Files of this computer, its key vault, and what is downloaded: a page in the browser has none.
const DESKTOP = [
  "backup_now", "cancel_catalog", "delete_catalog", "delete_type", "download_catalog", "export_list", "import_again", "import_keys", "import_pick", "import_rows", "import_server", "import_stop", "import_write",
  "open_data_folder", "pick_backup_folder", "read_theme_file", "remove_key", "restore_list", "save_calendar", "save_key", "save_theme_file", "search_more",
];

test("the demo answers every command of the app, except those of the desktop", () => {
  const asked = [...api.matchAll(/invoke(?:<[^(]*>)?\(\s*"(\w+)"/g)].map(([, name]) => name);
  const answers = backend();
  expect(asked.length).toBeGreaterThan(100);
  expect(asked.filter((name) => !(name in answers)).sort()).toEqual(DESKTOP);
  expect(Object.keys(answers).filter((name) => !asked.includes(name))).toEqual([]);
});

test("every page and a work of every type open with the list of the demo", async () => {
  const wrong = vi.spyOn(console, "error");
  await calls.saveSettings({ ...(await calls.getSettings()), motion: "off" }); // jsdom animates nothing
  render(App);
  const menu = within(await screen.findByRole("navigation", { name: "Menu" }));
  for (const button of menu.getAllByRole("button")) {
    await fireEvent.click(button);
    await act(() => new Promise((done) => setTimeout(done, 20)));
  }
  const types = new Set(app.works.map((w) => w.media_type));
  expect(types.size).toBe(12);
  for (const type of types) {
    const work = app.works.find((w) => w.media_type === type)!;
    await act(() => go({ screen: "work", id: work.id }));
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 }).textContent).toContain(work.title));
  }
  expect(refused).toEqual([]);
  expect(wrong).not.toHaveBeenCalled();
}, 30_000);

test("every work has a cover, and nobody real gets an invented face", () => {
  const answers = backend();
  for (const { id, title, cover } of answers.list_works()) {
    expect(picture(cover!), title).toMatch(/^data:image\/svg/);
    const { cast, crew } = answers.get_work({ id });
    expect([...(cast?.data ?? []), ...(crew?.data ?? [])].filter((p) => p.photo !== null), title).toEqual([]);
  }
});

test("the demo stands still on the day of its public data, and that data is of its works", () => {
  expect([today(), new Date().toDateString(), new Date(0).getTime()]).toEqual([said.on, "Sat Dec 26 2026", 0]);
  const works = new Map(MADE.map((m) => [`${m.type}/${m.title}`, m]));
  expect(works.size).toBe(MADE.length);
  for (const [name, { on }] of Object.entries(said.works as Record<string, { on?: string }>)) {
    const m = works.get(name);
    expect(m, name).toBeDefined();
    if (on) expect(Number(on.slice(0, 4)), name).toBe(m!.year);
    if (m!.out) expect(m!.release === "upcoming" || m!.kind === "season", name).toBe(m!.out > said.on);
  }
});

test("nothing leaves the page: no network, no form, and only secure links", () => {
  const rule = page.match(/Content-Security-Policy" content="([^"]+)"/)![1].split("; ");
  for (const one of ["default-src 'none'", "script-src 'self'", "connect-src 'none'", "form-action 'none'", "base-uri 'none'"]) expect(rule).toContain(one);

  const open = vi.spyOn(window, "open").mockReturnValue(null);
  for (const url of ["javascript:alert(1)", "data:text/html,x", "http://example.com", "https://", "https://a.com\n.b", " https://a.com"]) expect(() => backend().open_link({ url }), url).toThrow("https");
  expect(open).not.toHaveBeenCalled();
  backend().open_link({ url: "https://www.tvmaze.com/shows/618" });
  expect(open).toHaveBeenCalledWith("https://www.tvmaze.com/shows/618", "_blank", "noopener,noreferrer");
  open.mockRestore();
});

test("what the visitor changes stays until the page is closed, and reaches the statistics", async () => {
  await calls.boot();
  const planned = (await calls.listWorks()).find((w) => w.status === "planned" && w.total)!;
  const finished = async () => (await calls.getStats([planned.media_type], "this_year")).numbers.finished;
  const before = await finished();
  await expect(calls.setProgress(planned.id, planned.total! + 1)).rejects.toBe(`There are only ${planned.total}.`);
  expect((await calls.setProgress(planned.id, 1)).status).toBe("in_progress");
  await calls.setScore(planned.id, 90);
  const w: Work = await calls.setStatus(planned.id, "finished");
  expect([w.score, w.passes[0].done, await finished()]).toEqual([90, planned.total, before + 1]);
  expect((await calls.journalPage([planned.media_type], null, 1))[0].entries[0]).toMatchObject({ work_id: planned.id, kinds: ["finished", "scored"], score: 90 });
});

test("a work of the search enters the list once, and what needs the computer says so", async () => {
  await calls.boot();
  const found = (await calls.discover("movie", null, 1)).found;
  const listed = new Set((await calls.listCodes()).map(([, code]) => code));
  const fresh = found.find((f) => !listed.has(f.code))!;
  const first = await calls.addFromSource("movie", fresh.source, fresh.code);
  expect(first.existing).toBe(false);
  expect(await calls.addFromSource("movie", fresh.source, fresh.code)).toMatchObject({ id: first.id, existing: true });
  await expect(calls.openDataFolder()).rejects.toBe(DESKTOP_ONLY);
});
