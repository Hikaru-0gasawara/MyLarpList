import { act, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../api";
import { app } from "../state.svelte";
import { t } from "../strings";
import { DEFAULTS } from "../test-settings";
import { card, HEREDITARY, work, WORKS } from "../test-works";
import type { NewWork } from "../types";
import WorkForm from "./WorkForm.svelte";

vi.mock("../api");

beforeEach(() => {
  vi.mocked(api.listTopics).mockResolvedValue(["Grief", "Horror", "War"]);
  app.works = WORKS;
  app.settings = DEFAULTS;
  app.route = { screen: "search" };
});
afterEach(() => void vi.useRealTimers());

const label = (text: string) => screen.getByLabelText(text) as HTMLInputElement;
const write = (text: string, value: string) => fireEvent.input(label(text), { target: { value } });
const choose = (text: string, value: string) => fireEvent.change(label(text), { target: { value } });
const save = () => fireEvent.click(screen.getByRole("button", { name: t.form.save }));
const alert = () => screen.getAllByRole("alert").map((e) => e.textContent).join("");
/** The sentence that refuses a field: tied to it, and right after it, because the form may be taller than the window. */
function refusal(text: string) {
  const field = label(text);
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(document.activeElement).toBe(field);
  const sentence = document.getElementById(field.getAttribute("aria-describedby")!)!;
  expect((field.closest(".date") ?? field).nextElementSibling).toBe(sentence);
  return sentence.textContent;
}

async function setup(props: Partial<Parameters<typeof render<typeof WorkForm>>[1]> = {}) {
  const onsave = vi.fn(async (_fields: NewWork): Promise<unknown> => undefined);
  const view = render(WorkForm, { onsave, ...props });
  await act();
  return { onsave, view };
}

test("title and type follow the search until the person changes them in the form", async () => {
  const { view } = await setup({ title: "dun", type: "all" });
  expect(label(t.form.title).value).toBe("dun");
  expect(label(t.form.type).value).toBe("movie");
  await view.rerender({ title: " dune ", type: "book" });
  expect(label(t.form.title).value).toBe("dune");
  expect(label(t.form.type).value).toBe("book");
  await write(t.form.title, "Dune Messiah");
  await view.rerender({ title: "dune m", type: "anime" });
  expect(label(t.form.title).value).toBe("Dune Messiah");
  expect(label(t.form.type).value).toBe("anime");
  await choose(t.form.type, "manga");
  await view.rerender({ type: "series" });
  expect(label(t.form.type).value).toBe("manga");
});

test("a title emptied by the person stays empty", async () => {
  const { view } = await setup({ title: "dune" });
  await write(t.form.title, "");
  await view.rerender({ title: "dune 2" });
  expect(label(t.form.title).value).toBe("");
});

test("what is saved is what was written, and what was left empty is nothing", async () => {
  const { onsave } = await setup();
  await write(t.form.title, "Hereditary 2");
  await save();
  expect(onsave.mock.calls[0][0]).toEqual({ media_type: "movie", title: "Hereditary 2", year: null, creator: "", synopsis: "", topics: [], status: "planned", finished_on: null, finished_now: false });

  await choose(t.form.type, "book");
  await write(t.form.year, " 1977 ");
  await write(t.form.creator, " Stephen King ");
  await write(t.topics.label, "horror");
  await fireEvent.keyDown(label(t.topics.label), { key: "Enter" });
  await write(t.form.synopsis, "A hotel.\n\nA winter.\n");
  await choose(t.form.status, "in_progress");
  await save();
  expect(onsave.mock.calls[1][0]).toEqual({ media_type: "book", title: "Hereditary 2", year: 1977, creator: "Stephen King", synopsis: "A hotel.\n\nA winter.", topics: ["Horror"], status: "in_progress", finished_on: null, finished_now: false });
});

test("the words of the status follow the type", async () => {
  await setup();
  const words = () => [...(label(t.form.status) as unknown as HTMLSelectElement).options].map((o) => o.textContent);
  expect(words()).toEqual(["Planned", "Watching", "Watched", "Dropped"]);
  await choose(t.form.type, "manga");
  expect(words()).toEqual(["Planned", "Reading", "Read", "Dropped"]);
});

test("a finished work has no date unless the person gives one, and Today leaves the day and the time to Rust", async () => {
  const { onsave } = await setup({ title: "Dune" });
  expect(screen.queryByText(t.form.when)).toBeNull();
  await choose(t.form.status, "finished");
  expect(screen.getByRole("group", { name: t.form.when })).toBeTruthy();
  expect(label(t.form.unknown).checked).toBe(true);
  const sent = async () => (await save(), [onsave.mock.lastCall![0].finished_on, onsave.mock.lastCall![0].finished_now]);
  expect(await sent()).toEqual([null, false]);
  await fireEvent.click(label(t.form.today));
  expect(await sent()).toEqual([null, true]);
  await fireEvent.click(label(t.form.another));
  await write(t.form.date, "3/5/2019");
  expect(await sent()).toEqual(["2019-05-03", false]);
  await fireEvent.click(label(t.form.today));
  await choose(t.form.status, "dropped");
  expect(await sent()).toEqual([null, false]);
});

test("a date that is missing, impossible or in the future is refused next to the field", async () => {
  const { onsave } = await setup({ title: "Dune" });
  await choose(t.form.status, "finished");
  await fireEvent.click(label(t.form.another));
  for (const bad of ["", "31/02/2026", "03/05/0202", "01/01/2999"]) {
    await write(t.form.date, bad);
    await save();
    expect(refusal(t.form.date)).toBe(t.badDate);
  }
  expect(onsave).not.toHaveBeenCalled();
});

test("without a title, or with a year that is not one, nothing is sent and the field is shown", async () => {
  const { onsave } = await setup();
  await write(t.form.title, "  ");
  await save();
  expect(refusal(t.form.title)).toBe(t.form.noTitle);
  await write(t.form.title, "Dune");
  expect(alert()).toBe("");
  for (const bad of ["abc", "19x", "0", "12345", "-5", "1.5"]) {
    await write(t.form.year, bad);
    await save();
    expect(refusal(t.form.year)).toBe(t.form.badYear);
  }
  expect(onsave).not.toHaveBeenCalled();
});

test("a refusal from Rust appears in the form, nothing typed is lost, and it can be saved again", async () => {
  const onsave = vi.fn().mockRejectedValueOnce("The list could not be read or saved. Details: x.").mockResolvedValue(undefined);
  await setup({ onsave });
  await write(t.form.title, "Dune");
  await write(t.form.synopsis, "Sand.");
  await save();
  await vi.waitFor(() => expect(alert()).toBe("The list could not be read or saved. Details: x."));
  expect(label(t.form.title).value).toBe("Dune");
  expect(label(t.form.synopsis).value).toBe("Sand.");
  await save();
  expect(onsave).toHaveBeenCalledTimes(2);
  expect(alert()).toBe("");
});

test("a double click on Save saves once", async () => {
  const onsave = vi.fn(() => new Promise(() => {}));
  await setup({ title: "Dune", onsave });
  await Promise.all([save(), save()]);
  await save();
  expect(onsave).toHaveBeenCalledTimes(1);
});

test("a work of the same type and title is pointed out, and does not stop the person", async () => {
  const { onsave } = await setup();
  await write(t.form.title, " HÉREDITARY ");
  expect(screen.getByRole("status").textContent).toContain(t.form.have);
  expect(screen.getByRole("status").textContent).toContain("Movie, 2018");
  await save();
  expect(onsave).toHaveBeenCalledTimes(1);
  await choose(t.form.type, "book");
  expect(screen.getByRole("status").textContent?.trim()).toBe("");
  await choose(t.form.type, "movie");
  await fireEvent.click(screen.getByRole("button", { name: t.form.open }));
  expect(app.route).toEqual({ screen: "work", id: HEREDITARY.id });
});

test("with two works of the same title, the one of the same year is pointed out", async () => {
  app.works = [card("Dune", { year: 1984 }), card("Dune", { year: 2021 })];
  await setup({ title: "dune" });
  expect(screen.getByRole("status").textContent).toContain("1984");
  await write(t.form.year, "2021");
  expect(screen.getByRole("status").textContent).toContain("2021");
});

const DUNE = work({ title: "Dune", media_type: "book", year: 1965, creator: "Frank Herbert", synopsis: "Sand.", topics: ["Sci-fi"], status: "finished" });

test("editing starts from the work, without type, status and date", async () => {
  // A check wrote in the list, and nobody told the page yet: what was not touched here goes as the list has it.
  vi.mocked(api.getWork).mockResolvedValue({ ...DUNE, synopsis: "Sand and spice." });
  const { onsave } = await setup({ work: DUNE, oncancel: vi.fn() });
  expect(label(t.form.title).value).toBe("Dune");
  expect(label(t.form.year).value).toBe("1965");
  expect(label(t.form.creator).value).toBe("Frank Herbert");
  expect(label(t.form.synopsis).value).toBe("Sand.");
  for (const gone of [t.form.type, t.form.status]) expect(screen.queryByLabelText(gone)).toBeNull();
  expect(screen.queryByText(t.form.when)).toBeNull();
  await write(t.form.year, "");
  await save();
  expect(onsave.mock.calls[0][0]).toMatchObject({ title: "Dune", year: null, creator: "Frank Herbert", synopsis: "Sand and spice.", topics: ["Sci-fi"] });
});

test("editing a work does not say that it is already in the list", async () => {
  app.works = [card("Dune", { media_type: "book" })];
  await setup({ work: DUNE, oncancel: vi.fn() });
  expect(screen.queryByText(t.form.have)).toBeNull();
});

test("Esc leaves the edit only while nothing changed; Cancel always does", async () => {
  const oncancel = vi.fn();
  await setup({ work: DUNE, oncancel });
  await fireEvent.keyDown(label(t.form.title), { key: "Escape" });
  expect(oncancel).toHaveBeenCalledTimes(1);
  await write(t.form.title, "Dune 2");
  await fireEvent.keyDown(label(t.form.title), { key: "Escape" });
  expect(oncancel).toHaveBeenCalledTimes(1);
  expect(label(t.form.title).value).toBe("Dune 2");
  await write(t.form.title, "Dune");
  await fireEvent.click(screen.getByRole("button", { name: t.topics.remove("Sci-fi") }));
  await fireEvent.keyDown(label(t.form.title), { key: "Escape" });
  expect(oncancel).toHaveBeenCalledTimes(1);
  await fireEvent.click(screen.getByRole("button", { name: t.form.cancel }));
  expect(oncancel).toHaveBeenCalledTimes(2);
});

test("the type list shows only the types that are on, in the saved order", async () => {
  app.settings = { ...DEFAULTS, menu_types: DEFAULTS.menu_types.map((x) => (x.key === "anime" ? { ...x, shown: false } : x.key === "game" ? { ...x, shown: true } : x)) };
  await setup();
  const names = [...(label(t.form.type) as unknown as HTMLSelectElement).options].map((o) => o.textContent);
  expect(names).toEqual(["Movie", "Series", "Manga", "Book", "Game"]);
});
