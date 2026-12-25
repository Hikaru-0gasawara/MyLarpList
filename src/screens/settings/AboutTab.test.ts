import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../../lib/api";
import { SOURCE_CATALOG } from "../../lib/sources";
import { t } from "../../lib/strings";
import type { SourceState } from "../../lib/types";
import AboutTab from "./AboutTab.svelte";

vi.mock("../../lib/api");

const row = (id: string, on: boolean): SourceState => ({ id, types: [], needs_key: false, key_saved: false, on, checked_at: null, problem: null, auth_failed: false });
const credits = () => [...document.querySelectorAll<HTMLElement>("[data-credit]")].map((e) => e.dataset.credit);

beforeEach(() => vi.resetAllMocks());

test("credits_list_only_sources_in_use_and_on", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([row("tmdb", true), row("tvmaze", false), row("imdb", true)]);
  vi.mocked(api.openLink).mockResolvedValue();
  render(AboutTab);
  await screen.findByRole("button", { name: t.settings.openSite("TMDB") });
  // kitsu is not in use at all; tvmaze is in use but off.
  expect(credits()).toEqual(["tmdb", "justwatch", "imdb"]);
  expect(screen.getByText(t.settings.creditsText)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: t.settings.openSite("TMDB") }));
  expect(api.openLink).toHaveBeenCalledWith("https://www.themoviedb.org");
});

test("there is room for the scroll until Rust answers, and also goes when it fails", async () => {
  const room = () => document.querySelector("div[style*=height]");
  vi.mocked(api.sourcesState).mockResolvedValueOnce([row("imdb", true)]).mockRejectedValueOnce("No.");
  const { unmount } = render(AboutTab);
  expect(room()).toBeTruthy();
  await screen.findByRole("button", { name: t.settings.openSite("IMDb") });
  expect(room()).toBeNull();
  unmount();
  render(AboutTab);
  expect(room()).toBeTruthy();
  await screen.findByText(t.settings.creditsFailed);
  expect(room()).toBeNull();
});

test("TMDB's credit shows its logo, and no other credit has one", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([row("tmdb", true), row("imdb", true)]);
  render(AboutTab);
  await screen.findByRole("button", { name: t.settings.openSite("TMDB") });
  const logo = screen.getByRole("img", { name: "TMDB" });
  expect(logo.closest("[data-credit]")?.getAttribute("data-credit")).toBe("tmdb");
  expect(logo.getAttribute("src")).toBeTruthy();
  expect(screen.getAllByRole("img")).toHaveLength(1);
});

test("the JustWatch credit follows TMDB's, and only while TMDB is on", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([row("tmdb", true), row("imdb", true)]);
  const { unmount } = render(AboutTab);
  await screen.findByRole("button", { name: t.settings.openSite("TMDB") });
  expect(credits()).toEqual(["tmdb", "justwatch", "imdb"]);
  unmount();
  vi.mocked(api.sourcesState).mockResolvedValue([row("tmdb", false), row("imdb", true)]);
  render(AboutTab);
  await screen.findByText(/Information courtesy of IMDb/);
  expect(credits()).toEqual(["imdb"]);
});

test("a failed read leaves the palette credit and says so", async () => {
  vi.mocked(api.sourcesState).mockRejectedValue("no");
  render(AboutTab);
  await screen.findByText(t.settings.creditsFailed);
  expect(credits()).toEqual([]);
  expect(screen.getByText(t.settings.creditsText)).toBeTruthy();
});

test("the_imdb_sentence_is_exact", async () => {
  expect(SOURCE_CATALOG.find((x) => x.id === "imdb")!.credit!.text).toBe("Information courtesy of IMDb (https://www.imdb.com). Used with permission.");
  vi.mocked(api.sourcesState).mockResolvedValue([row("imdb", true)]);
  render(AboutTab);
  await screen.findByText("Information courtesy of IMDb (https://www.imdb.com). Used with permission.", { exact: false });
});

test("mdblist_is_credited_when_it_is_on", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([row("mdblist", true)]);
  vi.mocked(api.openLink).mockResolvedValue();
  render(AboutTab);
  await fireEvent.click(await screen.findByRole("button", { name: t.settings.openSite("MDBList") }));
  expect(credits()).toEqual(["mdblist"]);
  expect(screen.getByText("Ratings from MDBList.", { exact: false })).toBeTruthy();
  expect(api.openLink).toHaveBeenCalledWith("https://mdblist.com");
});
