import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, onTestFinished, test, vi } from "vitest";
import * as api from "../lib/api";
import { plus } from "../lib/calendar";
import { formatDay, today } from "../lib/dates";
import { app, drafts, go, saveAll, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { DEFAULTS, LIBRARY } from "../lib/test-settings";
import { card, work } from "../lib/test-works";
import type { Work } from "../lib/types";
import NotesPage from "./NotesPage.svelte";
import WorkPage from "./WorkPage.svelte";
import page from "./WorkPage.svelte?raw";
import scores from "./work/Scores.svelte?raw";

vi.mock("../lib/api");

const ID = 7;
const SQL = "The list could not be read or saved. Details: x.";
const REVERSED = "The end date is before the start date.";

// A small Rust: it keeps the work and answers every change with the whole of it, made anew each time.
let stored: Work;
const put = (over: Partial<Work>) => (stored = structuredClone({ ...stored, ...over }));

beforeEach(async () => {
  stored = work({
    id: ID, title: "Hereditary", year: 2018, creator: "Ari Aster", synopsis: "A family.\nA house.", topics: ["Horror", "Grief"],
    status: "finished", score: 92, review: "The car scene.", passes: [{ id: 1, started_on: "2026-11-20", finished_on: "2026-11-21", done: 0, minutes: null }],
  });
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockImplementation(async () => [card(stored.title, { id: ID, score: stored.score, status: stored.status })]);
  vi.mocked(api.collectionsOfWork).mockResolvedValue([]);
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  vi.mocked(api.worksOfPerson).mockResolvedValue([]);
  vi.mocked(api.listCollections).mockResolvedValue([]);
  vi.mocked(api.listOwnCinemas).mockResolvedValue([]);
  vi.mocked(api.listTopics).mockResolvedValue(["Grief", "Horror", "War"]);
  vi.mocked(api.coverUrl).mockImplementation((name) => `asset://${name}`);
  vi.mocked(api.getWork).mockImplementation(async () => stored);
  vi.mocked(api.setStatus).mockImplementation(async (_, status) => put({ status }));
  vi.mocked(api.setProgress).mockImplementation(async (_, done) => {
    if (stored.total !== null && done > stored.total) throw "The number done cannot be more than the total.";
    return put({ status: "in_progress", passes: stored.passes.map((p, i, all) => (i === all.length - 1 ? { ...p, done } : p)) });
  });
  vi.mocked(api.setTotal).mockImplementation(async (_, total) => put({ total }));
  vi.mocked(api.setScore).mockImplementation(async (_, score) => put({ score }));
  vi.mocked(api.setReview).mockImplementation(async (_, review) => put({ review }));
  vi.mocked(api.startAgain).mockImplementation(async () => put({ status: "in_progress", passes: [...stored.passes, { id: 9, started_on: "2026-12-04", finished_on: null, done: 0, minutes: null }] }));
  vi.mocked(api.setPassDates).mockImplementation(async (_, pass, started_on, finished_on) => {
    if (started_on && finished_on && finished_on < started_on) throw REVERSED;
    return put({ passes: stored.passes.map((p) => (p.id === pass ? { ...p, started_on, finished_on } : p)) });
  });
  vi.mocked(api.editWork).mockImplementation(async (_, edit) => put(edit));
  vi.mocked(api.deleteWork).mockResolvedValue(undefined);
  // jsdom does not open dialogs.
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  await start();
  go({ screen: "work", id: ID });
});
afterEach(() => void vi.useRealTimers());

const open = async () => {
  const view = render(WorkPage, { id: ID });
  await vi.waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toBeTruthy());
  return view;
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const press = (name: string | RegExp) => fireEvent.click(button(name));
const label = (text: string) => screen.getByLabelText(text) as HTMLInputElement;
/** A big score and what is under it: the number is a field. */
const scored = (box: string) => [...document.querySelectorAll<HTMLInputElement>(`${box} > *`)].map((e) => e.value || e.placeholder || e.textContent).join(" ");
const stub = () => scored(".stub");
const review = () => label(t.work.review) as unknown as HTMLTextAreaElement;
const write = (value: string) => fireEvent.input(review(), { target: { value } });
const texts = () => vi.mocked(api.setReview).mock.calls.map(([, text]) => text);
const settle = () => act(() => new Promise((r) => setTimeout(r)));
/** The sections of the page, by name, in the order they are drawn. */
const sections = () => screen.getAllByRole("region").flatMap((r) => r.getAttribute("aria-label") ?? []);
/** Where the answer of Sync is said. */
const syncSaid = () => button(t.work.sync).parentElement!.querySelector("[role=status]")!;
const deferred = <T>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};

test("the page shows the work", async () => {
  await open();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary");
  expect(screen.getByText("Movie · 2018 · Ari Aster")).toBeTruthy();
  expect([...document.querySelectorAll(".syn p")].map((p) => p.textContent)).toEqual(["A family.", "A house."]);
  expect(stub()).toBe("9.2 Awesome");
  expect(label(t.work.status).value).toBe("finished");
  expect(label(t.work.started).value).toBe("20/11/2026");
  expect(label(t.work.finished).value).toBe("21/11/2026");
  expect(review().value).toBe("The car scene.");
});

test("the_ticket_holds_status_dates_progress_score_and_sync", async () => {
  put({ media_type: "series", source: "tmdb", total: 10 });
  await open();
  const mine = within(document.querySelector<HTMLElement>(".mine")!);
  expect(mine.getByLabelText(t.work.status)).toBeTruthy();
  expect(mine.getByLabelText(t.work.finished)).toBeTruthy();
  expect(mine.getByLabelText(t.work.done)).toBeTruthy();
  expect(mine.getByLabelText(t.score.label)).toBeTruthy();
  const sync = mine.getByRole("button", { name: t.work.sync });
  expect(sync.parentElement!.querySelector("p[role=status]")).toBeTruthy();
});

test("from_the_second_pass_the_status_label_says_which_time", async () => {
  await open();
  expect(label(t.work.status).value).toBe("finished");
  cleanup();
  put({ passes: [1, 2].map((id) => ({ id, started_on: null, finished_on: `202${id}-01-01`, done: 0, minutes: null })) });
  await open();
  expect(screen.queryByLabelText(t.work.status)).toBeNull();
  expect(label("Status · 2nd time").value).toBe("finished");
});

test("sections_follow_the_order_in_settings", async () => {
  put({ ratings: [{ origin: "imdb", value: 8.1, out_of: 10, shown: "8.1/10", votes: 2000, via: null, fetched_on: "2026-12-04" }], passes: [1, 2].map((id) => ({ id, started_on: null, finished_on: `202${id}-01-01`, done: 0, minutes: null })) });
  const first = await open();
  expect(sections()).toEqual([t.work.sections.scores, t.work.sections.story, t.work.sections.people, t.work.sections.links, t.work.sections.mine]);
  first.unmount();
  app.settings = { ...app.settings, work_sections: ["mine", "people", "facts", "story", "watch", "scores", "parts", "links"].map((key) => ({ key, shown: key !== "people" })) };
  await open();
  expect(sections()).toEqual([t.work.sections.mine, t.work.sections.story, t.work.sections.scores, t.work.sections.links]);
});

test("the way to the notes stays when the section that has it is hidden", async () => {
  put({});
  const first = await open();
  expect(document.querySelectorAll("[data-notes]")).toHaveLength(1);
  first.unmount();
  app.settings = { ...app.settings, work_sections: app.settings.work_sections.map((x) => ({ ...x, shown: x.key !== "mine" })) };
  await open();
  expect(document.querySelectorAll("[data-notes]")).toHaveLength(1);
  await press(t.notes.title);
  expect(app.route.screen).toBe("notes");
});

test("the_review_sits_beside_the_ratings_and_still_saves_on_blur", async () => {
  put({ ratings: [IMDB] });
  const first = await open();
  const headings = (name: string) => within(screen.getByRole("region", { name })).getAllByRole("heading").map((h) => h.textContent);
  expect(headings(t.work.sections.scores)).toEqual([t.work.scores.yours, t.work.review, t.work.scores.title]);
  expect(headings(t.work.sections.story)).toEqual([t.form.synopsis]);
  await write("Beside it");
  await fireEvent.blur(review());
  await settle();
  expect(texts()).toEqual(["Beside it"]);
  first.unmount();
  put({ ratings: [], synopsis: "" });
  await open();
  expect(headings(t.work.sections.scores)).toEqual([t.work.review]);
  expect(screen.queryByRole("region", { name: t.work.sections.story })).toBeNull();
});

test("tags_and_collections_are_at_the_bottom", async () => {
  await open();
  const regions = screen.getAllByRole("region").filter((r) => r.hasAttribute("aria-label"));
  const mine = regions.at(-1)!;
  expect(mine.getAttribute("aria-label")).toBe(t.work.sections.mine);
  expect(within(mine).getByRole("combobox", { name: t.tags.label })).toBeTruthy();
  expect(within(mine).getByRole("heading", { name: t.collections.ofWork })).toBeTruthy();
  expect(mine.compareDocumentPosition(button(t.work.remove)) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("the box of the collections keeps the focus when its form closes, by Cancel or by Create", async () => {
  vi.mocked(api.createCollection).mockResolvedValue(3);
  await open();
  const picker = () => screen.queryByRole("combobox", { name: t.collections.addTo });
  const openForm = async () => {
    await fireEvent.change(picker()!, { target: { value: "new" } });
    await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(t.collections.name)));
  };
  await openForm();
  await fireEvent.input(screen.getByLabelText(t.collections.name), { target: { value: "Scary" } });
  await press(t.form.cancel);
  await vi.waitFor(() => expect(picker()).toBeTruthy());
  expect(document.activeElement).toBe(picker());
  await openForm();
  await press(t.collections.create); // the name typed before is still there
  await vi.waitFor(() => expect(api.createCollection).toHaveBeenCalledWith("Scary", ""));
  await vi.waitFor(() => expect(picker()).toBeTruthy());
  expect(document.activeElement).toBe(picker());
});

test("what is missing leaves no loose comma, dot or empty space", async () => {
  put({ year: null, creator: "", synopsis: "", topics: [] });
  await open();
  expect(screen.getByText("Movie")).toBeTruthy();
  expect(document.querySelector(".syn, .chips")).toBeNull();
});

test("a topic opens the library with only it", async () => {
  await open();
  await press("Grief");
  expect(app.route.screen).toBe("library");
  expect(app.filters).toMatchObject({ type: "all", status: "all", topics: ["Grief"] });
});

test("the_band_shows_three_topics", async () => {
  put({ topics: ["Grief", "Horror", "Family", "Cult", "Summer"] });
  await open();
  const band = within(document.querySelector<HTMLElement>(".about")!);
  expect(band.getAllByRole("button").map((b) => b.textContent)).toEqual(["Grief", "Horror", "Family"]);
});

test("a tag opens the library with only it, from its chip in the block of tags", async () => {
  put({ tags: ["DVD"] });
  await open();
  expect(within(document.querySelector<HTMLElement>(".about")!).queryByRole("button", { name: t.tags.open("DVD") })).toBeNull();
  const chip = within(screen.getByRole("region", { name: t.work.sections.mine })).getByRole("button", { name: t.tags.open("DVD") });
  // Its name starts with what it shows, so that saying the tag finds it, and says what it does.
  expect(chip.textContent).toBe("DVD");
  expect(chip.getAttribute("aria-label")).toBe("DVD, show your works with this tag");
  await fireEvent.click(chip);
  expect(app.route.screen).toBe("library");
  expect(app.filters).toMatchObject({ type: "all", status: "all", topics: [], tags: ["DVD"] });
});

test("tags are added in the block of tags, saved at once and never reordered", async () => {
  vi.mocked(api.setTags).mockImplementation(async (_, tags) => put({ tags }));
  app.tags = [{ name: "DVD", color: null }];
  vi.mocked(api.listTags).mockImplementation(async () => app.tags);
  await open();
  const field = screen.getByRole("combobox", { name: t.tags.label });
  await fireEvent.input(field, { target: { value: "dvd" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await vi.waitFor(() => expect(api.setTags).toHaveBeenCalledWith(ID, ["DVD"]));
  expect(screen.queryByRole("button", { name: t.tags.earlier("DVD") })).toBeNull();
  await fireEvent.input(field, { target: { value: "Gift" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await vi.waitFor(() => expect(api.setTags).toHaveBeenLastCalledWith(ID, ["DVD", "Gift"]));
});

test("the page waits for what was sent before it, so it never shows the work as it was", async () => {
  const slow = deferred<void>();
  vi.mocked(api.setScore).mockImplementationOnce(async (_, score) => {
    await slow.promise;
    return put({ score });
  });
  const view = await open();
  await fireEvent.change(label(t.score.label), { target: { value: "5" } });
  view.unmount();
  render(WorkPage, { id: ID });
  slow.resolve();
  await vi.waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toBeTruthy());
  expect(stub()).toBe("5.0 Bad");
});

test("a work that does not exist goes back by itself and says why", async () => {
  vi.mocked(api.getWork).mockRejectedValue("That work could not be found. It may have been deleted.");
  render(WorkPage, { id: ID });
  await vi.waitFor(() => expect(app.route.screen).toBe("library"));
  expect(app.toast).toEqual({ kind: "error", text: "That work could not be found. It may have been deleted." });
});

// Status

test("the status is saved at once, the page shows the answer and the list is read again", async () => {
  put({ status: "planned", passes: [{ id: 1, started_on: null, finished_on: null, done: 0, minutes: null }] });
  vi.mocked(api.setStatus).mockImplementation(async (_, status) => put({ status, passes: [{ id: 1, started_on: "2026-12-04", finished_on: null, done: 0, minutes: null }] }));
  await open();
  const words = [...(label(t.work.status) as unknown as HTMLSelectElement).options].map((o) => o.textContent);
  expect(words).toEqual(["Planned", "Watching", "Watched", "Dropped"]);
  expect(screen.queryByLabelText(t.work.started)).toBeNull();
  await fireEvent.change(label(t.work.status), { target: { value: "in_progress" } });
  await vi.waitFor(() => expect(label(t.work.started).value).toBe("04/12/2026"));
  expect(screen.queryByLabelText(t.work.finished)).toBeNull();
  await vi.waitFor(() => expect(app.works[0].status).toBe("in_progress"));
});

test("a refused status goes back to the stored one, with the sentence", async () => {
  vi.mocked(api.setStatus).mockRejectedValue(SQL);
  await open();
  await fireEvent.change(label(t.work.status), { target: { value: "dropped" } });
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  expect(label(t.work.status).value).toBe("finished");
});

test("an arrow opens the list of status instead of choosing the next one, which would invent a start date", async () => {
  await open();
  const showPicker = vi.fn();
  Object.assign(label(t.work.status), { showPicker });
  expect(await fireEvent.keyDown(label(t.work.status), { key: "ArrowDown" })).toBe(false);
  expect(showPicker).toHaveBeenCalled();
  expect(await fireEvent.keyDown(label(t.work.status), { key: "f" })).toBe(true);
});

test("a slow answer never takes back what was changed after it", async () => {
  const slow = deferred<void>();
  vi.mocked(api.setStatus).mockImplementationOnce(async (_, status) => {
    const answer = put({ status });
    await slow.promise;
    return answer;
  });
  await open();
  await fireEvent.change(label(t.work.status), { target: { value: "dropped" } });
  await fireEvent.change(label(t.score.label), { target: { value: "5" } });
  await settle();
  expect(label(t.work.status).value).toBe("dropped");
  expect(stub()).toBe("5.0 Bad");
  slow.resolve();
  await settle();
  expect(label(t.work.status).value).toBe("dropped");
  expect(stub()).toBe("5.0 Bad");
  expect(stored).toMatchObject({ status: "dropped", score: 50 });
});

// Score

test("the stub follows the bar, and the score is saved when it is released", async () => {
  await open();
  await fireEvent.input(label(t.score.label), { target: { value: "6.7" } });
  expect(stub()).toBe("6.7 Six Seven");
  expect(api.setScore).not.toHaveBeenCalled();
  await fireEvent.change(label(t.score.label), { target: { value: "6.7" } });
  await vi.waitFor(() => expect(app.works[0].score).toBe(67));
  expect(stub()).toBe("6.7 Six Seven");
});

test("an answer that arrives while the bar is held keeps the score being tried", async () => {
  const slow = deferred<void>();
  vi.mocked(api.setReview).mockImplementationOnce(async (_, review) => {
    await slow.promise;
    return put({ review });
  });
  await open();
  await write("Nice film.");
  await fireEvent.blur(review());
  await fireEvent.input(label(t.score.label), { target: { value: "3" } });
  slow.resolve();
  await settle();
  await fireEvent.change(label(t.score.label)); // the bar as it is now, as when the mouse is released
  await settle();
  expect(vi.mocked(api.setScore).mock.calls).toEqual([[ID, 30]]);
  expect(stored.score).toBe(30);
  expect(stub()).toBe("3.0 Garbage");
});

test("a refused score leaves the stub with the stored one", async () => {
  vi.mocked(api.setScore).mockRejectedValue(SQL);
  await open();
  await fireEvent.input(label(t.score.label), { target: { value: "5" } });
  await fireEvent.change(label(t.score.label), { target: { value: "5" } });
  await vi.waitFor(() => expect(stub()).toBe("9.2 Awesome"));
  expect(app.toast?.text).toBe(SQL);
});

test("a score is typed on the stub, and the whole page follows it before it is saved", async () => {
  put({ ratings: [{ origin: "imdb", shown: "8.0/10", votes: 90000, via: null, fetched_on: today() }] as unknown as Work["ratings"] });
  await open();
  const [yours, onStub] = [".yours input", ".stub input"].map((x) => document.querySelector<HTMLInputElement>(x)!);
  expect(document.querySelector(".stub")!.tagName).toBe("LABEL"); // all of it can be pressed, and not only the number
  await fireEvent.input(onStub, { target: { value: "6.7" } });
  expect(stub()).toBe("6.7 Six Seven");
  expect([yours.value, label(t.score.typeLabel).value, label(t.score.label).value]).toEqual(["6.7", "6.7", "6.7"]);
  expect(api.setScore).not.toHaveBeenCalled();
  await fireEvent.keyDown(onStub, { key: "Enter" });
  await vi.waitFor(() => expect(stored.score).toBe(67));
  // And the other way around, from "Your score".
  await fireEvent.input(yours, { target: { value: "10" } });
  expect(stub()).toBe("10 Absolute Cinema");
  await fireEvent.blur(yours);
  await vi.waitFor(() => expect(stored.score).toBe(100));
  expect(vi.mocked(api.setScore).mock.calls).toEqual([[ID, 67], [ID, 100]]);
});

test("a refused score typed on the stub gives the stored one back", async () => {
  vi.mocked(api.setScore).mockRejectedValue(SQL);
  await open();
  const field = document.querySelector<HTMLInputElement>(".stub input")!;
  await fireEvent.input(field, { target: { value: "5" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await vi.waitFor(() => expect(stub()).toBe("9.2 Awesome"));
});

test("removing the score empties the stub", async () => {
  await open();
  await press(t.score.remove);
  await vi.waitFor(() => expect(stub()).toBe(`– ${t.score.none}`));
  expect(stored.score).toBeNull();
});

// Review

const note = () => document.querySelector(".brief [role=status]")!.textContent!.trim();

test("the review is saved a little after the last key, and says so", async () => {
  await open();
  vi.useFakeTimers();
  expect(note()).toBe("");
  await write("The car");
  await write("The car scene. Again.");
  expect(note()).toBe(t.work.saving);
  await vi.advanceTimersByTimeAsync(499);
  expect(texts()).toEqual([]);
  await vi.advanceTimersByTimeAsync(1);
  await act();
  expect(texts()).toEqual(["The car scene. Again."]);
  expect(note()).toBe(t.work.saved);
});

test("the review is saved at once on leaving the field, and when the window is hidden", async () => {
  await open();
  await write("One");
  await fireEvent.blur(review());
  await settle();
  expect(texts()).toEqual(["One"]);
  await write("Two");
  await fireEvent(document, new Event("visibilitychange"));
  await settle();
  expect(texts()).toEqual(["One", "Two"]);
});

test("leaving the page saves the review in the work it belongs to", async () => {
  const view = await open();
  await write("For seven");
  view.unmount();
  await settle();
  expect(vi.mocked(api.setReview).mock.calls).toEqual([[ID, "For seven"]]);
  expect(drafts.size).toBe(0);
});

test("an answer never replaces the text the person is typing", async () => {
  const slow = deferred<void>();
  vi.mocked(api.setReview).mockImplementationOnce(async (_, review) => {
    await slow.promise;
    return put({ review });
  });
  await open();
  await write("One");
  await fireEvent.blur(review());
  await write("One and two");
  slow.resolve();
  await settle();
  expect(review().value).toBe("One and two");
  expect(note()).toBe(t.work.saving); // there is still something to save
  await fireEvent.change(label(t.score.label), { target: { value: "5" } });
  await settle();
  expect(review().value).toBe("One and two");
});

test("a review that could not be saved says so until it is, keeps the text, and tries again on the next key", async () => {
  vi.mocked(api.setReview).mockRejectedValueOnce(SQL);
  await open();
  await write("One");
  await fireEvent.blur(review());
  await settle();
  const error = () => document.getElementById(review().getAttribute("aria-describedby")!.split(" ").pop()!)!;
  expect(error().getAttribute("role")).toBe("alert");
  expect(error().textContent).toContain(SQL);
  expect(error().textContent).toContain(t.work.notSaved);
  expect(review().value).toBe("One");
  expect(note()).toBe("");
  await write("One!");
  expect(error().textContent).toContain(SQL);
  await fireEvent.blur(review());
  await settle();
  expect(texts()).toEqual(["One", "One!"]);
  expect(error().textContent).toBe("");
  expect(note()).toBe(t.work.saved);
});

test("a review already sent by the closing window still says it was saved", async () => {
  await open();
  await write("Last words");
  await saveAll();
  await fireEvent.blur(review());
  await settle();
  expect(texts()).toEqual(["Last words", "Last words"]);
  expect(note()).toBe(t.work.saved);
});

test("a review that could not be saved even on leaving is still there when the person comes back", async () => {
  vi.mocked(api.setReview).mockRejectedValueOnce(SQL).mockRejectedValueOnce(SQL);
  const view = await open();
  await write("Precious");
  await fireEvent.blur(review());
  await settle();
  view.unmount();
  await settle();
  expect(texts()).toEqual(["Precious", "Precious"]);
  expect(app.toast?.text).toBe(SQL);
  const again = await open();
  expect(review().value).toBe("Precious");
  again.unmount();
  await settle();
  expect(stored.review).toBe("Precious");
});

// Dates

const day = async (text: string, value: string) => fireEvent.input(label(text), { target: { value } });
// A date that is typed, in the order of the settings ("long": day first).
const typed = async (text: string, ...values: string[]) => {
  for (const value of values) {
    await fireEvent.keyDown(label(text), { key: "0" });
    await day(text, value);
  }
};
// A day chosen in the calendar: the change of the hidden date next to the field.
const pick = async (text: string, value: string) => {
  const hidden = label(text).closest(".dateinput")!.querySelector<HTMLInputElement>("input[type=date]")!;
  hidden.value = value;
  await fireEvent.change(hidden);
};
const dates = () => vi.mocked(api.setPassDates).mock.calls;
const dateError = () => document.getElementById(label(t.work.started).getAttribute("aria-describedby")!)!.textContent;

test("a date being typed is saved only when the person leaves", async () => {
  await open();
  await typed(t.work.started, "19/11/0002", "19/11/2025");
  await settle();
  expect(dates()).toEqual([]);
  await fireEvent.blur(label(t.work.started));
  await settle();
  expect(dates()).toEqual([[ID, 1, "2025-11-19", "2026-11-21"]]);
});

test("a date typed in the chosen order is saved as YYYY-MM-DD", async () => {
  await open();
  await typed(t.work.started, "5/1/2026");
  await fireEvent.keyDown(label(t.work.started), { key: "Enter" });
  await settle();
  expect(dates()).toEqual([[ID, 1, "2026-01-05", "2026-11-21"]]);
  expect(label(t.work.started).value).toBe("05/01/2026");
});

test("a date is typed in the other order when the settings say so", async () => {
  app.settings = { ...app.settings!, date_format: "month_first" };
  await open();
  expect(label(t.work.started).value).toBe("11/20/2026");
  await typed(t.work.started, "1/5/2026");
  await fireEvent.keyDown(label(t.work.started), { key: "Enter" });
  await settle();
  expect(dates()).toEqual([[ID, 1, "2026-01-05", "2026-11-21"]]);
});

test("Enter saves a typed date, once", async () => {
  await open();
  await typed(t.work.finished, "25/11/2026");
  await fireEvent.keyDown(label(t.work.finished), { key: "Enter" });
  await fireEvent.blur(label(t.work.finished));
  await settle();
  expect(dates()).toEqual([[ID, 1, "2026-11-20", "2026-11-25"]]);
});

test("a date chosen in the calendar is saved at once", async () => {
  await open();
  await typed(t.work.finished, "22/11/2026");
  await pick(t.work.finished, "2026-11-23");
  await settle();
  expect(dates()).toEqual([[ID, 1, "2026-11-20", "2026-11-23"]]);
});

test("an impossible date is refused with the error and nothing is saved", async () => {
  await open();
  for (const bad of ["31/02/2026", "2026", "19/11/0202", "01/01/2999"]) {
    await typed(t.work.started, bad);
    await fireEvent.blur(label(t.work.started));
    expect(label(t.work.started).value).toBe("20/11/2026");
    expect(dateError()).toBe(t.badDate);
    expect(label(t.work.started).getAttribute("aria-invalid")).toBe("true");
  }
  await typed(t.work.started, "19/11/2026");
  expect(dateError()).toBe("");
  expect(dates()).toEqual([]);
});

test("a cleared date is saved as nothing, and leaving an untouched field saves nothing", async () => {
  await open();
  await fireEvent.blur(label(t.work.started));
  await typed(t.work.started, "");
  await fireEvent.blur(label(t.work.started));
  await settle();
  expect(dates()).toEqual([[ID, 1, null, "2026-11-21"]]);
});

test("Escape puts the stored date back", async () => {
  await open();
  await typed(t.work.started, "01/01/2025");
  await fireEvent.keyDown(label(t.work.started), { key: "Escape" });
  expect(label(t.work.started).value).toBe("20/11/2026");
  await fireEvent.blur(label(t.work.started));
  expect(dates()).toEqual([]);
});

test("an end before the start is refused next to the fields, and the stored date comes back", async () => {
  await open();
  await typed(t.work.finished, "01/11/2026");
  await fireEvent.blur(label(t.work.finished));
  await vi.waitFor(() => expect(dateError()).toBe(REVERSED));
  expect(label(t.work.finished).value).toBe("21/11/2026");
  expect(app.toast).toBeNull();
  // Correcting the other one is also a way out.
  await typed(t.work.started, "01/10/2026");
  await fireEvent.blur(label(t.work.started));
  await settle();
  expect(dateError()).toBe("");
});

test("an answer does not replace a date being typed, nor touch the field that has the focus", async () => {
  await open();
  await day(t.work.started, "05/05/2025");
  await fireEvent.change(label(t.score.label), { target: { value: "5" } });
  await settle();
  expect(label(t.work.started).value).toBe("05/05/2025");
  // A date half typed into an empty field tells nothing, and is still in the field after an answer.
  label(t.work.finished).focus();
  label(t.work.finished).value = "06/06/2025";
  await fireEvent.change(label(t.score.label), { target: { value: "6" } });
  await settle();
  expect(label(t.work.finished).value).toBe("06/06/2025");
});

test("a date refused after Enter comes back to the stored one, even with the focus still in it", async () => {
  await open();
  label(t.work.finished).focus();
  await typed(t.work.finished, "01/11/2026");
  await fireEvent.keyDown(label(t.work.finished), { key: "Enter" });
  await vi.waitFor(() => expect(dateError()).toBe(REVERSED));
  expect(label(t.work.finished).value).toBe("21/11/2026");
});

test("a date sent while another is on its way is put together with the answer to that one", async () => {
  const slow = deferred<void>();
  vi.mocked(api.setPassDates).mockImplementationOnce(async (_, pass, started_on, finished_on) => {
    await slow.promise;
    return put({ passes: stored.passes.map((p) => (p.id === pass ? { ...p, started_on, finished_on } : p)) });
  });
  await open();
  await typed(t.work.started, "01/11/2026");
  await fireEvent.blur(label(t.work.started));
  await typed(t.work.finished, "30/11/2026");
  await fireEvent.blur(label(t.work.finished));
  slow.resolve();
  await settle();
  expect(dates()).toEqual([[ID, 1, "2026-11-01", "2026-11-21"], [ID, 1, "2026-11-01", "2026-11-30"]]);
});

test("two dates changed in a row do not undo each other", async () => {
  await open();
  await typed(t.work.started, "01/11/2026");
  await fireEvent.blur(label(t.work.started));
  await typed(t.work.finished, "30/11/2026");
  await fireEvent.blur(label(t.work.finished));
  await settle();
  expect(stored.passes[0]).toEqual({ id: 1, started_on: "2026-11-01", finished_on: "2026-11-30", done: 0, minutes: null });
  expect(label(t.work.started).value).toBe("01/11/2026");
});

test("a date refused while the person leaves the page is not lost in silence, before or after the answer", async () => {
  for (const wait of [settle, async () => {}]) {
    app.toast = null;
    const view = await open();
    fireEvent.keyDown(label(t.work.finished), { key: "1" });
    fireEvent.input(label(t.work.finished), { target: { value: "01/11/2026" } });
    fireEvent.blur(label(t.work.finished));
    await wait();
    view.unmount();
    await settle();
    expect(app.toast).toEqual({ kind: "error", text: REVERSED });
  }
});

test("a planned or dropped work shows only the dates that exist", async () => {
  put({ status: "dropped", passes: [{ id: 1, started_on: null, finished_on: null, done: 0, minutes: null }] });
  const view = await open();
  expect(screen.queryByLabelText(t.work.started)).toBeTruthy();
  expect(screen.queryByLabelText(t.work.finished)).toBeNull();
  view.unmount();
  put({ status: "planned", passes: [{ id: 1, started_on: null, finished_on: "2020-01-01", done: 0, minutes: null }] });
  await open();
  expect(screen.queryByLabelText(t.work.started)).toBeNull();
  expect((screen.getByLabelText(t.work.finished) as HTMLInputElement).value).toBe("01/01/2020");
});

// Again

test("a finished work can start again, once for each press", async () => {
  await open();
  expect(screen.queryByText(t.verbs.watch.times(1))).toBeNull();
  await Promise.all([press(t.verbs.watch.again), press(t.verbs.watch.again)]);
  await vi.waitFor(() => expect(label(`${t.work.status} · ${t.work.nth(2)}`).value).toBe("in_progress"));
  await settle();
  expect(api.startAgain).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("button", { name: t.verbs.watch.again })).toBeNull();
  const mine = within(document.querySelector<HTMLElement>(".mine")!);
  expect((mine.getByLabelText(t.work.started) as HTMLInputElement).value).toBe("04/12/2026");
  expect(screen.getByRole("region", { name: t.work.earlier })).toBeTruthy();
});

test("a book is read again, and the page says how many times", async () => {
  put({ media_type: "book", passes: [1, 2, 3].map((id) => ({ id, started_on: null, finished_on: `202${id}-01-01`, done: 0, minutes: null })) });
  await open();
  expect(button(t.verbs.read.again)).toBeTruthy();
  expect(screen.getByText(t.verbs.read.times(3))).toBeTruthy();
});

test("earlier passes come newest first, and their dates can be corrected", async () => {
  put({ passes: [1, 2, 3].map((id) => ({ id, started_on: null, finished_on: `202${id}-01-01`, done: 0, minutes: null })) });
  await open();
  const groups = within(screen.getByRole("region", { name: t.work.earlier })).getAllByRole("group");
  expect(groups.map((g) => g.getAttribute("aria-label") ?? document.getElementById(g.getAttribute("aria-labelledby")!)?.textContent)).toEqual(["2nd time", "1st time"]);
  const first = within(groups[1]);
  const finished = first.getByLabelText(t.work.finished) as HTMLInputElement;
  expect(finished.value).toBe("01/01/2021");
  await fireEvent.input(finished, { target: { value: "02/02/2021" } });
  await fireEvent.blur(finished);
  await settle();
  expect(dates()).toEqual([[ID, 1, null, "2021-02-02"]]);
});

// Edit

test("Edit opens the fields in place, and Save shows what Rust answers", async () => {
  await open();
  await press(t.work.edit);
  await vi.waitFor(() => expect(document.activeElement).toBe(label(t.form.title)));
  await fireEvent.input(label(t.form.title), { target: { value: "Hereditary II" } });
  vi.mocked(api.editWork).mockImplementation(async (_, edit) => put({ ...edit, title: "Hereditary II (stored)" }));
  await press(t.form.save);
  await vi.waitFor(() => expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary II (stored)"));
  expect(vi.mocked(api.editWork).mock.calls).toEqual([[ID, { title: "Hereditary II", year: 2018, creator: "Ari Aster", synopsis: "A family.\nA house.", topics: ["Horror", "Grief"] }]]);
  await vi.waitFor(() => expect(screen.queryByLabelText(t.form.title)).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.work.edit)));
});

test("a refused edit stays open with everything in it", async () => {
  vi.mocked(api.editWork).mockRejectedValue(SQL);
  await open();
  await press(t.work.edit);
  await fireEvent.input(label(t.form.title), { target: { value: "Hereditary II" } });
  await press(t.form.save);
  await vi.waitFor(() => expect(document.querySelector("form [role=alert]")!.textContent).toBe(SQL));
  expect(label(t.form.title).value).toBe("Hereditary II");
  await press(t.form.cancel);
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary");
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.work.edit)));
});

// Delete

test("deleting asks first, with the title and what is lost", async () => {
  await open();
  await press(t.work.remove);
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByRole("heading").textContent).toBe("Delete “Hereditary”?");
  expect(dialog.getByText(t.work.removeText)).toBeTruthy();
  expect(dialog.getAllByRole("button")[0].textContent).toBe(t.form.cancel);
  await fireEvent.click(dialog.getByRole("button", { name: t.form.cancel }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(api.deleteWork).not.toHaveBeenCalled();
});

test("after deleting, the person is back where they were, and nothing else is sent about the work", async () => {
  const view = await open();
  await write("Never sent");
  await press(t.work.remove);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  const yes = within(screen.getByRole("dialog")).getByRole("button", { name: t.work.removeYes });
  await Promise.all([fireEvent.click(yes), fireEvent.click(yes)]);
  await vi.waitFor(() => expect(app.route.screen).toBe("library"));
  expect(app.works).toEqual([]);
  expect(app.toast).toEqual({ kind: "notice", text: t.work.removed("Hereditary") });
  view.unmount();
  await settle();
  expect(api.deleteWork).toHaveBeenCalledTimes(1);
  expect(texts()).toEqual([]);
});

test("the review of a deleted work never goes to the next work with the same number", async () => {
  const view = await open();
  await write("About the old one");
  await press(t.work.remove);
  await press(t.work.removeYes);
  await vi.waitFor(() => expect(app.route.screen).toBe("library"));
  view.unmount();
  await settle();
  stored = work({ id: ID, title: "Another one", review: "" });
  go({ screen: "work", id: ID });
  await open();
  await settle();
  expect(review().value).toBe("");
  expect(texts()).toEqual([]);
});

test("after a delete that was refused, the review is saved again", async () => {
  vi.mocked(api.deleteWork).mockRejectedValueOnce(SQL);
  await open();
  await press(t.work.remove);
  await press(t.work.removeYes);
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  await write("Still here");
  await fireEvent.blur(review());
  await settle();
  expect(texts()).toEqual(["Still here"]);
  expect(note()).toBe(t.work.saved);
});

test("a review left during a delete that was later refused is saved when the window closes", async () => {
  const refusal = deferred<void>();
  vi.mocked(api.deleteWork).mockReturnValueOnce(refusal.promise.then(() => Promise.reject(SQL)));
  const view = await open();
  await write("Keep me");
  await press(t.work.remove);
  await press(t.work.removeYes);
  await fireEvent.blur(review());
  refusal.resolve();
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  view.unmount();
  await settle();
  await saveAll();
  expect(texts()).toContain("Keep me");
  expect(stored.review).toBe("Keep me");
});

test("a work that could not be deleted stays", async () => {
  vi.mocked(api.deleteWork).mockRejectedValue(SQL);
  await open();
  await press(t.work.remove);
  await press(t.work.removeYes);
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(app.route.screen).toBe("work");
});

// Cover

test("a cover can be chosen, with the button off while the window of the system is open", async () => {
  const dialog = deferred<Work | null>();
  vi.mocked(api.pickCover).mockReturnValueOnce(dialog.promise);
  await open();
  expect(screen.queryByRole("button", { name: t.work.removeCover })).toBeNull();
  const choose = button(t.work.chooseCover) as HTMLButtonElement;
  await fireEvent.click(choose);
  expect(choose.disabled).toBe(true);
  dialog.resolve(put({ cover: "own-7-1.png" }));
  await vi.waitFor(() => expect(document.querySelector<HTMLImageElement>(".art img")?.src).toBe("asset://own-7-1.png"));
  expect(choose.disabled).toBe(false);
  expect(button(t.work.removeCover)).toBeTruthy();
});

test("a cover chosen while the status changed does not bring the old status back", async () => {
  const dialog = deferred<Work | null>();
  vi.mocked(api.pickCover).mockReturnValueOnce(dialog.promise);
  await open();
  await press(t.work.chooseCover);
  const old = { ...stored, cover: "own-7-1.png" };
  await fireEvent.change(label(t.work.status), { target: { value: "dropped" } });
  await settle();
  put({ cover: "own-7-1.png" });
  dialog.resolve(old);
  await vi.waitFor(() => expect(document.querySelector<HTMLImageElement>(".art img")?.src).toBe("asset://own-7-1.png"));
  expect(label(t.work.status).value).toBe("dropped");
});

test("giving up the choice changes nothing, and a file that does not work says why", async () => {
  vi.mocked(api.pickCover).mockResolvedValueOnce(null).mockRejectedValueOnce("The file is not an image.");
  await open();
  await press(t.work.chooseCover);
  await settle();
  expect(app.toast).toBeNull();
  await press(t.work.chooseCover);
  await settle();
  expect(app.toast?.text).toBe("The file is not an image.");
  expect((button(t.work.chooseCover) as HTMLButtonElement).disabled).toBe(false);
});

test("Remove cover takes it away", async () => {
  put({ cover: "own-7-1.png" });
  vi.mocked(api.removeCover).mockImplementation(async () => put({ cover: null }));
  await open();
  await press(t.work.removeCover);
  await vi.waitFor(() => expect(document.querySelector(".art img")).toBeNull());
  expect(screen.queryByRole("button", { name: t.work.removeCover })).toBeNull();
});

test("after Remove cover the focus goes to Choose cover", async () => {
  put({ cover: "own-7-1.png" });
  vi.mocked(api.removeCover).mockImplementation(async () => put({ cover: null }));
  await open();
  const remove = button(t.work.removeCover);
  remove.focus();
  await fireEvent.click(remove);
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.work.chooseCover)));
});

const EPISODES = [
  { unit: "episode", season: 1, number: 1, title: "Pilot", aired_on: "2008-01-20", rating: 9, source: "tvmaze", score: null, review: "" },
  { unit: "episode", season: 1, number: 2, title: "Fly", aired_on: null, rating: 7.8, source: "tvmaze", score: 67, review: "" },
  { unit: "episode", season: 2, number: 1, title: "Grilled", aired_on: null, rating: null, source: "tvmaze", score: 80, review: "" },
] as Work["parts"];

test("each episode has a cell, and the chosen one gets a score and a review", async () => {
  put({ media_type: "series", parts: EPISODES });
  vi.mocked(api.setPartScore).mockImplementation(async (_id, at, score) => put({ parts: EPISODES.map((p) => (p.season === at.season && p.number === at.number ? { ...p, score } : p)) }));
  vi.mocked(api.setPartReview).mockImplementation(async (_id, at, review) => put({ parts: EPISODES.map((p) => (p.season === at.season && p.number === at.number ? { ...p, review } : p)) }));
  await open();
  const x = t.work.part;
  const cells = () => [...screen.getByRole("group", { name: x.views.grid }).querySelectorAll<HTMLElement>("[data-i]")];
  expect(cells().map((c) => c.textContent!.trim())).toEqual(["–", "6.7", "8.0"]);
  expect(cells().filter((c) => c.tabIndex === 0)).toHaveLength(1);
  await fireEvent.click(cells()[0]);
  expect(screen.getByRole("heading", { name: "Pilot" })).toBeTruthy();
  const region = within(screen.getByRole("region", { name: t.work.sections.parts }));
  await fireEvent.change(region.getByRole("slider"), { target: { value: "9.1" } });
  await vi.waitFor(() => expect(api.setPartScore).toHaveBeenCalledWith(expect.anything(), { unit: "episode", season: 1, number: 1 }, 91));
  await vi.waitFor(() => expect(cells()[0].textContent!.trim()).toBe("9.1"));
  // The text goes with the part it was typed in, even when another one is chosen before it is saved.
  await fireEvent.input(region.getByRole("textbox", { name: x.reviewOf("Season 1, episode 1") }), { target: { value: "Good start." } });
  await fireEvent.click(cells()[2]);
  await vi.waitFor(() => expect(api.setPartReview).toHaveBeenCalledWith(expect.anything(), { unit: "episode", season: 1, number: 1 }, "Good start."));
  await press("TVmaze");
  expect(cells().map((c) => c.textContent!.trim())).toEqual(["9.0", "7.8", "–"]);
  for (const view of ["wrapped", "timeline", "list"] as const) {
    await press(x.views[view]);
    expect(screen.getByRole("group", { name: x.views[view] }).querySelectorAll("[data-i]")).toHaveLength(view === "timeline" ? 2 : 3);
  }
  await press(x.views.grid);
  await press(x.myScores);
});

test("a chosen episode has its score ready to be typed, and Enter goes back to the cells", async () => {
  put({ media_type: "series", parts: EPISODES });
  vi.mocked(api.setPartScore).mockImplementation(async (_id, at, score) => put({ parts: stored.parts.map((p) => (p.season === at.season && p.number === at.number ? { ...p, score } : p)) }));
  await open();
  const x = t.work.part;
  const cells = () => [...document.querySelectorAll<HTMLElement>(".cell")];
  const big = () => document.querySelector<HTMLInputElement>(".editor .plate")!;
  expect(document.activeElement).toBe(document.body); // the page opens with one chosen, and takes the focus of nobody
  await fireEvent.click(cells()[1]);
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  expect([big().value, big().selectionStart, big().selectionEnd]).toEqual(["6.7", 0, 3]);
  await fireEvent.input(big(), { target: { value: "x" } });
  await fireEvent.keyDown(big(), { key: "Enter" }); // refused: it stays to be corrected
  expect(document.activeElement).toBe(big());
  await fireEvent.input(big(), { target: { value: "8.8" } });
  expect(await fireEvent.keyDown(big(), { key: "Enter" })).toBe(false); // the same Enter must not press the cell too
  expect(document.activeElement).toBe(cells()[1]);
  expect(document.querySelector(".tip")).toBeNull(); // it would say the score of before
  expect(await fireEvent.keyDown(cells()[1], { key: "Enter", repeat: true })).toBe(false); // nor press it while it is held
  await vi.waitFor(() => expect(cells()[1].textContent!.trim()).toBe("8.8"));
  expect(vi.mocked(api.setPartScore).mock.calls).toEqual([[ID, { unit: "episode", season: 1, number: 2 }, 88]]);
  // Esc undoes what was typed, and only then goes back.
  await fireEvent.click(cells()[2]);
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  await fireEvent.input(big(), { target: { value: "1" } });
  await fireEvent.keyDown(big(), { key: "Escape" });
  expect([document.activeElement, big().value]).toEqual([big(), "8.0"]);
  await fireEvent.keyDown(big(), { key: "Escape" });
  expect(document.activeElement).toBe(cells()[2]);
  // The arrow beside the name: a press of the mouse is ready to type too, and one of the keyboard stays for the next press.
  const before = button("Previous episode");
  await fireEvent.click(before, { detail: 1 });
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  expect(big().value).toBe("8.8");
  before.focus();
  await fireEvent.click(before);
  await settle();
  expect([document.activeElement, big().value]).toEqual([before, ""]);
  // In the list only the mouse goes on to the score: the arrows of the keyboard go through it.
  const list = screen.getByRole<HTMLSelectElement>("combobox", { name: x.choose.episode });
  list.focus();
  await fireEvent.change(list, { target: { value: list.options[2].value } });
  await settle();
  expect([document.activeElement, big().value]).toEqual([list, "8.0"]);
  await fireEvent.click(list.options[2], { detail: 1 });
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  // On the timeline a press chooses, and Enter goes back to the line.
  await press(x.views.timeline);
  const line = screen.getByRole("slider", { name: x.choose.episode });
  await fireEvent.input(line, { target: { value: "2" } });
  await fireEvent.click(line, { detail: 1 });
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  await fireEvent.keyDown(big(), { key: "Enter" });
  expect(document.activeElement).toBe(line);
  await fireEvent.keyDown(line, { key: "Enter", repeat: true });
  await settle();
  expect(document.activeElement).toBe(line);
  await fireEvent.keyDown(line, { key: "Enter" });
  await vi.waitFor(() => expect(document.activeElement).toBe(big()));
  await press(x.views.grid); // the view is kept from one work to the next
});

test("the chosen episode marks the work up to it, across the seasons, and takes it back", async () => {
  put({ media_type: "series", status: "in_progress", total: 3, parts: EPISODES, passes: [{ id: 1, started_on: null, finished_on: null, done: 1, minutes: null }] });
  await open();
  const cells = () => [...document.querySelectorAll<HTMLElement>(".cell")];
  const done = () => cells().map((c) => c.classList.contains("done"));
  expect(done()).toEqual([true, false, false]);
  expect(cells()[0].getAttribute("aria-label")).toMatch(/Watched$/);
  await fireEvent.click(cells()[2]);
  await fireEvent.click(button("Watched up to here"), { detail: 1 });
  await vi.waitFor(() => expect(done()).toEqual([true, true, true]));
  await fireEvent.click(button(t.work.part.notFrom), { detail: 2 }); // the rest of a double-click
  await settle();
  expect(vi.mocked(api.setProgress).mock.calls).toEqual([[ID, 3]]);
  await fireEvent.click(cells()[1]);
  await press(t.work.part.notFrom);
  await vi.waitFor(() => expect(done()).toEqual([true, false, false]));
  expect(api.setProgress).toHaveBeenLastCalledWith(ID, 1);
});

test("a manga scored by volume has nothing to mark there: its progress counts chapters", async () => {
  put({ media_type: "manga", total: 40, parts: [{ ...EPISODES[0], unit: "volume" }] });
  await open();
  await fireEvent.click(document.querySelector(".cell")!);
  expect(screen.getByRole("heading", { name: "Pilot" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Read up to here" })).toBeNull();
});

test("a manga says how many volumes it has, and gets a cell for each", async () => {
  put({ media_type: "manga", total: 120 });
  vi.mocked(api.setPartCount).mockImplementation(async (_id, unit, season, count) =>
    put({ parts: Array.from({ length: count }, (_, i) => ({ unit, season, number: i + 1, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: false })) }));
  await open();
  // Its chapters are known, so they are what it opens with.
  expect(screen.getByRole("group", { name: t.work.part.views.grid }).querySelectorAll("[data-i]")).toHaveLength(120);
  await press(t.work.part.title.volume);
  expect(screen.queryByRole("region", { name: t.work.owned.title })).toBeNull(); // one question at a time
  await fireEvent.input(screen.getByRole("spinbutton", { name: t.work.part.howMany.volume }), { target: { value: "14" } });
  screen.getByRole("button", { name: t.work.part.save }).focus();
  await press(t.work.part.save);
  await vi.waitFor(() => expect(api.setPartCount).toHaveBeenCalledWith(expect.anything(), "volume", 1, 14));
  await vi.waitFor(() => expect(screen.getByRole("group", { name: t.work.part.views.grid }).querySelectorAll("[data-i]")).toHaveLength(14));
  // The form is gone, and the focus is on the first volume.
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("group", { name: t.work.part.views.grid }).querySelector("[data-i]")));
});

test("a manga and a book change between the large pieces and the chapters, and a text goes with the one it was typed in", async () => {
  put({ media_type: "manga", total: 40, volumes: 3 });
  vi.mocked(api.setPartReview).mockImplementation(async () => stored);
  const view = await open();
  const cells = () => screen.getByRole("group", { name: t.work.part.views.grid }).querySelectorAll("[data-i]").length;
  expect(cells()).toBe(3);
  await fireEvent.input(screen.getByRole("textbox", { name: t.work.part.reviewOf("Volume 1") }), { target: { value: "The start." } });
  await press(t.work.part.title.chapter);
  expect(cells()).toBe(40);
  await vi.waitFor(() => expect(api.setPartReview).toHaveBeenCalledWith(ID, { unit: "volume", season: 1, number: 1 }, "The start."));
  await press(t.work.part.title.volume);
  expect(cells()).toBe(3);
  view.unmount();
  put({ media_type: "book", volumes: null, total: 300 });
  await open();
  expect(button(t.work.part.title.act).getAttribute("aria-pressed")).toBe("true");
  await press(t.work.part.title.chapter);
  expect(screen.getByRole("spinbutton", { name: t.work.part.howMany.chapter })).toBeTruthy();
});

test("the timeline chooses an episode even when none has a score", async () => {
  put({ media_type: "series", parts: EPISODES.map((p) => ({ ...p, score: null, rating: null })) });
  vi.mocked(api.setPartScore).mockImplementation(async (_id, at, score) => put({ parts: stored.parts.map((p) => (p.season === at.season && p.number === at.number ? { ...p, score } : p)) }));
  await open();
  const x = t.work.part;
  await press(x.views.timeline);
  expect(screen.getByText(x.noScores)).toBeTruthy();
  const line = () => screen.getByRole("slider", { name: x.choose.episode }) as HTMLInputElement;
  const list = () => screen.getByRole("combobox", { name: x.choose.episode }) as HTMLSelectElement;
  const shown = () => list().selectedOptions[0].textContent;
  expect([line().value, shown()]).toEqual(["0", "Season 1, episode 1"]);
  await fireEvent.input(line(), { target: { value: "2" } });
  expect(shown()).toBe("Season 2, episode 1");
  const next = button("Next episode");
  next.focus();
  await fireEvent.click(next); // the last one: nowhere to go, and the focus stays
  expect([shown(), document.activeElement]).toEqual(["Season 2, episode 1", next]);
  await press("Previous episode");
  expect(shown()).toBe("Season 1, episode 2");
  await fireEvent.change(list(), { target: { value: "0" } });
  // The one with the score stays chosen, though it is no longer the first without one.
  await fireEvent.change(within(screen.getByRole("region", { name: t.work.sections.parts })).getByRole("slider", { name: t.score.label }), { target: { value: "9.1" } });
  await vi.waitFor(() => expect(screen.queryByText(x.noScores)).toBeNull());
  expect(shown()).toBe("Season 1, episode 1");
});

test("the volumes of an edition say what is out and what comes, and Update asks again", async () => {
  vi.useFakeTimers({ now: new Date("2026-12-23T12:00:00"), toFake: ["Date"] });
  const volume = (number: number, original: string, br: string | null) => ({ number, original, br, pt: null, en: null });
  const list = (...data: ReturnType<typeof volume>[]) => ({ source: "wikipedia", fetched_on: "2026-12-23", data });
  put({ media_type: "manga", source: "kitsu", volumes: 3, listed: list(volume(1, "2024-03-04", "2025-06"), volume(2, "2024-09-04", null), volume(3, "2025-03-04", "2027-02-04")) });
  vi.mocked(api.followEdition).mockImplementation(async (_, edition, count) => put({ edition, volumes_out: count ? [[edition, count]] : [] }));
  await open();
  const shelf = () => screen.getAllByRole("checkbox").map((b) => b.getAttribute("aria-label"));
  const x = t.work.owned;
  // The country of the settings is Brazil, and the list has its days.
  expect(button("Brazil").getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByText("1 volume is out in Brazil. Next: volume 3, 4 Feb 2027.")).toBeTruthy();
  expect(shelf()).toEqual(["Volume 1", "Volume 2, not out yet", "Volume 3, out 4 Feb 2027"]);
  // Another one came out since.
  vi.mocked(api.syncWork).mockImplementationOnce(async () => (put({ listed: list(volume(1, "2024-03-04", "2025-06"), volume(2, "2024-09-04", "2026-12-20"), volume(3, "2025-03-04", "2027-02-04")) }), "Nothing new"));
  await press(x.update);
  await vi.waitFor(() => expect(screen.getByText("1 new volume out in Brazil.")).toBeTruthy());
  expect(shelf()[1]).toBe("Volume 2");
  vi.mocked(api.syncWork).mockResolvedValueOnce(null);
  await press(x.update);
  await vi.waitFor(() => expect(screen.getByText(x.justNow)).toBeTruthy());
  vi.mocked(api.syncWork).mockRejectedValueOnce("Kitsu did not answer.");
  await press(x.update);
  await vi.waitFor(() => expect(screen.getAllByText("Kitsu did not answer.").length).toBeGreaterThan(1));
  // The Sync worked, and the list of the volumes did not come with it.
  put({ listed: { ...stored.listed!, fetched_on: "2026-12-03" } });
  vi.mocked(api.syncWork).mockResolvedValueOnce("Nothing new");
  await press(x.update);
  await vi.waitFor(() => expect(screen.getByText(x.noAnswer("3 Dec 2026"))).toBeTruthy());
  // An edition that no list has is counted by hand.
  await press("Portugal");
  await vi.waitFor(() => expect(screen.getByText(x.noList("in Portugal"))).toBeTruthy());
  expect([screen.queryByRole("button", { name: x.all }), screen.queryByRole("button", { name: x.none })]).toEqual([null, null]); // none is known to be out, and none is owned
  vi.mocked(api.syncWork).mockResolvedValueOnce("Nothing new");
  await press(x.update);
  await vi.waitFor(() => expect(screen.getByText(x.unlisted("in Portugal"))).toBeTruthy());
  const region = within(screen.getByRole("region", { name: x.title }));
  await fireEvent.input(region.getByLabelText(t.work.part.howMany.volume), { target: { value: "2" } });
  await fireEvent.click(region.getByRole("button", { name: t.work.part.save }));
  expect(api.followEdition).toHaveBeenLastCalledWith(ID, "pt", 2);
  await vi.waitFor(() => expect(screen.getByText("2 volumes are out in Portugal. The original has 3.")).toBeTruthy());
});

test("a manga whose first volume is still to come says when it comes", async () => {
  put({ media_type: "manga", source: "kitsu", total: null, volumes: null, listed: { source: "wikipedia", fetched_on: "2026-12-23", data: [{ number: 1, original: "2099-02-04", br: null, pt: null, en: null }] } });
  await open();
  expect(screen.getByRole("region", { name: t.work.owned.title }).textContent).toContain("Next: volume 1, 4 Feb 2099.");
  expect(screen.getAllByRole("spinbutton", { name: t.work.part.howMany.volume })).toHaveLength(1); // one question at a time
});

test("a volume that only its mark kept on the shelf leaves it, and the focus stays there", async () => {
  const mine = (...numbers: number[]) => numbers.map((number) => ({ unit: "volume" as const, season: 1, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: true }));
  put({ media_type: "manga", volumes: 2, parts: mine(3) });
  vi.mocked(api.setOwned).mockImplementation(async () => put({ parts: [] }));
  await open();
  const last = screen.getByRole("checkbox", { name: /^Volume 3/ });
  last.focus();
  await fireEvent.click(last);
  await vi.waitFor(() => expect(screen.getAllByRole("checkbox")).toHaveLength(2));
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("checkbox", { name: "Volume 2" })));
});

test("the episodes hide the ratings of a site that is turned off", async () => {
  put({ media_type: "series", parts: EPISODES });
  await open();
  const theirs = () => document.body.innerHTML.includes("TVmaze:");
  expect(theirs()).toBe(true);
  await act(() => void (app.settings = { ...app.settings, ratings_off: ["tvmaze"] }));
  expect(theirs()).toBe(false);
  await act(() => void (app.settings = { ...app.settings, ratings_off: [] }));
});

test("a manga made by hand has no one to ask about its volumes", async () => {
  put({ media_type: "manga", volumes: 2 });
  await open();
  expect(screen.queryByRole("button", { name: t.work.owned.update })).toBeNull();
  expect(screen.getByText("2 volumes are out in the original edition.")).toBeTruthy();
});

test("the volumes of a manga are marked as owned one by one or all at once, which can be undone", async () => {
  put({ media_type: "manga", volumes: 3 });
  vi.mocked(api.setOwned).mockImplementation(async (_id, numbers, owned) => {
    const had = new Set(stored.parts.filter((p) => p.owned).map((p) => p.number));
    for (const n of numbers) owned ? had.add(n) : had.delete(n);
    return put({ parts: [...had].map((number) => ({ unit: "volume", season: 1, number, title: "", aired_on: null, rating: null, source: null, score: null, review: "", owned: true })) });
  });
  await open();
  const boxes = () => screen.getAllByRole("checkbox").map((b) => b.getAttribute("aria-checked"));
  await fireEvent.click(screen.getByRole("checkbox", { name: "Volume 2" }));
  await vi.waitFor(() => expect(boxes()).toEqual(["false", "true", "false"]));
  expect(screen.getByText("1 of 3")).toBeTruthy();
  await press(t.work.owned.all);
  await vi.waitFor(() => expect(boxes()).toEqual(["true", "true", "true"]));
  expect(api.setOwned).toHaveBeenLastCalledWith(ID, [1, 3], true);
  await act(() => void app.toast!.undo!());
  await vi.waitFor(() => expect(boxes()).toEqual(["false", "true", "false"]));
});

test("the review is a short one, and one from before the limit stays whole", async () => {
  put({ review: "Good." });
  await open();
  expect(review().maxLength).toBe(500);
  cleanup();
  put({ review: "x".repeat(700) });
  await open();
  expect(review().maxLength).toBe(700); // a word in it can still be replaced
  expect(review().value).toHaveLength(700);
  expect(document.querySelector(".brief")!.textContent).toContain("700/500");
});

test("the notes are a page of the work, opened from the panel beside its tags and back in one click", async () => {
  put({ notes: 1 });
  vi.mocked(api.listNotes).mockResolvedValue([{ id: 4, title: "The ending", body: "It was the house.", changed_at: "2026-12-04T10:00:00" }]);
  vi.mocked(api.addNote).mockImplementation(async () => (put({ notes: 2 }), { id: 5, title: "", body: "", changed_at: "2026-12-05T10:00:00" }));
  await open();
  const panel = within(screen.getByRole("region", { name: t.work.sections.mine }));
  expect(panel.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toContain(t.notes.title);
  expect(panel.getByText("1 note")).toBeTruthy();
  expect(review()).toBeTruthy(); // the review stays where it was
  await fireEvent.click(panel.getByRole("button", { name: t.notes.open }));
  expect(app.route).toEqual({ screen: "notes", id: ID });
  cleanup();
  render(NotesPage, { id: ID });
  await vi.waitFor(() => expect(label(t.notes.titleField).value).toBe("The ending"));
  expect(screen.queryByRole("button", { name: t.work.remove })).toBeNull();
  await press(t.notes.new);
  await vi.waitFor(() => expect(api.addNote).toHaveBeenCalled());
  await press(t.notes.back("Hereditary"));
  expect(app.route).toEqual({ screen: "work", id: ID });
});

test("a work without notes says what they are for, and starts the first one", async () => {
  await open();
  expect(screen.getByText(t.notes.about)).toBeTruthy();
  expect(button(t.notes.first)).toBeTruthy();
});

test("the hours of a game are only written, with no total, and finishing it leaves the score to give", async () => {
  put({ media_type: "game", status: "in_progress", total: null, score: null });
  await open();
  const hours = label(t.work.hours);
  expect([hours.value, hours.placeholder]).toEqual(["", t.work.optional]);
  expect(screen.queryByLabelText(t.work.total)).toBeNull();
  expect(document.querySelector(".mine .line .bar")).toBeNull();
  expect(screen.queryByRole("button", { name: /^(Mark|Unmark)/ })).toBeNull();
  await fireEvent.change(hours, { target: { value: "800" } });
  await vi.waitFor(() => expect(api.setProgress).toHaveBeenLastCalledWith(ID, 800));
  await fireEvent.change(hours, { target: { value: "" } }); // it may be taken away
  await vi.waitFor(() => expect(api.setProgress).toHaveBeenLastCalledWith(ID, 0));
  await press(t.work.finishedIt);
  await vi.waitFor(() => expect(api.setStatus).toHaveBeenLastCalledWith(ID, "finished"));
  await vi.waitFor(() => expect(document.querySelector(".mine .score")!.contains(document.activeElement)).toBe(true));
  expect(screen.queryByRole("button", { name: t.work.finishedIt })).toBeNull();
});

test("a game taken up again keeps its line, and the day it was finished once does not come back", async () => {
  put({ media_type: "game", status: "in_progress", total: null, passes: [{ id: 1, started_on: "2026-01-02", finished_on: "2026-01-10", done: 12, minutes: null }] });
  await open();
  expect([...document.querySelectorAll(".mine .row.even > :not(p)")].map((e) => e.querySelector("label")?.textContent ?? e.textContent!.trim())).toEqual([t.work.status, t.work.started, t.work.hours, t.work.finishedIt]);
  // A start after that day is not refused for a date that nobody sees.
  await typed(t.work.started, "1/3/2026");
  await fireEvent.blur(label(t.work.started));
  await vi.waitFor(() => expect(dates()).toEqual([[ID, 1, "2026-03-01", null]]));
  cleanup();
  vi.mocked(api.setPassDates).mockClear();
  put({ passes: [{ id: 1, started_on: "2026-01-02", finished_on: "2026-01-10", done: 12, minutes: null }] });
  await open();
  await press(t.work.finishedIt); // finished today: the stored day goes first
  await vi.waitFor(() => expect(api.setStatus).toHaveBeenLastCalledWith(ID, "finished"));
  expect(dates()).toEqual([[ID, 1, "2026-01-02", null]]);
});

test("a movie stopped midway says at which minute, and one that is not being watched has nothing to fill in", async () => {
  put({ media_type: "movie", status: "in_progress" });
  await open();
  await fireEvent.change(label(t.work.stoppedAt), { target: { value: "30" } });
  await vi.waitFor(() => expect(api.setProgress).toHaveBeenLastCalledWith(ID, 30));
  cleanup();
  put({ status: "planned" });
  await open();
  expect(screen.queryByLabelText(t.work.stoppedAt)).toBeNull();
});

test("the page says when more comes out, and a schedule is set for this work", async () => {
  put({ media_type: "anime", status: "in_progress" });
  const nothing = { schedules: [], parts: [], releases: [], airing: [], theaters: [] };
  vi.mocked(api.getCalendar).mockResolvedValue({ ...nothing, releases: [{ work_id: ID, on: plus(today(), 3), source: "kitsu" }] });
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  await open();
  const box = (await screen.findByRole("heading", { name: t.calendar.ofWork })).parentElement!;
  expect(vi.mocked(api.getCalendar).mock.lastCall).toEqual([today(), plus(today(), 366), ID]);
  expect(box.querySelector("p")!.textContent).toBe(`${t.calendar.next(formatDay(plus(today(), 3), app.settings))} Release, expected, from Kitsu`);
  await press(t.calendar.add);
  const dialog = await vi.waitFor(() => [...document.querySelectorAll("dialog")].find((d) => d.open)!);
  expect(dialog.textContent).toContain(stored.title);
  await press(t.calendar.form.add);
  await vi.waitFor(() => expect(api.addSchedule).toHaveBeenCalled());
  expect(vi.mocked(api.addSchedule).mock.lastCall![0]).toMatchObject({ work_id: ID, title: "", repeat: "weekly", time: null });
});

test("the last day of a movie in theaters is written on its page, and only a movie has one", async () => {
  const nothing = { schedules: [], parts: [], releases: [], airing: [], theaters: [] };
  vi.mocked(api.getCalendar).mockImplementation(async () => ({ ...nothing, theaters: stored.theaters_until ? [{ work_id: ID, on: stored.theaters_until }] : [] }));
  vi.mocked(api.setTheatersUntil).mockImplementation(async (_, until) => put({ theaters_until: until }));
  const name = t.calendar.theatersUntil;
  put({ media_type: "movie", status: "planned", theaters_until: null });
  await open();
  await screen.findByLabelText(name);
  const error = () => document.getElementById(label(name).getAttribute("aria-describedby")!)!.textContent;
  const write = async (text: string) => {
    await typed(name, text);
    await fireEvent.blur(label(name));
  };
  await write("31/02/2027");
  expect(error()).toBe(t.calendar.form.badDay);
  expect(api.setTheatersUntil).not.toHaveBeenCalled();
  await write("31/1/2027");
  await vi.waitFor(() => expect(label(name).value).toBe("31/01/2027"));
  expect(vi.mocked(api.setTheatersUntil).mock.calls).toEqual([[ID, "2027-01-31"]]);
  expect(error()).toBe("");
  // The field already says it: it is not repeated as the next date.
  expect(screen.queryByText(t.calendar.lastDay, { exact: false })).toBeNull();
  vi.mocked(api.setTheatersUntil).mockRejectedValueOnce(SQL);
  await write("1/2/2027");
  await vi.waitFor(() => expect(error()).toBe(SQL));
  expect(label(name).value).toBe("31/01/2027");
  cleanup();
  put({ media_type: "series" });
  await open();
  await screen.findByRole("heading", { name: t.calendar.ofWork });
  expect(screen.queryByLabelText(name)).toBeNull();
});

test("the last day of a finished movie can be taken out, and the focus stays on the page", async () => {
  put({ media_type: "movie", status: "finished", theaters_until: "2027-01-31" });
  vi.mocked(api.getCalendar).mockResolvedValue({ schedules: [], parts: [], releases: [], airing: [], theaters: [] });
  vi.mocked(api.setTheatersUntil).mockImplementation(async (_, until) => put({ theaters_until: until }));
  const main = document.body.appendChild(document.createElement("main")); // the one of App
  main.tabIndex = -1;
  onTestFinished(() => main.remove());
  await open();
  const field = await screen.findByLabelText(t.calendar.theatersUntil);
  field.focus();
  await fireEvent.input(field, { target: { value: "" } });
  await fireEvent.keyDown(field, { key: "Enter" });
  await vi.waitFor(() => expect(screen.queryByRole("heading", { name: t.calendar.ofWork })).toBeNull());
  expect(api.setTheatersUntil).toHaveBeenCalledWith(ID, null);
  await vi.waitFor(() => expect(document.activeElement).toBe(main));
});

test("the page of a movie says in which cinemas of the person it is, and one that comes back loses its old last day", async () => {
  vi.mocked(api.getCalendar).mockResolvedValue({ schedules: [], parts: [], releases: [], airing: [], theaters: [] });
  vi.mocked(api.setTheatersUntil).mockImplementation(async (_, until) => put({ theaters_until: until }));
  const cinemas = (works: number[]) => [{ id: 7, name: "MASP", country: "BR", city: null, works }, { id: 8, name: "Nimas", country: "PT", city: null, works: [] }];
  vi.mocked(api.listOwnCinemas).mockResolvedValue(cinemas([]));
  vi.mocked(api.showInOwnCinema).mockImplementation(async (_, work, on) => cinemas(on ? [work] : []));
  put({ media_type: "movie", status: "planned", theaters_until: "2020-01-31" });
  await open();
  const masp = await screen.findByRole<HTMLInputElement>("checkbox", { name: "MASP" });
  expect(within(screen.getByRole("group", { name: t.theaters.shownIn })).getAllByRole("checkbox")).toHaveLength(1);
  await fireEvent.click(masp);
  await vi.waitFor(() => expect(vi.mocked(api.showInOwnCinema).mock.calls).toEqual([[7, ID, true]]));
  expect(vi.mocked(api.setTheatersUntil).mock.calls).toEqual([[ID, null]]);
  await vi.waitFor(() => expect(label(t.calendar.theatersUntil).value).toBe(""));
  vi.mocked(api.showInOwnCinema).mockRejectedValueOnce(SQL);
  await fireEvent.click(masp);
  await vi.waitFor(() => expect(app.toast?.text).toBe(SQL));
  expect(masp.checked).toBe(true);
});

test("the next date is one that has not passed, and a Status that takes the dates away is seen", async () => {
  put({ media_type: "series", status: "in_progress" });
  const at = (ms: number) => new Date(Date.now() + ms);
  const episode = (number: number, when: Date) => ({ work_id: ID, unit: "episode" as const, season: 1, number, on: today(), at: when.toISOString(), source: "tvmaze" });
  let parts = [episode(5, at(-60_000)), episode(6, at(7 * 86_400_000))];
  vi.mocked(api.getCalendar).mockImplementation(async () => ({ schedules: [], parts, releases: [], airing: [], theaters: [] }));
  await open();
  const box = (await screen.findByRole("heading", { name: t.calendar.ofWork })).parentElement!;
  expect(box.querySelector("p")!.textContent).toContain("episode 6,");
  // Rust answers without the dates of a dropped work.
  parts = [];
  await fireEvent.change(label(t.work.status), { target: { value: "dropped" } });
  await vi.waitFor(() => expect(box.querySelector("p")).toBeNull());
});

test("the last schedule of a finished work takes the calendar away with it, and the focus stays on the page", async () => {
  put({ status: "finished" });
  let schedules = [{ id: 3, work_id: ID, title: "", repeat: "weekly" as const, weekdays: [0], every_days: null, time: null, zone: "Asia/Tokyo", starts_on: "2026-12-01", ends_on: null, paused_on: null, paused_until: null }];
  vi.mocked(api.getCalendar).mockImplementation(async () => ({ schedules, parts: [], releases: [], airing: [], theaters: [] }));
  vi.mocked(api.deleteSchedule).mockImplementation(async () => void (schedules = []));
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  const main = document.body.appendChild(document.createElement("main")); // the one of App
  main.tabIndex = -1;
  onTestFinished(() => main.remove());
  await open();
  const edit = await screen.findByRole("button", { name: t.calendar.edit(stored.title) });
  edit.focus();
  await fireEvent.click(edit);
  await fireEvent.click(await screen.findByRole("button", { name: t.calendar.form.remove }));
  await vi.waitFor(() => expect(screen.queryByRole("heading", { name: t.calendar.ofWork })).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(main));
});

test("a finished work with nothing to come has no calendar on its page", async () => {
  put({ status: "finished" });
  vi.mocked(api.getCalendar).mockResolvedValue({ schedules: [], parts: [], releases: [], airing: [], theaters: [] });
  await open();
  await vi.waitFor(() => expect(api.getCalendar).toHaveBeenCalled());
  expect(screen.queryByRole("heading", { name: t.calendar.ofWork })).toBeNull();
});

test("a banner takes the place of the blurred cover, and Remove banner brings that back", async () => {
  vi.mocked(api.pickBanner).mockImplementation(async () => put({ banner: "own-7-2.png" }));
  vi.mocked(api.removeBanner).mockImplementation(async () => put({ banner: null }));
  await open();
  expect(document.querySelector(".banner")).toBeNull();
  expect(screen.queryByRole("button", { name: t.work.removeBanner })).toBeNull();
  await press(t.work.chooseBanner);
  await vi.waitFor(() => expect(document.querySelector(".banner")).toBeTruthy());
  expect(document.querySelector<HTMLElement>(".banner")!.style.getPropertyValue("--img")).toContain("own-7-2.png");
  expect(document.querySelector(".blurback")).toBeNull();
  const remove = button(t.work.removeBanner);
  remove.focus();
  await fireEvent.click(remove);
  await vi.waitFor(() => expect(document.activeElement).toBe(button(t.work.chooseBanner)));
  expect(document.querySelector(".blurback")).toBeTruthy();
  expect(api.removeCover).not.toHaveBeenCalled();
});

test("progress: two fields, only for a type with a unit, saved on change, with Rust's refusal beside them", async () => {
  put({ media_type: "movie" });
  const first = await open();
  expect(screen.queryByLabelText(t.work.done)).toBeNull();
  first.unmount();
  put({ media_type: "manga", status: "in_progress", total: 120, passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 45, minutes: null }] });
  await open();
  expect(document.querySelector(".line p:not(.err)")!.textContent).toBe("45 of 120 chapters");
  await fireEvent.change(label(t.work.done), { target: { value: "50" } });
  await vi.waitFor(() => expect(document.querySelector(".line p:not(.err)")!.textContent).toBe("50 of 120 chapters"));
  expect(api.setProgress).toHaveBeenCalledWith(ID, 50);
  await fireEvent.change(label(t.work.done), { target: { value: "500" } });
  await vi.waitFor(() => expect(document.querySelector(".line .err")!.textContent).toContain("more than the total"));
  expect(label(t.work.done).value).toBe("50");
  await fireEvent.change(label(t.work.total), { target: { value: "" } });
  await vi.waitFor(() => expect(api.setTotal).toHaveBeenCalledWith(ID, null));
});

test("the buttons beside Done count every fast press, and stop at the ends without losing the focus", async () => {
  put({ media_type: "manga", status: "in_progress", total: 47, passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 45, minutes: null }] });
  await open();
  const plus = button("Mark chapter 46 as read");
  plus.focus();
  for (let i = 0; i < 3; i++) await fireEvent.click(plus);
  await vi.waitFor(() => expect(label(t.work.done).value).toBe("47"));
  await settle();
  expect(vi.mocked(api.setProgress).mock.calls).toEqual([[ID, 46], [ID, 47]]);
  expect(plus.getAttribute("aria-disabled")).toBe("true");
  expect(document.activeElement).toBe(plus);
  expect(document.querySelector(".line .err")!.textContent).toBe("");
  await press("Unmark chapter 47");
  await vi.waitFor(() => expect(label(t.work.done).value).toBe("46"));
});

test("a press on + does not hide why the typed number was refused", async () => {
  put({ media_type: "manga", status: "in_progress", total: 47, passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 45, minutes: null }] });
  await open();
  await fireEvent.change(label(t.work.done), { target: { value: "-5" } });
  await press("Mark chapter 46 as read");
  await vi.waitFor(() => expect(api.setProgress).toHaveBeenCalledWith(ID, 46));
  await settle();
  expect(document.querySelector(".line .err")!.textContent).toBe(t.work.badProgress);
});

test("the_progress_line_says_left_all_or_no_total_yet_and_never_0_left", async () => {
  const series = (done: number, total: number | null) => put({ media_type: "series", status: "in_progress", total, passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done, minutes: null }] });
  const count = () => document.querySelector(".line")!.textContent!;
  for (const [done, total, line] of [[40, 44, "4 episodes left"], [13, 13, "All 13 episodes"], [40, null, "40 episodes, no total yet"]] as const) {
    series(done, total);
    const view = await open();
    expect(screen.getByText(line)).toBeTruthy();
    expect(count()).not.toMatch(/\b0 \w+ left/);
    view.unmount();
  }
});

const manga = () => put({ media_type: "manga", status: "in_progress", total: 120, passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 45, minutes: null }] });

test("a blank Done changes nothing and an unreadable one is refused, Total too", async () => {
  manga();
  await open();
  await fireEvent.change(label(t.work.done), { target: { value: "" } });
  await settle();
  expect(api.setProgress).not.toHaveBeenCalled();
  expect(label(t.work.done).value).toBe("45");
  for (const field of [label(t.work.done), label(t.work.total)]) {
    Object.defineProperty(field, "validity", { value: { badInput: true } });
    await fireEvent.change(field, { target: { value: "" } });
  }
  await settle();
  expect(api.setProgress).not.toHaveBeenCalled();
  expect(api.setTotal).not.toHaveBeenCalled();
  expect(document.querySelector(".line .err")!.textContent).toBe(t.work.badProgress);
});

test("a number typed in Done or Total is sent when the window closes", async () => {
  manga();
  await open();
  label(t.work.done).focus();
  label(t.work.done).value = "50";
  expect(await saveAll()).toBe(false);
  expect(api.setProgress).toHaveBeenCalledWith(ID, 50);
  label(t.work.total).focus();
  label(t.work.total).value = "130";
  await saveAll();
  expect(api.setTotal).toHaveBeenCalledWith(ID, 130);
});

// Score and ratings

const rated = (origin: string, value: number, out_of: number, shown: string, votes: number | null = null, via: string | null = null) => ({ origin, value, out_of, shown, votes, via, fetched_on: "2026-12-04" });
const IMDB = rated("imdb", 7.9, 10, "7.9/10", 61_204);
const RT = rated("rotten_tomatoes", 91, 100, "91%", null, "mdblist");
const MC = rated("metacritic", 74, 100, "74/100", null, "mdblist");
const MAL = rated("myanimelist", 7.48, 10, "7.5/10", 98_412);
const popular = (source: string, rank: number | null, members: number | null) => ({ source, fetched_on: "2026-12-04", data: { rank, members } });
/** Rotten Tomatoes has always its two scores in one card, also the one that is missing. */
const NO_RT = "Rotten Tomatoes – Critics No score yet– Audience No score yet";
const flat = (e: Element | null) => e!.textContent!.replace(/\s+/g, " ").trim();
/** Your score, every rating and the popularity, in order. */
const cards = () => [scored(".yours .plated"), ...[...document.querySelectorAll(".tiles .tile")].map(flat)].filter(Boolean);

test("the_scores_show_yours_the_public_rating_and_the_comparison", async () => {
  put({ source: "tmdb", ratings: [IMDB] });
  await open();
  const region = within(screen.getByRole("region", { name: t.work.sections.scores }));
  expect(region.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual([t.work.scores.yours, t.work.review, t.work.scores.title]);
  expect(cards()).toEqual(["9.2 Awesome", NO_RT, "IMDb 7.9/10 Audience", "Popularity 61,204 votes via IMDb"]);
  expect(region.getByText("You loved it. Most people like it.")).toBeTruthy();
  expect(flat(document.querySelector(".key"))).toBe("You 9.2 IMDb 7.9/10, you gave 1.3 more");
  expect(document.querySelector(".track")!.getAttribute("aria-hidden")).toBe("true");
});

test("without_a_score_the_comparison_invites_one", async () => {
  put({ score: null, ratings: [IMDB] });
  await open();
  expect(cards()[0]).toBe(`– ${t.score.none}`);
  expect(screen.getByText("Give it a score to see how you compare with IMDb voters.")).toBeTruthy();
  expect(document.querySelector(".key")).toBeNull();
  cleanup();
  put({ media_type: "manga", ratings: [rated("mangaupdates", 7.7, 10, "7.7/10", 900)] });
  await open();
  expect(screen.getByText("Give it a score to see how you compare with MangaUpdates raters.")).toBeTruthy();
});

test("every rating stands in one place, the critics told apart from the audience, and the critics never enter the comparison", async () => {
  put({ ratings: [MC, RT, { ...RT, origin: "rotten_tomatoes_audience", value: 45, shown: "45%" }, IMDB] });
  await open();
  // The two of Rotten Tomatoes share a card, each with who gave it and on which side of 60% it is.
  expect(cards().slice(1)).toEqual(["Rotten Tomatoes 91% Critics Fresh 45% Audience Stale", "IMDb 7.9/10 Audience", "Metacritic 74/100 Critics Mostly good", "Popularity 61,204 votes via IMDb"]);
  expect(screen.getByText("via MDBList")).toBeTruthy(); // once for all of them
  expect(screen.getByText("91% of critics liked it, like you.")).toBeTruthy();
  expect(flat(document.querySelector(".key"))).toBe("You 9.2 IMDb 7.9/10, you gave 1.3 more");
  cleanup();
  put({ ratings: [RT, MC] }); // critics alone: nothing to compare with
  await open();
  expect(cards()).toHaveLength(3);
  expect(document.querySelector(".key")).toBeNull();
  expect(screen.queryByText(/Give it a score/)).toBeNull();
  cleanup();
  put({ ratings: [RT, { ...IMDB, votes: 49 }] }); // too few votes to compare
  await open();
  expect(document.querySelector(".key")).toBeNull();
});

test("a rating is turned off and on from the page, leaves the comparison too, and the next one stands in", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  put({ ratings: [IMDB, RT, { ...RT, origin: "rotten_tomatoes_audience", value: 85, shown: "85%" }] });
  await open();
  await press(t.work.scores.choose);
  const box = (name: string) => screen.getByRole("checkbox", { name }) as HTMLInputElement;
  expect(screen.getAllByRole("checkbox").map((b) => (b as HTMLInputElement).checked)).toEqual([true, true]); // its critics and its audience are one choice
  await fireEvent.click(box("IMDb"));
  await vi.waitFor(() => expect(cards().slice(1)).toEqual(["Rotten Tomatoes 91% Critics Fresh 85% Audience Hot"]));
  expect(vi.mocked(api.saveSettings).mock.lastCall![0].ratings_off).toEqual(["imdb"]);
  expect(flat(document.querySelector(".key"))).toContain("Rotten Tomatoes audience 85%");
  await fireEvent.click(box("Rotten Tomatoes"));
  await vi.waitFor(() => expect(screen.getByText(t.work.scores.allHidden)).toBeTruthy());
  await fireEvent.click(box("IMDb")); // the way back stays there
  await vi.waitFor(() => expect(cards()[1]).toBe("IMDb 7.9/10 Audience"));
});

test("with nothing but Rotten Tomatoes to show, its switch stays when it is turned off", async () => {
  vi.mocked(api.saveSettings).mockImplementation(async (s) => s);
  put({ source: "tmdb", ratings: [] });
  await open();
  await press(t.work.scores.choose);
  const box = () => screen.getByRole("checkbox", { name: "Rotten Tomatoes" }) as HTMLInputElement;
  box().focus();
  await fireEvent.click(box());
  await vi.waitFor(() => expect(screen.getByText(t.work.scores.allHidden)).toBeTruthy());
  expect([box().checked, document.activeElement === box()]).toEqual([false, true]);
  await fireEvent.click(box());
  await vi.waitFor(() => expect(cards()[1]).toBe(NO_RT));
});

test("popularity_shows_the_rank_and_members", async () => {
  put({ media_type: "anime", ratings: [MAL], popularity: popular("myanimelist", 1284, 241_530) });
  await open();
  expect(cards()).toEqual(["9.2 Awesome", "MyAnimeList 7.5/10 Audience 98,412 votes", "Popularity #1,284 241,530 members via MyAnimeList"]);
  cleanup();
  put({ media_type: "manga", ratings: [], popularity: popular("mangadex", null, 142_766) });
  await open();
  expect(cards()).toEqual(["9.2 Awesome", "Popularity 142,766 follows via MangaDex"]);
  cleanup();
  put({ media_type: "anime", ratings: [], popularity: popular("myanimelist", 3, null) });
  await open();
  expect(cards()).toEqual(["9.2 Awesome", "Popularity #3 via MyAnimeList"]);
  cleanup();
  // A popularity with neither number draws no card; on a movie, the IMDb votes then stay on the rating card.
  put({ media_type: "movie", ratings: [IMDB], popularity: popular("myanimelist", null, null) });
  await open();
  expect(cards()).toEqual(["9.2 Awesome", "IMDb 7.9/10 Audience 61,204 votes"]);
});

test("a_count_of_one_is_singular", async () => {
  put({ ratings: [{ ...IMDB, votes: 1 }] });
  await open();
  expect(cards().slice(1)).toEqual(["IMDb 7.9/10 Audience", "Popularity 1 vote via IMDb"]);
  cleanup();
  put({ media_type: "anime", ratings: [{ ...MAL, votes: 1 }], popularity: popular("myanimelist", 3, 1) });
  await open();
  expect(cards().slice(1)).toEqual(["MyAnimeList 7.5/10 Audience 1 vote", "Popularity #3 1 member via MyAnimeList"]);
  cleanup();
  put({ ratings: [], popularity: popular("myanimelist", null, 1) });
  await open();
  expect(cards().slice(1)).toEqual(["Popularity 1 member via MyAnimeList"]);
  cleanup();
  put({ media_type: "manga", popularity: popular("mangadex", null, 1) });
  await open();
  expect(cards().slice(1)).toEqual(["Popularity 1 follow via MangaDex"]);
});

test("a_work_with_popularity_and_no_ratings_shows_your_score_and_the_popularity", async () => {
  put({ media_type: "anime", popularity: popular("myanimelist", 1284, 241_530) });
  await open();
  expect(sections()).toContain(t.work.sections.scores);
  expect(cards()).toEqual(["9.2 Awesome", "Popularity #1,284 241,530 members via MyAnimeList"]);
  expect(document.querySelector(".versus p")).toBeNull();
});

test("a_movie_without_popularity_shows_its_imdb_votes_there_and_not_in_the_rating_card", async () => {
  put({ ratings: [IMDB] });
  await open();
  expect(cards().slice(1)).toEqual(["IMDb 7.9/10 Audience", "Popularity 61,204 votes via IMDb"]);
  cleanup();
  put({ media_type: "anime", ratings: [MAL, IMDB] }); // only a movie or a series counts its IMDb votes as popularity
  await open();
  expect(cards().slice(1)).toEqual(["MyAnimeList 7.5/10 Audience 98,412 votes", "IMDb 7.9/10 Audience 61,204 votes"]);
});

test("each score of Rotten Tomatoes has its own picture: fresh, rotten, certified, and gray when it is missing", async () => {
  const tomato = (critics: object | null, audience: object | null) => put({ source: "tmdb", ratings: [critics && { ...RT, ...critics }, audience && { ...RT, origin: "rotten_tomatoes_audience", ...audience }].filter(Boolean) as Work["ratings"] });
  const drawn = () => [...document.querySelectorAll(".pair .half")].map((h) => h.querySelector("svg")!.innerHTML.replace(/<!--.*?-->/g, ""));
  const seen: Record<string, string[]> = {};
  for (const [name, ...scores] of [["high", { value: 91 }, { value: 85 }], ["low", { value: 30 }, { value: 30 }], ["sealed", { value: 91, certified: true }, { value: 95, certified: true }]] as const) {
    tomato(...(scores as [object, object]));
    await open();
    seen[name] = drawn();
    if (name === "sealed") expect(cards()[1]).toBe("Rotten Tomatoes 91% Critics Certified Fresh 91% Audience Verified Hot");
    cleanup();
  }
  expect(new Set(Object.values(seen).flat()).size).toBe(6); // no two are the same
  tomato({ value: 91 }, null);
  await open();
  expect([...document.querySelectorAll(".pair svg")].map((e) => e.classList.contains("none"))).toEqual([false, true]);
});

test("a missing score says which Source needs its key, and stays quiet when that Source works", async () => {
  const source = (over: object) => [{ id: "mdblist", types: ["movie"], needs_key: true, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false, ...over }] as never;
  vi.mocked(api.sourcesState).mockResolvedValue(source({}));
  put({ source: "tmdb", ratings: [RT] });
  await open();
  await vi.waitFor(() => expect(screen.getByText((_, e) => e?.tagName === "P" && !!e.textContent?.startsWith(t.work.scores.needsKey(t.work.scores.ofAudience, "MDBList")))).toBeTruthy());
  await press(t.found.openSources);
  expect(app.route).toMatchObject({ screen: "settings", tab: "sources", source: "mdblist" });
  cleanup();
  vi.mocked(api.sourcesState).mockResolvedValue(source({ key_saved: true }));
  await open();
  await settle();
  expect(screen.queryByRole("button", { name: t.found.openSources })).toBeNull();
});

test("an_old_score_says_the_day_it_is_from", async () => {
  put({ ratings: [IMDB, { ...RT, via: "wikidata", fetched_on: "2022-11-29" }] });
  await open();
  expect(cards()).toContain("Rotten Tomatoes 91% Critics Fresh as of 29 Nov 2022– Audience No score yet");
  expect(screen.getByText("via Wikidata")).toBeTruthy();
});

test("everyone opens a window with their photo, their other works and, for a free photo, the page of its author", async () => {
  const photo = "https://thumb.wikimedia.org/wikipedia/commons/thumb/1/1a/Avery_Sample.jpg/330px-Avery_Sample.jpg";
  vi.mocked(api.openLink).mockResolvedValue(undefined);
  vi.mocked(api.searchThumb).mockResolvedValue("a.jpg");
  vi.mocked(api.worksOfPerson).mockResolvedValue([{ id: ID, role: "Author", cast: false }, { id: 8, role: "The Keeper", cast: true }, { id: 99, role: "", cast: false }]);
  put({ media_type: "manga", cast: extra("kitsu", [{ name: "Guts", role: "", photo: null }]), crew: extra("mangabaka", [{ name: "Avery Sample", role: "Author", photo }]) });
  await open();
  app.works = [...app.works, card("Second Tide", { id: 8 })];
  expect(screen.getByRole("heading", { name: "Characters" })).toBeTruthy();
  expect(screen.getByText(/^Photos from Wikimedia Commons/)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Avery Sample, Author" }));
  expect(api.worksOfPerson).toHaveBeenCalledWith("Avery Sample");
  const sheet = () => within(document.querySelector<HTMLElement>("dialog[open]")!);
  await vi.waitFor(() => expect(sheet().getAllByRole("listitem").map((li) => li.querySelector(".text")!.textContent)).toEqual([expect.stringMatching(/^Hereditary.*Author$/), expect.stringMatching(/^Second Tide.*as The Keeper$/)]));
  await fireEvent.click(sheet().getByRole("button", { name: t.person.credit }));
  expect(api.openLink).toHaveBeenLastCalledWith("https://commons.wikimedia.org/wiki/File:Avery_Sample.jpg");
  await fireEvent.click(sheet().getByRole("button", { name: "Look up on Wikipedia" }));
  expect(api.openLink).toHaveBeenLastCalledWith("https://en.wikipedia.org/w/index.php?search=Avery%20Sample");
  await fireEvent.click(sheet().getByRole("button", { name: /^S?\s*Second Tide/ }));
  expect(app.route).toEqual({ screen: "work", id: 8 });
  expect(document.querySelector("dialog[open]")).toBeNull();
});

test("someone without a photo opens too, and a movie says what brings the photos", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", types: ["movie"], needs_key: true, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false }]);
  put({ source: "wikidata", cast: extra("wikidata", [{ name: "Robin Low", role: "", photo: null }]) });
  await open();
  await vi.waitFor(() => expect(screen.getByText(t.person.noPhotos + t.person.thenSync)).toBeTruthy());
  await fireEvent.click(screen.getByRole("button", { name: "Robin Low" }));
  await vi.waitFor(() => expect(screen.getByText(t.person.none)).toBeTruthy());
});

test("a_rating_from_mdblist_says_via_mdblist", async () => {
  put({ ratings: [{ ...IMDB, via: "mdblist" }] });
  await open();
  expect(cards().slice(1)).toEqual(["IMDb 7.9/10 Audience", "Popularity 61,204 votes via IMDb"]);
});

test("a_live_score_moves_the_comparison", async () => {
  put({ ratings: [IMDB] });
  await open();
  await fireEvent.input(label(t.score.label), { target: { value: "7" } });
  expect(screen.getByText("You thought it was fine. Most people like it.")).toBeTruthy();
  expect(flat(document.querySelector(".key"))).toBe("You 7.0 IMDb 7.9/10, you gave 0.9 less");
  expect(cards()[0]).toBe("7.0 Good");
  expect(api.setScore).not.toHaveBeenCalled();
});

test("external_ratings_show_in_their_own_format_with_via", async () => {
  put({
    source: "tmdb",
    ratings: [
      rated("imdb", 8.1, 10, "8.1/10", 2_000_000),
      rated("rotten_tomatoes", 95, 100, "95%", null, "mdblist"),
      rated("openlibrary", 4.2, 5, "4.2/5", 120),
      rated("letterboxd", 4.1, 5, "4.1/5", null, "mdblist"),
    ],
  });
  await open();
  expect(cards()).toEqual(["9.2 Awesome", "Rotten Tomatoes 95% Critics Fresh – Audience No score yet", "IMDb 8.1/10 Audience", "Letterboxd 4.1/5 Audience", "Open Library 4.2/5 Readers 120 votes", "Popularity 2,000,000 votes via IMDb"]);
  expect(screen.getByText("via MDBList")).toBeTruthy();
});

test("a_work_made_by_hand_shows_no_ratings_and_no_source_line", async () => {
  await open();
  expect(screen.queryByRole("heading", { name: t.work.scores.title })).toBeNull();
  expect(screen.queryByText(/Last synced/)).toBeNull();
});

test("the_sync_button_shows_only_for_a_work_from_a_source", async () => {
  await open();
  expect(screen.queryByRole("button", { name: t.work.sync })).toBeNull();
  cleanup();
  put({ source: "tmdb" });
  await open();
  expect(button(t.work.sync)).toBeTruthy();
});

test("the_last_sync_line_names_the_day_and_the_source", async () => {
  put({ source: "tmdb", fetched_on: "2026-11-20" });
  await open();
  expect(screen.getByText(`Last synced 20 Nov 2026, from TMDB. ${t.work.syncHint}`)).toBeTruthy();
});

test("sync_says_the_sentence_politely_and_reloads_the_work", async () => {
  put({ source: "tmdb" });
  vi.mocked(api.syncWork).mockImplementation(async () => {
    put({ latest: "12" });
    return "2 new episodes";
  });
  await open();
  const loads = vi.mocked(api.getWork).mock.calls.length;
  await press(t.work.sync);
  await vi.waitFor(() => expect(screen.getAllByRole("status").map((x) => x.textContent)).toContain("2 new episodes"));
  expect(api.syncWork).toHaveBeenCalledWith(ID);
  expect(vi.mocked(api.getWork).mock.calls.length).toBeGreaterThan(loads);
});

test("the_button_is_disabled_while_syncing_and_keeps_focus", async () => {
  put({ source: "tmdb" });
  let finish!: (said: string | null) => void;
  vi.mocked(api.syncWork).mockReturnValue(new Promise((done) => (finish = done)));
  await open();
  button(t.work.sync).focus();
  await press(t.work.sync);
  const busy = button(t.work.syncing) as HTMLButtonElement;
  expect(busy.disabled).toBe(true);
  await act(() => finish("Nothing new"));
  await vi.waitFor(() => expect((button(t.work.sync) as HTMLButtonElement).disabled).toBe(false));
  expect(document.activeElement).toBe(button(t.work.sync));
});

test("the_same_answer_twice_gives_the_region_new_text_each_time", async () => {
  put({ source: "tmdb" });
  vi.mocked(api.syncWork).mockResolvedValue("Nothing new");
  await open();
  const region = syncSaid();
  // What the region said before each change of its text: a screen reader reads a change, never the same text set again.
  const before: (string | null)[] = [];
  new MutationObserver((records) => before.push(...records.map((r) => r.oldValue))).observe(region, { characterData: true, characterDataOldValue: true, childList: true, subtree: true });
  for (const _ of [1, 2]) {
    await press(t.work.sync);
    await vi.waitFor(() => expect((button(t.work.sync) as HTMLButtonElement).disabled).toBe(false));
  }
  await settle();
  expect([...before, region.textContent]).toEqual(["", "Nothing new", "", "Nothing new"]);
});

test("a_sync_answered_with_nothing_keeps_the_sentence_and_does_not_read_the_work_again", async () => {
  put({ source: "tmdb" });
  vi.mocked(api.syncWork).mockResolvedValueOnce("1 new episode").mockResolvedValueOnce(null);
  await open();
  const region = syncSaid();
  const synced = () => vi.waitFor(() => expect((button(t.work.sync) as HTMLButtonElement).disabled).toBe(false));
  await press(t.work.sync);
  await synced();
  expect(region.textContent).toBe("1 new episode");
  const loads = vi.mocked(api.getWork).mock.calls.length;
  await press(t.work.sync);
  await synced();
  await settle();
  expect(api.syncWork).toHaveBeenCalledTimes(2);
  expect(region.textContent).toBe("1 new episode");
  expect(api.getWork).toHaveBeenCalledTimes(loads);
});

test("a_refused_sync_shows_its_sentence", async () => {
  put({ source: "tmdb" });
  vi.mocked(api.syncWork).mockRejectedValue("TMDB is off. Turn it on in Settings › Sources to sync this work.");
  await open();
  await press(t.work.sync);
  await vi.waitFor(() => expect(screen.getAllByRole("status").map((x) => x.textContent)).toContain("TMDB is off. Turn it on in Settings › Sources to sync this work."));
});

// Details, where to watch, cast and trailer

const extra = <T>(source: string, data: T) => ({ source, fetched_on: "2026-12-04", data });
const people = () => within(screen.getByRole("region", { name: t.work.sections.people }));

test("the_details_list_each_fact_under_its_label", async () => {
  put({ media_type: "series", total: 44, release: "running", facts: extra("tvmaze", [{ key: "network", value: "AMC" }, { key: "start", value: "2008-01-20" }]) });
  await open();
  const region = within(screen.getByRole("region", { name: t.work.sections.facts }));
  expect(region.getByRole("heading", { level: 2 }).textContent).toBe("Details");
  expect([...document.querySelectorAll(".facts > div")].map((row) => [row.querySelector("dt")!.textContent, row.querySelector("dd")!.textContent])).toEqual([
    ["Episodes", "44"], ["Status", "Airing"], ["Premiered", "20 Jan 2008"], ["Network", "AMC"],
  ]);
});

test("where_to_watch_names_the_country_the_day_and_justwatch", async () => {
  vi.mocked(api.searchThumb).mockRejectedValue("The thumbnail could not be fetched.");
  const offer = (kind: "stream" | "free" | "rent" | "buy", name: string) => ({ kind, name, logo: `https://image.tmdb.org/t/p/w92/${name[0]}.jpg` });
  put({ source: "tmdb", watch: extra("tmdb", { country: "BR", offers: [offer("rent", "Apple TV"), offer("stream", "Netflix"), offer("stream", "Max"), offer("rent", "Apple TV")] }) });
  await open();
  const region = within(screen.getByRole("region", { name: t.work.sections.watch }));
  expect(region.getByRole("heading", { level: 2 }).textContent).toBe("Where to watch");
  expect(region.getByText("In Brazil · via TMDB, data from JustWatch · as of 4 Dec 2026")).toBeTruthy();
  // Only the groups with an offer, each offer with its logo from Rust, or two letters.
  expect(region.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Stream", "Rent"]);
  expect(region.getAllByRole("listitem").map(flat)).toEqual(["Ne Netflix", "Ma Max", "Ap Apple TV", "Ap Apple TV"]);
  expect(api.searchThumb).toHaveBeenCalledWith("tmdb", "https://image.tmdb.org/t/p/w92/N.jpg");
});

test("a_cast_photo_comes_through_rust_and_falls_back_to_initials", async () => {
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://search/${name}`);
  vi.mocked(api.searchThumb).mockImplementation(async (_, url) => {
    if (url.endsWith("toni.jpg")) return "toni.jpg";
    throw "The thumbnail could not be fetched.";
  });
  const photo = (name: string) => `https://static.tvmaze.com/uploads/${name}.jpg`;
  put({ media_type: "series", source: "tvmaze", cast: extra("tvmaze", [
    { name: "Toni Collette", role: "Annie Graham", photo: photo("toni") },
    { name: "Alex Wolff", role: "Peter Graham", photo: photo("alex") },
    { name: "Milly Shapiro", role: "", photo: null },
  ]) });
  await open();
  expect(people().getByRole("heading", { level: 2, name: "Cast" })).toBeTruthy();
  expect(people().getByText("via TVmaze")).toBeTruthy();
  expect(vi.mocked(api.searchThumb).mock.calls).toEqual([["tvmaze", photo("toni")], ["tvmaze", photo("alex")]]);
  const each = people().getAllByRole("listitem");
  await vi.waitFor(() => expect(each[0].querySelector("img")?.getAttribute("src")).toBe("asset://search/toni.jpg"));
  expect(each[0].querySelector("img")!.getAttribute("alt")).toBe("");
  expect(each.map(flat)).toEqual(["Toni Collette as Annie Graham", "AW Alex Wolff as Peter Graham", "MS Milly Shapiro"]);
  expect(each[1].querySelector("img")).toBeNull();
});

test("the_trailer_opens_in_the_browser", async () => {
  vi.mocked(api.openLink).mockResolvedValue(undefined);
  put({ source: "tmdb", trailer: extra("tmdb", { url: "https://www.youtube.com/watch?v=abc", name: "Official Trailer" }) });
  await open();
  expect(people().getByText("via TMDB")).toBeTruthy();
  await fireEvent.click(people().getByRole("button", { name: "Official Trailer Opens in your browser" }));
  expect(api.openLink).toHaveBeenCalledWith("https://www.youtube.com/watch?v=abc");
  vi.mocked(api.openLink).mockRejectedValue("Only https links open.");
  await fireEvent.click(people().getByRole("button", { name: /^Official Trailer/ }));
  await vi.waitFor(() => expect(app.toast?.text).toBe("Only https links open."));
});

test("a_synced_work_seen_once_shows_its_cast_and_trailer_in_people", async () => {
  put({ source: "tmdb", cast: extra("tmdb", [{ name: "Toni Collette", role: "Annie Graham", photo: null }]), trailer: extra("tmdb", { url: "https://www.youtube.com/watch?v=abc", name: "" }) });
  await open();
  expect(stored.passes).toHaveLength(1);
  expect(people().getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Cast", "Trailer"]);
  // A trailer without a name is called Trailer.
  expect(people().getByRole("button", { name: "Trailer Opens in your browser" })).toBeTruthy();
});

test("after_a_sync_a_cast_row_never_keeps_the_photo_of_the_person_before", async () => {
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://search/${name}`);
  const late = deferred<string>();
  vi.mocked(api.searchThumb).mockImplementation(async (_, url) => (url.endsWith("toni.jpg") ? "toni.jpg" : late.promise));
  const person = (name: string, photo: string | null) => ({ name, role: "", photo });
  put({ media_type: "series", source: "tvmaze", cast: extra("tvmaze", [person("Toni Collette", "https://static.tvmaze.com/toni.jpg"), person("Alex Wolff", "https://static.tvmaze.com/alex.jpg")]) });
  vi.mocked(api.syncWork).mockImplementation(async () => {
    put({ cast: extra("tvmaze", [person("Gabriel Byrne", null), person("Milly Shapiro", null)]) });
    return "The cast changed";
  });
  await open();
  const rows = () => people().getAllByRole("listitem");
  await vi.waitFor(() => expect(rows()[0].querySelector("img")).toBeTruthy());
  await press(t.work.sync);
  await vi.waitFor(() => expect(rows().map(flat)).toEqual(["GB Gabriel Byrne", "MS Milly Shapiro"]));
  // The photo still on its way for the person before lands after the Sync: it is dropped.
  await act(() => late.resolve("alex.jpg"));
  await settle();
  expect(screen.getByRole("region", { name: t.work.sections.people }).querySelectorAll("img")).toHaveLength(0);
});

test("cast_and_crew_are_rows_apart_each_with_its_source_and_one_tab_stop", async () => {
  const person = (name: string, role: string) => ({ name, role, photo: null });
  put({ source: "tvmaze", cast: extra("tvmaze", [person("Toni Collette", "Annie Graham"), person("Milly Shapiro", "")]), crew: extra("tmdb", [person("Ari Aster", "Director, Writer"), person("Colin Stetson", "Composer")]) });
  await open();
  expect(people().getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Cast", "Crew"]);
  expect(people().getAllByText(/^via /).map((v) => v.textContent)).toEqual(["via TVmaze", "via TMDB"]);
  // A character is "as …", a job is itself, and someone without a role has only a name.
  const names = (list: string) => within(people().getByRole("list", { name: list })).getAllByRole("button").map((p) => p.getAttribute("aria-label"));
  expect(names("Cast")).toEqual(["Toni Collette, as Annie Graham", "Milly Shapiro"]);
  expect(names("Crew")).toEqual(["Ari Aster, Director, Writer", "Colin Stetson, Composer"]);
  expect(flat(people().getByRole("button", { name: /^Colin/ }))).toBe("CS Colin Stetson Composer");
  // The arrow keys walk the row from its one tab stop.
  const [first, second] = within(people().getByRole("list", { name: "Cast" })).getAllByRole("button");
  expect([first.tabIndex, second.tabIndex]).toEqual([0, -1]);
  first.focus();
  await fireEvent.keyDown(first, { key: "ArrowRight" });
  expect(document.activeElement).toBe(second);
  expect([first.tabIndex, second.tabIndex]).toEqual([-1, 0]);
});

test("a_crew_alone_still_shows_the_people_section", async () => {
  put({ source: "tmdb", crew: extra("tmdb", [{ name: "Ari Aster", role: "Director", photo: null }]) });
  await open();
  expect(people().getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(["Crew"]);
});

test("the score numbers and the ticket stub follow the text size, and look as before at the default one", () => {
  // jsdom draws nothing, so the rules are read. In em at the default 14px, each is within a pixel of its old size.
  const at14 = (css: string, rule: RegExp) => [...css.matchAll(rule)].map(([, n, unit]) => (unit === "em" ? Math.round(Number(n) * 14) : `${n}${unit}`));
  expect(at14(scores, /strong\{font:600 min\(([\d.]+)(px|em)/g)).toEqual([26]);
  expect(at14(page, /\.stub(?: span)?\)\{(?:--big|font-size):([\d.]+)(px|em)/g)).toEqual([50, 13, 36]);
  // The stub's column grows with the text too: 128px, and 96px in a narrow window.
  expect(at14(page, /\.mine\{[^}]*grid-template-columns:minmax\(0,1fr\) ([\d.]+)(px|em)/g)).toEqual([128, 96]);
  // The big numbers take at most the width of their card: "2,857,431" is 5.2em wide in Consolas, the widest of the fonts.
  expect(scores).toMatch(/\.val\{container-type:inline-size/);
  expect(Number(scores.match(/([\d.]+)cqi/)?.[1]) * 5.2).toBeLessThanOrEqual(100);
});

test("a_movie_from_imdb_without_a_cover_says_why_while_tmdb_has_no_key", async () => {
  const tmdb = { id: "tmdb", types: ["movie" as const], needs_key: true, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false };
  vi.mocked(api.sourcesState).mockResolvedValue([tmdb]);
  put({ source: "imdb" });
  const { unmount } = await open();
  expect(await screen.findByText(t.found.noPictures)).toBeTruthy();
  await press(t.found.openSources);
  expect(app.route).toEqual({ screen: "settings", tab: "sources", source: "tmdb" });
  unmount();

  // With the key saved, and for a work made by hand, there is nothing to say.
  vi.mocked(api.sourcesState).mockResolvedValue([{ ...tmdb, key_saved: true }]);
  const second = await open();
  await settle();
  expect(screen.queryByText(t.found.noPictures)).toBeNull();
  second.unmount();
  vi.mocked(api.sourcesState).mockClear();
  put({ source: null });
  await open();
  await settle();
  expect(api.sourcesState).not.toHaveBeenCalled();
});

test("what_the_check_in_the_background_brought_shows_on_the_open_page", async () => {
  put({ source: "imdb", cover: null });
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  await open();
  await write("Half a sen");
  put({ cover: "src-7-1.png" });
  await act(() => void app.checks++);
  await vi.waitFor(() => expect(document.querySelector(".art img")?.getAttribute("src")).toBe("asset://src-7-1.png"));
  expect(review().value).toBe("Half a sen");
});

test("a_check_does_not_write_over_a_total_being_typed", async () => {
  put({ media_type: "series", total: 10 });
  await open();
  label(t.work.total).focus();
  put({ total: 11 });
  await act(() => void app.checks++);
  await vi.waitFor(() => expect(label(t.work.total).value).toBe("11")); // nothing typed yet
  await fireEvent.input(label(t.work.total), { target: { value: "2" } });
  put({ total: 12, cover: "src-7-1.png" });
  await act(() => void app.checks++);
  await vi.waitFor(() => expect(document.querySelector(".art img")).toBeTruthy());
  expect(label(t.work.total).value).toBe("2");
  await fireEvent.change(label(t.work.total), { target: { value: "024" } });
  await vi.waitFor(() => expect(stored.total).toBe(24));
  await vi.waitFor(() => expect(label(t.work.total).value).toBe("24"));
  // The person puts back what was there and leaves: no change is fired, and the field shows what the check brought.
  await fireEvent.input(label(t.work.total), { target: { value: "2" } });
  put({ total: 30 });
  await act(() => void app.checks++);
  await settle();
  await fireEvent.input(label(t.work.total), { target: { value: "24" } });
  await fireEvent.blur(label(t.work.total));
  expect(label(t.work.total).value).toBe("30");
});

test("a_refused_total_stays_to_be_corrected_whatever_else_changes", async () => {
  put({ media_type: "series", total: 10 });
  await open();
  await fireEvent.change(label(t.work.total), { target: { value: "1.5" } });
  expect(screen.getByText(t.work.badProgress)).toBeTruthy();
  await fireEvent.change(label(t.work.status), { target: { value: "dropped" } });
  await vi.waitFor(() => expect(stored.status).toBe("dropped"));
  await settle();
  expect(label(t.work.total).value).toBe("1.5");
  expect(screen.getByText(t.work.badProgress)).toBeTruthy();
});

test("an_edit_keeps_what_a_check_filled_while_the_form_was_open", async () => {
  put({ year: null, creator: "", synopsis: "" });
  await open();
  await press(t.work.edit);
  put({ year: 2018, creator: "Ari Aster", synopsis: "A family." });
  await act(() => void app.checks++);
  await settle();
  await fireEvent.input(label(t.form.title), { target: { value: "Hereditary II" } });
  await fireEvent.input(label(t.form.creator), { target: { value: "Aster" } });
  await press(t.form.save);
  await vi.waitFor(() => expect(api.editWork).toHaveBeenCalled());
  expect(vi.mocked(api.editWork).mock.calls[0][1]).toMatchObject({ title: "Hereditary II", year: 2018, creator: "Aster", synopsis: "A family." });
});

test("the_focus_stays_in_the_row_of_people_when_a_check_makes_it_shorter", async () => {
  const main = document.body.appendChild(document.createElement("main")); // the one of App.svelte
  main.tabIndex = -1;
  onTestFinished(() => main.remove());
  const cast = (...names: string[]) => ({ source: "tmdb", fetched_on: "2026-12-01", data: names.map((name) => ({ name, role: "", photo: null })) });
  put({ cast: cast("A", "B", "C") });
  await open();
  const person = (name: string) => screen.queryByRole("button", { name });
  person("C")!.focus();
  put({ cast: cast("A", "B") });
  await act(() => void app.checks++);
  await vi.waitFor(() => expect(person("C")).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(person("B")));
  put({ cast: null });
  await act(() => void app.checks++);
  await vi.waitFor(() => expect(document.activeElement).toBe(main));
});

// Time spent

const RUN = { minutes: 0, estimated: 0 };

test("the time a finished book took is written as people write it, and goes away when it is emptied", async () => {
  put({ media_type: "book", spent: { minutes: 0, estimated: 330 } });
  vi.mocked(api.setPassMinutes).mockImplementation(async (_, pass, minutes) => put({ spent: { ...RUN, minutes: minutes ?? 0 }, passes: stored.passes.map((p) => (p.id === pass ? { ...p, minutes } : p)) }));
  await open();
  expect(screen.getByText(t.work.timeSpent("about 4–7h"))).toBeTruthy();
  const field = label(t.work.time);
  await fireEvent.change(field, { target: { value: "390" } });
  await vi.waitFor(() => expect(field.value).toBe("6h 30m"));
  expect(api.setPassMinutes).toHaveBeenLastCalledWith(ID, 1, 390);
  expect(document.querySelector(".mine")!.textContent).not.toContain("Time spent:"); // the field says it
  await fireEvent.change(field, { target: { value: "a while" } });
  expect(await screen.findByText(t.work.badTime)).toBeTruthy();
  expect(field.value).toBe("a while");
  expect(field.getAttribute("aria-invalid")).toBe("true");
  await fireEvent.change(field, { target: { value: "" } });
  await vi.waitFor(() => expect(api.setPassMinutes).toHaveBeenLastCalledWith(ID, 1, null));
  expect(screen.queryByText(t.work.badTime)).toBeNull();
});

test("the time being typed is saved when the window closes, and what is no time holds it open", async () => {
  vi.mocked(api.setPassMinutes).mockImplementation(async (_, pass, minutes) => put({ passes: stored.passes.map((p) => (p.id === pass ? { ...p, minutes } : p)) }));
  await open();
  const field = label(t.work.time);
  field.focus();
  await fireEvent.input(field, { target: { value: "2h" } });
  expect(await saveAll()).toBe(false);
  expect(api.setPassMinutes).toHaveBeenCalledWith(ID, 1, 120);
  await fireEvent.input(field, { target: { value: "soon" } });
  expect(await saveAll()).toBe(true);
  // The window that closes takes the focus out of the field before it asks.
  await fireEvent.change(field, { target: { value: "1:30" } });
  field.blur();
  expect(await saveAll()).toBe(true);
  expect(field.value).toBe("1:30");
});

test("the time has an error of its own, Escape puts it back, and typing goes on while it is saved", async () => {
  let answer = () => {};
  vi.mocked(api.setPassMinutes).mockImplementation((_, pass, minutes) => new Promise((r) => (answer = () => r(put({ passes: stored.passes.map((p) => (p.id === pass ? { ...p, minutes } : p)) })))));
  await open();
  const field = label(t.work.time);
  field.focus();
  await fireEvent.change(field, { target: { value: "1:30" } });
  await fireEvent.input(label(t.work.started), { target: { value: "1" } });
  expect(screen.getByText(t.work.badTime)).toBeTruthy();
  expect(field.getAttribute("aria-invalid")).toBe("true");
  await fireEvent.keyDown(field, { key: "Escape" });
  expect(field.value).toBe("");
  expect(screen.queryByText(t.work.badTime)).toBeNull();
  await fireEvent.change(field, { target: { value: "90" } });
  await vi.waitFor(() => expect(api.setPassMinutes).toHaveBeenCalledWith(ID, 1, 90));
  await fireEvent.input(field, { target: { value: "2h" } });
  answer();
  await settle();
  expect(field.value).toBe("2h");
  await fireEvent.keyDown(field, { key: "Escape" });
  expect(field.value).toBe("1h 30m");
  // Escape before the answer puts back what is no longer stored: the answer is written over it.
  await fireEvent.change(field, { target: { value: "100" } });
  await vi.waitFor(() => expect(api.setPassMinutes).toHaveBeenCalledWith(ID, 1, 100));
  await fireEvent.keyDown(field, { key: "Escape" });
  expect(field.value).toBe("1h 30m");
  answer();
  await vi.waitFor(() => expect(field.value).toBe("1h 40m"));
  // More than Rust can hold goes as one it refuses in words.
  await fireEvent.change(field, { target: { value: "99999999h" } });
  await vi.waitFor(() => expect(api.setPassMinutes).toHaveBeenLastCalledWith(ID, 1, 600_001));
  answer(); // what is not answered would hold the changes of the next test
  await settle();
});

test("the error of the time goes away with its field", async () => {
  put({ media_type: "book" });
  await open();
  await fireEvent.change(label(t.work.time), { target: { value: "1:30" } });
  expect(screen.getByText(t.work.badTime)).toBeTruthy();
  await fireEvent.change(label(t.work.status), { target: { value: "in_progress" } });
  await vi.waitFor(() => expect(screen.queryByLabelText(t.work.time)).toBeNull());
  expect(screen.queryByText(t.work.badTime)).toBeNull();
});

test("the time of a work that goes on again leaves the focus on the status once it is emptied", async () => {
  put({ media_type: "book", status: "in_progress", passes: [{ id: 1, started_on: null, finished_on: null, done: 3, minutes: 90 }] });
  vi.mocked(api.setPassMinutes).mockImplementation(async (_, pass, minutes) => put({ passes: stored.passes.map((p) => (p.id === pass ? { ...p, minutes } : p)) }));
  await open();
  label(t.work.time).focus();
  await fireEvent.change(label(t.work.time), { target: { value: "" } });
  await vi.waitFor(() => expect(screen.queryByLabelText(t.work.time)).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(label(t.work.status)));
});

test("a work in progress has no field for the time, and a game has only its hours", async () => {
  put({ media_type: "book", status: "in_progress", passes: [{ id: 1, started_on: "2026-11-20", finished_on: null, done: 3, minutes: null }] });
  const first = await open();
  expect(screen.queryByLabelText(t.work.time)).toBeNull();
  first.unmount();
  put({ media_type: "game", status: "finished", spent: { minutes: 0, estimated: 600 } });
  await open();
  expect(screen.queryByLabelText(t.work.time)).toBeNull();
  expect(document.querySelector(".mine")!.textContent).not.toContain("Time spent");
});

test("a play of a board game is logged as finished today, once for a double click", async () => {
  put({ media_type: "board_game", passes: [{ id: 1, started_on: null, finished_on: "2026-11-21", done: 0, minutes: null }] });
  await open();
  expect(screen.queryByRole("button", { name: t.verbs.play.again })).toBeNull();
  await fireEvent.click(button(t.work.logPlay), { detail: 1 });
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.work.playLogged("Hereditary")));
  await fireEvent.click(button(t.work.logPlay), { detail: 2 });
  await settle();
  expect(api.startAgain).toHaveBeenCalledTimes(1);
  expect(api.setStatus).toHaveBeenLastCalledWith(ID, "finished");
  expect(screen.getByText(t.verbs.play.times(2))).toBeTruthy();
  // Enter held down presses again and again, and no play can be taken away.
  expect(await fireEvent.keyDown(button(t.work.logPlay), { key: "Enter", repeat: true })).toBe(false);
  // Only the first of the two was saved: it is being played, and the button is gone.
  vi.mocked(api.setStatus).mockRejectedValueOnce(SQL);
  button(t.work.logPlay).focus();
  await press(t.work.logPlay);
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: t.work.logPlay })).toBeNull());
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByLabelText(/^Status/)));
});

// Related works

test("of two works that read the same the second is linked too, and an Undo that is refused says why", async () => {
  const x = t.work.related;
  vi.mocked(api.listWorks).mockImplementation(async () => [card(stored.title, { id: ID }), card("Weezer", { id: 31 }), card("Weezer", { id: 32 })]);
  vi.mocked(api.setLink).mockImplementation(async (_, other, linked) => put({ links: linked ? [...stored.links, other] : stored.links.filter((l) => l !== other) }));
  put({ links: [31] });
  await start();
  go({ screen: "work", id: ID });
  await open();
  await press(x.link);
  await fireEvent.input(label(x.field), { target: { value: "weezer" } });
  await fireEvent.input(label(x.field), { target: { value: document.querySelector<HTMLOptionElement>("datalist option")!.value } });
  await fireEvent.submit(label(x.field).closest("form")!);
  await vi.waitFor(() => expect(api.setLink).toHaveBeenCalledWith(ID, 32, true));
  await fireEvent.click((await screen.findAllByRole("button", { name: x.unlink("Weezer") }))[0]);
  await vi.waitFor(() => expect(app.toast?.undo).toBeTruthy());
  vi.mocked(api.setLink).mockRejectedValueOnce(SQL);
  await app.toast!.undo!();
  expect(app.toast).toMatchObject({ kind: "error", text: SQL });
});

test("a work is linked by its name, opens from its card, and unlinking can be undone", async () => {
  const x = t.work.related;
  const others = [card("Dune", { id: 21, media_type: "book", year: 1965 }), card("Dune", { id: 22, media_type: "movie", year: 2021 }), card("Midsommar", { id: 23, media_type: "movie", year: 2019 })];
  vi.mocked(api.listWorks).mockImplementation(async () => [card(stored.title, { id: ID }), ...others]);
  vi.mocked(api.setLink).mockImplementation(async (_, other, linked) => put({ links: linked ? [...stored.links, other] : stored.links.filter((l) => l !== other) }));
  await start();
  go({ screen: "work", id: ID });
  await open();
  await press(x.link);
  const field = () => label(x.field);
  await vi.waitFor(() => expect(document.activeElement).toBe(field()));
  await fireEvent.input(field(), { target: { value: "dune" } });
  expect([...document.querySelectorAll<HTMLOptionElement>("datalist option")].map((o) => o.value)).toEqual(["Dune (Book, 1965)", "Dune (Movie, 2021)"]);
  await fireEvent.submit(field().closest("form")!); // two have this title: neither is guessed
  expect(await screen.findByText(x.none)).toBeTruthy();
  await fireEvent.input(field(), { target: { value: "Dune (Book, 1965)" } });
  await fireEvent.submit(field().closest("form")!);
  await vi.waitFor(() => expect(api.setLink).toHaveBeenCalledWith(ID, 21, true));
  await vi.waitFor(() => expect(document.activeElement).toBe(button(x.link)));
  const region = within(screen.getByRole("region", { name: t.work.sections.links }));
  await fireEvent.click(region.getByRole("button", { name: x.unlink("Dune") }));
  await vi.waitFor(() => expect(region.queryByRole("listitem")).toBeNull());
  expect(document.activeElement).toBe(button(x.link));
  await vi.waitFor(() => expect(app.toast?.text).toBe(x.unlinked("Dune")));
  await app.toast!.undo!();
  await fireEvent.click(await region.findByRole("button", { name: /^Dune/ }));
  expect(app.route).toMatchObject({ screen: "work", id: 21 });
});

test("the names of episodes not seen yet are hidden when the person asks for it", async () => {
  app.settings = { ...app.settings, hide_unseen: true };
  put({ media_type: "series", status: "in_progress", total: 3, parts: EPISODES.map((p) => ({ ...p, score: null })), passes: [{ id: 1, started_on: null, finished_on: "2026-01-01", done: 2, minutes: null }, { id: 2, started_on: null, finished_on: null, done: 0, minutes: null }] });
  await open();
  await press(t.work.part.views.list);
  const names = [...document.querySelectorAll(".row .name")].map((n) => n.textContent);
  expect(names.slice(0, 2)).toEqual(["Pilot", "Fly"]); // seen in the time before
  expect(names[2]).not.toContain("Grilled");
  expect(document.body.innerHTML).not.toContain("Grilled");
  cleanup();
  put({ parts: EPISODES });
  await open();
  await press(t.work.part.views.list);
  expect(document.body.innerHTML).toContain("Grilled"); // with a score, it was seen
  cleanup();
  put({ status: "finished", parts: EPISODES.map((p) => ({ ...p, score: null })), passes: [{ id: 1, started_on: null, finished_on: "2026-01-01", done: 0, minutes: null }] });
  await open();
  await press(t.work.part.views.list);
  expect(document.body.innerHTML).toContain("Grilled"); // seen whole, though no number was written
});

test("the line under the fields says no time that the field already says, and nothing left of a finished work", async () => {
  put({ media_type: "book", total: 312, spent: { minutes: 95, estimated: 0 }, passes: [{ id: 1, started_on: null, finished_on: "2026-11-21", done: 0, minutes: 95 }] });
  const first = await open();
  const line = () => document.querySelector(".line")!.textContent!;
  expect(label(t.work.time).value).toBe("1h 35m");
  expect(line()).toContain("0 of 312 pages");
  expect(line()).not.toMatch(/Time spent|left/);
  first.unmount();
  put({ spent: { minutes: 95, estimated: 330 }, passes: [{ id: 1, started_on: null, finished_on: "2025-11-21", done: 312, minutes: null }, ...stored.passes.map((p) => ({ ...p, id: 2 }))] });
  await open();
  expect(line()).toContain("Time spent: about");
});
