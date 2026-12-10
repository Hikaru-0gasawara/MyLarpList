import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card } from "../lib/test-works";
import type { Settings } from "../lib/types";
import Progress from "./Progress.svelte";

vi.mock("../lib/api");

const WORKS = [
  card("Berserk", { media_type: "manga", status: "in_progress", done: 45, total: 120 }),
  card("Vagabond", { media_type: "manga", status: "in_progress", done: 7, total: null }),
  card("Dune", { media_type: "book", status: "in_progress", done: 200, total: 400 }),
  card("Akira", { media_type: "comic", status: "in_progress", done: 1, total: 6 }),
  card("Vinland", { media_type: "manga", status: "in_progress", done: 12, total: null, latest: "1131" }),
  card("One Piece", { media_type: "manga", status: "in_progress", done: 1131, total: null, latest: "1131" }),
];

async function open(settings: Settings = LIBRARY) {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(settings);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue(WORKS);
  await start();
  return render(Progress);
}

beforeEach(() => void (app.works = []));

test("a line shows the numbers, the percent and what is left, or that there is no total yet", async () => {
  await open();
  const berserk = screen.getByRole("button", { name: /Berserk/ });
  expect(berserk.textContent).toContain("45 / 120");
  expect(berserk.textContent).toContain("37%");
  expect(berserk.textContent).toContain("75 chapters left");
  const vagabond = screen.getByRole("button", { name: /Vagabond/ });
  expect(vagabond.textContent).toContain(t.progress.noTotal);
  expect(vagabond.textContent).not.toContain("%");
});

test("the latest chapter stands in for a total, and caught up with it nothing is left", async () => {
  await open();
  const vinland = screen.getByRole("button", { name: /Vinland/ });
  expect(vinland.textContent).toContain("12 of 1,131 so far");
  expect(vinland.textContent).toContain("1%");
  const caughtUp = screen.getByRole("button", { name: /One Piece/ }).textContent;
  expect(caughtUp).toContain("1,131 of 1,131 so far");
  expect(caughtUp).not.toContain("%");
  expect(caughtUp).not.toContain("left");
});

test("a type that is off never shows, and the filter lists only the types that are on", async () => {
  await open();
  expect(screen.queryByRole("button", { name: /Akira/ })).toBeNull(); // comic is off in the defaults
  const options = [...screen.getByLabelText(t.progress.type).querySelectorAll("option")].map((o) => o.value);
  expect(options).not.toContain("comic");
  await fireEvent.change(screen.getByLabelText(t.progress.type), { target: { value: "book" } });
  expect(screen.queryByRole("button", { name: /Berserk/ })).toBeNull();
  expect(screen.getByRole("button", { name: /Dune/ })).toBeTruthy();
});

test("a line opens its work", async () => {
  await open();
  await fireEvent.click(screen.getByRole("button", { name: /Berserk/ }));
  expect(app.route).toEqual({ screen: "work", id: WORKS[0].id });
});
