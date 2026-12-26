import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Added, Boot, CalendarDates, CatalogState, CollectionCard, Credit, DiscoverReply, Edition, Folder, Found, ImportLine, ImportOptions, ImportPick, ImportReport, ImportState, KeyRead, JournalDay, MediaType, Narrow, News, NewWork, Note, Period, Playing, Preview, Queue, Released, Releases, Rule, Saved, Schedule, SearchReply, Settings, OwnCinema, PartUnit, Sheet, SourceState, Stats, Status, Suggested, Tag, Work, WorkCard, WorkEdit } from "./types";

let coversDir = "";

export async function boot(): Promise<Boot> {
  const b = await invoke<Boot>("boot");
  coversDir = b.covers_dir;
  return b;
}

/** The address of a cover file. It only works after `boot()`, which says where the covers are. */
export const coverUrl = (name: string) => convertFileSrc(`${coversDir}\\${name}`);

/** The address of a search thumbnail, which lives in `<data>/search` and is dropped at every start. Only after `boot()`. */
export const thumbUrl = (name: string) => convertFileSrc(`${coversDir.slice(0, -"covers".length)}search\\${name}`);

/** Where the copies go until the person chooses a folder: `<data>/backups`, next to the covers. Only after `boot()`. */
export const backupsDir = () => `${coversDir.slice(0, -"covers".length)}backups`;

export const listWorks = () => invoke<WorkCard[]>("list_works");
export const getWork = (id: number) => invoke<Work>("get_work", { id });
export const createWork = (new_: NewWork) => invoke<Work>("create_work", { new: new_ });
export const editWork = (id: number, edit: WorkEdit) => invoke<Work>("edit_work", { id, edit });
export const deleteWork = (id: number) => invoke<void>("delete_work", { id });
export const setStatus = (id: number, status: Status) => invoke<Work>("set_status", { id, status });
export const setPassDates = (id: number, passId: number, startedOn: string | null, finishedOn: string | null) =>
  invoke<Work>("set_pass_dates", { id, passId, startedOn, finishedOn });
export const setPassMinutes = (id: number, passId: number, minutes: number | null) => invoke<Work>("set_pass_minutes", { id, passId, minutes });
export const setLink = (id: number, other: number, linked: boolean) => invoke<Work>("set_link", { id, other, linked });
export const startAgain = (id: number) => invoke<Work>("start_again", { id });
export const setProgress = (id: number, done: number) => invoke<Work>("set_progress", { id, done });
export const setTotal = (id: number, total: number | null) => invoke<Work>("set_total", { id, total });
export const setTheatersUntil = (id: number, until: string | null) => invoke<Work>("set_theaters_until", { id, until });
export const setScore = (id: number, score: number | null) => invoke<Work>("set_score", { id, score });
/** Where a part is: its unit, season and number. */
type Place = { unit: PartUnit; season: number; number: number };
export const setPartScore = (id: number, at: Place, score: number | null) => invoke<Work>("set_part_score", { id, at, score });
export const setPartReview = (id: number, at: Place, review: string) => invoke<Work>("set_part_review", { id, at, review });
export const setPartCount = (id: number, unit: PartUnit, season: number, count: number) => invoke<Work>("set_part_count", { id, unit, season, count });
/** Marks these volumes as on the person's shelf, or not. */
export const setOwned = (id: number, numbers: number[], owned: boolean) => invoke<Work>("set_owned", { id, numbers, owned });
/** Follows the volumes of an edition; with `count`, how many of it are out, as the person knows it. 0 forgets that count. */
export const followEdition = (id: number, edition: Edition, count: number | null) => invoke<Work>("follow_edition", { id, edition, count });
/** The Schedules, and the dates the Sources gave between two days, of every work or of one. */
export const getCalendar = (from: string, to: string, workId: number | null = null) => invoke<CalendarDates>("get_calendar", { from, to, workId });
export const addSchedule = (rule: Rule) => invoke<Schedule>("add_schedule", { rule });
export const saveSchedule = (id: number, rule: Rule) => invoke<Schedule>("save_schedule", { id, rule });
export const deleteSchedule = (id: number) => invoke<void>("delete_schedule", { id });
/** Asks where to save the dates as a file for another program. Null when the person gave up. */
export const saveCalendar = (text: string) => invoke<string | null>("save_calendar", { text });
export const listNotes = (workId: number) => invoke<Note[]>("list_notes", { workId });
export const addNote = (workId: number, title: string, body: string) => invoke<Note>("add_note", { workId, title, body });
export const saveNote = (workId: number, id: number, title: string, body: string) => invoke<Note>("save_note", { workId, id, title, body });
/** Stores a photo for a Note and answers the name of its file, for `coverUrl`. Sent as it is: as JSON it would be four times larger. */
export const addPhoto = async (workId: number, photo: Blob) => invoke<string>("add_photo", await photo.arrayBuffer(), { headers: { work: String(workId) } });
/** Answers the Note as it was, for Undo. */
export const deleteNote = (workId: number, id: number) => invoke<Note>("delete_note", { workId, id });
// A Canvas is a Note of no work: the work of its photos is 0.
export const listCanvases = () => invoke<Sheet[]>("list_canvases");
export const openCanvas = (id: number) => invoke<Note>("open_canvas", { id });
export const addCanvas = (title: string, body: string) => invoke<Note>("add_canvas", { title, body });
export const saveCanvas = (id: number, title: string, body: string) => invoke<Note>("save_canvas", { id, title, body });
/** Answers it as it was, for Undo. */
export const deleteCanvas = (id: number) => invoke<Note>("delete_canvas", { id });
export const setReview = (id: number, review: string) => invoke<Work>("set_review", { id, review });

// The ones that open a window of the system answer null when the person gives up.
export const pickCover = (id: number) => invoke<Work | null>("pick_picture", { id, which: "cover" });
export const removeCover = (id: number) => invoke<Work>("remove_picture", { id, which: "cover" });
export const pickBanner = (id: number) => invoke<Work | null>("pick_picture", { id, which: "banner" });
export const removeBanner = (id: number) => invoke<Work>("remove_picture", { id, which: "banner" });

export const setTags = (id: number, tags: string[]) => invoke<Work>("set_tags", { id, tags });
export const listTags = () => invoke<Tag[]>("list_tags");
export const setTagColor = (name: string, color: string | null) => invoke<void>("set_tag_color", { name, color });
export const renameTag = (old: string, new_: string) => invoke<void>("rename_tag", { old, new: new_ });
export const deleteTag = (name: string) => invoke<void>("delete_tag", { name });
export const listFolders = () => invoke<Folder[]>("list_folders");
/** Without `id`, a new one among the works of `type`, or among everything. `works`: all that it holds from now on. Answers its number. */
export const saveFolder = (id: number | null, type: MediaType | null, look: Pick<Folder, "name" | "icon" | "color">, works: number[]) => invoke<number>("save_folder", { id, mediaType: type, look, works });
export const putInFolder = (id: number, workId: number, on: boolean) => invoke<void>("put_in_folder", { id, workId, on });
export const deleteFolder = (id: number) => invoke<void>("delete_folder", { id });
/** The picture is sent as it is, as a photo is. */
export const setFolderCover = (id: number, picture: ArrayBuffer) => invoke<void>("set_folder_cover", picture, { headers: { folder: String(id) } });
export const removeFolderCover = (id: number) => invoke<void>("remove_folder_cover", { id });
export const listCollections = () => invoke<CollectionCard[]>("list_collections");
export const getCollection = (id: number) => invoke<CollectionCard>("get_collection", { id });
export const createCollection = (name: string, description: string) => invoke<number>("create_collection", { name, description });
export const editCollection = (id: number, name: string, description: string) => invoke<void>("edit_collection", { id, name, description });
export const deleteCollection = (id: number) => invoke<void>("delete_collection", { id });
export const addToCollection = (id: number, workId: number) => invoke<void>("add_to_collection", { id, workId });
export const removeFromCollection = (id: number, workId: number) => invoke<void>("remove_from_collection", { id, workId });
/** `index` counts the whole collection, works of types that are off included. */
export const moveInCollection = (id: number, workId: number, index: number) => invoke<void>("move_in_collection", { id, workId, index });
/** The collections a work is in, as [id, name], by name. */
export const collectionsOfWork = (workId: number) => invoke<[number, string][]>("collections_of_work", { workId });
export const journalPage = (types: MediaType[], until: string | null, days: number) => invoke<JournalDay[]>("journal_page", { types, until, days });
export const hideJournalEntry = (workId: number, day: string) => invoke<void>("hide_journal_entry", { workId, day });
export const getStats = (types: MediaType[], period: Period) => invoke<Stats>("get_stats", { types, period });
/** The works of the list with this person, by name. */
export const worksOfPerson = (name: string) => invoke<Credit[]>("works_of_person", { name });
export const getQueue = () => invoke<Queue | null>("get_queue");
export const keepQueue = (queue: Queue) => invoke<void>("keep_queue", { queue });
export const listTopics = () => invoke<string[]>("list_topics");
export const getSettings = () => invoke<Settings>("get_settings");
export const saveSettings = (settings: Settings) => invoke<Settings>("save_settings", { settings });
export const resetTiers = () => invoke<Settings>("reset_tiers");

export const pickBackupFolder = () => invoke<Settings | null>("pick_backup_folder");
export const backupNow = () => invoke<string>("backup_now");
export const exportList = () => invoke<string | null>("export_list");
/** Answers where the list it replaced was saved. */
export const restoreList = () => invoke<string | null>("restore_list");
/** A theme file the person chose: its name and its text. Null when the dialog was closed. */
export const readThemeFile = () => invoke<[string, string] | null>("read_theme_file");
export const saveThemeFile = (name: string, text: string) => invoke<string | null>("save_theme_file", { name, text });
export const openDataFolder = () => invoke<void>("open_data_folder");
/** Saves a copy of the list, then deletes the works of the type. Answers how many there were. */
export const deleteType = (mediaType: MediaType) => invoke<[number, string]>("delete_type", { mediaType });

/** Runs `end` when the person closes the window, which goes away after it ends, unless it called `preventDefault`. */
export const onClose = (end: (event: { preventDefault(): void }) => Promise<void>) => getCurrentWindow().onCloseRequested(end);
/** Runs `then` each time the check at open has written into the works. */
export const onChecked = (then: () => void) => listen("checked", then);

export const sourcesState = () => invoke<SourceState[]>("sources_state");
/** Tests the key with one call. A refused key rejects with a sentence; the key is never sent back. */
export const saveKey = (source: string, key: string) => invoke<Saved>("save_key", { source, key });
/** Asks for a file with keys and saves each. Null when the person cancelled. */
export const importKeys = () => invoke<KeyRead[] | null>("import_keys");
/** Asks for the files of other services, reads them on this computer and starts to look for their works. Null when the person cancelled. */
export const importPick = () => invoke<ImportState | null>("import_pick");
/** The same from an Audiobookshelf server. The address and the key are kept nowhere. */
export const importServer = (address: string, key: string) => invoke<ImportState | null>("import_server", { address, key });
/** Null when no import is open. */
export const importState = () => invoke<ImportState | null>("import_state");
/** Rejects while the search goes on. */
export const importRows = () => invoke<ImportLine[]>("import_rows");
export const importStop = () => invoke<void>("import_stop");
/** Looks for the works not looked for yet. */
export const importAgain = () => invoke<ImportState | null>("import_again");
export const importClose = () => invoke<void>("import_close");
/** Saves a copy of the list, then writes: one pick for each row, in their order. */
export const importWrite = (picks: ImportPick[], options: ImportOptions) => invoke<ImportReport>("import_write", { picks, options });
export const removeKey = (source: string) => invoke<void>("remove_key", { source });
export const catalogsState = () => invoke<CatalogState[]>("catalogs_state");
/** Rejects with a sentence when the Source is off, the disk is short or the Catalog is already being downloaded. */
export const downloadCatalog = (id: string) => invoke<CatalogState[]>("download_catalog", { id });
export const cancelCatalog = (id: string) => invoke<CatalogState[]>("cancel_catalog", { id });
export const deleteCatalog = (id: string) => invoke<CatalogState[]>("delete_catalog", { id });
/** Only https links open. */
export const openLink = (url: string) => invoke<void>("open_link", { url });

/** Asks the Catalog, then the first ready Source of the type, passing over those in `skip` (an earlier answer's `asked`). Blank text is refused; `source` is null when no Source of the type is ready. */
export const searchSources = (mediaType: MediaType, text: string, skip: string[] = []) => invoke<SearchReply>("search_sources", { mediaType, text, skip });
/** One more page (from 1) of what a live Source answered to the same text. Only it is asked; `found` and `in_list` are of that page. */
export const searchMore = (mediaType: MediaType, text: string, source: string, page: number) => invoke<SearchReply>("search_more", { mediaType, text, source, page });
/** One page (from 1) of the popular works of a type. `source`: null for the first page, where Rust picks the first ready Source or a Catalog; then the one that gave the first page, and only it is asked. */
export const discover = (mediaType: MediaType, source: string | null, page: number, filter: Partial<Narrow> = {}) => invoke<DiscoverReply>("discover", { mediaType, source, page, filter });
/** What may be suggested of a type. The Sources are asked once a day, or now with `again`, by the codes of the `liked` works and by the `topics` that each has a word for. */
export const suggested = (mediaType: MediaType, liked: number[], topics: string[], again = false) => invoke<Suggested>("suggested", { mediaType, liked, topics, again });
/** What is new of a type, asked once a day, or now with `again`. */
export const releases = (mediaType: MediaType, again = false) => invoke<Releases>("releases", { mediaType, again });
/** What comes out of a type from one day to another, in the list or not, asked once a day, or now with `again`. */
export const released = (mediaType: MediaType, from: string, to: string, again = false) => invoke<Released>("released", { mediaType, from, to, again });
/** What the cinemas of a city of Brazil showed lately, asked once a day, or now with `again`. Without a city, only which cities there are. */
export const cinemas = (city: string | null, again = false) => invoke<Playing>("cinemas", { city, again });
// The cinemas that the person writes. Each change answers with all of them.
export const listOwnCinemas = () => invoke<OwnCinema[]>("list_own_cinemas");
/** In the country and the city that are looked at. */
export const addOwnCinema = (name: string) => invoke<OwnCinema[]>("add_own_cinema", { name });
export const renameOwnCinema = (id: number, name: string) => invoke<OwnCinema[]>("rename_own_cinema", { id, name });
export const deleteOwnCinema = (id: number) => invoke<OwnCinema[]>("delete_own_cinema", { id });
/** A movie that comes back loses a last day that went by. */
export const showInOwnCinema = (id: number, workId: number, on: boolean) => invoke<OwnCinema[]>("show_in_own_cinema", { id, workId, on });
/** The works of the season that `day` is in. */
export const season = (mediaType: MediaType, day: string, again = false) => invoke<Released>("season", { mediaType, day, again });
export const hideWork = (found: Found) => invoke<void>("hide_work", { found });
export const unhideWork = (source: string, code: string) => invoke<void>("unhide_work", { source, code });
export const listHidden = () => invoke<Found[]>("list_hidden");
export const listNews = () => invoke<News[]>("list_news");
export const closeNews = (id: number) => invoke<void>("close_news", { id });
/** The up to 5,000 works of a type with the most votes in its Catalog (`titles` of a DiscoverReply), the best known first. Nothing leaves this computer. */
export const bestKnown = (mediaType: MediaType) => invoke<Found[]>("best_known", { mediaType });
/** Every code of every work in the list, as [source, code, work id]. */
export const listCodes = () => invoke<[string, string, number][]>("list_codes");
/** All that the page of a result shows: it asks the same Sources as adding it, and writes nothing in the list. */
export const previewFromSource = (mediaType: MediaType, source: string, code: string) => invoke<Preview>("preview_from_source", { mediaType, source, code });
/** Adds a result as a Planned work; every other ready Source of the type fills the gaps, but none is asked again for the result whose page is open. A work already in the list answers with `existing`. */
export const addFromSource = (mediaType: MediaType, source: string, code: string) => invoke<Added>("add_from_source", { mediaType, source, code });
/** Brings a work up to date from its Source and answers what changed; `null` when it was synced a moment ago. */
export const syncWork = (id: number) => invoke<string | null>("sync_work", { id });
/** Downloads a result's thumbnail into `<data>/search` and answers its file name, for `thumbUrl`. */
export const searchThumb = (source: string, url: string) => invoke<string>("search_thumb", { source, url });
/** The same for a Catalog result, which has no address: a ready Source is asked by its code. Null when none gives a picture. */
export const catalogThumb = (mediaType: MediaType, source: string, code: string) => invoke<string | null>("catalog_thumb", { mediaType, source, code });
/** The addresses of the pictures of these results of a Catalog, by code, when a Source gives them all in one call. The others come from `catalogThumb`. */
export const catalogPictures = (mediaType: MediaType, source: string, codes: string[]) => invoke<Record<string, string>>("catalog_pictures", { mediaType, source, codes });
