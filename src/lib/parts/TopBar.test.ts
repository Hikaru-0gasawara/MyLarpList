import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../api";
import { app, back, go, openType, setSearch, start } from "../state.svelte";
import { t } from "../strings";
import { DEFAULTS, LIBRARY } from "../test-settings";
import { HEREDITARY, WORKS } from "../test-works";
import TopBar from "./TopBar.svelte";

vi.mock("../api");

const field = () => screen.getByLabelText(t.search.label) as HTMLInputElement;
const type = (text: string) => fireEvent.input(field(), { target: { value: text } });

beforeEach(async () => {
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  await start();
  render(TopBar);
});

test("Ctrl+K focuses the field and selects its text, on any screen", async () => {
  setSearch("dune");
  go({ screen: "work", id: HEREDITARY.id });
  back();
  await vi.waitFor(() => expect(field().value).toBe("dune"));
  expect(await fireEvent.keyDown(document.body, { key: "k", ctrlKey: true })).toBe(false);
  expect(document.activeElement).toBe(field());
  expect([field().selectionStart, field().selectionEnd]).toEqual([0, 4]);
});

test("Ctrl+K works from inside another field, and AltGr+K does not trigger it", async () => {
  const other = document.body.appendChild(document.createElement("textarea"));
  other.focus();
  await fireEvent.keyDown(other, { key: "k", ctrlKey: true, altKey: true });
  expect(document.activeElement).toBe(other);
  await fireEvent.keyDown(other, { key: "K", ctrlKey: true });
  expect(document.activeElement).toBe(field());
  other.remove();
});

test("typing opens the result, and erasing returns to the library with its filters", async () => {
  app.filters.topics = ["Horror"];
  app.scroll = 340;
  await type("d");
  expect(app.route.screen).toBe("search");
  expect(app.scroll).toBe(0);
  await type("du");
  await type("dune");
  expect(app.search.text).toBe("dune");
  await type("");
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
  expect(app.scroll).toBe(340);
  // One history entry for the whole search: there is nothing left to go back to.
  back();
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
});

test("spaces are not a search", async () => {
  await type("  ");
  expect(app.route.screen).toBe("library");
  expect(field().value).toBe("  ");
  await type("  d");
  expect(app.route.screen).toBe("search");
  await type("  ");
  expect(app.route.screen).toBe("library");
});

test("Esc does the same as erasing, and does nothing when the field is empty", async () => {
  app.filters.topics = ["Horror"];
  await type("dune");
  await fireEvent.keyDown(field(), { key: "Escape" });
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
  expect(field().value).toBe("");

  go({ screen: "work", id: HEREDITARY.id });
  await fireEvent.keyDown(field(), { key: "Escape" });
  expect(app.route.screen).toBe("work");
  go({ screen: "search" });
  await fireEvent.keyDown(field(), { key: "Escape" });
  expect(app.route.screen).toBe("search");
});

test("changing the type keeps the text and the result open", async () => {
  await type("horror");
  // A name, not an instruction: a screen reader says it before the type chosen.
  await fireEvent.change(screen.getByRole("combobox", { name: "Search in" }), { target: { value: "book" } });
  expect(app.search).toMatchObject({ text: "horror", type: "book" });
  expect(app.route.screen).toBe("search");
  expect(field().value).toBe("horror");
});

test("opening a work from the result empties the field, and Back brings the result with its text and type", async () => {
  app.filters.topics = ["Horror"];
  await type("horror");
  app.search.type = "movie";
  go({ screen: "work", id: HEREDITARY.id });
  await vi.waitFor(() => expect(field().value).toBe(""));
  app.search.type = "all";
  back();
  expect(app.route.screen).toBe("search");
  expect(app.search).toMatchObject({ text: "horror", type: "movie" });
  await vi.waitFor(() => expect(field().value).toBe("horror"));
  await type("");
  expect(app.route.screen).toBe("library");
  expect(app.filters.topics).toEqual(["Horror"]);
});

test("searching from the page of a work returns to that page", async () => {
  go({ screen: "work", id: HEREDITARY.id });
  await type("dune");
  await type("");
  expect(app.route).toEqual({ screen: "work", id: HEREDITARY.id });
});

test("choosing a type in the menu leaves the search and empties the field", async () => {
  app.filters = { ...app.filters, topics: ["Horror"], status: "planned", sort: "title", view: "wall" };
  await type("dune");
  openType("book");
  expect(app.route.screen).toBe("library");
  expect(app.filters).toEqual({ type: "book", status: "all", topics: [], tags: [], tier: null, sort: "title", view: "wall" });
  await vi.waitFor(() => expect(field().value).toBe(""));
});

test("choosing the type that is already open adds nothing to the history", () => {
  openType("book");
  openType("book");
  back();
  expect(app.filters.type).toBe("all");
  app.filters.topics = ["Horror"];
  openType("all");
  expect(app.filters.topics).toEqual([]);
  back();
  expect(app.filters.topics).toEqual(["Horror"]);
});

test("Back with nothing behind stays where it is", () => {
  back();
  expect(app.route.screen).toBe("library");
});

test("Enter asks the Sources once there is text, and does nothing on spaces", async () => {
  await type("  ");
  await fireEvent.keyDown(field(), { key: "Enter" });
  expect(app.asked).toBe(0);
  await type("dune");
  await fireEvent.keyDown(field(), { key: "Enter" });
  expect(app.asked).toBe(1);
});

test("a held Enter asks the Sources once", async () => {
  await type("dune");
  const before = app.asked;
  await fireEvent.keyDown(field(), { key: "Enter" });
  await fireEvent.keyDown(field(), { key: "Enter", repeat: true });
  expect(app.asked).toBe(before + 1);
});
