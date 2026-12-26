use std::collections::HashMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::calendar::{self, Calendar, Rule, Schedule};
use crate::discover::{self, Releases, Suggested};
use crate::news::{self, News};
use crate::people;
use crate::settings::{self, Settings};
use crate::journal::{self, Day};
use crate::stats::{self, Period, Stats};
use crate::works::{self, MediaType, NewWork, Picture, Status, Work, WorkCard, WorkEdit};
use crate::cinemas::{self, Playing};
use crate::collections::{self, CollectionCard};
use crate::folders::{self, Folder, Look};
use crate::own_cinemas::{self, OwnCinema};
use crate::tags::{self, Tag};
use std::sync::Arc;

use tauri_plugin_opener::OpenerExt;

use crate::catalog::{self, CatalogError, CatalogState, Catalogs, CATALOGS};
use crate::import::job::ImportState;
use crate::net::{Fetch, NetError};
use crate::canvas::{self, Sheet};
use crate::notes::{self, Note};
use crate::parts::{self, PartUnit, Place};
use crate::found::Found;
use crate::released::{self, Released};
use crate::sources::dated;
use crate::sources::lists::Filter;
use crate::sources::order::{self, Added, Asked, CatalogTurn, DiscoverReply, Gathered, Preview, SearchReply};
use crate::sources::{self, Saved, SourceState};
use crate::sync::SyncError;
use crate::vault::Vault;
use crate::{backup, check, covers, db, import, sync};

/// The connection, or the sentence that says why the list could not be opened.
pub struct AppState {
    pub data_dir: PathBuf,
    pub conn: Mutex<Result<Connection, String>>,
    pub backup_problem: Option<String>,
    pub fetch: Arc<dyn Fetch>,
    pub vault: Arc<dyn Vault>,
    pub catalogs: Arc<Catalogs>,
    /// When each work was last synced by the person, for the 10-second rule.
    pub synced: Mutex<HashMap<i64, Instant>>,
    pub seen: Mutex<Option<Seen>>,
    /// How many times the list was restored: an answer asked for before is of another list.
    pub restores: AtomicU32,
    /// Of each type, whether what comes out is being asked: who comes after waits, and finds the answers kept.
    pub asking: [tauri::async_runtime::Mutex<()>; MediaType::ALL.len()],
    /// The import that is open. Closing the app forgets it.
    pub import: Mutex<Option<import::job::Session>>,
}

#[derive(Serialize)]
pub struct Boot {
    problem: Option<String>,
    backup_problem: Option<String>,
    covers_dir: String,
    version: String,
}

pub(crate) fn text(e: impl Display) -> String {
    e.to_string()
}

pub(crate) fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// A panic in one command must not lock the person out of the list for good.
pub(crate) fn locked<T>(conn: &Mutex<Result<Connection, String>>, f: impl FnOnce(&mut Connection) -> Result<T, String>) -> Result<T, String> {
    let mut guard = conn.lock().unwrap_or_else(|e| e.into_inner());
    match &mut *guard {
        Ok(conn) => f(conn),
        Err(problem) => Err(problem.clone()),
    }
}

fn with<T>(state: &AppState, f: impl FnOnce(&mut Connection) -> Result<T, String>) -> Result<T, String> {
    locked(&state.conn, f)
}

/// Answers every change with the work as it is now.
fn changed(conn: &Connection, id: i64, result: Result<(), works::Error>) -> Result<Work, String> {
    result.and_then(|()| works::get(conn, id)).map_err(text)
}

/// The sentence for the screen when the list file cannot be opened. Nothing in the folder is touched.
pub fn open_problem(err: &db::OpenError, data_dir: &Path) -> String {
    let file = data_dir.join(db::FILE);
    let backups = data_dir.join("backups");
    // Only a damaged file is replaced by a backup: any other file is the newest copy of the list.
    let way_out = match err {
        db::OpenError::Newer { .. } => "Update MyLarpList to open it, and leave the file where it is.".to_owned(),
        db::OpenError::Damaged(_) => format!(
            "To recover, move that file to another folder, open MyLarpList again and restore a backup. Automatic copies are in the backup folder you chose or, by default, in {}.",
            backups.display()
        ),
        // The copy before an update always goes to <data>/backups, whatever folder the person chose.
        db::OpenError::Backup(_) => format!("Free some space on the disk, or check that the folder {} can be written to, then open MyLarpList again.", backups.display()),
        db::OpenError::Io(_) | db::OpenError::Sql(_) => "Close any other program that uses that file, then open MyLarpList again.".to_owned(),
    };
    format!("{err} The file is {}. {way_out}", file.display())
}

/// Only `pick_backup_folder` changes the folder, so whatever the screen sends is ignored.
pub fn save_keeping_folder(conn: &Connection, mut sent: Settings) -> Result<Settings, String> {
    sent.backup_folder = settings::load(conn).map_err(text)?.backup_folder;
    settings::save(conn, &sent).map_err(text)?;
    settings::load(conn).map_err(text)
}

/// What the Sources card shows: every Catalog, sized for the cast option as it is now.
fn states_of(catalogs: &Catalogs, s: &Settings) -> Vec<CatalogState> {
    catalogs.state(s.imdb_cast)
}

/// Download and Update ask for the cast only for IMDb, and only when the settings say so.
pub fn download_cast(s: &Settings, id: &str) -> bool {
    s.imdb_cast && id == "imdb"
}

/// Queues the Catalog. The cast is only for IMDb, and only when the person asked for it in the settings.
pub fn download_catalog_of(catalogs: &Arc<Catalogs>, f: Arc<dyn Fetch>, s: &Settings, id: &str) -> Result<Vec<CatalogState>, String> {
    let def = catalog::def(id).ok_or("That Catalog does not exist.")?;
    if s.sources_off.iter().any(|o| o == id) {
        return Err(text(CatalogError::Off(catalog::site_name(def))));
    }
    catalogs.start(f, id, download_cast(s, id)).map_err(text)?;
    Ok(states_of(catalogs, s))
}

/// A Source that is off gets no call: its Catalog's job stops.
pub fn cancel_for_off_sources(catalogs: &Catalogs, s: &Settings) {
    for def in CATALOGS.iter().filter(|d| s.sources_off.iter().any(|o| o == d.id)) {
        catalogs.cancel(def.id);
    }
}

/// Restores the list from `zip` and drops the TMDB sections it brought back past 180 days, as an opening does.
/// Then stops the Catalog job of a Source the restored settings turn off, as `save_settings` does.
pub fn restore_from(state: &AppState, zip: &Path) -> Result<PathBuf, String> {
    let (copy, s) = with(state, |c| {
        let copy = backup::restore(c, &state.data_dir, zip, now()).map_err(text)?;
        // The list is restored by now: a purge that fails waits for the next opening, as at open.
        let _ = works::purge_tmdb_extras(c, now().date());
        // What Discover kept names works by their number in the list from before.
        state.restores.fetch_add(1, Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(state.data_dir.join("discover"));
        Ok((copy, settings::load(c)))
    })?;
    forget_seen(state);
    // What it found names works of the list from before.
    import::job::close(state);
    if let Ok(s) = s {
        cancel_for_off_sources(&state.catalogs, &s);
    }
    Ok(copy)
}

/// Catalog file work waits while a Catalog is swapped or deleted, so it runs off the async thread, like the Catalog search.
async fn off_thread<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| "Something went wrong. Try again.".to_owned())?
}

/// Imports the file, sets it, then deletes the old one. A failure leaves no new file behind.
pub fn set_picture_from_file(conn: &mut Connection, data_dir: &Path, id: i64, which: Picture, source: &Path, now: chrono::NaiveDateTime) -> Result<Work, String> {
    let name = covers::import(data_dir, id, source, now).map_err(text)?;
    match works::set_picture(conn, id, which, Some(&name), now) {
        Ok(old) => {
            if let Some(old) = old {
                covers::remove(data_dir, &old);
            }
            works::get(conn, id).map_err(text)
        }
        Err(e) => {
            covers::remove(data_dir, &name);
            Err(text(e))
        }
    }
}

pub fn remove_picture_of(conn: &mut Connection, data_dir: &Path, id: i64, which: Picture, now: chrono::NaiveDateTime) -> Result<Work, String> {
    if let Some(old) = works::set_picture(conn, id, which, None, now).map_err(text)? {
        covers::remove(data_dir, &old);
    }
    works::get(conn, id).map_err(text)
}

/// The files of the pictures go after the row, so a failed delete never loses one.
pub fn delete_work_and_cover(conn: &mut Connection, data_dir: &Path, id: i64) -> Result<(), String> {
    // A row that cannot be read as a whole must still be deletable.
    let pictures = works::get(conn, id).map(|w| [w.cover, w.banner]).unwrap_or_default();
    works::delete(conn, id).map_err(text)?;
    for name in pictures.into_iter().flatten() {
        covers::remove(data_dir, &name);
    }
    Ok(())
}

/// Saves a copy of the whole list, then deletes the works of the type and their cover files. Answers how many there were and where the copy is.
pub fn delete_type_of(conn: &mut Connection, data_dir: &Path, media_type: works::MediaType, now: chrono::NaiveDateTime) -> Result<(usize, String), String> {
    let kind = works::to_text(&media_type);
    let n: i64 = conn.query_row("SELECT count(*) FROM work WHERE media_type = ?1", [&kind], |r| r.get(0)).map_err(text)?;
    let copy = backup::unused_name(&data_dir.join("backups"), &format!("before-delete-{kind}-{}", now.date()));
    backup::write_zip(conn, data_dir, &copy).map_err(text)?;
    for name in works::delete_type(conn, media_type).map_err(text)? {
        covers::remove(data_dir, &name);
    }
    Ok((n as usize, copy.display().to_string()))
}

fn picked(path: Option<tauri_plugin_dialog::FilePath>) -> Result<Option<PathBuf>, String> {
    path.map(|p| p.into_path().map_err(|_| "The chosen location could not be used.".to_owned())).transpose()
}

#[tauri::command]
pub async fn boot(state: State<'_, AppState>) -> Result<Boot, String> {
    let problem = state.conn.lock().unwrap_or_else(|e| e.into_inner()).as_ref().err().cloned();
    let covers_dir = std::path::absolute(state.data_dir.join("covers")).unwrap_or_else(|_| state.data_dir.join("covers"));
    Ok(Boot { problem, backup_problem: state.backup_problem.clone(), covers_dir: covers_dir.display().to_string(), version: env!("CARGO_PKG_VERSION").to_owned() })
}

#[tauri::command]
pub async fn list_works(state: State<'_, AppState>) -> Result<Vec<WorkCard>, String> {
    with(&state, |c| works::list(c).map_err(text))
}

#[tauri::command]
pub async fn get_work(state: State<'_, AppState>, id: i64) -> Result<Work, String> {
    with(&state, |c| works::get(c, id).map_err(text))
}

#[tauri::command]
pub async fn create_work(state: State<'_, AppState>, new: NewWork) -> Result<Work, String> {
    with(&state, |c| {
        let id = works::create(c, &new, now()).map_err(text)?;
        works::get(c, id).map_err(text)
    })
}

#[tauri::command]
pub async fn edit_work(state: State<'_, AppState>, id: i64, edit: WorkEdit) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::edit(c, id, &edit, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn delete_work(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| delete_work_and_cover(c, &state.data_dir, id))
}

#[tauri::command]
pub async fn set_status(state: State<'_, AppState>, id: i64, status: Status) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_status(c, id, status, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_pass_dates(state: State<'_, AppState>, id: i64, pass_id: i64, started_on: Option<NaiveDate>, finished_on: Option<NaiveDate>) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_pass_dates(c, id, pass_id, started_on, finished_on, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_pass_minutes(state: State<'_, AppState>, id: i64, pass_id: i64, minutes: Option<u32>) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_pass_minutes(c, id, pass_id, minutes, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_link(state: State<'_, AppState>, id: i64, other: i64, linked: bool) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_link(c, id, other, linked, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn start_again(state: State<'_, AppState>, id: i64) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::start_again(c, id, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_progress(state: State<'_, AppState>, id: i64, done: u32) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_progress(c, id, done, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_total(state: State<'_, AppState>, id: i64, total: Option<u32>) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_total(c, id, total, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_score(state: State<'_, AppState>, id: i64, score: Option<u8>) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_score(c, id, score, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_review(state: State<'_, AppState>, id: i64, review: String) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_review(c, id, &review, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_part_score(state: State<'_, AppState>, id: i64, at: Place, score: Option<u8>) -> Result<Work, String> {
    with(&state, |c| {
        let r = parts::set_score(c, id, at, score, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_part_review(state: State<'_, AppState>, id: i64, at: Place, review: String) -> Result<Work, String> {
    with(&state, |c| {
        let r = parts::set_review(c, id, at, &review, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_part_count(state: State<'_, AppState>, id: i64, unit: PartUnit, season: u32, count: u32) -> Result<Work, String> {
    with(&state, |c| {
        let r = parts::set_count(c, id, unit, season, count, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn set_owned(state: State<'_, AppState>, id: i64, numbers: Vec<u32>, owned: bool) -> Result<Work, String> {
    with(&state, |c| {
        let r = parts::set_owned(c, id, &numbers, owned, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn follow_edition(state: State<'_, AppState>, id: i64, edition: parts::Edition, count: Option<u32>) -> Result<Work, String> {
    with(&state, |c| {
        let r = parts::follow(c, id, edition, count, now());
        changed(c, id, r)
    })
}

/// The Schedules, and the dates the Sources gave between two days, of every work or of one.
#[tauri::command]
pub async fn get_calendar(state: State<'_, AppState>, from: NaiveDate, to: NaiveDate, work_id: Option<i64>) -> Result<Calendar, String> {
    with(&state, |c| calendar::read(c, from, to, work_id).map_err(text))
}

#[tauri::command]
pub async fn set_theaters_until(state: State<'_, AppState>, id: i64, until: Option<NaiveDate>) -> Result<Work, String> {
    with(&state, |c| {
        let r = calendar::set_theaters_until(c, id, until, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn add_schedule(state: State<'_, AppState>, rule: Rule) -> Result<Schedule, String> {
    with(&state, |c| calendar::add(c, &rule, now()).map_err(text))
}

#[tauri::command]
pub async fn save_schedule(state: State<'_, AppState>, id: i64, rule: Rule) -> Result<Schedule, String> {
    with(&state, |c| calendar::save(c, id, &rule, now()).map_err(text))
}

#[tauri::command]
pub async fn delete_schedule(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| calendar::delete(c, id).map_err(text))
}

#[tauri::command]
pub async fn list_notes(state: State<'_, AppState>, work_id: i64) -> Result<Vec<Note>, String> {
    with(&state, |c| notes::list(c, work_id).map_err(text))
}

#[tauri::command]
pub async fn add_note(state: State<'_, AppState>, work_id: i64, title: String, body: String) -> Result<Note, String> {
    with(&state, |c| notes::add(c, work_id, &title, &body, now()).map_err(text))
}

/// Saves a photo for a Note, or for a Canvas with 0 for the work, sent as its bytes with the work in a header, and answers the name of its file.
#[tauri::command]
pub async fn add_photo(state: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let work = request.headers().get("work").and_then(|h| h.to_str().ok()).and_then(|h| h.parse::<i64>().ok());
    let (tauri::ipc::InvokeBody::Raw(bytes), Some(work)) = (request.body(), work) else { return Err("The photo could not be read.".into()) };
    covers::save_photo(&state.data_dir, work, bytes, now()).map_err(text)
}

#[tauri::command]
pub async fn save_note(state: State<'_, AppState>, work_id: i64, id: i64, title: String, body: String) -> Result<Note, String> {
    with(&state, |c| notes::save(c, work_id, id, &title, &body, now()).map_err(text))
}

#[tauri::command]
pub async fn delete_note(state: State<'_, AppState>, work_id: i64, id: i64) -> Result<Note, String> {
    with(&state, |c| notes::delete(c, work_id, id, now()).map_err(text))
}

#[tauri::command]
pub async fn list_canvases(state: State<'_, AppState>) -> Result<Vec<Sheet>, String> {
    with(&state, |c| canvas::list(c).map_err(text))
}

#[tauri::command]
pub async fn open_canvas(state: State<'_, AppState>, id: i64) -> Result<Note, String> {
    with(&state, |c| canvas::open(c, id).map_err(text))
}

#[tauri::command]
pub async fn add_canvas(state: State<'_, AppState>, title: String, body: String) -> Result<Note, String> {
    with(&state, |c| canvas::add(c, &title, &body, now()).map_err(text))
}

#[tauri::command]
pub async fn save_canvas(state: State<'_, AppState>, id: i64, title: String, body: String) -> Result<Note, String> {
    with(&state, |c| canvas::save(c, id, &title, &body, now()).map_err(text))
}

#[tauri::command]
pub async fn delete_canvas(state: State<'_, AppState>, id: i64) -> Result<Note, String> {
    with(&state, |c| canvas::delete(c, id).map_err(text))
}

#[tauri::command]
pub async fn journal_page(state: State<'_, AppState>, types: Vec<MediaType>, until: Option<NaiveDate>, days: usize) -> Result<Vec<Day>, String> {
    with(&state, |c| journal::page(c, &types, until, days).map_err(text))
}

#[tauri::command]
pub async fn get_stats(state: State<'_, AppState>, types: Vec<MediaType>, period: Period) -> Result<Stats, String> {
    with(&state, |c| stats::compute(c, &types, period, now().date()).map_err(text))
}

#[tauri::command]
pub async fn hide_journal_entry(state: State<'_, AppState>, work_id: i64, day: NaiveDate) -> Result<(), String> {
    with(&state, |c| journal::hide(c, work_id, day).map_err(text))
}

#[tauri::command]
pub async fn pick_picture(app: AppHandle, state: State<'_, AppState>, id: i64, which: Picture) -> Result<Option<Work>, String> {
    // The lock is taken only after the dialog closes.
    let mut dialog = app.dialog().file().add_filter("Images", &["png", "jpg", "jpeg", "webp"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(source) = picked(dialog.blocking_pick_file())? else { return Ok(None) };
    with(&state, |c| set_picture_from_file(c, &state.data_dir, id, which, &source, now())).map(Some)
}

#[tauri::command]
pub async fn remove_picture(state: State<'_, AppState>, id: i64, which: Picture) -> Result<Work, String> {
    with(&state, |c| remove_picture_of(c, &state.data_dir, id, which, now()))
}

#[tauri::command]
pub async fn set_tags(state: State<'_, AppState>, id: i64, tags: Vec<String>) -> Result<Work, String> {
    with(&state, |c| {
        let r = works::set_tags(c, id, &tags, now());
        changed(c, id, r)
    })
}

#[tauri::command]
pub async fn list_tags(state: State<'_, AppState>) -> Result<Vec<Tag>, String> {
    with(&state, |c| tags::all(c).map_err(text))
}

#[tauri::command]
pub async fn set_tag_color(state: State<'_, AppState>, name: String, color: Option<String>) -> Result<(), String> {
    with(&state, |c| tags::set_color(c, &name, color.as_deref()).map_err(text))
}

#[tauri::command]
pub async fn rename_tag(state: State<'_, AppState>, old: String, new: String) -> Result<(), String> {
    with(&state, |c| tags::rename(c, &old, &new).map_err(text))
}

#[tauri::command]
pub async fn delete_tag(state: State<'_, AppState>, name: String) -> Result<(), String> {
    with(&state, |c| tags::delete(c, &name).map_err(text))
}

#[tauri::command]
pub async fn list_collections(state: State<'_, AppState>) -> Result<Vec<CollectionCard>, String> {
    with(&state, |c| collections::list(c).map_err(text))
}

#[tauri::command]
pub async fn get_collection(state: State<'_, AppState>, id: i64) -> Result<CollectionCard, String> {
    with(&state, |c| collections::get(c, id).map_err(text))
}

#[tauri::command]
pub async fn create_collection(state: State<'_, AppState>, name: String, description: String) -> Result<i64, String> {
    with(&state, |c| collections::create(c, &name, &description, now()).map_err(text))
}

#[tauri::command]
pub async fn edit_collection(state: State<'_, AppState>, id: i64, name: String, description: String) -> Result<(), String> {
    with(&state, |c| collections::edit(c, id, &name, &description).map_err(text))
}

#[tauri::command]
pub async fn delete_collection(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| collections::delete(c, id).map_err(text))
}

#[tauri::command]
pub async fn add_to_collection(state: State<'_, AppState>, id: i64, work_id: i64) -> Result<(), String> {
    with(&state, |c| collections::add(c, id, work_id).map_err(text))
}

#[tauri::command]
pub async fn remove_from_collection(state: State<'_, AppState>, id: i64, work_id: i64) -> Result<(), String> {
    with(&state, |c| collections::remove(c, id, work_id).map_err(text))
}

#[tauri::command]
pub async fn move_in_collection(state: State<'_, AppState>, id: i64, work_id: i64, index: usize) -> Result<(), String> {
    with(&state, |c| collections::move_to(c, id, work_id, index).map_err(text))
}

#[tauri::command]
pub async fn collections_of_work(state: State<'_, AppState>, work_id: i64) -> Result<Vec<(i64, String)>, String> {
    with(&state, |c| collections::of_work(c, work_id).map_err(text))
}

#[tauri::command]
pub async fn list_topics(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    with(&state, |c| works::all_topics(c).map_err(text))
}

#[tauri::command]
pub async fn delete_type(state: State<'_, AppState>, media_type: MediaType) -> Result<(usize, String), String> {
    with(&state, |c| delete_type_of(c, &state.data_dir, media_type, now()))
}

#[tauri::command]
pub async fn open_data_folder(state: State<'_, AppState>) -> Result<(), String> {
    let folder = std::path::absolute(&state.data_dir).unwrap_or_else(|_| state.data_dir.clone());
    // Explorer answers 1 even when it worked, so only a program that did not start is a failure.
    std::process::Command::new("explorer").arg(folder).status().map(|_| ()).map_err(|_| "The data folder could not be opened.".to_owned())
}

#[tauri::command]
pub async fn sources_state(state: State<'_, AppState>) -> Result<Vec<SourceState>, String> {
    with(&state, |c| {
        let off = settings::load(c).map_err(text)?.sources_off;
        sources::sources_state(c, state.vault.as_ref(), &off).map_err(text)
    })
}

// The list is locked only before and after the test call, never during it.
async fn try_key(state: &AppState, source: &str, key: &str) -> Result<Saved, String> {
    let (id, key) = with(state, |c| sources::begin_key_test(c, source, key, now()).map_err(text))?;
    // The call can wait 30 s: it runs on a thread of its own, so no command thread is held.
    let (fetch, sent) = (state.fetch.clone(), key.clone());
    let result = tauri::async_runtime::spawn_blocking(move || sources::run_key_test(fetch.as_ref(), id, &sent)).await.map_err(|_| "The key could not be tested.".to_owned())?;
    with(state, |c| sources::finish_key_test(c, state.vault.as_ref(), id, &key, now(), result).map_err(text))
}

/// The site answered, so the app is online: the works get what the new key brings now, and not at the next opening.
fn after_keys(app: AppHandle, state: &AppState, works_now: bool) {
    forget_seen(state);
    if works_now && check::wanted(&state.conn, false) {
        check::start(app);
    }
}

#[tauri::command]
pub async fn save_key(app: AppHandle, state: State<'_, AppState>, source: String, key: String) -> Result<Saved, String> {
    let saved = try_key(&state, &source, &key).await;
    after_keys(app, &state, matches!(saved, Ok(Saved::Ok)));
    saved
}

/// What came of one key of a file. Never the key.
#[derive(Debug, Serialize)]
pub struct KeyRead {
    source: &'static str,
    saved: Option<Saved>,
    problem: Option<String>,
}

/// Asks for a text file with keys, such as a `.env`, and tests and saves each as `save_key` does. Nothing when the person cancelled. The file stays as it is.
#[tauri::command]
pub async fn import_keys(app: AppHandle, state: State<'_, AppState>) -> Result<Option<Vec<KeyRead>>, String> {
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = picked(dialog.blocking_pick_file())? else { return Ok(None) };
    let mut read = vec![];
    for (source, key) in sources::read_keys(&read_small_text(&path, "a file with keys")?) {
        let (saved, problem) = match try_key(&state, source, &key).await {
            Ok(saved) => (Some(saved), None),
            Err(problem) => (None, Some(problem)),
        };
        read.push(KeyRead { source, saved, problem });
    }
    after_keys(app, &state, read.iter().any(|k| k.saved == Some(Saved::Ok)));
    Ok(Some(read))
}

/// Asks for the files of other services, reads them on this computer and starts to look for their works. Nothing when the person cancelled.
#[tauri::command]
pub async fn import_pick(app: AppHandle, state: State<'_, AppState>) -> Result<Option<ImportState>, String> {
    let mut dialog = app.dialog().file().add_filter("Exports", &["zip", "csv", "xml", "gz", "json", "opml"]).add_filter("All files", &["*"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(paths) = dialog.blocking_pick_files() else { return Ok(None) };
    let paths = paths.into_iter().filter_map(|p| picked(Some(p)).transpose()).collect::<Result<Vec<_>, _>>()?;
    let told = off_thread(move || import::read::files(&paths, now().date()).map_err(text)).await?;
    Ok(begin_import(app.clone(), &state, told))
}

/// Reads an Audiobookshelf server. The address and the key are used now and kept nowhere.
#[tauri::command]
pub async fn import_server(app: AppHandle, state: State<'_, AppState>, address: String, key: String) -> Result<Option<ImportState>, String> {
    let fetch = state.fetch.clone();
    let told = off_thread(move || import::audiobookshelf::read(fetch.as_ref(), &address, &key).and_then(|told| told.settled(now().date()).ok_or(NetError::Said("You have not listened to anything on that server yet."))).map_err(text)).await?;
    Ok(begin_import(app.clone(), &state, told))
}

fn begin_import(app: AppHandle, state: &AppState, told: import::Told) -> Option<ImportState> {
    import::job::begin(state, told);
    import::job::look(app);
    import::job::view(state)
}

#[tauri::command]
pub async fn import_state(state: State<'_, AppState>) -> Result<Option<ImportState>, String> {
    Ok(import::job::view(&state))
}

#[tauri::command]
pub async fn import_rows(state: State<'_, AppState>) -> Result<Vec<import::job::Line>, String> {
    import::job::lines(&state)
}

#[tauri::command]
pub async fn import_stop(state: State<'_, AppState>) -> Result<(), String> {
    import::job::stop(&state);
    Ok(())
}

/// Looks again for the works that were not looked for: the search was stopped, or a Source failed.
#[tauri::command]
pub async fn import_again(app: AppHandle, state: State<'_, AppState>) -> Result<Option<ImportState>, String> {
    import::job::look(app.clone());
    Ok(import::job::view(&state))
}

#[tauri::command]
pub async fn import_close(state: State<'_, AppState>) -> Result<(), String> {
    import::job::close(&state);
    Ok(())
}

/// Writes what the person chose, after a copy of the list. The check in the background then brings the covers and the rest.
#[tauri::command]
pub async fn import_write(app: AppHandle, picks: Vec<import::write::Pick>, options: import::write::Options) -> Result<import::job::Wrote, String> {
    let writer = app.clone();
    let wrote = off_thread(move || import::job::write(&writer.state::<AppState>(), &picks, &options, now())).await?;
    after_keys(app.clone(), &app.state::<AppState>(), true);
    Ok(wrote)
}

// As with the key, the list is locked only to plan and to write, never while the Catalog is read or a Source is called.
// The Catalog's turn and its answer are decided in `order`, so the tests run the same decisions.
// `skip`: the Sources the earlier answers for the same text and type already asked (their `asked`), so that this one asks the next ready Source.
#[tauri::command]
pub async fn search_sources(state: State<'_, AppState>, media_type: MediaType, text: String, skip: Vec<String>) -> Result<SearchReply, String> {
    let query = text.trim().to_owned();
    if query.is_empty() {
        return Err("Type what to search for.".to_owned());
    }
    let s = with(&state, |c| settings::load(c).map_err(self::text))?;
    let (catalogs, q) = (state.catalogs.clone(), query.clone());
    let (s, skip, turn) = tauri::async_runtime::spawn_blocking(move || {
        let turn = order::search_catalog(&s, &catalogs, media_type, &q, &skip);
        (s, skip, turn)
    })
    .await
    .map_err(|_| "The search could not be finished.".to_owned())?;
    let (before, none_ready) = match turn {
        CatalogTurn::Found(def, hits) => return with(&state, |c| order::finish_catalog_search(c, def, hits).map_err(self::text)),
        CatalogTurn::Live(before, none_ready) => (before, none_ready),
    };
    match with(&state, |c| order::plan_search(c, state.vault.as_ref(), &s, media_type, now().date(), &skip).map_err(self::text))? {
        Some(asked) => search_live(&state, &s, before, asked, media_type, query, 1).await,
        None => none_ready.map_err(self::text),
    }
}

/// One more page of what a live Source answered to the same text: only it is asked. `page` counts from 1.
#[tauri::command]
pub async fn search_more(state: State<'_, AppState>, media_type: MediaType, text: String, source: String, page: u32) -> Result<SearchReply, String> {
    let (s, asked) = with(&state, |c| {
        let s = settings::load(c).map_err(self::text)?;
        let asked = order::plan_more(c, state.vault.as_ref(), &s, media_type, &source, now().date()).map_err(self::text)?;
        Ok((s, asked))
    })?;
    let reply = search_live(&state, &s, vec![], asked, media_type, text, page).await?;
    // There is no other Source to go on to: the page just did not come.
    reply.problem.clone().map_or(Ok(reply), Err)
}

/// Asks a ready Source for a page, with no lock, and then reads in the list which of its works are there. `before`: what the search asked until then.
async fn search_live(state: &AppState, s: &Settings, before: Vec<String>, asked: Asked, t: MediaType, query: String, page: u32) -> Result<SearchReply, String> {
    let (fetch, adult) = (state.fetch.clone(), s.show_adult);
    let (asked, result) = tauri::async_runtime::spawn_blocking(move || {
        let result = order::run_search(fetch.as_ref(), &asked, t, &query, page, adult);
        (asked, result)
    })
    .await
    .map_err(|_| "The search could not be finished.".to_owned())?;
    with(state, |c| {
        let anime_on = order::hides_anime(c, state.vault.as_ref(), s).map_err(text)?;
        order::finish_search(c, before, &asked, result, anime_on, now()).map_err(text)
    })
}

/// One page (from 1) of the works of a type, the best known first, or narrowed to what `filter` says. `source`: none for the first page, and who gave it for the next ones.
#[tauri::command]
pub async fn discover(state: State<'_, AppState>, media_type: MediaType, source: Option<String>, page: u32, filter: Filter) -> Result<DiscoverReply, String> {
    const FAILED: &str = "The list of works could not be read.";
    let mut s = with(&state, |c| settings::load(c).map_err(text))?;
    let (narrowed, first) = (filter != Filter::default(), source.is_none());
    let mut came = None;
    if narrowed && first {
        // The Catalog's turn comes first: then nothing leaves this computer.
        let (catalogs, filter) = (state.catalogs.clone(), filter.clone());
        (s, came) = blocking(FAILED, move || {
            let reply = order::by_catalog(&s, &catalogs, media_type, &filter);
            (s, reply.map(|reply| (reply, None)))
        })
        .await?;
    }
    let (reply, failed) = match came {
        Some(came) => came,
        None => {
            let wanted = filter.wanted().map_err(text)?;
            let asked = with(&state, |c| order::plan_popular(c, state.vault.as_ref(), &s, media_type, source.as_deref(), wanted.as_ref(), now().date()).map_err(text))?;
            let (fetch, catalogs) = (state.fetch.clone(), state.catalogs.clone());
            let ran;
            (s, ran) = blocking(FAILED, move || {
                let ran = order::run_popular(fetch.as_ref(), &catalogs, &s, asked, media_type, wanted.as_ref(), page);
                (s, ran)
            })
            .await?;
            ran
        }
    };
    with(&state, |c| {
        let anime_on = order::hides_anime(c, state.vault.as_ref(), &s).map_err(text)?;
        let mut reply = order::finish_popular(c, reply, failed, anime_on, now()).map_err(text)?;
        if first && !narrowed {
            order::offer(c, state.vault.as_ref(), &s, media_type, &mut reply).map_err(text)?;
        }
        Ok(reply)
    })
}

/// Runs what asks a Source or reads a Catalog away from the async thread.
async fn blocking<T: Send + 'static>(failed: &str, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| failed.to_owned())
}

/// The candidates of the suggestions of a type, asked once a day, or now with `again`. `liked`: the works to start from, and `topics` the person's best ones, both from the screen, the best first.
#[tauri::command]
pub async fn suggested(state: State<'_, AppState>, media_type: MediaType, liked: Vec<i64>, topics: Vec<String>, again: bool) -> Result<Suggested, String> {
    const FAILED: &str = "The suggestions could not be read.";
    let (s, anime_on) = with(&state, |c| {
        let s = settings::load(c).map_err(text)?;
        let anime_on = order::hides_anime(c, state.vault.as_ref(), &s).map_err(text)?;
        Ok((s, anime_on))
    })?;
    if !s.suggestions {
        return Ok(Suggested::default());
    }
    let last = discover::kept_suggested(&state.data_dir, &s, anime_on, media_type, now());
    if let Some((last, true)) = &last {
        if !again {
            return Ok(last.clone());
        }
    }
    let catalogs = state.catalogs.clone();
    let (s, known) = blocking(FAILED, move || {
        let known = order::plan_known(&s, &catalogs, media_type);
        (s, known)
    })
    .await?;
    let (jobs, restores) = with(&state, |c| Ok((discover::plan_suggested(c, state.vault.as_ref(), &s, known, media_type, &liked, &topics, now().date()).map_err(text)?, state.restores.load(Ordering::Relaxed))))?;
    if jobs.is_empty() {
        return Ok(last.map(|(last, _)| last).unwrap_or_default());
    }
    let (fetch, catalogs) = (state.fetch.clone(), state.catalogs.clone());
    let (s, answers) = blocking(FAILED, move || {
        let answers = discover::run(fetch.as_ref(), &catalogs, &s, media_type, jobs);
        (s, answers)
    })
    .await?;
    with(&state, |c| {
        // The list was restored meanwhile: these start from works of the one before.
        if state.restores.load(Ordering::Relaxed) != restores {
            return Ok(Suggested::default());
        }
        discover::finish_suggested(c, &state.data_dir, &s, anime_on, media_type, answers, now()).map_err(text)
    })
}

/// What is new of a type, asked once a day, or now with `again`.
#[tauri::command]
pub async fn releases(state: State<'_, AppState>, media_type: MediaType, again: bool) -> Result<Releases, String> {
    let (s, anime_on) = with(&state, |c| {
        let s = settings::load(c).map_err(text)?;
        let anime_on = order::hides_anime(c, state.vault.as_ref(), &s).map_err(text)?;
        Ok((s, anime_on))
    })?;
    let last = with(&state, |c| Ok(discover::kept_releases(c, &state.data_dir, &s, anime_on, media_type, now())))?;
    if let Some((last, true)) = &last {
        if !again {
            return Ok(last.clone());
        }
    }
    let jobs = with(&state, |c| discover::plan_releases(c, state.vault.as_ref(), &s, media_type, now().date()).map_err(text))?;
    if jobs.is_empty() {
        return Ok(last.map(|(last, _)| last).unwrap_or_default());
    }
    let (fetch, catalogs) = (state.fetch.clone(), state.catalogs.clone());
    let (s, answers) = blocking("The new releases could not be read.", move || {
        let answers = discover::run(fetch.as_ref(), &catalogs, &s, media_type, jobs);
        (s, answers)
    })
    .await?;
    with(&state, |c| discover::finish_releases(c, &state.data_dir, &s, anime_on, media_type, answers, now()).map_err(text))
}

/// What comes out from one day to the other, asked once a day, or now with `again`.
#[tauri::command]
pub async fn released(state: State<'_, AppState>, media_type: MediaType, from: NaiveDate, to: NaiveDate, again: bool) -> Result<Released, String> {
    // Each month is a call or two to every Source: more than what a screen shows is a mistake.
    // A day more on each side, as the moment of a thing may fall on another day here.
    let (Some(from), Some(to), true) = (from.pred_opt(), to.succ_opt(), from <= to && (to - from).num_days() <= 62) else { return Err("Those days cannot be shown at once.".into()) };
    what_comes_out(state, media_type, dated::spans(media_type, from, to), Some((from, to)), again).await
}

/// What the cinemas of a city showed lately, which only Brazil tells: asked once a day at most, or now with `again`. Without a city, only which ones there are.
#[tauri::command]
pub async fn cinemas(state: State<'_, AppState>, city: Option<String>, again: bool) -> Result<Playing, String> {
    // Who comes after waits, and finds the answer kept.
    static ALONE: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());
    let _alone = ALONE.lock().await;
    let (fetch, dir) = (state.fetch.clone(), state.data_dir.clone());
    blocking("The cinemas could not be read.", move || cinemas::playing(fetch.as_ref(), &dir, city.as_deref(), again, now())).await
}

#[tauri::command]
pub async fn list_own_cinemas(state: State<'_, AppState>) -> Result<Vec<OwnCinema>, String> {
    own_cinemas_after(&state, |_| Ok(()))
}

#[tauri::command]
pub async fn list_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    with(&state, |c| folders::list(c).map_err(text))
}

/// Without `id`, a new one among the works of `media_type`, or among everything. Answers its number.
#[tauri::command]
pub async fn save_folder(state: State<'_, AppState>, id: Option<i64>, media_type: Option<works::MediaType>, look: Look, works: Vec<i64>) -> Result<i64, String> {
    with(&state, |c| folders::save(c, id, media_type, &look, &works).map_err(text))
}

#[tauri::command]
pub async fn put_in_folder(state: State<'_, AppState>, id: i64, work_id: i64, on: bool) -> Result<(), String> {
    with(&state, |c| folders::put(c, id, work_id, on).map_err(text))
}

#[tauri::command]
pub async fn delete_folder(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| folders::delete(c, &state.data_dir, id).map_err(text))
}

/// The bytes come as they are, with the number of the Folder in a header.
#[tauri::command]
pub async fn set_folder_cover(state: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let id = request.headers().get("folder").and_then(|h| h.to_str().ok()).and_then(|h| h.parse::<i64>().ok());
    let (tauri::ipc::InvokeBody::Raw(bytes), Some(id)) = (request.body(), id) else { return Err("The picture could not be read.".into()) };
    with(&state, |c| folders::set_cover(c, &state.data_dir, id, Some(bytes), now()).map_err(text))
}

/// It is drawn from what is in it again.
#[tauri::command]
pub async fn remove_folder_cover(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| folders::set_cover(c, &state.data_dir, id, None, now()).map_err(text))
}

/// Every change of the cinemas that the person writes answers with all of them as they are now.
fn own_cinemas_after(state: &AppState, change: impl FnOnce(&mut Connection) -> Result<(), own_cinemas::Error>) -> Result<Vec<OwnCinema>, String> {
    with(state, |c| change(c).and_then(|()| own_cinemas::list(c, now().date())).map_err(text))
}

/// In the country and the city that are looked at.
#[tauri::command]
pub async fn add_own_cinema(state: State<'_, AppState>, name: String) -> Result<Vec<OwnCinema>, String> {
    let s = with(&state, |c| settings::load(c).map_err(text))?;
    let city = s.cinema_city.as_deref().filter(|_| s.watch_country == "BR"); // the only country with cities to choose
    own_cinemas_after(&state, |c| own_cinemas::add(c, &name, &s.watch_country, city))
}

#[tauri::command]
pub async fn rename_own_cinema(state: State<'_, AppState>, id: i64, name: String) -> Result<Vec<OwnCinema>, String> {
    own_cinemas_after(&state, |c| own_cinemas::rename(c, id, &name))
}

#[tauri::command]
pub async fn delete_own_cinema(state: State<'_, AppState>, id: i64) -> Result<Vec<OwnCinema>, String> {
    own_cinemas_after(&state, |c| own_cinemas::delete(c, id))
}

#[tauri::command]
pub async fn show_in_own_cinema(state: State<'_, AppState>, id: i64, work_id: i64, on: bool) -> Result<Vec<OwnCinema>, String> {
    own_cinemas_after(&state, |c| own_cinemas::show(c, id, work_id, on, now()))
}

/// The works of the season this day is in.
#[tauri::command]
pub async fn season(state: State<'_, AppState>, media_type: MediaType, day: NaiveDate, again: bool) -> Result<Released, String> {
    what_comes_out(state, media_type, vec![dated::Span::season(day)], None, again).await
}

async fn what_comes_out(state: State<'_, AppState>, t: MediaType, spans: Vec<dated::Span>, within: Option<(NaiveDate, NaiveDate)>, again: bool) -> Result<Released, String> {
    let _alone = state.asking[t as usize].lock().await;
    let (s, anime_on) = with(&state, |c| {
        let s = settings::load(c).map_err(text)?;
        let anime_on = order::hides_anime(c, state.vault.as_ref(), &s).map_err(text)?;
        Ok((s, anime_on))
    })?;
    let read = |s: &Settings| with(&state, |c| released::read(c, &state.data_dir, s, anime_on, t, &spans, within, now()).map_err(text));
    let jobs = with(&state, |c| released::plan(c, state.vault.as_ref(), &state.data_dir, &s, t, &spans, again, now()).map_err(text))?;
    if jobs.is_empty() {
        return read(&s);
    }
    let fetch = state.fetch.clone();
    let (s, answers) = blocking("What comes out could not be read.", move || {
        let answers = released::run(fetch.as_ref(), &s, t, now().date(), jobs);
        (s, answers)
    })
    .await?;
    let problem = with(&state, |c| released::finish(c, &state.data_dir, &s, t, answers, now()).map_err(text))?;
    Ok(Released { problem, ..read(&s)? })
}

/// "Not interested": the work leaves Discover.
#[tauri::command]
pub async fn hide_work(state: State<'_, AppState>, found: Found) -> Result<(), String> {
    with(&state, |c| discover::hide(c, &found, now()).map_err(text))
}

#[tauri::command]
pub async fn unhide_work(state: State<'_, AppState>, source: String, code: String) -> Result<(), String> {
    with(&state, |c| discover::unhide(c, &source, &code).map_err(text))
}

#[tauri::command]
pub async fn list_hidden(state: State<'_, AppState>) -> Result<Vec<Found>, String> {
    with(&state, |c| discover::hidden(c).map_err(text))
}

/// The works of the list that this person is in.
#[tauri::command]
pub async fn works_of_person(state: State<'_, AppState>, name: String) -> Result<Vec<people::Credit>, String> {
    with(&state, |c| people::works_of(c, &name).map_err(text))
}

/// The queue at the top of Discover, as it was left.
#[tauri::command]
pub async fn get_queue(state: State<'_, AppState>) -> Result<Option<discover::Queue>, String> {
    Ok(discover::queue(&state.data_dir))
}

#[tauri::command]
pub async fn keep_queue(state: State<'_, AppState>, queue: discover::Queue) -> Result<(), String> {
    discover::keep_queue(&state.data_dir, &queue).map_err(|_| "The queue could not be saved.".to_owned())
}

/// "New for you".
#[tauri::command]
pub async fn list_news(state: State<'_, AppState>) -> Result<Vec<News>, String> {
    with(&state, |c| news::list(c, now().date()).map_err(text))
}

#[tauri::command]
pub async fn close_news(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    with(&state, |c| news::close(c, id).map_err(text))
}

/// The works with the most votes in the Catalog on this computer, best known first. Nothing leaves it.
#[tauri::command]
pub async fn best_known(state: State<'_, AppState>, media_type: MediaType) -> Result<Vec<Found>, String> {
    let s = with(&state, |c| settings::load(c).map_err(text))?;
    let catalogs = state.catalogs.clone();
    tauri::async_runtime::spawn_blocking(move || order::best_known(&s, &catalogs, media_type).map_err(text)).await.map_err(|_| "The list of works could not be read.".to_owned())?
}

/// Every (Source, code) of every work in the list, with its work.
#[tauri::command]
pub async fn list_codes(state: State<'_, AppState>) -> Result<Vec<(String, String, i64)>, String> {
    with(&state, |c| Ok(works::codes_in_list(c).map_err(text)?.into_iter().map(|((source, code), id)| (source, code, id)).collect()))
}

/// What the Sources said of the result whose page was opened last, so that adding it asks nobody again.
/// Forgotten when the Sources that would answer may have changed: their keys, the settings or the whole list.
pub struct Seen {
    result: (MediaType, String, String),
    /// A work added on another day asks again: its ratings say the day they were fetched.
    on: NaiveDate,
    gathered: Gathered,
}

fn forget_seen(state: &AppState) {
    *state.seen.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// The first steps of an add: what the Sources say of a result. `Err` is the work of the list that it already is.
async fn gather(state: &AppState, media_type: MediaType, source: &str, code: &str, failed: &str) -> Result<Result<Gathered, i64>, String> {
    let s = with(state, |c| settings::load(c).map_err(text))?;
    // Reads the Catalog's own file: not with the list locked, nor on the async thread.
    let catalogs = state.catalogs.clone();
    let (s, catalog) = tauri::async_runtime::spawn_blocking(move || {
        let catalog = order::plan_catalog(&s, &catalogs, media_type);
        (s, catalog)
    })
    .await
    .map_err(|_| failed.to_owned())?;
    let plan = with(state, |c| order::plan_add(c, state.vault.as_ref(), &s, catalog, media_type, source, code, now().date()).map_err(text))?;
    if let Some(id) = plan.existing() {
        return Ok(Err(id));
    }
    let (fetch, catalogs) = (state.fetch.clone(), state.catalogs.clone());
    let (plan, fetched) = tauri::async_runtime::spawn_blocking(move || {
        let fetched = order::run_add(fetch.as_ref(), &catalogs, &plan);
        (plan, fetched)
    })
    .await
    .map_err(|_| failed.to_owned())?;
    with(state, |c| order::gather(c, &plan, fetched, now()).map(Ok).map_err(text))
}

/// All that the page of a result shows, with nothing added to the list.
#[tauri::command]
pub async fn preview_from_source(state: State<'_, AppState>, media_type: MediaType, source: String, code: String) -> Result<Preview, String> {
    preview_of(&state, media_type, source, code).await
}

async fn preview_of(state: &AppState, media_type: MediaType, source: String, code: String) -> Result<Preview, String> {
    let gathered = match gather(state, media_type, &source, &code, "The work could not be opened.").await? {
        Ok(gathered) => gathered,
        Err(id) => return Ok(Preview::listed(id)),
    };
    let preview = with(state, |c| order::preview(c, &state.data_dir, &gathered, now()).map_err(text))?;
    // With something missing, adding it asks again: it may come this time.
    let seen = gathered.whole().then(|| Seen { result: (media_type, source, code), on: now().date(), gathered });
    *state.seen.lock().unwrap_or_else(PoisonError::into_inner) = seen;
    Ok(preview)
}

#[tauri::command]
pub async fn add_from_source(state: State<'_, AppState>, media_type: MediaType, source: String, code: String) -> Result<Added, String> {
    add_of(&state, media_type, source, code).await
}

async fn add_of(state: &AppState, media_type: MediaType, source: String, code: String) -> Result<Added, String> {
    let result = (media_type, source, code);
    let seen = state.seen.lock().unwrap_or_else(PoisonError::into_inner).take_if(|s| s.result == result && s.on == now().date());
    let gathered = match seen {
        Some(seen) => seen.gathered,
        None => match gather(state, media_type, &result.1, &result.2, "The work could not be added.").await? {
            Ok(gathered) => gathered,
            Err(id) => return Ok(Added { id, existing: true, missed: vec![] }),
        },
    };
    with(state, |c| order::save(c, &state.data_dir, gathered, now()).map_err(text))
}

/// A second Sync of the same work within this many seconds is ignored.
const SYNC_GAP: Duration = Duration::from_secs(10);

fn too_soon(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|l| now.saturating_duration_since(l) < SYNC_GAP)
}

/// The same three steps as `add_from_source`; the list is locked only to plan and to write.
async fn sync_steps(state: &AppState, id: i64) -> Result<String, String> {
    const FAILED: &str = "The work could not be synced.";
    let (s, t) = with(state, |c| Ok((settings::load(c).map_err(text)?, works::media_type_of(c, id).map_err(text)?)))?;
    let t = t.ok_or_else(|| SyncError::Gone.to_string())?;
    let catalogs = state.catalogs.clone();
    let (s, catalog) = tauri::async_runtime::spawn_blocking(move || {
        let catalog = order::plan_catalog(&s, &catalogs, t);
        (s, catalog)
    })
    .await
    .map_err(|_| FAILED.to_owned())?;
    let plan = with(state, |c| sync::plan_sync(c, state.vault.as_ref(), &s, catalog, &state.data_dir, id, now().date(), &[]).map_err(text))?;
    let (fetch, catalogs) = (state.fetch.clone(), state.catalogs.clone());
    let (plan, fetched) = tauri::async_runtime::spawn_blocking(move || {
        let fetched = sync::run_sync(fetch.as_ref(), &catalogs, &plan);
        (plan, fetched)
    })
    .await
    .map_err(|_| FAILED.to_owned())?;
    with(state, |c| sync::finish_sync(c, &state.data_dir, &plan, fetched, now()).map(|done| done.said).map_err(text))
}

/// `None`: ignored, because the same work was synced a moment ago.
#[tauri::command]
pub async fn sync_work(state: State<'_, AppState>, id: i64) -> Result<Option<String>, String> {
    let begun = Instant::now();
    {
        let mut last = state.synced.lock().unwrap_or_else(|e| e.into_inner());
        if too_soon(last.get(&id).copied(), begun) {
            return Ok(None);
        }
        last.insert(id, begun);
    }
    let said = sync_steps(&state, id).await;
    if said.is_err() {
        // A refusal is worth asking again at once, once the person has put it right.
        state.synced.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    }
    said.map(Some)
}

#[tauri::command]
pub async fn search_thumb(state: State<'_, AppState>, source: String, url: String) -> Result<String, String> {
    thumb_for(&state, source, url).await
}

/// Reads the Sources turned off with the list locked, and lets go of the lock before the call: the fetch uses only the network and the `search` folder.
pub async fn thumb_for(state: &AppState, source: String, url: String) -> Result<String, String> {
    let off = with(state, |c| settings::load(c).map(|s| s.sources_off).map_err(text))?;
    let (fetch, data_dir) = (state.fetch.clone(), state.data_dir.clone());
    tauri::async_runtime::spawn_blocking(move || order::thumb(fetch.as_ref(), &data_dir, &off, &source, &url)).await.map_err(|_| "The thumbnail could not be fetched.".to_owned())?
}

/// The picture of a Catalog result, by its code, from a ready Source: the name of the file in `<data>/search`, or `None` when nobody gives one.
#[tauri::command]
pub async fn catalog_thumb(state: State<'_, AppState>, media_type: MediaType, source: String, code: String) -> Result<Option<String>, String> {
    const FAILED: &str = "The picture could not be fetched.";
    let (catalogs, data_dir, s, c) = (state.catalogs.clone(), state.data_dir.clone(), source.clone(), code.clone());
    let codes = match tauri::async_runtime::spawn_blocking(move || order::picture_codes(&catalogs, &data_dir, media_type, &s, &c)).await.map_err(|_| FAILED.to_owned())? {
        Ok(codes) => codes,
        Err(name) => return Ok(Some(name)),
    };
    let plan = with(&state, |c| {
        let s = settings::load(c).map_err(text)?;
        order::plan_picture(c, state.vault.as_ref(), &s, media_type, &codes, now().date()).map_err(text)
    })?;
    let Some(plan) = plan else { return Ok(None) };
    let (fetch, data_dir) = (state.fetch.clone(), state.data_dir.clone());
    let (plan, result) = tauri::async_runtime::spawn_blocking(move || {
        let result = order::run_picture(fetch.as_ref(), &data_dir, &plan, media_type, &source, &code);
        (plan, result)
    })
    .await
    .map_err(|_| FAILED.to_owned())?;
    match result {
        Ok(name) => Ok(name),
        Err(e) => with(&state, |c| {
            order::picture_failed(c, &plan, e, now());
            Ok(None)
        }),
    }
}

/// The addresses of the pictures of these Catalog results, by their codes, when a Source gives them all in one call. The ones left out have none, or are asked for one by one, by `catalog_thumb`.
#[tauri::command]
pub async fn catalog_pictures(state: State<'_, AppState>, media_type: MediaType, source: String, codes: Vec<String>) -> Result<HashMap<String, String>, String> {
    const FAILED: &str = "The pictures could not be fetched.";
    let (catalogs, from) = (state.catalogs.clone(), source.clone());
    let codes = blocking(FAILED, move || order::pictures_codes(&catalogs, media_type, &from, codes)).await?;
    let plan = with(&state, |c| {
        let s = settings::load(c).map_err(text)?;
        order::plan_pictures(c, state.vault.as_ref(), &s, &source, codes, now().date()).map_err(text)
    })?;
    let Some(plan) = plan else { return Ok(HashMap::new()) };
    let fetch = state.fetch.clone();
    // No Source here has a key that it could refuse, so a failure has nothing to mark: the drawn covers stay.
    Ok(blocking(FAILED, move || order::run_pictures(fetch.as_ref(), &plan, media_type)).await?.unwrap_or_default())
}

#[tauri::command]
pub async fn remove_key(state: State<'_, AppState>, source: String) -> Result<(), String> {
    forget_seen(&state);
    with(&state, |c| sources::remove_key(c, state.vault.as_ref(), &source).map_err(text))
}

#[tauri::command]
pub async fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    let url = sources::secure_link(&url).map_err(text)?;
    app.opener().open_url(url, None::<&str>).map_err(|_| "The link could not be opened.".to_owned())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    with(&state, |c| settings::load(c).map_err(text))
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    save_settings_of(&state, settings)
}

fn save_settings_of(state: &AppState, settings: Settings) -> Result<Settings, String> {
    let saved = with(state, |c| save_keeping_folder(c, settings))?;
    forget_seen(state);
    cancel_for_off_sources(&state.catalogs, &saved);
    Ok(saved)
}

// The list is locked only to read the settings.
#[tauri::command]
pub async fn catalogs_state(state: State<'_, AppState>) -> Result<Vec<CatalogState>, String> {
    let (s, catalogs) = (with(&state, |c| settings::load(c).map_err(text))?, state.catalogs.clone());
    off_thread(move || Ok(states_of(&catalogs, &s))).await
}

#[tauri::command]
pub async fn download_catalog(state: State<'_, AppState>, id: String) -> Result<Vec<CatalogState>, String> {
    let (s, catalogs, fetch) = (with(&state, |c| settings::load(c).map_err(text))?, state.catalogs.clone(), state.fetch.clone());
    off_thread(move || download_catalog_of(&catalogs, fetch, &s, &id)).await
}

#[tauri::command]
pub async fn cancel_catalog(state: State<'_, AppState>, id: String) -> Result<Vec<CatalogState>, String> {
    let (s, catalogs) = (with(&state, |c| settings::load(c).map_err(text))?, state.catalogs.clone());
    off_thread(move || {
        catalogs.cancel(&id);
        Ok(states_of(&catalogs, &s))
    })
    .await
}

#[tauri::command]
pub async fn delete_catalog(state: State<'_, AppState>, id: String) -> Result<Vec<CatalogState>, String> {
    let (s, catalogs) = (with(&state, |c| settings::load(c).map_err(text))?, state.catalogs.clone());
    off_thread(move || {
        catalogs.delete(&id).map_err(text)?;
        Ok(states_of(&catalogs, &s))
    })
    .await
}

/// The renewal of the Catalogs that are due, when the app opens.
pub fn refresh_at_open(state: &AppState) {
    let Ok(s) = with(state, |c| settings::load(c).map_err(text)) else { return };
    state.catalogs.refresh(&state.fetch, &s, now());
}

#[tauri::command]
pub async fn reset_tiers(state: State<'_, AppState>) -> Result<Settings, String> {
    with(&state, |c| {
        let mut current = settings::load(c).map_err(text)?;
        current.tiers = Settings::default().tiers;
        settings::save(c, &current).map_err(text)?;
        Ok(current)
    })
}

#[tauri::command]
pub async fn pick_backup_folder(app: AppHandle, state: State<'_, AppState>) -> Result<Option<Settings>, String> {
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(folder) = picked(dialog.blocking_pick_folder())? else { return Ok(None) };
    with(&state, |c| {
        let mut current = settings::load(c).map_err(text)?;
        current.backup_folder = Some(folder);
        settings::save(c, &current).map_err(text)?;
        Ok(Some(current))
    })
}

#[tauri::command]
pub async fn backup_now(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, |c| {
        let chosen = settings::load(c).map_err(text)?.backup_folder;
        let folder = backup::target_folder(chosen.as_deref(), &state.data_dir).map_err(text)?;
        let path = backup::manual(c, &state.data_dir, &folder, now()).map_err(text)?;
        Ok(path.display().to_string())
    })
}

#[tauri::command]
pub async fn export_list(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut dialog = app
        .dialog()
        .file()
        .add_filter("Zip file", &["zip"])
        .set_file_name(format!("mylarplist-export-{}.zip", now().date()));
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(dest) = picked(dialog.blocking_save_file())? else { return Ok(None) };
    with(&state, |c| backup::write_zip(c, &state.data_dir, &dest).map_err(text))?;
    Ok(Some(dest.display().to_string()))
}

#[tauri::command]
pub async fn restore_list(app: AppHandle, state: State<'_, AppState>) -> Result<Option<String>, String> {
    let mut dialog = app.dialog().file().add_filter("Zip file", &["zip"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(zip) = picked(dialog.blocking_pick_file())? else { return Ok(None) };
    let copy = restore_from(&state, &zip)?;
    Ok(Some(copy.display().to_string()))
}

const TEXT_LIMIT: usize = 64 * 1024;
const THEME: &str = "a theme file";

/// The text of a small file, such as `a theme file`: at most 64 KiB, and UTF-8. Anything else is refused with a sentence.
fn read_small_text(path: &Path, what: &str) -> Result<String, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| format!("That file could not be read. Details: {e}."))?;
    file.take(TEXT_LIMIT as u64 + 1).read_to_end(&mut bytes).map_err(|e| format!("That file could not be read. Details: {e}."))?;
    if bytes.len() > TEXT_LIMIT {
        return Err(format!("That file is larger than 64 KiB, so it is not {what}."));
    }
    String::from_utf8(bytes).map_err(|_| format!("That file is not text in UTF-8, so it is not {what}."))
}

/// Asks for a theme file and answers its name and its text. Nothing else leaves the dialog.
#[tauri::command]
pub async fn read_theme_file(app: AppHandle) -> Result<Option<(String, String)>, String> {
    let mut dialog = app.dialog().file().add_filter("Theme file", &["json", "yaml", "yml"]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = picked(dialog.blocking_pick_file())? else { return Ok(None) };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Some((name, read_small_text(&path, THEME)?)))
}

/// Asks where to save a theme as `<name>.json` and writes the text there. Answers the place, or nothing when the person cancelled.
#[tauri::command]
pub async fn save_theme_file(app: AppHandle, name: String, text: String) -> Result<Option<String>, String> {
    let safe: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    save_text(&app, ("Theme file", "json"), &safe, &text, "The theme")
}

/// The dates of the Calendar as a file for another program, written by the screen.
#[tauri::command]
pub async fn save_calendar(app: AppHandle, text: String) -> Result<Option<String>, String> {
    save_text(&app, ("Calendar file", "ics"), &format!("mylarplist-calendar-{}", now().date()), &text, "The calendar")
}

/// Asks where to save a text and answers where it was saved, or `None` when the person gave up.
fn save_text(app: &AppHandle, (kind, extension): (&str, &str), name: &str, text: &str, what: &str) -> Result<Option<String>, String> {
    let mut dialog = app.dialog().file().add_filter(kind, &[extension]).set_file_name(format!("{name}.{extension}"));
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let Some(dest) = picked(dialog.blocking_save_file())? else { return Ok(None) };
    std::fs::write(&dest, text).map_err(|e| format!("{what} could not be saved. Details: {e}."))?;
    Ok(Some(dest.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ScoreFormat;
    use crate::works::Picture::{Banner, Cover};

    fn at() -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn new_work(title: &str) -> NewWork {
        NewWork { media_type: works::MediaType::Movie, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false }
    }

    fn png(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, b"\x89PNG\r\n\x1a\nbytes").unwrap();
        p
    }

    fn cover_files(data: &Path) -> Vec<String> {
        match std::fs::read_dir(data.join("covers")) {
            Ok(r) => r.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(),
            Err(_) => vec![],
        }
    }

    #[test]
    fn save_ignores_the_folder_sent() {
        let (_d, conn) = setup();
        let mut stored = Settings::default();
        stored.backup_folder = Some("C:/chosen".into());
        settings::save(&conn, &stored).unwrap();
        let sent = Settings { score_format: ScoreFormat::Letters, backup_folder: Some("C:/elsewhere".into()), ..Settings::default() };
        let saved = save_keeping_folder(&conn, sent.clone()).unwrap();
        assert_eq!(saved.score_format, ScoreFormat::Letters);
        assert_eq!(saved.backup_folder, Some("C:/chosen".into()));
        assert_eq!(settings::load(&conn).unwrap(), saved);
        // and a folder cannot be invented from nothing either
        let (_d2, fresh) = setup();
        assert_eq!(save_keeping_folder(&fresh, sent).unwrap().backup_folder, None);
    }

    #[test]
    fn a_refused_save_says_why_in_a_sentence() {
        let (_d, conn) = setup();
        let mut bad = Settings::default();
        bad.tiers[0].color = "red".into();
        let e = save_keeping_folder(&conn, bad).unwrap_err();
        assert_eq!(e, "A tier color must be # followed by six hex digits.");
    }

    #[test]
    fn picking_a_cover_replaces_and_deletes_the_old_file() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let first = set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "a.png"), at()).unwrap();
        let first_name = first.cover.clone().unwrap();
        assert_eq!(cover_files(d.path()), [first_name.clone()]);
        let later = at() + chrono::Duration::seconds(5);
        let second = set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "b.png"), later).unwrap();
        let second_name = second.cover.unwrap();
        assert_ne!(first_name, second_name);
        assert_eq!(cover_files(d.path()), [second_name]);
    }

    #[test]
    fn a_missing_work_leaves_no_file_behind() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let e = set_picture_from_file(&mut conn, d.path(), 99, Cover, &png(src.path(), "a.png"), at()).unwrap_err();
        assert_eq!(e, "That work could not be found. It may have been deleted.");
        assert!(cover_files(d.path()).is_empty());
    }

    #[test]
    fn a_bad_file_changes_nothing() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let good = set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "a.png"), at()).unwrap();
        let fake = src.path().join("fake.png");
        std::fs::write(&fake, b"MZ not an image").unwrap();
        assert!(set_picture_from_file(&mut conn, d.path(), id, Cover, &fake, at()).is_err());
        assert_eq!(works::get(&conn, id).unwrap().cover, good.cover);
        assert_eq!(cover_files(d.path()).len(), 1);
    }

    #[test]
    fn removing_and_deleting_take_the_cover_file_along() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "a.png"), at()).unwrap();
        assert_eq!(remove_picture_of(&mut conn, d.path(), id, Cover, at()).unwrap().cover, None);
        assert!(cover_files(d.path()).is_empty());
        let later = at() + chrono::Duration::seconds(5);
        set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "b.png"), later).unwrap();
        delete_work_and_cover(&mut conn, d.path(), id).unwrap();
        assert!(cover_files(d.path()).is_empty());
        assert!(works::get(&conn, id).is_err());
        assert!(delete_work_and_cover(&mut conn, d.path(), id).is_err());
    }

    #[test]
    fn a_banner_lives_beside_the_cover_and_goes_with_the_work() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let mut pick = |which, file: &str| set_picture_from_file(&mut conn, d.path(), id, which, &png(src.path(), file), at()).unwrap();
        let cover = pick(Cover, "a.png").cover;
        let first = pick(Banner, "b.png");
        assert_eq!(first.cover, cover);
        let second = pick(Banner, "c.png").banner;
        assert_ne!(second, first.banner);
        assert_eq!(cover_files(d.path()).len(), 2, "the replaced banner's file is gone");
        assert_eq!(remove_picture_of(&mut conn, d.path(), id, Banner, at()).unwrap().cover, cover);
        assert_eq!(cover_files(d.path()), [cover.unwrap()]);
        set_picture_from_file(&mut conn, d.path(), id, Banner, &png(src.path(), "d.png"), at()).unwrap();
        delete_work_and_cover(&mut conn, d.path(), id).unwrap();
        assert!(cover_files(d.path()).is_empty());
        let id = works::create(&mut conn, &new_work("B"), at()).unwrap();
        set_picture_from_file(&mut conn, d.path(), id, Banner, &png(src.path(), "e.png"), at()).unwrap();
        delete_type_of(&mut conn, d.path(), works::MediaType::Movie, at()).unwrap();
        assert!(cover_files(d.path()).is_empty());
    }

    #[test]
    fn deleting_a_work_deletes_its_source_cover_file() {
        let (d, mut conn) = setup();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let name = covers::save_source_cover(d.path(), id, b"\x89PNG\r\n\x1a\nx", "png", at()).unwrap();
        works::set_cover(&mut conn, id, Some(&name), at()).unwrap();
        delete_work_and_cover(&mut conn, d.path(), id).unwrap();
        assert!(cover_files(d.path()).is_empty());
    }

    #[test]
    fn deleting_a_type_saves_a_copy_first_and_removes_its_covers() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let movie = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let book = works::create(&mut conn, &NewWork { media_type: works::MediaType::Book, ..new_work("B") }, at()).unwrap();
        set_picture_from_file(&mut conn, d.path(), movie, Cover, &png(src.path(), "a.png"), at()).unwrap();
        let kept = set_picture_from_file(&mut conn, d.path(), book, Cover, &png(src.path(), "b.png"), at()).unwrap().cover.unwrap();
        assert_eq!(delete_type_of(&mut conn, d.path(), works::MediaType::Movie, at()).unwrap().0, 1);
        assert_eq!(cover_files(d.path()), [kept]);
        assert_eq!(works::list(&conn).unwrap().len(), 1);
        let copy = d.path().join("backups").join("before-delete-movie-2026-12-04.zip");
        assert!(copy.is_file());
        // A second copy of the same day never replaces the first.
        assert_eq!(delete_type_of(&mut conn, d.path(), works::MediaType::Book, at()).unwrap().0, 1);
        assert!(d.path().join("backups").join("before-delete-book-2026-12-04.zip").is_file());
        assert_eq!(delete_type_of(&mut conn, d.path(), works::MediaType::Book, at()).unwrap().0, 0);
        assert!(d.path().join("backups").join("before-delete-book-2026-12-04-2.zip").is_file());
    }

    #[test]
    fn deleting_a_type_answers_where_the_copy_is() {
        let (d, mut conn) = setup();
        works::create(&mut conn, &new_work("A"), at()).unwrap();
        let (n, copy) = delete_type_of(&mut conn, d.path(), works::MediaType::Movie, at()).unwrap();
        assert_eq!((n, copy), (1, d.path().join("backups").join("before-delete-movie-2026-12-04.zip").display().to_string()));
    }

    #[test]
    fn a_copy_that_cannot_be_written_blocks_deleting_a_type() {
        let (d, mut conn) = setup();
        let src = tempfile::tempdir().unwrap();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        let cover = set_picture_from_file(&mut conn, d.path(), id, Cover, &png(src.path(), "a.png"), at()).unwrap().cover.unwrap();
        std::fs::write(d.path().join("backups"), "a file where the folder should be").unwrap();
        assert!(delete_type_of(&mut conn, d.path(), works::MediaType::Movie, at()).is_err());
        assert_eq!(works::list(&conn).unwrap().len(), 1);
        assert_eq!(cover_files(d.path()), [cover]);
    }

    #[test]
    fn a_restored_cover_name_that_is_not_ours_is_never_deleted() {
        let (d, mut conn) = setup();
        let id = works::create(&mut conn, &new_work("A"), at()).unwrap();
        std::fs::write(d.path().join("precious.txt"), b"keep").unwrap();
        works::set_cover(&mut conn, id, Some("../precious.txt"), at()).unwrap();
        remove_picture_of(&mut conn, d.path(), id, Cover, at()).unwrap();
        works::set_cover(&mut conn, id, Some("../precious.txt"), at()).unwrap();
        delete_work_and_cover(&mut conn, d.path(), id).unwrap();
        assert!(d.path().join("precious.txt").exists());
    }

    #[test]
    fn the_open_problem_names_the_file_and_the_way_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(db::FILE);
        std::fs::write(&path, b"not a database").unwrap();
        let err = db::open(dir.path()).unwrap_err();
        let said = open_problem(&err, dir.path());
        assert!(said.contains(&path.display().to_string()), "{said}");
        assert!(said.contains("move that file to another folder"), "{said}");
        assert!(said.contains(&dir.path().join("backups").display().to_string()), "{said}");
        assert!(said.starts_with("The list file is damaged."), "{said}");
        assert!(said.contains(". The file is "), "{said}");
        assert_eq!(std::fs::read(&path).unwrap(), b"not a database");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        // A healthy file is the newest copy: moving it away for a backup would lose the latest changes.
        let healthy = |err: db::OpenError| {
            let said = open_problem(&err, dir.path());
            assert!(said.contains(&path.display().to_string()), "{said}");
            assert!(!said.contains("move that file") && !said.contains("restore"), "{said}");
            said
        };
        let full = healthy(db::OpenError::Backup(backup::BackupError::Io(std::io::Error::other("disk full"))));
        assert!(full.contains("Free some space") && full.contains(&dir.path().join("backups").display().to_string()), "{full}");
        for err in [db::OpenError::Io(std::io::Error::other("locked")), db::OpenError::Sql(rusqlite::Error::QueryReturnedNoRows)] {
            let said = healthy(err);
            assert!(said.ends_with("Close any other program that uses that file, then open MyLarpList again."), "{said}");
        }
    }

    #[test]
    fn a_newer_file_says_to_update() {
        let said = open_problem(&db::OpenError::Newer { found: 9 }, Path::new("C:/data"));
        assert!(said.contains("Update MyLarpList"), "{said}");
        assert!(!said.contains("move that file"), "{said}");
    }

    #[test]
    fn a_second_sync_within_ten_seconds_is_ignored() {
        let t0 = Instant::now();
        assert!(!too_soon(None, t0));
        assert!(too_soon(Some(t0), t0 + Duration::from_millis(9_900)));
        assert!(!too_soon(Some(t0), t0 + Duration::from_secs(10)));
    }

    #[test]
    fn a_poisoned_lock_still_works() {
        let (d, conn) = setup();
        let state = AppState {
            data_dir: PathBuf::new(),
            conn: Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[])),
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        };
        let _ = std::thread::scope(|s| s.spawn(|| with(&state, |_| -> Result<(), String> { panic!("boom") })).join());
        assert!(state.conn.is_poisoned());
        assert_eq!(with(&state, |c| works::list(c).map_err(text)).unwrap().len(), 0);
    }

    #[test]
    fn a_failed_open_answers_every_command_with_the_same_text() {
        let d = tempfile::tempdir().unwrap();
        let state = AppState {
            data_dir: PathBuf::new(),
            conn: Mutex::new(Err("Nope.".into())),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[])),
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        };
        assert_eq!(with(&state, |c| works::list(c).map_err(text)).unwrap_err(), "Nope.");
    }

    #[test]
    fn download_is_refused_while_the_source_is_off() {
        let d = tempfile::tempdir().unwrap();
        let c = Arc::new(Catalogs::new(d.path().join("catalogs")));
        let rec = Arc::new(crate::net::Recorded::new(&[]));
        let off = Settings { sources_off: vec!["manami".into()], ..Settings::default() };
        let e = download_catalog_of(&c, rec.clone(), &off, "manami").unwrap_err();
        assert_eq!(e, format!("Turn {} on first.", crate::catalog::site_name(crate::catalog::def("manami").unwrap())));
        assert!(rec.streamed().is_empty() && c.state(false).iter().all(|s| s.job.is_none()));
        assert!(download_catalog_of(&c, rec, &Settings::default(), "nope").is_err());
    }

    #[test]
    fn only_imdb_asks_for_the_cast_and_only_when_wanted() {
        let s = |imdb_cast| Settings { imdb_cast, ..Settings::default() };
        assert!(download_cast(&s(true), "imdb") && !download_cast(&s(false), "imdb") && !download_cast(&s(true), "openlibrary"));
    }

    /// A manami job held at its download until the gate is released.
    fn manami_downloading(c: &Arc<Catalogs>) -> Arc<crate::catalog::job::Gated> {
        let def = &crate::catalog::job::TINY_MANAMI;
        let g = crate::catalog::job::Gated::new(crate::net::Recorded::new(&[]).serving(
            def.files[0].url,
            crate::net::Served { file: "catalogs/manami/anime-offline-database.jsonl", gzip: false, ranges: true, tag: Some("t"), cuts: &[] },
        ));
        c.start_def(g.clone(), def, false).unwrap();
        crate::catalog::job::wait_for(|| g.entered() == 1);
        g
    }

    #[test]
    fn turning_a_source_off_stops_its_catalog_job() {
        let d = tempfile::tempdir().unwrap();
        let c = Arc::new(Catalogs::new(d.path().join("catalogs")));
        let g = manami_downloading(&c);
        cancel_for_off_sources(&c, &Settings { sources_off: vec!["manami".into()], ..Settings::default() });
        assert_eq!(c.state(false)[2].job.as_ref().unwrap().step, crate::catalog::Step::Stopping);
        g.release();
        crate::catalog::job::wait_for(|| c.state(false)[2].job.is_none());
        assert!(c.state(false)[2].problem.is_none() && c.installed("manami").is_none());
    }

    #[test]
    fn a_restore_that_turns_a_source_off_stops_its_catalog_job() {
        let (d, conn) = setup();
        let other = tempfile::tempdir().unwrap();
        let copy = db::open(other.path()).unwrap();
        settings::save(&copy, &Settings { sources_off: vec!["manami".into()], ..Settings::default() }).unwrap();
        let zip = other.path().join("copy.zip");
        backup::write_zip(&copy, other.path(), &zip).unwrap();
        let state = AppState {
            data_dir: d.path().to_path_buf(),
            conn: Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[])),
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        };
        let g = manami_downloading(&state.catalogs);
        restore_from(&state, &zip).unwrap();
        assert_eq!(state.catalogs.state(false)[2].job.as_ref().unwrap().step, crate::catalog::Step::Stopping);
        g.release();
        crate::catalog::job::wait_for(|| state.catalogs.state(false)[2].job.is_none());
    }

    #[test]
    fn a_restore_drops_tmdb_sections_180_days_old_at_once() {
        let (d, conn) = setup();
        let other = tempfile::tempdir().unwrap();
        let copy = db::open(other.path()).unwrap();
        copy.execute("INSERT INTO work (id, media_type, title, status, added_on, changed_at, source) VALUES (1, 'movie', 'Old', 'planned', '2026-01-01', '2026-01-01 00:00:00', 'tmdb')", []).unwrap();
        let ago = |days: i64| (now().date() - chrono::Duration::days(days)).to_string();
        for (kind, days) in [("cast", 180), ("trailer", 10)] {
            copy.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, ?1, 'tmdb', '[]', ?2)", [kind.to_string(), ago(days)]).unwrap();
        }
        let zip = other.path().join("copy.zip");
        backup::write_zip(&copy, other.path(), &zip).unwrap();
        let state = AppState {
            data_dir: d.path().to_path_buf(),
            conn: Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[])),
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        };
        std::fs::create_dir_all(d.path().join("discover")).unwrap();
        std::fs::write(d.path().join("discover/suggested-movie.json"), "{}").unwrap();
        restore_from(&state, &zip).unwrap();
        assert!(!d.path().join("discover").exists() && state.restores.load(Ordering::Relaxed) == 1, "the reasons of the other list go with it, and so do those still on their way");
        let kinds = with(&state, |c| Ok(c.prepare("SELECT kind FROM work_extra").unwrap().query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>())).unwrap();
        assert_eq!(kinds, ["trailer"]);
    }

    #[test]
    fn a_thumbnail_of_a_source_turned_off_in_the_settings_is_never_fetched() {
        let (d, conn) = setup();
        settings::save(&conn, &Settings { sources_off: vec!["tvmaze".into()], ..Settings::default() }).unwrap();
        let state = AppState {
            data_dir: d.path().to_path_buf(),
            conn: Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[])), // panics on any call
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        };
        let url = "https://static.tvmaze.com/uploads/images/medium_portrait/501/1253519.jpg";
        assert_eq!(tauri::async_runtime::block_on(thumb_for(&state, "tvmaze".into(), url.into())), Err("That Source is off.".to_owned()));
        assert!(!d.path().join("search").exists());
    }

    const TVMAZE_SHOW: &str = "https://api.tvmaze.com/shows/169?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_COVER: &str = "https://static.tvmaze.com/uploads/images/original_untouched/501/1253519.jpg";

    /// The state with a list in `d`, and TVmaze answering with Breaking Bad.
    fn state_with_tvmaze(d: &tempfile::TempDir, conn: Connection) -> AppState {
        AppState {
            data_dir: d.path().to_path_buf(),
            conn: Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(crate::net::Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))])),
            vault: Arc::new(crate::vault::MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(d.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        }
    }

    fn preview(state: &AppState) -> Result<Preview, String> {
        tauri::async_runtime::block_on(preview_of(state, MediaType::Series, "tvmaze".into(), "169".into()))
    }

    fn add(state: &AppState) -> Result<Added, String> {
        tauri::async_runtime::block_on(add_of(state, MediaType::Series, "tvmaze".into(), "169".into()))
    }

    /// Every row of every table the add writes.
    fn rows(state: &AppState) -> Vec<i64> {
        let tables = ["work", "pass", "event", "work_code", "external_rating", "work_extra", "topic", "work_topic"];
        with(state, |c| Ok(tables.iter().map(|t| c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap()).collect())).unwrap()
    }

    #[test]
    fn opening_a_result_shows_the_work_and_writes_nothing_in_the_list() {
        let (d, conn) = setup();
        let state = state_with_tvmaze(&d, conn);
        let before = rows(&state);
        let p = preview(&state).unwrap();
        assert_eq!(rows(&state), before);
        assert!(!d.path().join("covers").exists());
        assert_eq!((p.listed, p.missed.len()), (None, 0));
        let w = p.work.unwrap();
        assert_eq!((w.id, w.title.as_str(), w.total, w.cover), (0, "Breaking Bad", Some(62), None));
        assert!(!w.ratings.is_empty() && !w.topics.is_empty() && w.cast.is_some());
        assert!(d.path().join("search").join(p.cover.unwrap()).is_file());
    }

    #[test]
    fn adding_the_result_that_is_open_asks_no_source_again() {
        let (d, conn) = setup();
        let mut state = state_with_tvmaze(&d, conn);
        let shown = preview(&state).unwrap().work.unwrap();
        state.fetch = Arc::new(crate::net::Recorded::new(&[])); // panics on any call
        let added = add(&state).unwrap();
        assert!(!added.existing);
        let w = with(&state, |c| works::get(c, added.id).map_err(text)).unwrap();
        assert!(d.path().join("covers").join(w.cover.clone().unwrap()).is_file());
        let json = |w: Work| serde_json::to_value(Work { id: 0, cover: None, passes: vec![], ..w }).unwrap();
        assert_eq!(json(w), json(shown), "what is added is what was shown");
        // It is in the list now: its page opens that work, and adding it again does not make another.
        assert_eq!(preview(&state).unwrap().listed, Some(added.id));
        assert_eq!(add(&state).unwrap(), Added { id: added.id, existing: true, missed: vec![] });
    }

    #[test]
    fn what_was_fetched_is_used_once_the_same_day_and_for_that_result_only() {
        let (d, conn) = setup();
        let state = state_with_tvmaze(&d, conn);
        let seen = |state: &AppState| state.seen.lock().unwrap().is_some();
        preview(&state).unwrap();
        assert!(tauri::async_runtime::block_on(add_of(&state, MediaType::Series, "nope".into(), "169".into())).is_err());
        assert!(seen(&state));
        state.seen.lock().unwrap().as_mut().unwrap().on = now().date() - chrono::Days::new(1);
        add(&state).unwrap(); // asks again
        assert!(seen(&state));
    }

    #[test]
    fn what_was_fetched_is_forgotten_when_the_settings_change() {
        let (d, conn) = setup();
        let state = state_with_tvmaze(&d, conn);
        let before = rows(&state);
        preview(&state).unwrap();
        save_settings_of(&state, Settings { sources_off: vec!["tvmaze".into()], ..Settings::default() }).unwrap();
        assert!(add(&state).unwrap_err().contains("is not ready any more"), "a Source that is off adds nothing, not even from its earlier answer");
        assert_eq!(rows(&state), before);
    }

    #[test]
    fn a_cover_that_did_not_come_while_looking_is_asked_for_again_by_the_add() {
        let (d, conn) = setup();
        let mut state = state_with_tvmaze(&d, conn);
        let whole = std::mem::replace(&mut state.fetch, Arc::new(crate::net::Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 500, Some("not-json-example.html"))])));
        let p = preview(&state).unwrap();
        assert_eq!((p.work.is_some(), p.cover), (true, None));
        state.fetch = whole;
        let id = add(&state).unwrap().id;
        assert!(with(&state, |c| works::get(c, id).map_err(text)).unwrap().cover.is_some());
    }

    #[test]
    fn a_result_listed_under_another_code_opens_that_work() {
        let (d, conn) = setup();
        conn.execute("INSERT INTO work (id, media_type, title, status, added_on, changed_at) VALUES (7, 'series', 'Mine', 'finished', '2026-01-01', '2026-01-01 00:00:00')", []).unwrap();
        conn.execute("INSERT INTO work_code (work_id, source, code) VALUES (7, 'imdb', 'tt0903747')", []).unwrap();
        let state = state_with_tvmaze(&d, conn);
        let p = preview(&state).unwrap();
        assert_eq!((p.listed, p.work.is_none()), (Some(7), true));
    }

    #[test]
    fn a_result_whose_source_does_not_answer_says_so() {
        let (d, conn) = setup();
        let mut state = state_with_tvmaze(&d, conn);
        state.fetch = Arc::new(crate::net::Recorded::new(&[(TVMAZE_SHOW, 500, Some("not-json-example.html"))]));
        assert_eq!(preview(&state).unwrap_err(), "The site answered with an error (status 500). Try again later.");
        assert!(state.seen.lock().unwrap().is_none());
    }

    #[test]
    fn theme_file_over_64_kib_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.json");
        std::fs::write(&big, vec![b' '; TEXT_LIMIT + 1]).unwrap();
        assert!(read_small_text(&big, THEME).unwrap_err().contains("64 KiB"));
        let ok = dir.path().join("ok.json");
        std::fs::write(&ok, vec![b' '; TEXT_LIMIT]).unwrap();
        assert_eq!(read_small_text(&ok, THEME).unwrap().len(), TEXT_LIMIT);
    }

    #[test]
    fn theme_file_not_utf8_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.yaml");
        std::fs::write(&bad, [0x62, 0xff, 0xfe]).unwrap();
        assert!(read_small_text(&bad, THEME).unwrap_err().contains("UTF-8"));
    }
}
