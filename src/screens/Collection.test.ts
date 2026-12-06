import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { CollectionCard } from "../lib/types";
import Collection from "./Collection.svelte";
import Collections from "./Collections.svelte";

vi.mock("../lib/api");

const A = card("Alpha");
const HIDDEN = card("Hidden game", { media_type: "game" }); // games are off in the test settings
const B = card("Bravo");
let stored: CollectionCard;

beforeEach(async () => {
  stored = { id: 5, name: "Saga", description: "", work_ids: [A.id, HIDDEN.id, B.id] };
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([A, HIDDEN, B]);
  vi.mocked(api.getCollection).mockImplementation(async () => structuredClone(stored));
  vi.mocked(api.listCollections).mockImplementation(async () => [structuredClone(stored)]);
  vi.mocked(api.moveInCollection).mockResolvedValue(undefined);
  await start();
});

test("a work of a type that is off is neither shown nor counted, and stays in the collection", async () => {
  render(Collections);
  expect(await screen.findByText(t.collections.count(2))).toBeTruthy();
  app.route = { screen: "home" };
  render(Collection, { id: 5 });
  expect(await screen.findByText("Bravo")).toBeTruthy();
  expect(screen.queryByText("Hidden game")).toBeNull();
  expect(screen.getByText(t.collections.hidden(1))).toBeTruthy();
});

test("Move up acts on the shown works: Bravo goes before Alpha, and the hidden one keeps its place after it", async () => {
  render(Collection, { id: 5 });
  await fireEvent.click(await screen.findByRole("button", { name: t.collections.moveUp("Bravo") }));
  expect(api.moveInCollection).toHaveBeenCalledWith(5, B.id, 0);
});
