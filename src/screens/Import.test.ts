import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { imp, openImport } from "../lib/importing.svelte";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Found, ImportLine, ImportMatch, ImportReport, ImportState } from "../lib/types";
import Import from "./Import.svelte";

vi.mock("../lib/api");

const x = t.import;
const HEAT = card("Heat", { status: "planned" });
const found = (title: string, over: Partial<Found> = {}): Found => ({ source: "tmdb", code: title, media_type: "movie", title, year: 1995, creator: "", thumb: null, adult: false, anime_like: false, ...over });
const match = (title: string, over: Partial<ImportMatch> = {}): ImportMatch => ({ work_id: null, found: found(title), exact: true, ...over });
const line = (title: string, over: Partial<ImportLine> = {}): ImportLine => ({ title, named: true, year: 1995, creator: "", media_type: "movie", status: "finished", score: null, times: 1, last: null, found: [], sure: false, looked: true, ...over });
const LINES = [
  line("Heat", { sure: true, found: [match("Heat", { work_id: HEAT.id })], times: 3, last: "2024-02-09" }),
  line("Tide", { sure: true, found: [match("Maré")], status: null }),
  line("Twin", { found: [match("Twins", { exact: false }), match("Twin")] }),
  line("Lost", { media_type: "game" }),
];
const state = (over: Partial<ImportState> = {}): ImportState => ({ services: ["Letterboxd", "IMDb"], works: LINES.length, done: LINES.length, looking: false, problem: null, left: [], vague: 0, lists: 2, tags: 0, ...over });
const REPORT: ImportReport = { added: 1, filled: 1, same: 0, left: [{ title: "Lost", why: "You left it out." }], kept: [], unread: [{ title: "Pilot", why: "An episode." }], waiting: [["TMDB", 1]], backup: "C:\\copies\\before.zip", check_off: false };

beforeEach(async () => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([HEAT]);
  vi.mocked(api.importRows).mockResolvedValue(LINES);
  vi.mocked(api.importWrite).mockResolvedValue(REPORT);
  vi.mocked(api.importStop).mockResolvedValue();
  vi.mocked(api.importClose).mockResolvedValue();
  await start();
  Object.assign(imp, { state: undefined, lines: [], picks: [], group: "sure", options: { lists: true, tags: true, plans: false, unsaid: "planned" }, report: null, busy: null, problem: "" });
});

async function open(now: ImportState | null, service?: string) {
  vi.mocked(api.importState).mockResolvedValue(now);
  render(Import, { service });
  await waitFor(() => expect(imp.state).toEqual(now));
}
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const tab = (group: keyof typeof x.groups) => fireEvent.click(screen.getByRole("tab", { name: new RegExp(`^${x.groups[group]}`) }));
const last = () => vi.mocked(api.importWrite).mock.lastCall!;

test("the files are chosen, looked for and reviewed", async () => {
  await open(null, "letterboxd");
  expect([...document.querySelectorAll("details[open] b")].map((b) => b.textContent)).toEqual(["Letterboxd"]);
  vi.mocked(api.importPick).mockResolvedValue(state({ looking: true, done: 1 }));
  vi.mocked(api.importState).mockResolvedValue(state({ looking: true, done: 1 }));
  await press(x.choose);
  await screen.findByText(x.looking(1, 4));
  expect(screen.getByText("4 works from Letterboxd and IMDb")).toBeTruthy();
  expect(document.activeElement, "the button went away").toBe(screen.getByRole("heading", { name: x.title }));
  await press(x.stop);
  expect(api.importStop).toHaveBeenCalled();
  vi.mocked(api.importState).mockResolvedValue(state());
  await screen.findByText("Tide", {}, { timeout: 3000 });
  expect(screen.getAllByRole("tab").map((b) => b.textContent)).toEqual(["Matched 2", "In doubt 1", "Not found 1"]);
  expect(app.said).toBe(x.over);
});

test("only what is sure enters by itself", async () => {
  await open(state());
  await screen.findByText("Tide");
  expect(screen.getByText("as Maré")).toBeTruthy();
  expect(screen.getByText("Movie · Finished · 3 times · last on 9 Feb 2024")).toBeTruthy();
  expect(screen.getByText(new RegExp(x.split(1, 1).replace(".", "\\.")))).toBeTruthy();
  await press("Import 2 works");
  await screen.findByText(x.done);
  expect(last()).toEqual([[{ one: 0 }, { one: 0 }, "out", "out"], { lists: true, tags: true, plans: false, unsaid: "planned" }]);
  expect(screen.getByText(x.added(1)) && screen.getByText(x.waiting("1 work", "TMDB")) && screen.getByText(x.backup(REPORT.backup))).toBeTruthy();
  expect(screen.getByText(x.unread(1)) && screen.getByText("Pilot"), "what the files had and was not read").toBeTruthy();
  expect(api.listWorks).toHaveBeenCalledTimes(2);
  vi.mocked(api.importState).mockResolvedValue(null);
  await press(x.anotherOne);
  expect(screen.getByRole("button", { name: x.choose })).toBeTruthy();
});

test("the person chooses among the ones in doubt, and what to add by hand", async () => {
  await open(state());
  await screen.findByText("Tide");
  await fireEvent.click(screen.getByRole("checkbox", { name: `${x.include}: Tide` }));
  await tab("doubt");
  const which = within(screen.getByRole("group", { name: x.choices("Twin") }));
  expect((which.getByRole("radio", { name: x.leave }) as HTMLInputElement).checked).toBe(true);
  await press(x.exact(1));
  expect((which.getAllByRole("radio")[1] as HTMLInputElement).checked, "the one with the same title, not the first").toBe(true);
  await tab("none");
  await fireEvent.click(screen.getByRole("checkbox", { name: `${x.hand}: Lost` }));
  await fireEvent.click(screen.getByRole("checkbox", { name: x.plans(1) }));
  await press("Import 3 works");
  await waitFor(() => expect(api.importWrite).toHaveBeenCalled());
  expect(last()).toEqual([[{ one: 0 }, "out", { one: 1 }, "hand"], { lists: true, tags: true, plans: true, unsaid: "planned" }]);
});

test("a type that is off is told, and so are the rows that were not read", async () => {
  await open(state({ vague: 2, left: [{ title: "Pilot", why: "An episode." }] }));
  await screen.findByText("Tide");
  expect(screen.queryByText(x.typesOff(["Games"]))).toBeNull();
  await tab("none");
  await press(x.allHand);
  expect(screen.getByText(x.typesOff(["Games"]))).toBeTruthy();
  expect(screen.getByText(x.vague(2)) && screen.getByText(x.unread(1)) && screen.getByText("Pilot")).toBeTruthy();
  await tab("sure");
  await press(x.out);
  await tab("none");
  await press(x.out);
  expect((screen.getByRole("button", { name: "Import 0 works" }) as HTMLButtonElement).disabled).toBe(true);
});

test("what was not looked for can be looked for again, and the choices stay", async () => {
  const early = [LINES[0], line("Tide", { looked: false })];
  vi.mocked(api.importRows).mockResolvedValue(early);
  await open(state({ works: 2, done: 1, problem: "TMDB could not be searched." }));
  await screen.findByText("Heat");
  await fireEvent.click(screen.getByRole("checkbox", { name: `${x.include}: Heat` }));
  expect(screen.getByText(/TMDB could not be searched\. 1 work not looked for yet\./)).toBeTruthy();
  vi.mocked(api.importAgain).mockResolvedValue(state({ works: 2, done: 1, looking: true }));
  vi.mocked(api.importRows).mockResolvedValue([LINES[0], LINES[1]]);
  vi.mocked(api.importState).mockResolvedValue(state({ works: 2 }));
  await press(x.again);
  await screen.findByRole("tab", { name: "Matched 2" }, { timeout: 3000 });
  expect(imp.picks).toEqual(["out", { one: 0 }]);
});

test("a choice stays when the new search did not get to its line", async () => {
  const early = [line("Heat", { looked: false }), line("Tide", { looked: false })];
  vi.mocked(api.importRows).mockResolvedValue(early);
  await open(state({ works: 2, done: 0, problem: "TMDB could not be searched." }));
  await screen.findByText("Heat");
  await press(x.allHand);
  vi.mocked(api.importAgain).mockResolvedValue(state({ works: 2, done: 0 })); // over at once
  vi.mocked(api.importRows).mockResolvedValue([early[0], LINES[1]]);
  await press(x.again);
  await screen.findByRole("tab", { name: "Matched 1" });
  expect(imp.picks).toEqual(["hand", { one: 0 }]);
});

test("a choice to add by hand stays when the new search finds nothing, and goes when it finds something else", async () => {
  const early = [line("Heat", { looked: false }), line("Twin", { looked: false, found: [match("Twins", { exact: false })] })];
  vi.mocked(api.importRows).mockResolvedValue(early);
  await open(state({ works: 2, done: 0, problem: "TMDB could not be searched." }));
  await waitFor(() => expect(imp.lines).toHaveLength(2));
  imp.picks = ["hand", { one: 0 }];
  vi.mocked(api.importAgain).mockResolvedValue(state({ works: 2 }));
  vi.mocked(api.importRows).mockResolvedValue([line("Heat"), line("Twin", { found: [match("Twin", { work_id: 9 }), match("Twins", { exact: false })] })]);
  await press(x.again);
  await waitFor(() => expect(imp.picks).toEqual(["hand", "out"]));
});

test("a choice for all is for the ones that match what was typed", async () => {
  vi.mocked(api.importRows).mockResolvedValue([...Array(12).keys()].map((n) => line(n < 2 ? `Star ${n}` : `Ship ${n}`)));
  await open(state({ works: 12 }));
  await screen.findByText("Star 0");
  await press(x.allHand);
  await fireEvent.input(screen.getByRole("searchbox", { name: x.find }), { target: { value: "star" } });
  await press(x.out);
  expect(imp.picks.map((p) => p === "hand")).toEqual([false, false, ...Array(10).fill(true)]);
});

test("one with only a number cannot be added by hand", async () => {
  vi.mocked(api.importRows).mockResolvedValue([line("anime/7", { named: false }), line("Lost")]);
  await open(state({ works: 2 }));
  await screen.findByText("anime/7");
  expect((screen.getByRole("checkbox", { name: `${x.hand}: anime/7` }) as HTMLInputElement).disabled).toBe(true);
  expect(screen.getByText(x.noName)).toBeTruthy();
  await press(x.allHand);
  expect(imp.picks).toEqual(["out", "hand"]);
});

test("the focus goes to the first of the new lines, even when it cannot be chosen", async () => {
  vi.mocked(api.importRows).mockResolvedValue([...Array(80).keys()].map((n) => line(`anime/${n}`, { named: false })));
  await open(state({ works: 80 }));
  await screen.findByText("anime/49");
  await press(x.more(30));
  expect(document.activeElement?.textContent).toContain("anime/50");
});

test("nothing is looked for during the write, and what came of it waits to be seen", async () => {
  const lines = [LINES[1], line("Lost", { looked: false })];
  vi.mocked(api.importRows).mockResolvedValue(lines);
  await open(state({ works: 2, done: 1 }));
  await screen.findByText("Tide");
  let over = (_report: ImportReport) => {};
  vi.mocked(api.importWrite).mockReturnValue(new Promise((yes) => (over = yes)));
  await press("Import 1 work");
  await press(x.again);
  expect(api.importAgain).not.toHaveBeenCalled();
  expect(screen.getByText("Tide")).toBeTruthy();
  await waitFor(() => expect(api.importWrite).toHaveBeenCalled());
  cleanup();
  over(REPORT);
  await waitFor(() => expect(imp.busy).toBeNull());
  vi.mocked(api.importState).mockResolvedValue(null);
  openImport();
  render(Import, {});
  await screen.findByText(x.done);
  openImport();
  await screen.findByRole("button", { name: x.choose });
});

test("the page can be left during the write, and the review is still there", async () => {
  await open(state());
  await screen.findByText("Tide");
  await fireEvent.click(screen.getByRole("checkbox", { name: `${x.include}: Tide` }));
  let refuse = (_why: string) => {};
  vi.mocked(api.importWrite).mockReturnValue(new Promise((_, no) => (refuse = no)));
  await press("Import 1 work");
  await waitFor(() => expect(api.importWrite).toHaveBeenCalled());
  cleanup();
  vi.mocked(api.importState).mockResolvedValue(null); // Rust has it in its hands
  render(Import, {});
  await screen.findByText(x.writing);
  refuse("The disk is full.");
  await waitFor(() => expect(app.toast?.text).toBe("The disk is full."));
  expect(imp.picks).toEqual([{ one: 0 }, "out", "out", "out"]);
});

test("a long list of what stayed out can be read to its end", async () => {
  const left = [...Array(450).keys()].map((n) => ({ title: `Work ${n}`, why: "You left it out." }));
  vi.mocked(api.importWrite).mockResolvedValue({ ...REPORT, left });
  await open(state());
  await screen.findByText("Tide");
  await press("Import 2 works");
  await screen.findByText("Work 199");
  await press(x.more(200));
  await press(x.more(50));
  expect(document.activeElement?.textContent, "the button is gone").toContain("Work 400");
  expect(screen.getByText("Work 449")).toBeTruthy();
});

test("a new import does not open on what came of the last one", async () => {
  await open(null);
  imp.report = REPORT;
  await screen.findByText(x.done);
  openImport("letterboxd");
  expect(app.route).toEqual({ screen: "import", service: "letterboxd" });
  await screen.findByRole("button", { name: x.choose });
});

test("a refused file or key says why, and the key goes away once it is used", async () => {
  await open(null, "audiobookshelf");
  vi.mocked(api.importPick).mockRejectedValue("notes.csv is not a file this app can import.");
  await press(x.choose);
  await screen.findByText("notes.csv is not a file this app can import.");
  const [address, key] = [screen.getByLabelText(x.server.address), screen.getByLabelText(x.server.key)] as HTMLInputElement[];
  await fireEvent.input(address, { target: { value: "nas:13378" } });
  await fireEvent.input(key, { target: { value: "abc" } });
  vi.mocked(api.importServer).mockRejectedValueOnce("The server did not accept that key.").mockResolvedValue(state());
  await press(x.server.read);
  await screen.findByText("The server did not accept that key.");
  expect(key.value, "to be fixed").toBe("abc");
  vi.mocked(api.importState).mockResolvedValue(state());
  await press(x.server.read);
  await screen.findByText("Tide");
  expect(vi.mocked(api.importServer).mock.lastCall).toEqual(["nas:13378", "abc"]);
});

test("a write that fails keeps the review, and cancelling asks first", async () => {
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) { this.open = false; };
  await open(state());
  await screen.findByText("Tide");
  vi.mocked(api.importWrite).mockRejectedValue("The disk is full.");
  await press("Import 2 works");
  await waitFor(() => expect(app.toast?.text).toBe("The disk is full."));
  expect(screen.getByText("Tide")).toBeTruthy();
  await press(x.close);
  expect(api.importClose).not.toHaveBeenCalled();
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: x.close }));
  await screen.findByRole("button", { name: x.choose });
});
