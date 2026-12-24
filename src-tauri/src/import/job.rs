//! One import at a time: what the files said, the search for its works, which goes on while the person does other things, and the writing of what they chose.
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;
use tauri::Manager;

use super::place::{self, Ask, Candidate, Row};
use super::write::{self, Options, Pick, Report};
use super::{Left, Told, SERVICES};
use crate::commands::{self, locked, text, AppState};
use crate::works::{MediaType, Status};
use crate::{backup, settings};

pub struct Session {
    /// What the files said, but for its entries, which are in `rows`.
    told: Told,
    rows: Vec<Row>,
    /// Of the search that goes on, or of the last one. Each search has its own.
    stop: Arc<AtomicBool>,
    looking: bool,
    done: usize,
    problem: Option<String>,
}

/// What the screen shows of the import.
#[derive(Debug, Serialize)]
pub struct ImportState {
    services: Vec<&'static str>,
    works: usize,
    /// How many of them were looked for.
    done: usize,
    looking: bool,
    /// Why some were not found, when a Source failed.
    problem: Option<String>,
    left: Vec<Left>,
    vague: usize,
    /// How many lists and Tags the files have.
    lists: usize,
    tags: usize,
}

/// A row for the review: what tells one work from another, and nothing of what the person wrote.
#[derive(Debug, Serialize)]
pub struct Line {
    title: String,
    /// False: the title is only its code, so there is nothing to add by hand.
    named: bool,
    year: Option<i32>,
    creator: String,
    media_type: MediaType,
    status: Option<Status>,
    score: Option<u8>,
    /// How many times it was finished.
    times: usize,
    last: Option<NaiveDate>,
    found: Vec<Candidate>,
    sure: bool,
    looked: bool,
}

#[derive(Debug, Serialize)]
pub struct Wrote {
    #[serde(flatten)]
    report: Report,
    /// What the files had that is no work of the review, and what else there is to know of them.
    unread: Vec<Left>,
    /// Where the copy from before is.
    backup: String,
    /// The app does not look for news at the start, so nothing completes the new works by itself.
    check_off: bool,
}

const BUSY: &str = "Wait for the search to end, or stop it.";
const NONE: &str = "There is no import open. Choose the files again.";

fn open<T>(state: &AppState, f: impl FnOnce(&mut Option<Session>) -> T) -> T {
    f(&mut state.import.lock().unwrap_or_else(PoisonError::into_inner))
}

fn names(all: impl Iterator<Item = String>) -> usize {
    all.map(|n| n.to_lowercase()).collect::<std::collections::HashSet<_>>().len()
}

/// The import that is open, if any.
pub fn view(state: &AppState) -> Option<ImportState> {
    open(state, |s| {
        s.as_ref().map(|s| ImportState {
            services: s.told.services.iter().filter_map(|id| SERVICES.iter().find(|(i, _)| i == id)).map(|(_, name)| *name).collect(),
            works: s.rows.len(),
            done: s.done,
            looking: s.looking,
            problem: s.problem.clone(),
            left: s.told.left.clone(),
            vague: s.told.vague,
            lists: names(s.rows.iter().flat_map(|r| r.entry.lists.iter().map(|(n, _)| n.clone()))),
            tags: names(s.rows.iter().flat_map(|r| r.entry.tags.iter().cloned())),
        })
    })
}

/// The rows to review, once the search is over.
pub fn lines(state: &AppState) -> Result<Vec<Line>, String> {
    open(state, |s| {
        let s = s.as_ref().ok_or(NONE)?;
        if s.looking {
            return Err(BUSY.to_owned());
        }
        let line = |r: &Row| {
            let e = &r.entry;
            Line {
                title: e.shown(),
                named: !e.title.is_empty(),
                year: e.year,
                creator: e.creator.clone(),
                media_type: e.media_type,
                status: e.status,
                score: e.score,
                times: e.passes.len(),
                last: e.passes.iter().filter_map(|p| p.finished).max(),
                found: r.found.clone(),
                sure: r.sure,
                looked: r.looked,
            }
        };
        Ok(s.rows.iter().map(line).collect())
    })
}

/// Opens an import with what the files said, in the place of the one that was open.
pub fn begin(state: &AppState, mut told: Told) {
    let rows = std::mem::take(&mut told.entries).into_iter().map(Row::new).collect();
    open(state, |s| {
        if let Some(old) = s.replace(Session { told, rows, stop: Arc::default(), looking: false, done: 0, problem: None }) {
            old.stop.store(true, Ordering::Relaxed);
        }
    });
}

pub fn stop(state: &AppState) {
    open(state, |s| s.iter().for_each(|s| s.stop.store(true, Ordering::Relaxed)));
}

pub fn close(state: &AppState) {
    stop(state);
    open(state, |s| *s = None);
}

/// Marks the search as going on, so that no other starts, and gives what it needs.
fn claim(state: &AppState) -> Option<(Arc<AtomicBool>, Vec<Row>)> {
    open(state, |s| {
        let s = s.as_mut().filter(|s| !s.looking)?;
        (s.looking, s.problem, s.stop) = (true, None, Arc::default());
        Some((s.stop.clone(), s.rows.clone()))
    })
}

/// Looks for the works not looked for yet, on a thread of its own.
pub fn look(app: tauri::AppHandle) {
    let state = app.state::<AppState>();
    if let Some((stop, rows)) = claim(&state) {
        let app = app.clone();
        std::thread::spawn(move || search(&app.state::<AppState>(), stop, rows));
    }
}

fn search(state: &AppState, stop: Arc<AtomicBool>, mut rows: Vec<Row>) {
    // Another import may be open by now: what this search says is not of it.
    let mine = |f: &mut dyn FnMut(&mut Session)| open(state, |s| s.as_mut().filter(|s| Arc::ptr_eq(&s.stop, &stop)).map(f)).is_some();
    let tell = |done, _| {
        mine(&mut |s| s.done = done);
    };
    let ask = Ask { conn: &state.conn, f: state.fetch.as_ref(), vault: state.vault.as_ref(), catalogs: &state.catalogs, stop: &stop, now: commands::now(), tell: &tell };
    let end = catch_unwind(AssertUnwindSafe(|| place::find(&ask, &mut rows))).unwrap_or_else(|_| Err("The search stopped by an error of the app. Look for the rest again.".to_owned()));
    let problem = end.unwrap_or_else(Some);
    mine(&mut |s| {
        s.done = rows.iter().filter(|r| r.looked).count();
        (s.rows, s.looking, s.problem) = (std::mem::take(&mut rows), false, problem.clone());
    });
}

/// Saves a copy of the whole list, then writes what the person chose, all of it or nothing. The import is over when it works, and stays open when it does not.
pub fn write(state: &AppState, picks: &[Pick], o: &Options, now: NaiveDateTime) -> Result<Wrote, String> {
    // Taken out, so that a second click finds nothing to write.
    let s = open(state, |s| match s {
        None => Err(NONE),
        Some(s) if s.looking => Err(BUSY),
        Some(s) if s.rows.len() != picks.len() => Err("The review is not of these files. Open it again."),
        _ => s.take().ok_or(NONE),
    })?;
    let wrote = locked(&state.conn, |c| {
        let settings = settings::load(c).map_err(text)?;
        let ready = place::ready(c, state.vault.as_ref(), &settings).map_err(text)?;
        let copy = backup::unused_name(&state.data_dir.join("backups"), &format!("before-import-{}", now.date()));
        backup::write_zip(c, &state.data_dir, &copy).map_err(text)?;
        let tx = c.transaction().map_err(text)?;
        let report = write::write(&tx, &s.rows, picks, &s.told.about, &ready, o, now).map_err(text)?;
        tx.commit().map_err(text)?;
        Ok(Wrote { report, unread: s.told.left.clone(), backup: copy.display().to_string(), check_off: !settings.check_at_open })
    });
    if wrote.is_err() {
        open(state, |now| now.get_or_insert(s).looking = false);
    }
    wrote
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::place::tests::{entry, list};
    use super::super::{tests::on, Entry};
    use super::*;
    use crate::catalog::Catalogs;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::MediaType::{BoardGame, Movie};

    const ALL: Options = Options { lists: true, tags: true, plans: false, unsaid: Status::Planned };

    fn state(dir: &tempfile::TempDir, conn: Connection) -> AppState {
        AppState {
            data_dir: dir.path().to_path_buf(),
            conn: std::sync::Mutex::new(Ok(conn)),
            backup_problem: None,
            fetch: Arc::new(Recorded::new(&[])),
            vault: Arc::new(MemoryVault::default()),
            catalogs: Arc::new(Catalogs::new(dir.path().join("catalogs"))),
            synced: Default::default(),
            seen: Default::default(),
            restores: Default::default(),
            asking: Default::default(),
            import: Default::default(),
        }
    }

    /// A list with Heat, and a file with it, a board game with its code, and a film that no one is asked for: TMDB has no key.
    fn told() -> Told {
        let heat = Entry { status: Some(Status::Finished), passes: vec![on("2024-02-09")], score: Some(90), lists: vec![("Sunday".into(), 1)], ..entry(Movie, "Heat", Some(1995), &[]) };
        let left = vec![Left { title: "Pilot".into(), why: "It is one episode.".into() }];
        Told { left, services: vec!["letterboxd", "boardgamegeek"], entries: vec![heat, entry(BoardGame, "Harbor", None, &[("boardgamegeek", "13")])], ..Told::default() }
    }

    fn setup() -> (tempfile::TempDir, AppState) {
        let (dir, conn) = list(&[(Movie, "Heat", Some(1995), "", Status::Finished, &[])]);
        let state = state(&dir, conn.into_inner().unwrap().unwrap());
        (dir, state)
    }

    fn look_now(state: &AppState) {
        let (stop, rows) = claim(state).unwrap();
        search(state, stop, rows);
    }

    #[test]
    fn an_import_is_found_reviewed_and_written_once() {
        let (_d, state) = setup();
        begin(&state, told());
        look_now(&state);
        let v = view(&state).unwrap();
        assert_eq!((v.services.as_slice(), v.works, v.done, v.looking, v.lists), (&["Letterboxd", "BoardGameGeek"][..], 2, 2, false, 1));
        let all = lines(&state).unwrap();
        assert!(all.iter().all(|l| l.sure) && all[0].found[0].work_id == Some(1));
        assert_eq!(write(&state, &[Pick::One(0)], &ALL, commands::now()).unwrap_err(), "The review is not of these files. Open it again.");
        let wrote = write(&state, &[Pick::One(0), Pick::One(0)], &ALL, commands::now()).unwrap();
        assert_eq!((wrote.report.added, wrote.report.filled, wrote.check_off), (1, 1, false));
        assert!(std::path::Path::new(&wrote.backup).is_file());
        let sent = serde_json::to_value(&wrote).unwrap();
        assert_eq!((&sent["added"], &sent["unread"][0]["title"]), (&1.into(), &"Pilot".into()));
        assert_eq!(write(&state, &[Pick::One(0), Pick::One(0)], &ALL, commands::now()).unwrap_err(), NONE);
    }

    #[test]
    fn a_search_that_goes_on_lets_nothing_be_written() {
        let (_d, state) = setup();
        begin(&state, told());
        let (stop, rows) = claim(&state).unwrap();
        assert!(claim(&state).is_none(), "one search at a time");
        assert_eq!((lines(&state).unwrap_err(), write(&state, &[Pick::Out, Pick::Out], &ALL, commands::now()).unwrap_err()), (BUSY.to_owned(), BUSY.to_owned()));
        // Other files are chosen in the middle of it: what it finds is of no one.
        begin(&state, Told { entries: vec![entry(Movie, "Tide", None, &[])], ..Told::default() });
        assert!(stop.load(Ordering::Relaxed));
        search(&state, stop, rows);
        assert_eq!((view(&state).unwrap().works, view(&state).unwrap().done), (1, 0));
    }

    #[test]
    fn a_write_that_fails_leaves_the_import_and_the_list_as_they_were() {
        let (_d, state) = setup();
        begin(&state, told());
        look_now(&state);
        locked(&state.conn, |c| c.execute_batch("CREATE TRIGGER no BEFORE INSERT ON work BEGIN SELECT RAISE(ABORT, 'no'); END").map_err(text)).unwrap();
        assert!(write(&state, &[Pick::One(0), Pick::One(0)], &ALL, commands::now()).is_err());
        let score: Option<u8> = locked(&state.conn, |c| c.query_row("SELECT score FROM work", [], |r| r.get(0)).map_err(text)).unwrap();
        assert_eq!((score, view(&state).unwrap().done), (None, 2));
        close(&state);
        assert!(view(&state).is_none());
    }

    #[test]
    fn a_pick_is_read_as_the_screen_sends_it() {
        let picks: Vec<Pick> = serde_json::from_str(r#"["out", "hand", {"one": 2}]"#).unwrap();
        assert_eq!(picks, [Pick::Out, Pick::Hand, Pick::One(2)]);
    }
}
