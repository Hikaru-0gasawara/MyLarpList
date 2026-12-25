import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import * as api from "../../lib/api";
import { SOURCE_CATALOG } from "../../lib/sources";
import { app, start } from "../../lib/state.svelte";
import { t } from "../../lib/strings";
import { LIBRARY } from "../../lib/test-settings";
import type { CatalogState, Settings } from "../../lib/types";
import CatalogSection from "./CatalogSection.svelte";

vi.mock("../../lib/api");

const c = t.sources.catalog;
let stored: Settings;
const base = (id: string, extra: Partial<CatalogState> = {}): CatalogState => ({ id, installed: null, partial_bytes: 0, on_disk: false, download_bytes: 59_000_000, need_bytes: 1_300_000_000, job: null, problem: null, refresh_days: 7, ...extra });

beforeEach(async () => {
  stored = structuredClone(LIBRARY);
  vi.resetAllMocks();
  vi.mocked(api.boot).mockResolvedValue({ problem: null, backup_problem: null, covers_dir: "C:\\covers", version: "1.2.3" });
  vi.mocked(api.listWorks).mockResolvedValue([]);
  vi.mocked(api.getSettings).mockImplementation(async () => stored);
  vi.mocked(api.listTags).mockResolvedValue([]);
  vi.mocked(api.listFolders).mockResolvedValue([]);
  vi.mocked(api.saveSettings).mockImplementation(async (s) => (stored = structuredClone(s)));
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
  await start();
});

const show = (id: string, catalog: CatalogState | undefined, onstates = vi.fn(), on = true) => {
  render(CatalogSection, { info: SOURCE_CATALOG.find((x) => x.id === id)!, catalog, on, onstates });
  return onstates;
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });

test("a_catalog_card_shows_its_size_and_download", () => {
  show("imdb", base("imdb", { download_bytes: 1_300_000_000 }));
  // Since choice 15 every ready Source also gets the text: the offer must not promise that a search stays here.
  expect(screen.getByText("Search movies and series on this computer as well. Each search still sends its text to every ready Source.")).toBeTruthy();
  expect(button(c.download("1.3 GB"))).toBeTruthy();
  expect(screen.getByText(c.need("1.3 GB"))).toBeTruthy();
});

test("download_asks_rust_and_hands_its_answer_up", async () => {
  const answer = [base("manami", { job: { step: "download", done: 0, total: null } })];
  vi.mocked(api.downloadCatalog).mockResolvedValue(answer);
  const onstates = show("manami", base("manami"));
  await fireEvent.click(button(c.download("59 MB")));
  await vi.waitFor(() => expect(onstates).toHaveBeenCalledWith(answer));
  expect(api.downloadCatalog).toHaveBeenCalledWith("manami");
});

test("a_part_left_over_offers_resume", () => {
  show("openlibrary", base("openlibrary", { partial_bytes: 700_000_000, download_bytes: 3_400_000_000 }));
  expect(button(c.resume("700 MB", "3.4 GB"))).toBeTruthy();
});

test("download_shows_progress_and_stop", async () => {
  vi.mocked(api.cancelCatalog).mockResolvedValue([]);
  show("manami", base("manami", { job: { step: "download", done: 45, total: 100 } }));
  const bar = screen.getByRole("progressbar");
  expect(bar.getAttribute("aria-valuenow")).toBe("45");
  expect(screen.getByText(c.steps.download)).toBeTruthy();
  await fireEvent.click(button(c.stop));
  expect(api.cancelCatalog).toHaveBeenCalledWith("manami");
});

test("the_progress_bar_says_its_numbers_in_text", () => {
  const { unmount } = render(CatalogSection, { info: SOURCE_CATALOG.find((x) => x.id === "imdb")!, catalog: base("imdb", { job: { step: "download", done: 120_000_000, total: 232_000_000 } }), onstates: vi.fn(), on: true });
  expect(screen.getByText(c.of("120 MB", "232 MB"))).toBeTruthy();
  expect(screen.getByRole("progressbar").getAttribute("aria-valuetext")).toBe(c.of("120 MB", "232 MB"));
  unmount();
  show("imdb", base("imdb", { job: { step: "download", done: 120_000_000, total: null } }));
  expect(screen.getByText("120 MB")).toBeTruthy();
  expect(screen.getByRole("progressbar").hasAttribute("aria-valuenow")).toBe(false);
});

test("installed_shows_size_date_update_and_delete", () => {
  show("imdb", base("imdb", { installed: { bytes: 1_300_000_000, built_at: "2026-12-01T10:00:00", cast: false } }));
  expect(screen.getByText(c.installed("1.3 GB", "1 Dec 2026"))).toBeTruthy();
  expect(button(c.update)).toBeTruthy();
  expect(button(c.delete)).toBeTruthy();
});

test("a_catalog_of_a_part_of_a_type_says_which_part", () => {
  show("vndb", base("vndb"));
  expect(screen.getByText(c.offer("visual novels"))).toBeTruthy();
});

test("manami_has_no_update", () => {
  show("manami", base("manami", { installed: { bytes: 59_000_000, built_at: "2026-07-01T10:00:00", cast: false } }));
  expect(screen.queryByRole("button", { name: c.update })).toBeNull();
  expect(button(c.delete)).toBeTruthy();
});

test("delete_asks_first", async () => {
  vi.mocked(api.deleteCatalog).mockResolvedValue([base("manami")]);
  const onstates = show("manami", base("manami", { installed: { bytes: 59_000_000, built_at: "2026-07-01T10:00:00", cast: false } }));
  await fireEvent.click(button(c.delete));
  expect(screen.getByText(c.deleteTitle("manami"))).toBeTruthy();
  expect(screen.getByText(c.deleteText("anime"))).toBeTruthy();
  expect(api.deleteCatalog).not.toHaveBeenCalled();
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: c.delete }));
  await vi.waitFor(() => expect(onstates).toHaveBeenCalled());
  expect(api.deleteCatalog).toHaveBeenCalledWith("manami");
});

test("the_cast_box_saves_imdb_cast_and_adds_its_size", async () => {
  const bigger = base("imdb", { download_bytes: 2_400_000_000 });
  vi.mocked(api.catalogsState).mockResolvedValue([bigger]);
  const onstates = show("imdb", base("imdb", { download_bytes: 1_300_000_000 }));
  expect(screen.getByText(c.cast("1.1 GB"))).toBeTruthy();
  expect(screen.getByText(c.terms)).toBeTruthy();
  await fireEvent.click(screen.getByLabelText(c.cast("1.1 GB")));
  await vi.waitFor(() => expect(stored.imdb_cast).toBe(true));
  await vi.waitFor(() => expect(onstates).toHaveBeenCalledWith([bigger]));
  expect(app.settings.imdb_cast).toBe(true);
});

test("an_old_imdb_copy_without_cast_says_update_adds_it", async () => {
  stored.imdb_cast = true;
  await start();
  show("imdb", base("imdb", { installed: { bytes: 1_300_000_000, built_at: "2026-12-01T10:00:00", cast: false } }));
  expect(screen.getByText(c.castHint)).toBeTruthy();
});

test("a_problem_shows_its_sentence", () => {
  show("manami", base("manami", { problem: "The disk filled up." }));
  expect(screen.getByRole("status").textContent).toBe("The disk filled up.");
});

test("a_stop_says_stopped_when_the_job_ends_and_gives_the_focus_back", async () => {
  vi.mocked(api.cancelCatalog).mockResolvedValue([]);
  const { rerender } = render(CatalogSection, { info: SOURCE_CATALOG.find((x) => x.id === "manami")!, catalog: base("manami", { partial_bytes: 10_000_000, job: { step: "download", done: 5, total: 10 } }), onstates: vi.fn(), on: true });
  const stop = button(c.stop);
  stop.focus();
  await fireEvent.click(stop);
  await rerender({ catalog: base("manami", { partial_bytes: 10_000_000 }) });
  expect(screen.getByRole("status").textContent).toBe(c.stopped);
  await vi.waitFor(() => expect(document.activeElement).toBe(button(c.resume("10 MB", "59 MB"))));
});

test("a_refused_download_says_why", async () => {
  vi.mocked(api.downloadCatalog).mockRejectedValue("This needs about 1.5 GB free on the disk, and there is 1.4 GB.");
  show("manami", base("manami"));
  await fireEvent.click(button(c.download("59 MB")));
  await vi.waitFor(() => expect(screen.getByRole("status").textContent).toContain("1.4 GB"));
});

const IMDB = SOURCE_CATALOG.find((x) => x.id === "imdb")!;
const here = base("imdb", { installed: { bytes: 1_300_000_000, built_at: "2026-12-01T10:00:00", cast: false } });

test("each_step_is_named_in_the_polite_region", async () => {
  const { rerender } = render(CatalogSection, { info: IMDB, catalog: base("imdb", { job: { step: "waiting", done: 0, total: null } }), on: true, onstates: vi.fn() });
  expect(screen.getByRole("status").textContent).toBe(c.steps.waiting);
  expect(screen.getByRole("progressbar").hasAttribute("aria-valuenow")).toBe(false);
  await rerender({ catalog: base("imdb", { job: { step: "read", done: 0, total: null } }) });
  expect(screen.getByRole("status").textContent).toBe(c.steps.read);
  await rerender({ catalog: base("imdb", { job: { step: "index", done: 0, total: null } }) });
  expect(screen.getByRole("status").textContent).toBe(c.steps.index);
});

test("a_late_stop_that_still_built_the_catalog_says_it_is_ready", async () => {
  vi.mocked(api.cancelCatalog).mockResolvedValue([]);
  const { rerender } = render(CatalogSection, { info: IMDB, catalog: base("imdb", { job: { step: "download", done: 1, total: 2 } }), on: true, onstates: vi.fn() });
  await fireEvent.click(button(c.stop)); // the job finished anyway
  await rerender({ catalog: here });
  expect(screen.getByRole("status").textContent).toBe(c.ready);
});

test("an_update_says_ready_only_when_a_new_catalog_came", async () => {
  vi.mocked(api.cancelCatalog).mockResolvedValue([]);
  const updating = { ...here, job: { step: "download" as const, done: 1, total: 2 } };
  const { rerender } = render(CatalogSection, { info: IMDB, catalog: updating, on: true, onstates: vi.fn() });
  await fireEvent.click(button(c.stop));
  await rerender({ catalog: here });
  expect(screen.getByRole("status").textContent).toBe(c.stopped);
  // The Source was turned off mid-Update: no Stop was pressed, and nothing new came.
  await rerender({ catalog: updating });
  await rerender({ catalog: here, on: false });
  expect(screen.getByRole("status").textContent).toBe("");
  await rerender({ catalog: updating, on: true });
  await rerender({ catalog: { ...here, installed: { ...here.installed!, built_at: "2026-12-07T10:00:00" } } });
  expect(screen.getByRole("status").textContent).toBe(c.ready);
});

test("stopping_keeps_the_stop_button_focused_and_inert", async () => {
  vi.mocked(api.cancelCatalog).mockResolvedValue([]);
  const onstates = vi.fn();
  const { rerender } = render(CatalogSection, { info: IMDB, catalog: base("imdb", { job: { step: "download", done: 1, total: 2 } }), on: true, onstates });
  button(c.stop).focus();
  await rerender({ catalog: base("imdb", { job: { step: "stopping", done: 1, total: 2 } }) });
  const stop = button(c.stop);
  expect(stop.getAttribute("aria-disabled")).toBe("true");
  expect(document.activeElement).toBe(stop);
  await fireEvent.click(stop);
  expect(api.cancelCatalog).not.toHaveBeenCalled();
  expect(screen.getByRole("status").textContent).toBe(c.steps.stopping);
  expect(screen.getByText(c.stoppingHint)).toBeTruthy();
});

test("an_off_source_cannot_download_or_update", () => {
  const { unmount } = render(CatalogSection, { info: IMDB, catalog: base("imdb"), on: false, onstates: vi.fn() });
  expect((button(/^Download/) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(c.off("IMDb"))).toBeTruthy();
  unmount();
  render(CatalogSection, { info: IMDB, catalog: here, on: false, onstates: vi.fn() });
  expect((button(c.update) as HTMLButtonElement).disabled).toBe(true);
  expect((button(c.delete) as HTMLButtonElement).disabled).toBe(false);
});

test("a_part_left_over_can_be_deleted", async () => {
  vi.mocked(api.deleteCatalog).mockResolvedValue([base("openlibrary")]);
  const card = (catalog: CatalogState, onstates = vi.fn()) => render(CatalogSection, { info: SOURCE_CATALOG.find((x) => x.id === "openlibrary")!, catalog, on: true, onstates });
  let shown = card(base("openlibrary"));
  expect(screen.queryByRole("button", { name: c.delete })).toBeNull(); // nothing on disk
  shown.unmount();
  shown = card(base("openlibrary", { problem: "The disk filled up." }));
  expect(button(c.delete)).toBeTruthy();
  shown.unmount();
  const onstates = vi.fn();
  card(base("openlibrary", { partial_bytes: 2_000_000_000, on_disk: true, download_bytes: 3_400_000_000 }), onstates);
  await fireEvent.click(button(c.delete));
  await fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: c.delete }));
  await vi.waitFor(() => expect(onstates).toHaveBeenCalledWith([base("openlibrary")]));
  expect(api.deleteCatalog).toHaveBeenCalledWith("openlibrary");
});

test("a_job_that_ends_while_the_source_is_off_focuses_what_still_works", async () => {
  const running = (extra: Partial<CatalogState> = {}) => base("imdb", { job: { step: "download", done: 1, total: 2 }, ...extra });
  const { rerender } = render(CatalogSection, { info: IMDB, catalog: running({ partial_bytes: 10_000_000, on_disk: true }), on: false, onstates: vi.fn() });
  button(c.stop).focus();
  await rerender({ catalog: base("imdb", { partial_bytes: 10_000_000, on_disk: true }) });
  await vi.waitFor(() => expect(document.activeElement).toBe(button(c.delete)));
  // Nothing on disk and the Source off: no button works, so the heading takes the focus.
  await rerender({ catalog: running() });
  button(c.stop).focus();
  await rerender({ catalog: base("imdb") });
  await vi.waitFor(() => expect(document.activeElement).toBe(screen.getByRole("heading", { name: c.title })));
});

test("delete_shows_for_any_file_on_disk", () => {
  show("imdb", base("imdb", { on_disk: true }));
  expect(button(c.delete)).toBeTruthy();
});

test("the_delete_confirm_of_a_catalog_never_installed_does_not_mention_search", async () => {
  show("imdb", base("imdb", { on_disk: true }));
  await fireEvent.click(button(c.delete));
  expect(screen.getByText(c.deleteLeftovers(IMDB.name))).toBeTruthy();
  expect(screen.queryByText(c.deleteText("movies and series"))).toBeNull();
});
