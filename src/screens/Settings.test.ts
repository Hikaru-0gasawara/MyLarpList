import { act, fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import * as api from "../lib/api";
import App from "../App.svelte";
import { app, back, drafts, go, start, type Route } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { formatDay, today } from "../lib/dates";
import { DEFAULTS, LIBRARY } from "../lib/test-settings";
import { DUNE, WORKS } from "../lib/test-works";
import type { CatalogState, Found, MediaType, Settings, SourceState } from "../lib/types";
import SettingsScreen from "./Settings.svelte";

vi.mock("../lib/api");

const NAME = "A tier name must be 1 to 40 characters.";
const ORDER = "Each tier must start above the one below it, the lowest at 0, and Six Seven at 67.";
const SQL = "The list could not be read or saved. Details: x.";

// A small Rust: it checks the tiers as settings.rs does, keeps the folder it has, and answers with a copy.
let stored: Settings;
function save(s: Settings) {
  if (s.tiers.some((x) => x.name.trim().length < 1 || x.name.trim().length > 40)) throw NAME;
  const ladder = s.tiers.filter((x) => x.key !== "six_seven").map((x) => x.min);
  if (ladder[0] > 100 || ladder.at(-1) !== 0 || ladder.some((min, i) => i > 0 && min >= ladder[i - 1])) throw ORDER;
  return (stored = structuredClone({ ...s, backup_folder: stored.backup_folder }));
}
/** Settings that were stored before the screen opened. */
const use = (over: Partial<Settings>) => (app.settings = stored = structuredClone({ ...stored, ...over }));
const renamed = (key: string, name: string) => DEFAULTS.tiers.map((x) => (x.key === key ? { ...x, name } : x));

beforeEach(async () => {
  stored = structuredClone(LIBRARY);
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\data\\covers", version: "1.2.3" });
  vi.mocked(api.backupsDir).mockReturnValue("C:\\data\\backups");
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockImplementation(async () => stored);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  vi.mocked(api.catalogsState).mockResolvedValue([]);
  vi.mocked(api.listHidden).mockResolvedValue([]);
  vi.mocked(api.listNews).mockResolvedValue([]);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => save(s));
  vi.mocked(api.resetTiers).mockImplementation(async () => (stored = { ...stored, tiers: structuredClone(DEFAULTS.tiers) }));
  // jsdom does not open dialogs.
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  await start();
});

type Tab = Extract<Route, { screen: "settings" }>["tab"];
/** Opens the screen on a tab, as the menu does. The tests that follow the old single page say which tab holds what they use. */
const open = (tab: Tab = "scores") => {
  go({ screen: "settings", tab });
  return render(SettingsScreen);
};
const tabButton = (tab: Tab) => screen.getByRole("tab", { name: t.settings.tabs[tab] });
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const press = (name: string | RegExp) => fireEvent.click(screen.queryByRole("button", { name }) ?? screen.getByRole("tab", { name }));
const row = (name: string) => within(screen.getByRole("group", { name }));
const field = (tier: string, label: string) => row(tier).getByLabelText(label) as HTMLInputElement;
const said = (input: HTMLElement) => document.getElementById(input.getAttribute("aria-describedby")!)!.textContent;
const joke = () => screen.getByRole("checkbox", { name: /^Joke tier/ }) as HTMLInputElement;
const tiers = () => [...document.querySelectorAll(".tier")].map((g) => g.getAttribute("aria-label"));
const sent = () => vi.mocked(api.saveSettings).mock.calls.map(([s]) => s);
const settle = () => act(() => new Promise((r) => setTimeout(r)));
const deferred = <T>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};
const type = async (input: HTMLInputElement, value: string) => {
  input.focus();
  await fireEvent.input(input, { target: { value } });
};
const options = (tier: string) => [...row(tier).getByLabelText<HTMLSelectElement>(t.settings.from).options].map((o) => o.textContent);
const choose = (tier: string, text: string) => {
  const select = row(tier).getByLabelText<HTMLSelectElement>(t.settings.from);
  return fireEvent.change(select, { target: { value: [...select.options].find((o) => o.textContent === text)!.value } });
};
const newStart = () => screen.getByLabelText<HTMLInputElement | HTMLSelectElement>(t.settings.newFrom);
const mins = () => stored.tiers.map((x) => [x.key, x.min]);
const enter = (input: HTMLElement) => fireEvent.keyDown(input, { key: "Enter" });

test("the screen shows what is stored", async () => {
  open();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(t.settings.title);
  expect(button(t.settings.formats.ten).getAttribute("aria-pressed")).toBe("true");
  expect(tiers()).toEqual(DEFAULTS.tiers.map((x) => x.name));
  expect(field("Peak Fiction", t.settings.name).value).toBe("Peak Fiction");
  expect(field("Peak Fiction", t.settings.from).value).toBe("9.7");
  expect(field("Peak Fiction", t.settings.color).value).toBe("#2e9bff");
  expect(row("Peak Fiction").getByText("9.7 to 9.9")).toBeTruthy();
  expect(field("Absolute Cinema", t.settings.from).value).toBe("10");
  // These two cuts are fixed: shown, never a field.
  for (const [tier, cut] of [["Six Seven", "6.7"], ["Pure Dumpster Juice", "0"]]) {
    expect(row(tier).queryByLabelText(t.settings.from)).toBeNull();
    expect(row(tier).getByText(cut, { selector: ".cut" })).toBeTruthy();
  }
  expect(joke().checked).toBe(true);
});

test("the Appearance and Data tabs show what is stored", async () => {
  open("appearance");
  expect(button(t.settings.themes.system).getAttribute("aria-pressed")).toBe("true");
  await press(t.settings.tabs.data);
  expect(screen.getByText("C:\\data\\backups")).toBeTruthy();
  expect(screen.getByText(t.settings.daily)).toBeTruthy();
});

test("a chosen folder is the one shown", async () => {
  use({ backup_folder: "D:\\Copies" });
  open("data");
  expect(screen.getByText("D:\\Copies")).toBeTruthy();
  expect(screen.queryByText("C:\\data\\backups")).toBeNull();
});

test("Letters is saved at once, and the tiers show their ranges in letters", async () => {
  open();
  await press(t.settings.formats.letters);
  expect(sent()[0].score_format).toBe("letters");
  await vi.waitFor(() => expect(row("Peak Fiction").getByText("A+", { selector: ".plate" })).toBeTruthy());
  expect(button(t.settings.formats.letters).getAttribute("aria-pressed")).toBe("true");
  // A letter covers several scores: the start is chosen from the letters that fit, and the exact scores are beside it.
  expect(options("Peak Fiction")).toEqual(["A+", "A"]);
  expect(options("Awesome")).toEqual(["A", "A-", "B+", "B"]);
  expect(row("Awesome").getByText("90 to 96")).toBeTruthy();
});

test("the theme is saved at once, and a refused one leaves the stored one with the sentence", async () => {
  vi.mocked(api.saveSettings).mockRejectedValueOnce(SQL);
  open("appearance");
  await press(t.settings.themes.dark);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: SQL }));
  expect(button(t.settings.themes.system).getAttribute("aria-pressed")).toBe("true");
  await press(t.settings.themes.dark);
  await vi.waitFor(() => expect(app.settings.theme).toBe("dark"));
  expect(button(t.settings.themes.dark).getAttribute("aria-pressed")).toBe("true");
});

test("turning the joke off is saved, and its row goes away once Rust answers", async () => {
  const answer = deferred<Settings>();
  vi.mocked(api.saveSettings).mockReturnValueOnce(answer.promise);
  open();
  await fireEvent.click(joke());
  expect(sent()[0].joke_tier).toBe(false);
  expect(joke().checked).toBe(true); // not stored yet
  expect(tiers()).toContain("Six Seven");
  answer.resolve(save(sent()[0]));
  await vi.waitFor(() => expect(tiers()).not.toContain("Six Seven"));
  expect(joke().checked).toBe(false);
  expect(screen.getByLabelText(t.settings.joke("Six Seven"))).toBe(joke());
});

test("erasing a tier name shows the sentence of Rust, and the stored name comes back on leaving", async () => {
  open();
  const name = field("Peak Fiction", t.settings.name);
  await type(name, "");
  await enter(name);
  await vi.waitFor(() => expect(said(name)).toBe(NAME));
  expect(name.value).toBe("");
  expect(name.getAttribute("aria-invalid")).toBe("true");
  await fireEvent.blur(name);
  await settle();
  expect(name.value).toBe("Peak Fiction");
  // What the sentence was about is gone, and what is shown is right.
  expect(said(name)).toBe("");
  expect(name.getAttribute("aria-invalid")).toBeNull();
  expect(app.toast).toBeNull(); // it was already said next to the field
  expect(sent()).toHaveLength(1); // refused as it is: not sent again
  expect(app.settings.tiers[1].name).toBe("Peak Fiction");
});

test("a name refused as the field is left comes back stored, and the sentence is said all the same", async () => {
  open();
  const name = field("Peak Fiction", t.settings.name);
  await type(name, "");
  await fireEvent.blur(name);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: NAME }));
  expect(name.value).toBe("Peak Fiction");
  expect(said(name)).toBe("");
  expect(name.getAttribute("aria-invalid")).toBeNull();
});

test("a name is saved on Enter, only once when the field is left, and Esc gives the stored one back", async () => {
  open();
  const name = field("Great", t.settings.name);
  await type(name, "Very good");
  await fireEvent.keyDown(name, { key: "Escape" });
  expect(name.value).toBe("Great");
  await fireEvent.blur(name);
  await settle();
  expect(sent()).toEqual([]);
  await type(name, "Very good");
  await enter(name);
  await settle();
  await fireEvent.blur(name);
  await settle();
  expect(sent().map((s) => s.tiers[3].name)).toEqual(["Very good"]);
  expect(tiers()).toContain("Very good");
  expect(field("Very good", t.settings.name).value).toBe("Very good");
});

test("what is typed again while a name is on its way stays in the field", async () => {
  const answer = deferred<Settings>();
  vi.mocked(api.saveSettings).mockReturnValueOnce(answer.promise);
  open();
  const name = field("Good", t.settings.name);
  await type(name, "One");
  await fireEvent.blur(name);
  await type(name, "One two");
  answer.resolve(save(sent()[0]));
  await settle();
  expect(name.value).toBe("One two");
});

test("a cut is typed in the chosen format", async () => {
  use({ score_format: "hundred" });
  open();
  const cut = field("Peak Fiction", t.settings.from);
  expect(cut.value).toBe("97");
  expect(row("Peak Fiction").getByText("97 to 99")).toBeTruthy();
  await type(cut, "95");
  await enter(cut);
  await vi.waitFor(() => expect(row("Awesome").getByText("90 to 94")).toBeTruthy());
  expect(sent()[0].tiers[1].min).toBe(95);
});

test("a cut is typed in percent when the format is Percentage", async () => {
  use({ score_format: "percent" });
  open();
  const cut = field("Peak Fiction", t.settings.from);
  expect(cut.value).toBe("97%");
  await type(cut, "95%");
  await enter(cut);
  await vi.waitFor(() => expect(stored.tiers[1].min).toBe(95));
});

test("with stars the start is chosen from the quarters that fit, and the exact scores are beside it", async () => {
  use({ score_format: "stars" });
  open();
  expect(row("Great").getByText("4★ to 4.25★")).toBeTruthy();
  expect(row("Great").getByText("80 to 89")).toBeTruthy();
  expect(options("Great")).toEqual(["4.25★", "4★", "3.75★"]);
  await choose("Great", "4.25★");
  await vi.waitFor(() => expect(stored.tiers[3].min).toBe(85));
  expect(row("Great").getByText("85 to 89")).toBeTruthy();
  expect(row("Good").getByText("70 to 84")).toBeTruthy();
  // 97 is inside a quarter: it is said as it is, and nothing rounds it.
  expect(options("Peak Fiction")).toEqual(["97", "4.75★"]);
  expect(row("Peak Fiction").getByLabelText<HTMLSelectElement>(t.settings.from).value).toBe("97");
  expect(row("Peak Fiction").getByText("97 to 99")).toBeTruthy();
  await choose("Peak Fiction", "4.75★");
  await vi.waitFor(() => expect(row("Peak Fiction").getByText("95 to 99")).toBeTruthy());
  // The two that do not move say where they are.
  expect(row("Six Seven").getByText("67", { selector: ".cut" })).toBeTruthy();
  expect(row("Pure Dumpster Juice").getByText("0★", { selector: ".cut" })).toBeTruthy();
});

test("a start that could not be saved goes back to the stored one, with the sentence", async () => {
  use({ score_format: "stars" });
  vi.mocked(api.saveSettings).mockRejectedValueOnce(SQL);
  open();
  await choose("Great", "4.25★");
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  expect(row("Great").getByLabelText<HTMLSelectElement>(t.settings.from).value).toBe("80");
});

test("a tier is added where the person says, with its name ready to be written", async () => {
  open();
  await type(newStart() as HTMLInputElement, "nine");
  await press(t.settings.add);
  expect(said(newStart())).toBe(t.score.invalidTen);
  await type(newStart() as HTMLInputElement, "9");
  await press(t.settings.add);
  expect(said(newStart())).toBe(t.settings.taken("Awesome"));
  expect(sent()).toEqual([]);
  await type(newStart() as HTMLInputElement, "8,5");
  expect(said(newStart())).toBe("");
  await press(t.settings.add);
  await vi.waitFor(() => expect(tiers()).toContain(t.settings.newTier));
  expect(tiers().slice(2, 5)).toEqual(["Awesome", t.settings.newTier, "Great"]);
  expect(row(t.settings.newTier).getByText("8.5 to 8.9")).toBeTruthy();
  expect(row("Great").getByText("8.0 to 8.4")).toBeTruthy();
  const name = field(t.settings.newTier, t.settings.name);
  await vi.waitFor(() => expect(document.activeElement).toBe(name));
  expect(name.selectionEnd! - name.selectionStart!).toBe(t.settings.newTier.length);
  expect(newStart().value).toBe("");
});

test("with letters a new tier starts from a letter that no other tier starts from", async () => {
  use({ score_format: "letters" });
  open();
  const free = [...(newStart() as HTMLSelectElement).options].map((o) => o.textContent);
  expect(free).toEqual(["A", "B+", "B", "C+", "C", "D+", "D", "E+", "E"]);
  await fireEvent.change(newStart(), { target: { value: "83" } });
  await press(t.settings.add);
  await vi.waitFor(() => expect(mins()).toContainEqual([expect.any(String), 83]));
  expect(tiers().slice(2, 5)).toEqual(["Awesome", t.settings.newTier, "Great"]);
});

test("a removed tier gives its scores to the one below, and Undo brings it back", async () => {
  const before = mins();
  open();
  const gone = row("Bad").getByRole("button", { name: t.settings.removeTier("Bad") });
  gone.focus();
  await fireEvent.click(gone);
  await vi.waitFor(() => expect(tiers()).not.toContain("Bad"));
  expect(row("Garbage").getByText("0.1 to 5.9")).toBeTruthy();
  expect(app.toast?.text).toBe("Bad removed. Garbage now has its scores.");
  await vi.waitFor(() => expect(document.activeElement).toBe(field("Garbage", t.settings.name)));
  // What was changed meanwhile stays.
  await type(field("Good", t.settings.name), "Fine");
  await enter(field("Good", t.settings.name));
  await vi.waitFor(() => expect(tiers()).toContain("Fine"));
  await app.toast!.undo!();
  await settle();
  expect(mins()).toEqual(before);
  expect(tiers()).toContain("Fine");
});

test("the lowest tier can go too: the one above takes its scores, and gets its start back with Undo", async () => {
  const before = mins();
  open();
  await press(t.settings.removeTier("Pure Dumpster Juice"));
  await vi.waitFor(() => expect(row("Garbage").getByText("0 to 3.9")).toBeTruthy());
  expect(app.toast?.text).toBe("Pure Dumpster Juice removed. Garbage now has its scores.");
  expect(row("Garbage").getByText("0", { selector: ".cut" })).toBeTruthy();
  await app.toast!.undo!();
  await settle();
  expect(mins()).toEqual(before);
});

test("the second click of a double click does not remove the tier that took the place", async () => {
  open();
  const x = (name: string) => row(name).getByRole("button", { name: t.settings.removeTier(name) });
  await fireEvent.click(x("Great"), { detail: 1 });
  await vi.waitFor(() => expect(tiers()).not.toContain("Great"));
  await fireEvent.click(x("Good"), { detail: 2 });
  await settle();
  expect(tiers()).toContain("Good");
  // Two clicks apart are two removals.
  await fireEvent.click(x("Good"), { detail: 1 });
  await vi.waitFor(() => expect(tiers()).not.toContain("Good"));
});

test("Undo gives back the place of a tier even when the ones next to it moved past it", async () => {
  const before = mins();
  open();
  for (const [name, start] of [["Good", "8"], ["Good", "8.5"], ["Awesome", "8"], ["Awesome", "7.5"]]) {
    await press(t.settings.removeTier("Great"));
    await vi.waitFor(() => expect(tiers()).not.toContain("Great"));
    const undo = app.toast!.undo!;
    await type(field(name, t.settings.from), start);
    await enter(field(name, t.settings.from));
    await vi.waitFor(() => expect(mins()).not.toEqual(before.filter(([key]) => key !== "great")));
    await undo();
    await settle();
    expect([name, start, mins()]).toEqual([name, start, before]);
    // What needs attention next is the tier that came back.
    expect(document.activeElement).toBe(field("Great", t.settings.name));
  }
  // Its start was given to a new tier, which makes room.
  await press(t.settings.removeTier("Great"));
  await vi.waitFor(() => expect(tiers()).not.toContain("Great"));
  const undo = app.toast!.undo!;
  await type(newStart() as HTMLInputElement, "8");
  await press(t.settings.add);
  await vi.waitFor(() => expect(tiers()).toContain(t.settings.newTier));
  await undo();
  await settle();
  expect(mins().filter(([key]) => before.some(([k]) => k === key))).toEqual(before);
  expect(row(t.settings.newTier).getByText("8.1 to 8.9")).toBeTruthy();
  expect(app.toast?.kind).not.toBe("error");
});

test("a value refused while a removed tier can still come back stays in its field with the reason, until something changes", async () => {
  open();
  const cut = () => field("Good", t.settings.from);
  /** Removes a tier and leaves a start that has no room in the field of Good. */
  const refused = async (gone: string) => {
    await press(t.settings.removeTier(gone));
    await vi.waitFor(() => expect(tiers()).not.toContain(gone));
    await settle(); // the name next to it takes the focus
    await type(cut(), "9.5");
    await fireEvent.blur(cut());
    await settle();
    expect([cut().value, !!said(cut()), !!app.toast?.undo]).toEqual(["9.5", true, true]);
  };
  const clean = async () => vi.waitFor(() => expect([cut().value, said(cut())]).toEqual(["7.0", ""]));
  await refused("Great");
  await app.toast!.undo!(); // the reason would not be true with Great back
  await clean();
  // Left once more, it goes by itself.
  await refused("Great");
  await fireEvent.blur(cut());
  await clean();
  await app.toast!.undo!();
  // Another format says another thing about what can be typed.
  await refused("Bad");
  await press(t.settings.formats.letters);
  await vi.waitFor(() => expect(document.querySelector("select.min")).toBeTruthy());
  await press(t.settings.formats.ten);
  await vi.waitFor(() => expect(document.querySelector("select.min")).toBeNull());
  await clean();
  await refused("Garbage");
  await press(t.settings.removeTier("Good"));
  await vi.waitFor(() => expect(tiers()).not.toContain("Good"));
  await app.toast!.undo!();
  await clean();
});

test("a sentence under a field waits for the release of what is being pressed below it", async () => {
  open();
  const cut = field("Great", t.settings.from);
  await type(cut, "eight");
  await enter(cut);
  expect(said(cut)).toBe(t.score.invalidTen);
  // jsdom presses nothing.
  const find = vi.spyOn(document, "querySelector").mockImplementation((q) => (q === ":active" ? document.body : Document.prototype.querySelector.call(document, q)));
  onTestFinished(() => void find.mockRestore());
  await fireEvent.blur(cut);
  await settle();
  expect(said(cut)).toBe(t.score.invalidTen);
  await fireEvent(window, new Event("pointerup"));
  await settle();
  expect(said(cut)).toBe("");
  expect(cut.value).toBe("8.0");
});

test("the sentence of a refused new tier goes when a change of the settings can make it untrue", async () => {
  open();
  await type(newStart() as HTMLInputElement, "8");
  await press(t.settings.add);
  expect(said(newStart())).toBe(t.settings.taken("Great"));
  await press(t.settings.removeTier("Great"));
  await vi.waitFor(() => expect(tiers()).not.toContain("Great"));
  expect(said(newStart())).toBe("");
  await type(newStart() as HTMLInputElement, "85");
  await press(t.settings.add);
  expect(said(newStart())).toBe(t.score.invalidTen);
  await press(t.settings.formats.hundred);
  await vi.waitFor(() => expect(said(newStart())).toBe(""));
});

test("the last tier stays, and Reset does not let Undo bring a tier twice", async () => {
  use({ tiers: DEFAULTS.tiers.filter((x) => ["great", "six_seven", "juice"].includes(x.key)) });
  open();
  expect(row("Six Seven").queryByRole("button")).toBeNull();
  await press(t.settings.removeTier("Great"));
  await vi.waitFor(() => expect(tiers()).not.toContain("Great"));
  expect(row("Pure Dumpster Juice").queryByRole("button")).toBeNull();
  expect(row("Pure Dumpster Juice").getByText("0 to 10")).toBeTruthy();
  expect(app.toast?.undo).toBeTruthy();
  await press(t.settings.reset);
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: t.settings.reset }));
  await vi.waitFor(() => expect(tiers()).toContain("Peak Fiction"));
  expect(app.toast).toBeNull();
});

test("one sentence says that the joke tier keeps its score, only while it is on", async () => {
  open();
  expect(screen.getByText(new RegExp(t.settings.jokeOnly("6.7", "Six Seven")))).toBeTruthy();
  await fireEvent.click(joke());
  await vi.waitFor(() => expect(screen.queryByText(new RegExp(t.settings.jokeOnly("6.7", "Six Seven")))).toBeNull());
  expect(screen.getByText(t.settings.start)).toBeTruthy();
});

test("with letters and with stars the joke is said by its own score, since D+ covers others too", async () => {
  for (const score_format of ["letters", "stars"] as const) {
    use({ score_format });
    const { unmount } = open();
    expect(screen.getByText(new RegExp(t.settings.jokeOnly("67", "Six Seven")))).toBeTruthy();
    unmount();
  }
});

test("a start that is not a score, or that has no room, is refused at once", async () => {
  open();
  const cut = field("Great", t.settings.from);
  await type(cut, "eight");
  await enter(cut);
  expect(said(cut)).toBe(t.score.invalidTen);
  expect(sent()).toEqual([]);
  await type(cut, "9.5");
  await enter(cut);
  expect(said(cut)).toBe("Between the tiers next to it, Great can start from 7.1 to 8.9.");
  await fireEvent.blur(cut);
  await settle();
  expect(cut.value).toBe("8.0");
  expect(said(cut)).toBe("");
  expect(cut.getAttribute("aria-invalid")).toBeNull();
  expect(sent()).toEqual([]);
});

test("a color is saved when the picker ends, not at each step of it", async () => {
  open();
  const color = field("Good", t.settings.color);
  await fireEvent.input(color, { target: { value: "#000000" } });
  await settle();
  expect(sent()).toEqual([]);
  await fireEvent.change(color, { target: { value: "#ffffff" } });
  await vi.waitFor(() => expect(stored.tiers[4].color).toBe("#ffffff"));
  // Its range is drawn in the new color, with ink that can be read on it.
  const plate = row("Good").getByText("7.0 to 7.9");
  await vi.waitFor(() => expect(plate.style.getPropertyValue("--t")).toBe("#ffffff"));
  expect(plate.style.getPropertyValue("--tk")).toBe("#15171c");
});

test("a refused color goes back to the stored one, with the sentence", async () => {
  vi.mocked(api.saveSettings).mockRejectedValueOnce(SQL);
  open();
  const color = field("Good", t.settings.color);
  await fireEvent.change(color, { target: { value: "#000000" } });
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  expect(color.value).toBe("#ffdc2b");
});

test("Reset tiers asks first, then gives back the original tiers", async () => {
  use({ tiers: renamed("peak", "Mine") });
  open();
  await press(t.settings.reset);
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByRole("heading").textContent).toBe(t.settings.resetTitle);
  expect(dialog.getByText(t.settings.resetText)).toBeTruthy();
  expect(dialog.getAllByRole("button")[0].textContent).toBe(t.form.cancel);
  await fireEvent.click(dialog.getByRole("button", { name: t.form.cancel }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(api.resetTiers).not.toHaveBeenCalled();

  await press(t.settings.reset);
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: t.settings.reset }));
  await vi.waitFor(() => expect(tiers()).toContain("Peak Fiction"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

// Backup

test("Restore asks first, and Cancel does not open the file", async () => {
  open("data");
  await press(t.settings.restore);
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByRole("heading").textContent).toBe(t.settings.restoreTitle);
  expect(dialog.getByText(t.settings.restoreText)).toBeTruthy();
  expect(dialog.getAllByRole("button")[0].textContent).toBe(t.form.cancel);
  await fireEvent.click(dialog.getByRole("button", { name: t.form.cancel }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(api.restoreList).not.toHaveBeenCalled();
});

const restore = async () => {
  await press(t.settings.restore);
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: t.settings.restore }));
};

const COPY = "C:\\data\\backups\\before-restore-2026-12-05-101010.zip";

test("a restored list is read again from the start, and the person is told where the list it replaced went", async () => {
  vi.mocked(api.restoreList).mockResolvedValue(COPY);
  open("data");
  vi.mocked(api.listWorks).mockResolvedValue([DUNE]);
  stored = { ...stored, theme: "light" };
  await restore();
  await vi.waitFor(() => expect(app.route.screen).toBe("library"));
  expect(app.works).toEqual([DUNE]);
  expect(app.settings.theme).toBe("light");
  expect(app.toast).toEqual({ kind: "notice", text: t.settings.restored(COPY) });
  expect(app.toast?.text).toContain(COPY);
});

test("giving up in the window of the system changes nothing, and a file that does not work says why", async () => {
  vi.mocked(api.restoreList).mockResolvedValueOnce(null).mockRejectedValueOnce("The file is not a MyLarpList backup.");
  open("data");
  await restore();
  await settle();
  expect(api.boot).toHaveBeenCalledTimes(1);
  expect(app.toast).toBeNull();
  expect(app.route.screen).toBe("settings");
  await restore();
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "The file is not a MyLarpList backup." }));
  expect(app.route.screen).toBe("settings");
  expect(api.boot).toHaveBeenCalledTimes(1);
});

test("a change sent before Restore is answered before the file is asked for", async () => {
  const answer = deferred<Settings>();
  vi.mocked(api.saveSettings).mockReturnValueOnce(answer.promise);
  vi.mocked(api.restoreList).mockResolvedValue(null);
  open("appearance");
  await press(t.settings.themes.dark);
  await press(t.settings.tabs.data);
  await restore();
  await settle();
  expect(api.restoreList).not.toHaveBeenCalled();
  answer.resolve(save(sent()[0]));
  await vi.waitFor(() => expect(api.restoreList).toHaveBeenCalled());
});

test("a change clicked while the list is restored is made on the restored list", async () => {
  const held = deferred<void>();
  // The file has stars and its own name for Peak Fiction. Rust replaces everything with it when the restore ends.
  const file: Settings = { ...structuredClone(LIBRARY), score_format: "stars", tiers: renamed("peak", "Restored") };
  vi.mocked(api.restoreList).mockImplementationOnce(async () => {
    await held.promise;
    stored = structuredClone(file);
    return COPY;
  });
  open("data");
  await restore();
  await settle();
  await press(t.settings.tabs.appearance);
  await press(t.settings.themes.dark);
  held.resolve();
  await vi.waitFor(() => expect(stored.theme).toBe("dark"));
  expect(stored.score_format).toBe("stars");
  expect(stored.tiers[1].name).toBe("Restored");
  expect(app.settings).toEqual(stored);
});

test("a review a refused save left behind is sent again before the list is replaced, and a refusal does not stop the restore", async () => {
  drafts.set(DUNE.id, "Slow, then great.");
  vi.mocked(api.setReview).mockRejectedValueOnce(SQL);
  vi.mocked(api.restoreList).mockResolvedValue(null);
  open("data");
  await restore();
  await vi.waitFor(() => expect(api.restoreList).toHaveBeenCalled());
  expect(api.setReview).toHaveBeenCalledWith(DUNE.id, "Slow, then great.");
  expect(vi.mocked(api.setReview).mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(api.restoreList).mock.invocationCallOrder[0]);
});

test("after giving up a restore the focus is back on Restore", async () => {
  const picked = deferred<string | null>();
  vi.mocked(api.restoreList).mockReturnValueOnce(picked.promise);
  open("data");
  const restoreButton = button(t.settings.restore) as HTMLButtonElement;
  restoreButton.focus();
  await restore();
  await settle();
  expect(restoreButton.disabled).toBe(true);
  restoreButton.blur(); // what the browser does to a button that is turned off
  picked.resolve(null);
  await vi.waitFor(() => expect(restoreButton.disabled).toBe(false));
  await settle();
  expect(document.activeElement).toBe(restoreButton);
});

test("a change sent before Change folder is answered before the window of the system opens", async () => {
  const answer = deferred<Settings>();
  vi.mocked(api.saveSettings).mockReturnValueOnce(answer.promise);
  vi.mocked(api.pickBackupFolder).mockResolvedValue(null);
  open("appearance");
  await press(t.settings.themes.dark);
  await press(t.settings.tabs.data);
  await press(t.settings.changeFolder);
  await settle();
  expect(api.pickBackupFolder).not.toHaveBeenCalled();
  answer.resolve(save(sent()[0]));
  await vi.waitFor(() => expect(api.pickBackupFolder).toHaveBeenCalled());
});

test("while the window of the system is open its button is off, and then the focus comes back to it", async () => {
  const picked = deferred<Settings | null>();
  vi.mocked(api.pickBackupFolder).mockReturnValueOnce(picked.promise);
  open("data");
  const change = button(t.settings.changeFolder) as HTMLButtonElement;
  change.focus();
  await fireEvent.click(change);
  await fireEvent.click(change);
  expect(change.disabled).toBe(true);
  expect(api.pickBackupFolder).toHaveBeenCalledTimes(1);
  change.blur(); // what the browser does to a button that is turned off
  picked.resolve({ ...stored, backup_folder: "D:\\Copies" });
  await vi.waitFor(() => expect(screen.getByText("D:\\Copies")).toBeTruthy());
  expect(change.disabled).toBe(false);
  expect(document.activeElement).toBe(change);
});

test("giving up the folder changes nothing", async () => {
  vi.mocked(api.pickBackupFolder).mockResolvedValueOnce(null);
  open("data");
  await press(t.settings.changeFolder);
  await settle();
  expect(screen.getByText("C:\\data\\backups")).toBeTruthy();
  expect(app.toast).toBeNull();
});

test("a copy and an export say where the file went; giving up the export says nothing", async () => {
  const copy = deferred<string>();
  vi.mocked(api.backupNow).mockReturnValueOnce(copy.promise).mockRejectedValueOnce("The backup folder D:\\gone does not exist.");
  vi.mocked(api.exportList).mockResolvedValueOnce(null).mockResolvedValueOnce("D:\\mine.zip");
  open("data");
  const now = button(t.settings.backUp) as HTMLButtonElement;
  await fireEvent.click(now);
  await fireEvent.click(now);
  expect(now.disabled).toBe(true);
  copy.resolve("C:\\data\\backups\\mylarplist-manual-2026-12-05-101010.zip");
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "notice", text: t.settings.backedUp("C:\\data\\backups\\mylarplist-manual-2026-12-05-101010.zip") }));
  await settle();
  expect(api.backupNow).toHaveBeenCalledTimes(1);
  app.toast = null;
  await press(t.settings.export);
  await settle();
  expect(app.toast).toBeNull();
  await press(t.settings.export);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "notice", text: t.settings.exported("D:\\mine.zip") }));
  await settle();
  await press(t.settings.backUp);
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "The backup folder D:\\gone does not exist." }));
});

// Tabs

test("the tab comes from the route, and a tab button changes it and moves with the arrow keys", async () => {
  open("appearance");
  expect(tabButton("appearance").getAttribute("aria-selected")).toBe("true");
  expect(tabButton("appearance").getAttribute("tabindex")).toBe("0");
  expect(tabButton("scores").getAttribute("tabindex")).toBe("-1");
  expect(screen.getByRole("tabpanel").getAttribute("aria-labelledby")).toBe(tabButton("appearance").id);
  expect(button(t.settings.clocks.h24).getAttribute("aria-pressed")).toBe("true");
  await press(t.settings.tabs.menu);
  expect(app.route).toEqual({ screen: "settings", tab: "menu" });
  tabButton("menu").focus();
  await fireEvent.keyDown(tabButton("menu"), { key: "ArrowRight" });
  expect(app.route).toEqual({ screen: "settings", tab: "scores" });
  await vi.waitFor(() => expect(document.activeElement).toBe(tabButton("scores")));
  await fireEvent.keyDown(tabButton("scores"), { key: "ArrowLeft" });
  expect(app.route).toEqual({ screen: "settings", tab: "menu" });
  await fireEvent.keyDown(tabButton("menu"), { key: "ArrowLeft" });
  expect(app.route).toEqual({ screen: "settings", tab: "appearance" });
  await fireEvent.keyDown(tabButton("appearance"), { key: "ArrowLeft" }); // around to the last
  expect(app.route).toEqual({ screen: "settings", tab: "data" });
});

test("every option is still there in the five tabs, each group under its name", async () => {
  open("appearance");
  const titles = () => within(screen.getByRole("tabpanel")).getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(screen.getByLabelText(t.settings.textSize)).toBeTruthy();
  expect(titles()).toEqual([t.settings.parts.dates]);
  expect(screen.getByRole("group", { name: t.settings.dateFormat })).toBeTruthy();
  await press(t.settings.tabs.menu);
  expect(titles()).toEqual([t.settings.parts.menu, t.settings.parts.shortcuts, t.settings.parts.home, t.settings.parts.discover, t.settings.parts.work]);
  expect(screen.getByRole("group", { name: t.settings.side })).toBeTruthy();
  expect(screen.getByRole("checkbox", { name: t.home.rows.planned })).toBeTruthy();
  expect(screen.getByRole("checkbox", { name: t.work.sections.story })).toBeTruthy();
  await press(t.settings.tabs.scores);
  expect(button(t.settings.formats.letters)).toBeTruthy();
  await press(t.settings.tabs.sources);
  expect(await screen.findByRole("list", { name: t.sources.all })).toBeTruthy();
  await press(t.settings.tabs.data);
  expect(titles()).toEqual([t.settings.backup, t.import.title, t.settings.deleteType, t.settings.parts.about]);
  expect(screen.getByText(t.settings.version("1.2.3"))).toBeTruthy();
  expect(screen.getByRole("heading", { level: 3, name: t.settings.credits })).toBeTruthy();
});

test("the switch of the menu hides it and shows it again, and the keys are listed under it", async () => {
  open("menu");
  const shown = () => screen.getByRole<HTMLInputElement>("switch", { name: t.settings.menuShown });
  expect(shown().checked).toBe(true);
  await fireEvent.click(shown());
  await vi.waitFor(() => expect(stored.menu_hidden).toBe(true));
  await vi.waitFor(() => expect(shown().checked).toBe(false));
  await fireEvent.click(shown());
  await vi.waitFor(() => expect(stored.menu_hidden).toBe(false));
  expect(screen.getAllByRole("term").map((x) => x.textContent)).toContain("Ctrl S");
});

test("the Discover part turns suggestions off, and gives back what was hidden", async () => {
  const hidden = ["Heat", "Alien"].map((title): Found => ({ source: "tmdb", code: title, media_type: "movie", title, year: 1995, creator: "", thumb: null, adult: false, anime_like: false }));
  vi.mocked(api.listHidden).mockResolvedValue(hidden);
  open("menu");
  const shelf = await screen.findByRole("list", { name: t.settings.hidden });
  expect(within(shelf).getAllByRole("listitem")).toHaveLength(2);
  const warned = screen.getByRole<HTMLInputElement>("switch", { name: t.settings.warned });
  expect(warned.disabled).toBe(false);
  await fireEvent.click(screen.getByRole("switch", { name: t.settings.suggestions }));
  await vi.waitFor(() => expect(stored.suggestions).toBe(false));
  expect(warned.disabled).toBe(true); // it says nothing more
  // The focus goes to the next work, and to the title after the last one.
  await press(t.settings.showAgainOf("Heat"));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.settings.showAgainOf("Alien"))));
  expect(vi.mocked(api.unhideWork).mock.calls).toEqual([["tmdb", "Heat"]]);
  await press(t.settings.showAgainOf("Alien"));
  await vi.waitFor(() => expect(document.activeElement?.textContent).toBe(t.settings.hidden));
  expect(screen.getByText(t.settings.noneHidden)).toBeTruthy();
});

test("Alt and an arrow on a tab is not a move between the tabs, and the focus follows the tab that Back opens", async () => {
  open("data");
  await press(t.settings.tabs.scores);
  tabButton("scores").focus();
  // Not taken here: App goes back with it.
  for (const mod of ["altKey", "ctrlKey", "metaKey"]) expect(await fireEvent.keyDown(tabButton("scores"), { key: "ArrowLeft", [mod]: true })).toBe(true);
  expect(app.route).toEqual({ screen: "settings", tab: "scores" });
  await act(back);
  expect(app.route).toEqual({ screen: "settings", tab: "data" });
  expect(document.activeElement).toBe(tabButton("data"));
});

test("a text size is saved at once, and the screen applies it", async () => {
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  onTestFinished(() => void vi.unstubAllGlobals());
  app.ready = false; // App starts again, and the route it ends on is the first page
  const view = render(App);
  await vi.waitFor(() => expect(app.ready).toBe(true));
  go({ screen: "settings", tab: "appearance" });
  const size = await screen.findByLabelText(t.settings.textSize);
  await fireEvent.change(size, { target: { value: "16" } });
  await vi.waitFor(() => expect(sent()[0].text_size).toBe(16));
  await vi.waitFor(() => expect(document.documentElement.style.getPropertyValue("--fs")).toBe("16px"));
  await press(t.settings.densities.compact);
  await vi.waitFor(() => expect(document.documentElement.dataset.density).toBe("compact"));
  await press(t.settings.fonts.mono);
  await vi.waitFor(() => expect(document.documentElement.style.getPropertyValue("--font")).toContain("Consolas"));
  view.unmount();
});

test("dates show today in every format, the clock and the first day of the week are saved", async () => {
  open("appearance");
  expect(screen.getAllByRole("button", { name: new RegExp(`^${t.settings.dateFormats.iso}`) })).toHaveLength(1);
  expect(button(new RegExp(`^${t.settings.dateFormats.iso}`)).textContent).toContain(formatDay(today(), { ...DEFAULTS, date_format: "iso" }));
  await press(new RegExp(`^${t.settings.dateFormats.day_first}`));
  await vi.waitFor(() => expect(stored.date_format).toBe("day_first"));
  await press(t.settings.clocks.h12);
  await press(t.stats.when.weekdays[1]);
  await vi.waitFor(() => expect([stored.clock, stored.week_start]).toEqual(["h12", 1]));
});

test("the last page of the menu cannot be hidden, and a move is saved at once", async () => {
  use({ menu_top: LIBRARY.menu_top.map((x) => ({ ...x, shown: x.key === "journal" })) });
  open("menu");
  const box = screen.getByRole("checkbox", { name: t.pages.journal }) as HTMLInputElement;
  expect(box.disabled).toBe(true);
  await fireEvent.click(box);
  expect(sent()).toEqual([]);
  await press(t.collections.moveDown(t.pages.home));
  await vi.waitFor(() => expect(stored.menu_top.map((x) => x.key).slice(0, 2)).toEqual(["discover", "home"]));
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: t.collections.moveDown(t.pages.home) })));
});

test("the_work_page_tab_moves_and_hides_sections", async () => {
  open("menu");
  expect(screen.getByText(t.settings.workHint)).toBeTruthy();
  await fireEvent.click(screen.getByRole("switch", { name: t.settings.hideUnseen }));
  await vi.waitFor(() => expect(stored.hide_unseen).toBe(true));
  await press(t.settings.readBys.chapters);
  await vi.waitFor(() => expect(stored.read_by).toBe("chapters"));
  await press(t.collections.moveDown(t.work.sections.scores));
  await vi.waitFor(() => expect(stored.work_sections.map((x) => x.key).slice(0, 3)).toEqual(["story", "scores", "facts"]));
  await fireEvent.click(screen.getByRole("checkbox", { name: t.work.sections.facts }));
  await vi.waitFor(() => expect(stored.work_sections.find((x) => x.key === "facts")!.shown).toBe(false));
  expect(stored.work_sections.filter((x) => !x.shown).map((x) => x.key)).toEqual(["facts"]);
});

test("a type of the menu is turned off through Rust's rule, and the last one stays", async () => {
  use({ menu_types: LIBRARY.menu_types.map((x) => ({ ...x, shown: x.key === "movie" || x.key === "all" })) });
  open("menu");
  expect((screen.getByRole("checkbox", { name: t.types.movie.many }) as HTMLInputElement).disabled).toBe(true);
  expect((screen.getByRole("checkbox", { name: t.types.all.many }) as HTMLInputElement).disabled).toBe(false);
});

test("Delete a type's data only asks for the name once it is typed exactly, and then reads the list again", async () => {
  vi.mocked(api.deleteType).mockResolvedValue([2, "C:\data\backups\before-delete-movie.zip"]);
  open("data");
  await fireEvent.change(screen.getByLabelText(t.settings.deleteType), { target: { value: "movie" } });
  await press(t.settings.deleteTypeButton);
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByRole("heading").textContent).toBe(t.settings.deleteTypeTitle("Movies"));
  const yes = dialog.getByRole("button", { name: t.settings.deleteTypeYes }) as HTMLButtonElement;
  expect(yes.disabled).toBe(true);
  const typed = dialog.getByLabelText(t.settings.deleteTypeField);
  await fireEvent.input(typed, { target: { value: "movies" } });
  expect(yes.disabled).toBe(true);
  await fireEvent.input(typed, { target: { value: "Movies" } });
  expect(yes.disabled).toBe(false);
  vi.mocked(api.listWorks).mockClear();
  await fireEvent.click(yes);
  await vi.waitFor(() => expect(api.deleteType).toHaveBeenCalledWith("movie"));
  await vi.waitFor(() => expect(api.listWorks).toHaveBeenCalled());
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "notice", text: t.settings.typeDeleted(2, "Movies", "C:\data\backups\before-delete-movie.zip") }));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("Open data folder asks Rust to open it", async () => {
  open("data");
  await press(t.settings.openFolder);
  expect(api.openDataFolder).toHaveBeenCalled();
});

// Settings › Menu: the offer of a Catalog when a type is turned on.
const catalog = (id: string, extra: Partial<CatalogState> = {}): CatalogState => ({ id, installed: null, partial_bytes: 0, on_disk: false, download_bytes: 59_000_000, need_bytes: 1_300_000_000, job: null, problem: null, refresh_days: 7, ...extra });
const served = (id: string, on = true): SourceState => ({ id, types: [], needs_key: false, key_saved: false, on, checked_at: null, problem: null, auth_failed: false });
const offline = (...keys: string[]) => use({ menu_types: LIBRARY.menu_types.map((x) => ({ ...x, shown: !keys.includes(x.key) && x.shown })) });
const turnOn = (type: MediaType) => fireEvent.click(screen.getByRole("checkbox", { name: t.types[type].many }));
const offered = (types: string, source = "IMDb") => t.sources.catalog.offered(types, source, "59 MB");

test("turning_a_type_on_offers_its_catalog_once", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("imdb"), catalog("openlibrary")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("imdb"), served("openlibrary")]);
  offline("movie", "series");
  open("menu");
  expect(screen.queryByText(/can be searched on this computer/)).toBeNull(); // not at first open
  await turnOn("movie");
  await turnOn("series");
  expect(await screen.findByText(offered("Movies and series"))).toBeTruthy();
  expect(screen.getAllByText(/can be searched on this computer/)).toHaveLength(1);
  expect(stored.catalogs_offered).toEqual([]);
  await settle(); // the second type is asked about too
  await press(t.sources.catalog.notNow);
  await vi.waitFor(() => expect(stored.catalogs_offered).toEqual(["imdb"]));
  expect(api.downloadCatalog).not.toHaveBeenCalled();
  expect(screen.queryByText(/can be searched on this computer/)).toBeNull();
});

test("the_offer_of_a_catalog_of_a_part_of_a_type_says_which_part", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("vndb")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("vndb")]);
  offline("game");
  open("menu");
  await turnOn("game");
  expect(await screen.findByText(offered("Visual novels", "VNDB"))).toBeTruthy();
});

/** One toggle, then waits until the offer was computed (both reads answered) before looking. */
async function noOfferAfter(type: MediaType, refused = false) {
  vi.mocked(api.sourcesState).mockClear();
  await turnOn(type);
  await vi.waitFor(() => (refused ? expect(api.saveSettings).toHaveBeenCalled() : expect(api.sourcesState).toHaveBeenCalled()));
  await new Promise((r) => setTimeout(r, 0));
  expect(screen.queryByText(/can be searched on this computer/)).toBeNull();
}
const eligible = (id: string, over: Partial<CatalogState> = {}, on = true) => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog(id, over)]);
  vi.mocked(api.sourcesState).mockResolvedValue([served(id, on)]);
};

test("a type turned off again while the Catalogs are read gets no line, and one turned on twice gets one", async () => {
  const waiting: (() => void)[] = [];
  vi.mocked(api.catalogsState).mockImplementation(() => new Promise((done) => waiting.push(() => done([catalog("imdb")]))));
  vi.mocked(api.sourcesState).mockResolvedValue([{ ...served("imdb"), types: ["movie"] }, { ...served("tmdb"), types: ["movie"], needs_key: true }]);
  offline("movie", "series");
  open("menu");
  const line = () => document.body.textContent!.split("TMDB").length - 1;
  await turnOn("movie");
  await vi.waitFor(() => expect(waiting).toHaveLength(1));
  await turnOn("movie"); // off
  await vi.waitFor(() => expect(stored.menu_types.find((x) => x.key === "movie")!.shown).toBe(false));
  waiting[0]();
  await new Promise((r) => setTimeout(r, 0));
  expect([screen.queryByText(/can be searched on this computer/), line()]).toEqual([null, 0]);
  await turnOn("movie");
  await vi.waitFor(() => expect(waiting).toHaveLength(2));
  waiting[1]();
  expect(await screen.findByText(offered("Movies"))).toBeTruthy();
  const once = line();
  expect(once).toBeGreaterThan(0);
  await turnOn("movie"); // off, and on again before the answer
  await turnOn("movie");
  await vi.waitFor(() => expect(waiting).toHaveLength(3));
  waiting[2]();
  await new Promise((r) => setTimeout(r, 0));
  expect(line()).toBe(once);
});

test("no_offer_when_downloaded_source_off_or_already_offered: downloaded", async () => {
  eligible("imdb", { installed: { bytes: 1, built_at: "2026-01-01T00:00:00", cast: false } });
  offline("movie");
  open("menu");
  await noOfferAfter("movie");
});

test("no_offer_when_downloaded_source_off_or_already_offered: Source off", async () => {
  eligible("imdb", {}, false);
  offline("movie");
  open("menu");
  await noOfferAfter("movie");
});

test("no_offer_when_downloaded_source_off_or_already_offered: already offered", async () => {
  eligible("imdb");
  offline("movie");
  use({ catalogs_offered: ["imdb"] });
  open("menu");
  await noOfferAfter("movie");
});

test("no_offer_when_downloaded_source_off_or_already_offered: being downloaded", async () => {
  eligible("imdb", { job: { step: "download", done: 0, total: null } });
  offline("movie");
  open("menu");
  await noOfferAfter("movie");
});

test("no offer when the menu save was refused", async () => {
  eligible("imdb");
  offline("movie");
  open("menu");
  vi.mocked(api.saveSettings).mockRejectedValueOnce("The menu could not be saved.");
  await noOfferAfter("movie", true);
});

test("turning on an unrelated type keeps an unanswered line", async () => {
  eligible("imdb");
  offline("movie", "comic");
  open("menu");
  await turnOn("movie");
  await screen.findByText(offered("Movies and series"));
  await turnOn("comic");
  await vi.waitFor(() => expect(stored.menu_types.find((x) => x.key === "comic")?.shown).toBe(true));
  await new Promise((r) => setTimeout(r, 0));
  expect(screen.getByText(offered("Movies and series"))).toBeTruthy();
});

test("movies then books offer both Catalogs, each answered on its own", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("imdb"), catalog("openlibrary")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("imdb"), served("openlibrary")]);
  offline("movie", "book");
  open("menu");
  await turnOn("movie");
  await screen.findByText(offered("Movies and series"));
  await turnOn("book");
  await screen.findByText(offered("Books", "Open Library"));
  expect(screen.getByText(offered("Movies and series"))).toBeTruthy();
  await fireEvent.click(screen.getAllByRole("button", { name: t.sources.catalog.notNow })[0]);
  await vi.waitFor(() => expect(stored.catalogs_offered).toEqual(["imdb"]));
  expect(screen.queryByText(offered("Movies and series"))).toBeNull();
  expect(screen.getByText(offered("Books", "Open Library"))).toBeTruthy();
});

test("answering a line puts the focus on the next line's first button, the last one on the offer region", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("imdb"), catalog("openlibrary")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("imdb"), served("openlibrary")]);
  offline("movie", "book");
  open("menu");
  await turnOn("movie");
  await screen.findByText(offered("Movies and series"));
  await turnOn("book");
  await screen.findByText(offered("Books", "Open Library"));
  await fireEvent.click(screen.getAllByRole("button", { name: t.sources.catalog.notNow })[0]);
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: t.sources.catalog.offerDownload })));
  await press(t.sources.catalog.notNow);
  await vi.waitFor(() => expect(stored.catalogs_offered).toEqual(["imdb", "openlibrary"]));
  await vi.waitFor(() => expect(document.activeElement?.getAttribute("role")).toBe("status"));
});

test("a line goes away when none of its types is on any more", async () => {
  eligible("imdb");
  offline("movie");
  open("menu");
  await turnOn("movie");
  await screen.findByText(offered("Movies and series"));
  await turnOn("movie"); // off again
  await vi.waitFor(() => expect(screen.queryByText(offered("Movies and series"))).toBeNull());
});

test("download_from_the_offer_starts_the_catalog", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("manami")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("manami")]);
  vi.mocked(api.downloadCatalog).mockResolvedValue([]);
  offline("anime");
  open("menu");
  await turnOn("anime");
  await screen.findByText(offered("Anime", "manami"));
  await press(t.sources.catalog.offerDownload);
  expect(await screen.findByText(t.sources.catalog.started)).toBeTruthy();
  expect(api.downloadCatalog).toHaveBeenCalledWith("manami");
  expect(stored.catalogs_offered).toEqual(["manami"]);
});

test("a refused download is said in the offer line", async () => {
  vi.mocked(api.catalogsState).mockResolvedValue([catalog("manami")]);
  vi.mocked(api.sourcesState).mockResolvedValue([served("manami")]);
  vi.mocked(api.downloadCatalog).mockRejectedValue("There is not enough room on the disk.");
  offline("anime");
  open("menu");
  await turnOn("anime");
  await screen.findByText(offered("Anime", "manami"));
  await press(t.sources.catalog.offerDownload);
  expect(await screen.findByText("There is not enough room on the disk.")).toBeTruthy();
});

test("the format of a length and the numbers of the estimates are saved, and a refused number goes back", async () => {
  open("appearance");
  await press(t.settings.durations.minutes);
  await vi.waitFor(() => expect(stored.duration).toBe("minutes"));
  const field = screen.getByLabelText<HTMLInputElement>(t.settings.guesses.words_per_page);
  expect(field.value).toBe("275");
  await fireEvent.change(field, { target: { value: "300" } });
  await vi.waitFor(() => expect(stored.words_per_page).toBe(300));
  await fireEvent.change(field, { target: { value: "" } });
  await vi.waitFor(() => expect(field.value).toBe("300"));
  vi.mocked(api.saveSettings).mockRejectedValueOnce("The settings could not be saved.");
  await fireEvent.change(field, { target: { value: "9000" } });
  await vi.waitFor(() => expect(field.value).toBe("300"));
  // Rust cannot even read these: they go as the nearest it can, and it refuses them in words.
  for (const [typed, sent] of [["-5", 0], ["70000", 65_535]] as const) {
    vi.mocked(api.saveSettings).mockRejectedValueOnce("Words on a page must be from 50 to 1000.");
    await fireEvent.change(field, { target: { value: typed } });
    await vi.waitFor(() => expect(field.value).toBe("300"));
    expect(api.saveSettings).toHaveBeenLastCalledWith(expect.objectContaining({ words_per_page: sent }));
  }
});
