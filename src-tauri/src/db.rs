use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction};

use crate::backup::{self, BackupError};
use crate::topics::STARTER;

pub const FILE: &str = "mylarplist.db";

pub(crate) const MIGRATIONS: &[&str] = &[include_str!("../migrations/001.sql"), include_str!("../migrations/002.sql"), include_str!("../migrations/003.sql"), include_str!("../migrations/004.sql"), include_str!("../migrations/005.sql"), include_str!("../migrations/006.sql"), include_str!("../migrations/007.sql"), include_str!("../migrations/008.sql"), include_str!("../migrations/009.sql"), include_str!("../migrations/010.sql"), include_str!("../migrations/011.sql"), include_str!("../migrations/012.sql"), include_str!("../migrations/013.sql"), include_str!("../migrations/014.sql"), include_str!("../migrations/015.sql"), include_str!("../migrations/016.sql"), include_str!("../migrations/017.sql"), include_str!("../migrations/018.sql"), include_str!("../migrations/019.sql"), include_str!("../migrations/020.sql"), include_str!("../migrations/021.sql")];
pub const LATEST: usize = MIGRATIONS.len();

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("The list file is damaged. Details: {0}.")]
    Damaged(String),
    #[error("The list file was saved by a newer version of MyLarpList (data version {found}). Update MyLarpList to open it.")]
    Newer { found: usize },
    #[error("A copy could not be saved before updating the list, so nothing was changed. {0}")]
    Backup(#[from] BackupError),
    #[error("The list file or its folder could not be used. Details: {0}.")]
    Io(#[from] std::io::Error),
    #[error("The list could not be opened. Details: {0}.")]
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                OpenError::Damaged(e.to_string())
            }
            _ => OpenError::Sql(e),
        }
    }
}

pub fn version(conn: &Connection) -> rusqlite::Result<usize> {
    conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map(|v| v as usize)
}

fn apply(tx: &Transaction, from: usize, to: usize, migrations: &[&str]) -> rusqlite::Result<()> {
    for v in from..to.min(migrations.len()) {
        tx.execute_batch(migrations[v])?;
        tx.pragma_update(None, "user_version", (v + 1) as i64)?;
    }
    Ok(())
}

/// Does not insert the starter topics: restoring a backup uses this.
pub fn migrate(conn: &mut Connection, to: usize) -> rusqlite::Result<()> {
    migrate_with(conn, to, MIGRATIONS)
}

fn migrate_with(conn: &mut Connection, to: usize, migrations: &[&str]) -> rusqlite::Result<()> {
    // PRAGMA foreign_keys does nothing inside a transaction, so it is switched here, around them.
    // Rebuilding a table with foreign keys on would delete the rows that point at it.
    let was_on: bool = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
    conn.pragma_update(None, "foreign_keys", false)?;
    let result = (|| {
        for v in version(conn)?..to.min(migrations.len()) {
            let tx = conn.transaction()?;
            apply(&tx, v, v + 1, migrations)?;
            if tx.prepare("PRAGMA foreign_key_check")?.query([])?.next()?.is_some() {
                return Err(rusqlite::Error::SqliteFailure(
                    rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
                    Some("the update would leave rows pointing at rows that do not exist".into()),
                ));
            }
            tx.commit()?;
        }
        Ok(())
    })();
    let restored = conn.pragma_update(None, "foreign_keys", was_on);
    result.and(restored)
}

/// Looks at an existing file without any chance of writing to it.
/// A read-only connection never checkpoints a -wal into the main file.
fn inspect(path: &Path, latest: usize) -> Result<usize, OpenError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let found = version(&conn)?;
    if found > latest {
        return Err(OpenError::Newer { found });
    }
    let report: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if report != "ok" {
        return Err(OpenError::Damaged(report));
    }
    Ok(found)
}

pub fn open(data_dir: &Path) -> Result<Connection, OpenError> {
    open_with(data_dir, MIGRATIONS)
}

pub(crate) fn open_with(data_dir: &Path, migrations: &[&str]) -> Result<Connection, OpenError> {
    let latest = migrations.len();
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join(FILE);
    let found = if path.exists() { inspect(&path, latest)? } else { 0 };
    let mut conn = Connection::open(&path)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    if found == 0 {
        // One transaction, so a crash cannot leave a new file without its starter topics.
        let tx = conn.transaction()?;
        apply(&tx, 0, latest, migrations)?;
        for name in STARTER {
            tx.execute("INSERT INTO topic (name) VALUES (?1)", [name])?;
        }
        tx.commit()?;
    } else {
        if found < latest {
            // If the copy cannot be written, the update does not happen.
            let base = format!("before-update-v{found}-{}", chrono::Local::now().format("%Y-%m-%d"));
            backup::write_zip(&conn, data_dir, &backup::unused_name(&data_dir.join("backups"), &base))?;
        }
        migrate_with(&mut conn, latest, migrations)?;
    }
    // Only now: the migrations ran with foreign keys off.
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(dir.path()).unwrap();
        assert_eq!(version(&conn).unwrap(), LATEST);
        let n: i64 = conn.query_row("SELECT count(*) FROM topic", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, STARTER.len());
        drop(conn);
        let conn = open(dir.path()).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM topic", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, STARTER.len());
    }

    #[test]
    fn damaged_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        std::fs::write(&path, b"not a database").unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Damaged(_))));
        assert_eq!(std::fs::read(&path).unwrap(), b"not a database");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn newer_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 999).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Newer { found: 999 })));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(version(&Connection::open(&path).unwrap()).unwrap(), 999);
    }

    fn copy_dir(from: &Path, to: &Path) {
        for f in std::fs::read_dir(from).unwrap() {
            let f = f.unwrap();
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }

    #[test]
    fn newer_wal_file_is_kept() {
        let live = tempfile::tempdir().unwrap();
        let conn = open(live.path()).unwrap();
        conn.execute("INSERT INTO topic (name) VALUES ('Extra')", []).unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        // Copy while open: the version bump still lives only in the -wal.
        let dir = tempfile::tempdir().unwrap();
        copy_dir(live.path(), dir.path());
        drop(conn);
        let path = dir.path().join(FILE);
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Newer { found: 999 })));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn corrupt_content_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(dir.path()).unwrap();
        for i in 0..2000 {
            conn.execute("INSERT INTO topic (name) VALUES (?1)", [format!("Topic number {i} with some padding text")]).unwrap();
        }
        drop(conn);
        let path = dir.path().join(FILE);
        let mut bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 8 * 4096);
        let mid = bytes.len() / 2;
        bytes[mid..mid + 4096].fill(0xFF);
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Damaged(_))));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn good_file_with_pending_wal_opens() {
        let live = tempfile::tempdir().unwrap();
        let conn = open(live.path()).unwrap();
        conn.execute("INSERT INTO topic (name) VALUES ('Last write')", []).unwrap();
        let dir = tempfile::tempdir().unwrap();
        copy_dir(live.path(), dir.path());
        let copy = open(dir.path()).unwrap();
        let n: i64 = copy.query_row("SELECT count(*) FROM topic WHERE name = 'Last write'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn upgrade_keeps_every_row() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open_with(dir.path(), &MIGRATIONS[..1]).unwrap();
        conn.execute_batch(
            "INSERT INTO work (id, media_type, title, status, added_on, changed_at) VALUES
               (1, 'movie', 'One', 'finished', '2026-12-01', '2026-12-01 10:00:00'),
               (2, 'anime', 'Two', 'planned', '2026-12-01', '2026-12-01 10:00:00');
             INSERT INTO pass (work_id, finished_on) VALUES (1, '2026-12-01'), (1, NULL), (2, NULL);
             INSERT INTO event (work_id, kind, on_date, score) VALUES (1, 'scored', '2026-12-01', 90), (1, 'planned', '2026-12-01', NULL), (2, 'planned', '2026-12-01', NULL);
             INSERT INTO work_topic (work_id, topic_id, position) VALUES (1, 1, 0), (2, 2, 0);",
        )
        .unwrap();
        let counts = |c: &Connection| -> Vec<i64> {
            ["work", "pass", "event", "work_topic", "topic"].map(|t| c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap()).to_vec()
        };
        let before = counts(&conn);
        assert_eq!(before[..4], [2, 3, 3, 2]);
        drop(conn);
        let conn = open(dir.path()).unwrap();
        assert_eq!(version(&conn).unwrap(), LATEST);
        assert_eq!(counts(&conn), before);
        assert_eq!(conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        let copies: Vec<String> = std::fs::read_dir(dir.path().join("backups")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(copies.len() == 1 && copies[0].starts_with("before-update-v1-"), "{copies:?}");
        let (done, journal): (i64, i64) = conn.query_row("SELECT max(done), min(in_journal) FROM pass", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((done, journal), (0, 1));
        let totals: i64 = conn.query_row("SELECT count(*) FROM work WHERE total IS NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(totals, 2);
    }

    #[test]
    fn migration_006_clears_the_last_check_of_works_from_a_source_and_touches_nothing_else() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, 5).unwrap();
        conn.execute_batch(
            "INSERT INTO work (id, media_type, title, status, added_on, changed_at, score, review, source, fetched_at, checked_at) VALUES
               (1, 'series', 'From a Source', 'in_progress', '2026-01-01', '2026-01-02 10:00:00', 90, 'Mine.', 'tvmaze', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (2, 'movie', 'By hand', 'finished', '2026-01-01', '2026-01-02 10:00:00', NULL, '', NULL, NULL, '2026-01-04 10:00:00');
             INSERT INTO pass (work_id, started_on, finished_on, done) VALUES (1, '2026-01-01', NULL, 3), (2, NULL, '2026-01-02', 0);
             INSERT INTO event (work_id, kind, on_date, score) VALUES (1, 'scored', '2026-01-02', 90), (2, 'planned', '2026-01-01', NULL);
             INSERT INTO topic (id, name) VALUES (1, 'Drama');
             INSERT INTO work_topic (work_id, topic_id, position) VALUES (1, 1, 0), (2, 1, 0);
             INSERT INTO tag (id, name) VALUES (1, 'Rewatch');
             INSERT INTO work_tag (work_id, tag_id) VALUES (1, 1);",
        )
        .unwrap();
        let rows = |c: &Connection| -> Vec<Vec<rusqlite::types::Value>> {
            let mut all = vec![];
            for table in ["work", "pass", "event", "work_topic", "work_tag"] {
                let mut stmt = c.prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2")).unwrap();
                let keep: Vec<usize> = stmt.column_names().enumerate().filter(|(_, n)| *n != "checked_at").map(|(i, _)| i).collect();
                all.extend(stmt.query_map([], |r| keep.iter().map(|&i| r.get(i)).collect()).unwrap().map(Result::unwrap));
            }
            all
        };
        let before = rows(&conn);
        migrate(&mut conn, 6).unwrap();
        assert_eq!(rows(&conn), before);
        let checked: Vec<Option<String>> = conn.prepare("SELECT checked_at FROM work ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(checked, [None, Some("2026-01-04 10:00:00".to_string())]);
        // `links` is allowed already, so stage D needs no rebuild of the table.
        conn.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, 'links', 'myanimelist', '[]', '2026-01-05')", []).unwrap();
    }

    #[test]
    fn migration_007_keeps_every_section_accepts_a_crew_and_asks_again_only_for_movies_and_series() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut conn, 6).unwrap();
        conn.execute_batch(
            "INSERT INTO work (id, media_type, title, status, added_on, changed_at, source, checked_at) VALUES
               (1, 'movie', 'A movie', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-04 10:00:00'),
               (2, 'manga', 'A manga', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'mangadex', '2026-01-04 10:00:00'),
               (3, 'movie', 'By hand', 'planned', '2026-01-01', '2026-01-02 10:00:00', NULL, '2026-01-04 10:00:00');
             INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, 'cast', 'tmdb', '[]', '2026-01-03'), (2, 'facts', 'mangadex', '[]', '2026-01-03');",
        )
        .unwrap();
        migrate(&mut conn, 7).unwrap();
        conn.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, 'crew', 'tmdb', '[]', '2026-01-05')", []).unwrap();
        let rows: Vec<(i64, String, String, String)> =
            conn.prepare("SELECT work_id, kind, source, fetched_on FROM work_extra ORDER BY 1, 2").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(Result::unwrap).collect();
        let row = |id: i64, kind: &str, source: &str, on: &str| (id, kind.to_string(), source.to_string(), on.to_string());
        assert_eq!(rows, [row(1, "cast", "tmdb", "2026-01-03"), row(1, "crew", "tmdb", "2026-01-05"), row(2, "facts", "mangadex", "2026-01-03")]);
        let checked: Vec<bool> = conn.prepare("SELECT checked_at IS NOT NULL FROM work ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(checked, [false, true, true]);
        // The sections still go with their work.
        conn.execute("DELETE FROM work WHERE id = 1", []).unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM work_extra", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    }

    #[test]
    fn migration_010_shows_the_section_the_review_moved_to_unless_the_review_was_hidden() {
        for (story, scores) in [(true, true), (false, false)] {
            let dir = tempfile::tempdir().unwrap();
            let mut conn = open_with(dir.path(), &MIGRATIONS[..9]).unwrap();
            let mut s = crate::settings::Settings::default();
            for slot in &mut s.work_sections {
                slot.shown = slot.key != "scores" && (slot.key != "story" || story);
            }
            crate::settings::save(&conn, &s).unwrap();
            migrate(&mut conn, 10).unwrap();
            let shown: Vec<_> = crate::settings::load(&conn).unwrap().work_sections.into_iter().filter(|s| s.key == "scores" || s.key == "story").map(|s| (s.key, s.shown)).collect();
            assert_eq!(shown, [("scores".to_owned(), scores), ("story".to_owned(), story)]);
        }
    }

    #[test]
    fn migration_011_asks_again_for_a_work_fetched_today_and_leaves_one_made_by_hand() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..10]).unwrap();
        conn.execute_batch("INSERT INTO work (media_type, title, status, added_on, changed_at, source, fetched_at, checked_at) SELECT 'series', t, 'planned', '2026-12-08', '2026-12-08 09:00:00', s, f, f FROM (SELECT 'today' t, 'tvmaze' s, datetime('now','localtime') f UNION ALL SELECT 'before', 'tvmaze', '2026-01-02 03:04:05' UNION ALL SELECT 'mine', NULL, '2026-01-02 03:04:05')").unwrap();
        migrate(&mut conn, 11).unwrap();
        let stamps: Vec<(String, bool, bool)> = conn.prepare("SELECT title, fetched_at IS NULL, checked_at IS NULL FROM work ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(stamps, [("today".into(), true, true), ("before".into(), false, true), ("mine".into(), false, false)]);
    }

    #[test]
    fn migration_012_asks_again_only_for_what_is_still_coming_out() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..11]).unwrap();
        conn.execute_batch("INSERT INTO work (media_type, title, status, added_on, changed_at, source, release, checked_at) SELECT m, m, 'planned', '2026-12-08', '2026-12-08 09:00:00', 'kitsu', r, '2026-01-02 03:04:05' FROM (SELECT 'anime' m, 'running' r UNION ALL SELECT 'series', NULL UNION ALL SELECT 'anime', 'ended' UNION ALL SELECT 'manga', 'running')").unwrap();
        migrate(&mut conn, 12).unwrap();
        let again: Vec<bool> = conn.prepare("SELECT checked_at IS NULL FROM work ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(again, [true, true, false, false]);
    }

    #[test]
    fn migration_013_drops_the_news_of_what_does_not_come_out_in_parts() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..12]).unwrap();
        conn.execute_batch("INSERT INTO work (id, media_type, title, status, added_on, changed_at) VALUES (1, 'book', 'B', 'finished', '2026-12-08', '2026-12-08 09:00:00'), (2, 'anime', 'A', 'finished', '2026-12-08', '2026-12-08 09:00:00');
            INSERT INTO news (work_id, said, found_on) VALUES (1, 'Now 320 in total', '2026-12-09'), (2, 'Now 24 in total', '2026-12-09')").unwrap();
        migrate(&mut conn, 13).unwrap();
        let left: Vec<(i64, bool)> = conn.prepare("SELECT work_id, closed FROM news").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(left, [(2, false)]);
    }

    #[test]
    fn migration_014_keeps_every_section_accepts_volumes_and_asks_again_only_for_anime_and_manga() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..13]).unwrap();
        conn.execute_batch(
            "INSERT INTO work (id, media_type, title, status, added_on, changed_at, source, checked_at) VALUES
               (1, 'manga', 'A manga', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'mangadex', '2026-01-04 10:00:00'),
               (2, 'anime', 'An anime', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'kitsu', '2026-01-04 10:00:00'),
               (3, 'movie', 'A movie', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-04 10:00:00'),
               (4, 'manga', 'By hand', 'planned', '2026-01-01', '2026-01-02 10:00:00', NULL, '2026-01-04 10:00:00');
             INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, 'cast', 'kitsu', '[]', '2026-01-03'), (3, 'crew', 'tmdb', '[]', '2026-01-03');",
        )
        .unwrap();
        migrate(&mut conn, 14).unwrap();
        conn.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (1, 'volumes', 'wikipedia', '[]', '2026-01-05')", []).unwrap();
        let rows: Vec<(i64, String)> = conn.prepare("SELECT work_id, kind FROM work_extra ORDER BY 1, 2").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(rows, [(1, "cast".to_string()), (1, "volumes".into()), (3, "crew".into())]);
        let again: Vec<bool> = conn.prepare("SELECT checked_at IS NULL FROM work ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(again, [true, true, false, false]);
        conn.execute("DELETE FROM work WHERE id = 1", []).unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM work_extra", [], |r| r.get::<_, i64>(0)).unwrap(), 1, "the sections still go with their work");
    }

    #[test]
    fn migration_015_takes_the_total_of_games_away_and_gives_movies_their_minutes() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..14]).unwrap();
        conn.execute_batch(
            r#"INSERT INTO work (id, media_type, title, status, added_on, changed_at, source, checked_at, total) VALUES
               (1, 'game', 'From IGDB', 'finished', '2026-01-01', '2026-01-02 10:00:00', 'igdb', '2026-01-04 10:00:00', 27),
               (2, 'game', 'By hand', 'in_progress', '2026-01-01', '2026-01-02 10:00:00', NULL, '2026-01-04 10:00:00', 40),
               (3, 'movie', 'Seen', 'finished', '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-04 10:00:00', NULL),
               (4, 'movie', 'Stopped', 'in_progress', '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-04 10:00:00', NULL),
               (5, 'movie', 'No facts', 'finished', '2026-01-01', '2026-01-02 10:00:00', NULL, '2026-01-04 10:00:00', NULL),
               (6, 'series', 'Not this', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-04 10:00:00', NULL),
               (7, 'game', 'From VNDB', 'planned', '2026-01-01', '2026-01-02 10:00:00', 'vndb', '2026-01-04 10:00:00', 33);
             INSERT INTO work_code (work_id, source, code) VALUES (1, 'igdb', '11'), (7, 'vndb', 'v17');
             INSERT INTO pass (work_id, finished_on, done) VALUES (1, NULL, 27), (2, NULL, 12), (3, '2020-01-01', 0), (3, NULL, 0), (4, '2019-01-01', 0), (4, NULL, 0), (5, NULL, 0);
             INSERT INTO work_extra (work_id, kind, source, json, fetched_on) SELECT id, 'facts', 'tmdb', '[{"key":"language","value":"en"},{"key":"runtime","value":"117 min"}]', '2026-01-03' FROM work WHERE id IN (3, 4, 6);"#,
        )
        .unwrap();
        migrate(&mut conn, 15).unwrap();
        let works: Vec<(Option<u32>, bool)> = conn.prepare("SELECT total, checked_at IS NULL FROM work ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(works, [(None, true), (None, false), (Some(117), true), (Some(117), true), (None, false), (None, true), (None, true)]);
        let done: Vec<u32> = conn.prepare("SELECT done FROM pass ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(done, [27, 12, 117, 117, 117, 0, 0], "the hours stay, and only a time that is over is whole");
    }

    #[test]
    fn migration_016_lets_a_pass_have_its_real_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..15]).unwrap();
        conn.execute_batch(
            "INSERT INTO work (id, media_type, title, status, added_on, changed_at) VALUES (1, 'book', 'A', 'finished', '2026-01-01', '2026-01-01 10:00:00');
             INSERT INTO pass (work_id, finished_on, done) VALUES (1, '2026-01-02', 320), (1, NULL, 12);",
        )
        .unwrap();
        migrate(&mut conn, 16).unwrap();
        let passes: Vec<(u32, Option<u32>)> = conn.prepare("SELECT done, minutes FROM pass ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(passes, [(320, None), (12, None)]);
        assert!(conn.execute("UPDATE pass SET minutes = 0", []).is_err());
    }

    #[test]
    fn migration_020_marks_the_anime_films_and_asks_again_only_for_the_movies_that_may_be_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = open_with(dir.path(), &MIGRATIONS[..19]).unwrap();
        conn.execute_batch(
            r#"INSERT INTO work (id, media_type, title, status, score, added_on, changed_at, source, fetched_at, checked_at) VALUES
               (1, 'anime', 'A film', 'finished', 95, '2026-01-01', '2026-01-02 10:00:00', 'kitsu', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (2, 'anime', 'A series', 'finished', 90, '2026-01-01', '2026-01-02 10:00:00', 'kitsu', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (3, 'movie', 'Japanese', 'finished', 80, '2026-01-01', '2026-01-02 10:00:00', 'imdb', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (4, 'movie', 'In English', 'finished', 70, '2026-01-01', '2026-01-02 10:00:00', 'tmdb', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (5, 'movie', 'No facts', 'dropped', NULL, '2026-01-01', '2026-01-02 10:00:00', 'imdb', '2026-01-03 10:00:00', '2026-01-04 10:00:00'),
               (6, 'movie', 'By hand', 'planned', NULL, '2026-01-01', '2026-01-02 10:00:00', NULL, NULL, NULL);
             INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES
               (1, 'facts', 'kitsu', '[{"key":"format","value":"Movie"}]', '2026-01-03'), (2, 'facts', 'kitsu', '[{"key":"format","value":"TV"}]', '2026-01-03'),
               (3, 'facts', 'tmdb', '[{"key":"runtime","value":"84 min"},{"key":"language","value":"ja"}]', '2026-01-03'), (4, 'facts', 'tmdb', '[{"key":"language","value":"en"}]', '2026-01-03');"#,
        )
        .unwrap();
        migrate(&mut conn, 20).unwrap();
        let works: Vec<(bool, bool, bool)> = conn.prepare("SELECT anime_film, checked_at IS NULL, fetched_at IS NULL FROM work ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(works, [(true, false, false), (false, false, false), (false, true, false), (false, false, false), (false, true, true), (false, true, true)]);
        let kept: (i64, i64) = conn.query_row("SELECT count(*), sum(score) FROM work", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(kept, (6, 335));
    }

    #[test]
    fn migration_refuses_broken_links() {
        let dir = tempfile::tempdir().unwrap();
        drop(open_with(dir.path(), &MIGRATIONS[..1]).unwrap());
        let broken = [MIGRATIONS[0], "INSERT INTO pass (work_id) VALUES (999)"];
        let err = open_with(dir.path(), &broken).unwrap_err();
        assert!(matches!(&err, OpenError::Sql(e) if e.sqlite_error().is_some_and(|s| s.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY)), "{err:?}");
        let conn = open_with(dir.path(), &MIGRATIONS[..1]).unwrap();
        assert_eq!(version(&conn).unwrap(), 1);
        assert_eq!(conn.query_row("SELECT count(*) FROM pass", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn a_failed_migration_gives_foreign_keys_back() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let broken = [MIGRATIONS[0], "INSERT INTO pass (work_id) VALUES (999)"];
        assert!(migrate_with(&mut conn, 2, &broken).is_err());
        assert_eq!(conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        let errors = [
            OpenError::Damaged("file is not a database".into()),
            OpenError::Newer { found: 9 },
            OpenError::Backup(BackupError::NotABackup),
            OpenError::Io(std::io::Error::other("disk full")),
            OpenError::Sql(rusqlite::Error::QueryReturnedNoRows),
        ];
        for e in &errors {
            whole_sentence(e);
        }
        // the inner sentence is kept whole, with its reason and no doubled period
        let t = OpenError::Backup(BackupError::FolderMissing("C:/x".into())).to_string();
        assert!(t.ends_with("The backup folder C:/x does not exist. Choose another folder."), "{t}");
        assert!(!t.contains(".."), "{t}");
    }
}
