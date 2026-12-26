pub mod backup;
pub mod calendar;
pub mod canvas;
pub mod catalog;
pub mod check;
pub mod cinemas;
pub mod collections;
pub mod commands;
pub mod covers;
pub mod db;
pub mod discover;
pub mod folders;
pub mod found;
pub mod import;
pub mod journal;
pub mod net;
pub mod news;
pub mod notes;
pub mod own_cinemas;
pub mod parts;
pub mod people;
pub mod released;
pub mod settings;
pub mod sources;
pub mod spent;
pub mod stats;
pub mod sync;
pub mod tags;
pub mod topics;
pub mod vault;
pub mod works;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Local;
use tauri::Manager;

use commands::{open_problem, AppState};

/// An empty variable counts as not set.
fn data_dir_from(env: Option<OsString>, fallback: PathBuf) -> PathBuf {
    env.filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or(fallback)
}

pub fn run() {
    tauri::Builder::default()
        // Must come first: a second launch only brings the first window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = data_dir_from(std::env::var_os("MYLARPLIST_DATA_DIR"), app.path().app_data_dir()?);
            let mut backup_problem = None;
            let conn = match db::open(&data_dir) {
                Ok(conn) => {
                    let covers = data_dir.join("covers");
                    // Without the folder covers just do not show; importing one explains itself.
                    let _ = std::fs::create_dir_all(&covers);
                    let _ = app.asset_protocol_scope().allow_directory(std::path::absolute(&covers).unwrap_or(covers), false);
                    // Search thumbnails: dropped at every start, shown through the same protocol.
                    covers::clear_thumbs(&data_dir);
                    // Before the daily copy, which would carry them.
                    let _ = notes::sweep_photos(&conn, &data_dir);
                    // TMDB data is kept six months at most, with or without the check at open.
                    let _ = works::purge_tmdb_extras(&conn, Local::now().date_naive());
                    let _ = sources::try_refused_again(&conn, Local::now().date_naive());
                    let search = data_dir.join("search");
                    let _ = app.asset_protocol_scope().allow_directory(std::path::absolute(&search).unwrap_or(search), false);
                    let copy = settings::load(&conn).map_err(|e| e.to_string()).and_then(|s| {
                        let folder = backup::target_folder(s.backup_folder.as_deref(), &data_dir).map_err(|e| e.to_string())?;
                        backup::daily(&conn, &data_dir, &folder, Local::now().naive_local()).map_err(|e| e.to_string())
                    });
                    // A failed copy never stops the list from opening.
                    backup_problem = copy.err();
                    Ok(conn)
                }
                Err(e) => Err(open_problem(&e, &data_dir)),
            };
            let offline = std::env::var_os("MYLARPLIST_OFFLINE").is_some();
            let fetch = Arc::new(net::Web::new(env!("CARGO_PKG_VERSION"), offline));
            let vault = Arc::new(vault::WindowsVault::new(&data_dir));
            let catalogs = Arc::new(catalog::Catalogs::new(data_dir.join("catalogs")));
            // Nothing is being built at start: what a build left half-done goes.
            catalogs.tidy();
            app.manage(AppState { data_dir, conn: Mutex::new(conn), backup_problem, fetch, vault, catalogs, synced: Default::default(), seen: Default::default(), restores: Default::default(), asking: Default::default(), import: Default::default() });
            commands::refresh_at_open(&app.state::<AppState>());
            if check::wanted(&app.state::<AppState>().conn, offline) {
                check::start(app.handle().clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::boot,
            commands::list_works,
            commands::get_work,
            commands::create_work,
            commands::edit_work,
            commands::delete_work,
            commands::set_status,
            commands::set_pass_dates,
            commands::set_pass_minutes,
            commands::set_link,
            commands::start_again,
            commands::set_progress,
            commands::set_total,
            commands::set_score,
            commands::set_review,
            commands::set_part_score,
            commands::set_part_review,
            commands::set_part_count,
            commands::set_owned,
            commands::follow_edition,
            commands::works_of_person,
            commands::get_calendar,
            commands::set_theaters_until,
            commands::add_schedule,
            commands::save_schedule,
            commands::delete_schedule,
            commands::save_calendar,
            commands::list_notes,
            commands::add_note,
            commands::add_photo,
            commands::save_note,
            commands::delete_note,
            commands::list_canvases,
            commands::open_canvas,
            commands::add_canvas,
            commands::save_canvas,
            commands::delete_canvas,
            commands::pick_picture,
            commands::remove_picture,
            commands::set_tags,
            commands::list_tags,
            commands::set_tag_color,
            commands::rename_tag,
            commands::delete_tag,
            commands::list_collections,
            commands::get_collection,
            commands::create_collection,
            commands::edit_collection,
            commands::delete_collection,
            commands::add_to_collection,
            commands::remove_from_collection,
            commands::move_in_collection,
            commands::collections_of_work,
            commands::journal_page,
            commands::hide_journal_entry,
            commands::get_stats,
            commands::list_topics,
            commands::get_settings,
            commands::save_settings,
            commands::reset_tiers,
            commands::pick_backup_folder,
            commands::backup_now,
            commands::export_list,
            commands::restore_list,
            commands::read_theme_file,
            commands::save_theme_file,
            commands::delete_type,
            commands::open_data_folder,
            commands::sources_state,
            commands::save_key,
            commands::import_keys,
            commands::import_pick,
            commands::import_server,
            commands::import_state,
            commands::import_rows,
            commands::import_stop,
            commands::import_again,
            commands::import_close,
            commands::import_write,
            commands::search_sources,
            commands::search_more,
            commands::discover,
            commands::suggested,
            commands::releases,
            commands::released,
            commands::cinemas,
            commands::list_folders,
            commands::save_folder,
            commands::put_in_folder,
            commands::delete_folder,
            commands::set_folder_cover,
            commands::remove_folder_cover,
            commands::list_own_cinemas,
            commands::add_own_cinema,
            commands::rename_own_cinema,
            commands::delete_own_cinema,
            commands::show_in_own_cinema,
            commands::season,
            commands::hide_work,
            commands::get_queue,
            commands::keep_queue,
            commands::unhide_work,
            commands::list_hidden,
            commands::list_news,
            commands::close_news,
            commands::best_known,
            commands::list_codes,
            commands::preview_from_source,
            commands::add_from_source,
            commands::sync_work,
            commands::search_thumb,
            commands::catalog_thumb,
            commands::catalog_pictures,
            commands::remove_key,
            commands::open_link,
            commands::catalogs_state,
            commands::download_catalog,
            commands::cancel_catalog,
            commands::delete_catalog,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MyLarpList");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_data_dir_variable_counts_as_not_set() {
        let fallback = PathBuf::from("C:/app-data");
        assert_eq!(data_dir_from(None, fallback.clone()), fallback);
        assert_eq!(data_dir_from(Some("".into()), fallback.clone()), fallback);
        assert_eq!(data_dir_from(Some("D:/tmp".into()), fallback), PathBuf::from("D:/tmp"));
    }
}
