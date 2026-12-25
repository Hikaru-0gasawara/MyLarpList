import { act, fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../lib/api";
import { app, back, go, start } from "../lib/state.svelte";
import { t } from "../lib/strings";
import { LIBRARY } from "../lib/test-settings";
import { card, work } from "../lib/test-works";
import type { Added, Found, Preview, Work } from "../lib/types";
import FoundPage from "./FoundPage.svelte";

vi.mock("../lib/api");

const FOUND: Found = { source: "tmdb", code: "493922", media_type: "movie", title: "Hereditary", year: 2018, creator: "", thumb: "https://image.tmdb.org/a.jpg", adult: false, anime_like: false };
const FULL: Partial<Work> = {
  id: 0, title: "Hereditary", year: 2018, creator: "Ari Aster", synopsis: "A family.\nA house.", topics: ["Horror", "Grief"],
  ratings: [{ origin: "imdb", value: 7.3, out_of: 10, shown: "7.3/10", votes: 400000, via: null, fetched_on: "2026-12-19" }, { origin: "metacritic", value: 87, out_of: 100, shown: "87", votes: null, via: null, fetched_on: "2026-12-19" }],
  cast: { source: "tmdb", fetched_on: "2026-12-19", data: [{ name: "Toni Collette", role: "Annie", photo: null }] },
  crew: { source: "tmdb", fetched_on: "2026-12-19", data: [{ name: "Colin Stetson", role: "Composer", photo: null }] },
};
const seen = (over: Partial<Preview> = {}): Preview => ({ work: work(FULL), listed: null, cover: "found/big.jpg", missed: [], ...over });
const deferred = <T>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const choices = () => within(screen.getByRole("region", { name: t.found.asTitle })).getAllByRole("button");
const picture = () => document.querySelector(".art img")?.getAttribute("src");
const HERE = { screen: "found", found: FOUND } as const;

beforeEach(async () => {
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "0.1.0" });
  vi.mocked(api.getSettings).mockResolvedValue(LIBRARY);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.thumbUrl).mockImplementation((name) => `asset://search/${name}`);
  vi.mocked(api.searchThumb).mockResolvedValue("small.jpg");
  vi.mocked(api.previewFromSource).mockResolvedValue(seen());
  vi.mocked(api.sourcesState).mockResolvedValue([]);
  await start();
  go(HERE);
});
const open = async () => {
  const view = render(FoundPage, { found: FOUND });
  await act();
  return view;
};

test("what the search knew is there at once, and the choice does not wait for the details", async () => {
  const late = deferred<Preview>();
  vi.mocked(api.previewFromSource).mockReturnValue(late.promise);
  await open();
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hereditary");
  expect(screen.getByText("Movie · 2018")).toBeTruthy();
  await vi.waitFor(() => expect(picture()).toBe("asset://search/small.jpg"));
  expect(screen.getByText(t.found.details).closest("[role=status]")).toBeTruthy();
  expect(choices().map((b) => [b.textContent, (b as HTMLButtonElement).disabled])).toEqual([["Planned", false], ["Watching", false], ["Watched", false], ["Dropped", false]]);
  late.resolve(seen());
  await screen.findByText("Movie · 2018 · Ari Aster");
  expect(picture()).toBe("asset://search/found/big.jpg");
  expect(screen.queryByText(t.found.details)).toBeNull();
});

test("the details are shown, with nothing that belongs to a work of the list, and nothing is written", async () => {
  await open();
  await screen.findByText("Movie · 2018 · Ari Aster");
  expect([...document.querySelectorAll(".syn p")].map((p) => p.textContent)).toEqual(["A family.", "A house."]);
  expect(screen.getByText("Toni Collette")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Colin Stetson, Composer" })).toBeTruthy();
  expect(screen.getByText(t.work.scores.title)).toBeTruthy();
  expect(screen.queryByText(t.work.scores.yours)).toBeNull();
  expect(document.querySelector(".versus")).toBeNull(); // no invite to give a score either
  expect(screen.getByText("Metacritic")).toBeTruthy();
  expect(screen.queryByLabelText(t.work.review)).toBeNull();
  expect(screen.queryByRole("button", { name: "Horror" })).toBeNull(); // a topic filters the list, and this is not in it
  expect(api.addFromSource).not.toHaveBeenCalled();
  expect(api.setStatus).not.toHaveBeenCalled();
  expect(app.route).toEqual(HERE);
});

test("without a large cover the small one stays", async () => {
  vi.mocked(api.previewFromSource).mockResolvedValue(seen({ cover: null }));
  await open();
  await screen.findByText("Movie · 2018 · Ari Aster");
  await vi.waitFor(() => expect(picture()).toBe("asset://search/small.jpg"));
});

test("a small cover that comes after the large one does not take its place", async () => {
  const late = deferred<string>();
  vi.mocked(api.searchThumb).mockReturnValue(late.promise);
  await open();
  await vi.waitFor(() => expect(picture()).toBe("asset://search/found/big.jpg"));
  late.resolve("small.jpg");
  await act();
  expect(picture()).toBe("asset://search/found/big.jpg");
});

test("choosing Watched adds it with that status and opens the work in place of this page", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: false, missed: [] });
  await open();
  await fireEvent.click(button("Watched"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  expect(api.addFromSource).toHaveBeenCalledExactlyOnceWith("movie", "tmdb", "493922");
  expect(api.setStatus).toHaveBeenCalledExactlyOnceWith(7, "finished");
  expect(app.added).toEqual({ "tmdb/493922": 7 });
  expect(app.toast?.text).toBe(t.found.addedAs("Hereditary", "Watched"));
  back();
  expect(app.route.screen).not.toBe("found"); // Back leads to the results
});

test("Planned needs no second write, and a Source that did not answer is named", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: false, missed: ["tvmaze", "mdblist"] });
  await open();
  await fireEvent.click(button("Planned"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  expect(api.setStatus).not.toHaveBeenCalled();
  expect(app.toast?.text).toBe(t.found.missed("TVmaze, MDBList"));
});

test("a result that is in the list opens that work, with a notice", async () => {
  vi.mocked(api.previewFromSource).mockResolvedValue(seen({ work: null, listed: 3, cover: null }));
  await open();
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 3 }));
  expect(app.toast).toEqual({ kind: "notice", text: t.found.already("Hereditary") });
});

test("a work that got into the list meanwhile keeps its own status", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 3, existing: true, missed: [] });
  await open();
  await fireEvent.click(button("Dropped"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 3 }));
  expect(api.setStatus).not.toHaveBeenCalled();
  expect(app.toast?.text).toBe(t.found.already("Hereditary"));
});

test("a Source that fails says why, and Try again asks again", async () => {
  vi.mocked(api.previewFromSource).mockRejectedValueOnce("TMDB did not answer.");
  await open();
  expect((await screen.findByText("TMDB did not answer.")).closest("[role=status]")).toBeTruthy();
  expect(choices()).toHaveLength(4); // it can still be added
  await fireEvent.click(button(t.found.retry));
  await screen.findByText("Movie · 2018 · Ari Aster");
  expect(screen.queryByText("TMDB did not answer.")).toBeNull();
  expect(document.activeElement?.getAttribute("role")).toBe("status"); // the button is gone, and the focus is not lost
});

test("the other Sources that did not answer are named", async () => {
  vi.mocked(api.previewFromSource).mockResolvedValue(seen({ missed: ["mdblist"] }));
  await open();
  expect(await screen.findByText(t.found.lacking("MDBList"))).toBeTruthy();
});

test("a Bookmark that ends while the page is open turns it into the page of the work", async () => {
  await open();
  app.added["tmdb/493922"] = 7;
  await act();
  expect(app.route).toEqual({ screen: "work", id: 7 });
  expect(api.addFromSource).not.toHaveBeenCalled();
});

test("without a score of yours the ratings stand alone, and no box is empty", async () => {
  vi.mocked(api.previewFromSource).mockResolvedValue(seen({ work: work({ ...FULL, ratings: FULL.ratings!.slice(1) }) }));
  await open();
  expect(await screen.findByText("Metacritic")).toBeTruthy();
  expect(document.querySelectorAll(".tiles .tile")).toHaveLength(1);
  expect(document.querySelector(".yours")).toBeNull();
});

test("a failed add says why, stays here and gives the focus back to its button", async () => {
  vi.mocked(api.addFromSource).mockRejectedValue("TMDB did not answer.");
  await open();
  button("Watching").focus();
  await fireEvent.click(button("Watching"));
  await vi.waitFor(() => expect(app.toast).toEqual({ kind: "error", text: "TMDB did not answer." }));
  await vi.waitFor(() => expect((button("Watching") as HTMLButtonElement).disabled).toBe(false));
  expect(document.activeElement).toBe(button("Watching"));
  expect(app.route).toEqual(HERE);
});

test("a status that could not be saved still opens the work, which was added", async () => {
  vi.mocked(api.addFromSource).mockResolvedValue({ id: 7, existing: false, missed: [] });
  vi.mocked(api.setStatus).mockRejectedValue("The list could not be read or saved.");
  await open();
  await fireEvent.click(button("Watched"));
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  expect(app.toast).toEqual({ kind: "error", text: "The list could not be read or saved." });
});

test("an add that ends after the person left only says so", async () => {
  const late = deferred<Added>();
  vi.mocked(api.addFromSource).mockReturnValue(late.promise);
  const { unmount } = await open();
  await fireEvent.click(button("Planned"));
  expect(choices().every((b) => (b as HTMLButtonElement).disabled)).toBe(true);
  back();
  const here = app.route;
  unmount();
  vi.mocked(api.listWorks).mockResolvedValue([card("Hereditary", { id: 7 })]);
  late.resolve({ id: 7, existing: false, missed: [] });
  await vi.waitFor(() => expect(app.toast?.text).toBe(t.found.addedAs("Hereditary", "Planned")));
  expect(app.route).toEqual(here);
  expect(app.works.map((w) => w.id)).toEqual([7]);
});

test("details that say it is in the list do not take the person away from an add of their own", async () => {
  const details = deferred<Preview>();
  const late = deferred<Added>();
  vi.mocked(api.previewFromSource).mockReturnValue(details.promise);
  vi.mocked(api.addFromSource).mockReturnValue(late.promise);
  await open();
  await fireEvent.click(button("Planned"));
  details.resolve(seen({ work: null, listed: 7, cover: null }));
  await act();
  expect(app.route).toEqual(HERE);
  late.resolve({ id: 7, existing: false, missed: [] });
  await vi.waitFor(() => expect(app.route).toEqual({ screen: "work", id: 7 }));
  expect(app.toast?.text).toBe(t.found.addedAs("Hereditary", "Planned"));
});

test("a_movie_from_imdb_without_a_picture_says_why_while_tmdb_has_no_key", async () => {
  vi.mocked(api.sourcesState).mockResolvedValue([{ id: "tmdb", types: ["movie"], needs_key: true, key_saved: false, on: true, checked_at: null, problem: null, auth_failed: false }]);
  vi.mocked(api.previewFromSource).mockResolvedValue({ listed: null, work: work({ title: "Obsession", source: "imdb" }), cover: null, missed: [] });
  render(FoundPage, { found: { source: "imdb", code: "tt1", media_type: "movie", title: "Obsession", year: 2025, creator: "", thumb: null, adult: false, anime_like: false } });
  expect(await screen.findByText(t.found.noPictures)).toBeTruthy();
});

test("a synopsis from Wikipedia says so and links its page, also before the work is added", async () => {
  vi.mocked(api.openLink).mockResolvedValue();
  vi.mocked(api.previewFromSource).mockResolvedValue(seen({ work: work({ ...FULL, article: "https://en.wikipedia.org/wiki/Hereditary%20(film)" }) }));
  await open();
  await fireEvent.click(await screen.findByRole("button", { name: "Hereditary (film)" }));
  expect(api.openLink).toHaveBeenCalledWith("https://en.wikipedia.org/wiki/Hereditary%20(film)");
  await fireEvent.click(screen.getByRole("button", { name: t.work.article.license }));
  expect(api.openLink).toHaveBeenLastCalledWith("https://creativecommons.org/licenses/by-sa/4.0/");
});
