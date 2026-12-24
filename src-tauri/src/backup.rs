use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use rusqlite::params_from_iter;
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::Connection;
use serde_json::{json, Map, Number, Value};
use zip::write::SimpleFileOptions;

use crate::{db, journal, works};

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("The backup folder {0} does not exist. Choose another folder.")]
    FolderMissing(PathBuf),
    #[error("This file is not a MyLarpList backup. Choose another file.")]
    NotABackup,
    #[error("This backup was made by a newer version of MyLarpList (data version {found}). Update MyLarpList to restore it.")]
    NewerApp { found: usize },
    #[error("The list holds data that a backup cannot keep ({0}).")]
    Unsupported(String),
    #[error("The backup file or its folder could not be used. Details: {0}.")]
    Io(#[from] std::io::Error),
    #[error("The backup file could not be read or written. Details: {0}.")]
    Zip(#[from] zip::result::ZipError),
    #[error("The backup contents could not be read or written. Details: {0}.")]
    Json(#[from] serde_json::Error),
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

const APP: &str = "MyLarpList";
const JSON_NAME: &str = "mylarplist.json";
const KEEP_DAILY: usize = 10;

/// Own covers only: `own-[0-9-]+.(png|jpg|webp)`. Also decides which files may be deleted.
pub(crate) fn is_cover_name(name: &str) -> bool {
    let Some((stem, ext)) = name.strip_prefix("own-").and_then(|r| r.rsplit_once('.')) else { return false };
    !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit() || b == b'-') && matches!(ext, "png" | "jpg" | "webp")
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn table_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND substr(name, 1, 7) <> 'sqlite_' ORDER BY name")?
        .query_map([], |r| r.get(0))?
        .collect()
}

/// Every table as `[{column: value}]`. Names come from the database, so new tables need no change here.
fn dump(conn: &Connection) -> Result<Map<String, Value>, BackupError> {
    let mut out = Map::new();
    for table in table_names(conn)? {
        let mut stmt = conn.prepare(&format!("SELECT * FROM {}", quote(&table)))?;
        let cols: Vec<String> = stmt.column_names().map(String::from).collect();
        let mut rows = stmt.query([])?;
        let mut list = vec![];
        while let Some(row) = rows.next()? {
            let mut obj = Map::new();
            for (i, col) in cols.iter().enumerate() {
                let unsupported = || BackupError::Unsupported(format!("{table}.{col}"));
                let value = match row.get_ref(i)? {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => n.into(),
                    ValueRef::Real(f) => Number::from_f64(f).map(Value::Number).ok_or_else(unsupported)?,
                    ValueRef::Text(t) => Value::String(std::str::from_utf8(t).map_err(|_| unsupported())?.to_owned()),
                    ValueRef::Blob(_) => return Err(unsupported()),
                };
                obj.insert(col.clone(), value);
            }
            list.push(Value::Object(obj));
        }
        out.insert(table, Value::Array(list));
    }
    Ok(out)
}

fn to_sql(v: &Value) -> Option<SqlValue> {
    Some(match v {
        Value::Null => SqlValue::Null,
        Value::String(s) => SqlValue::Text(s.clone()),
        Value::Number(n) if n.is_f64() => SqlValue::Real(n.as_f64()?),
        Value::Number(n) => SqlValue::Integer(n.as_i64()?),
        _ => return None,
    })
}

/// Inserts rows. A real backup holds every table that `dump` writes for its version and every
/// column in every row: anything else, or a value of a shape the database never writes, is `NotABackup`.
fn load(conn: &Connection, tables: &Map<String, Value>) -> Result<(), BackupError> {
    if tables.keys().ne(&table_names(conn)?) {
        return Err(BackupError::NotABackup); // both sorted by name
    }
    for (table, rows) in tables {
        let columns: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1)")?
            .query_map([table], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for row in rows.as_array().ok_or(BackupError::NotABackup)? {
            let row = row.as_object().ok_or(BackupError::NotABackup)?;
            if row.len() != columns.len() {
                return Err(BackupError::NotABackup);
            }
            let (mut names, mut values) = (vec![], vec![]);
            for (col, v) in row {
                if !columns.contains(col) {
                    return Err(BackupError::NotABackup);
                }
                names.push(quote(col));
                values.push(to_sql(v).ok_or(BackupError::NotABackup)?);
            }
            let sql = format!("INSERT INTO {} ({}) VALUES ({})", quote(table), names.join(", "), vec!["?"; names.len()].join(", "));
            conn.execute(&sql, params_from_iter(values))?;
        }
    }
    Ok(())
}

fn ensure_dirs(data_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir.join("backups"))?;
    std::fs::create_dir_all(data_dir.join("covers"))
}

fn own_covers(data_dir: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let entries = match std::fs::read_dir(data_dir.join("covers")) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]), // no cover yet
        Err(e) => return Err(e),
    };
    let mut out = vec![];
    for e in entries {
        let e = e?;
        if let Some(name) = e.file_name().to_str().filter(|n| is_cover_name(n)) {
            if e.file_type()?.is_file() {
                out.push((name.to_owned(), e.path()));
            }
        }
    }
    Ok(out)
}

/// Writes to `<dest>.part`, syncs, then renames, so `dest` is either the old file or a whole new one.
/// `write` gets the file and hands it back when done. A failure removes the `.part`.
fn write_atomic(dest: &Path, write: impl FnOnce(std::fs::File) -> Result<std::fs::File, BackupError>) -> Result<(), BackupError> {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let run = || -> Result<(), BackupError> {
        write(std::fs::File::create(&part)?)?.sync_all()?;
        Ok(std::fs::rename(&part, dest)?)
    };
    let result = run();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

pub fn write_zip(conn: &Connection, data_dir: &Path, dest: &Path) -> Result<(), BackupError> {
    ensure_dirs(data_dir)?;
    let tables = dump(conn)?;
    let unshown = crate::notes::unshown(conn)?; // taken off a Note, and only kept for Undo until the program closes
    let covers: Vec<_> = own_covers(data_dir)?.into_iter().filter(|(name, _)| !unshown(name)).collect();
    let schema = db::version(conn)?;
    write_atomic(dest, |file| {
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        // Photos do not shrink: compressing them would only slow down the copy made at the first start of each day.
        let stored = options.compression_method(zip::CompressionMethod::Stored);
        zip.start_file(JSON_NAME, options)?;
        serde_json::to_writer(&mut zip, &json!({ "app": APP, "schema": schema, "tables": tables }))?;
        for (name, path) in covers {
            zip.start_file(format!("covers/{name}"), stored)?;
            std::io::copy(&mut std::fs::File::open(path)?, &mut zip)?;
        }
        Ok(zip.finish()?)
    })
}

fn is_daily_name(name: &str) -> bool {
    let Some(date) = name.strip_prefix("mylarplist-").and_then(|n| n.strip_suffix(".zip")) else { return false };
    date.len() == 10 && date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// One copy per day in `folder`, which must already exist. Old copies go only after the new one is in place.
pub fn daily(conn: &Connection, data_dir: &Path, folder: &Path, now: NaiveDateTime) -> Result<Option<PathBuf>, BackupError> {
    if !folder.is_dir() {
        return Err(BackupError::FolderMissing(folder.to_owned()));
    }
    let path = folder.join(format!("mylarplist-{}.zip", now.date()));
    if path.exists() {
        return Ok(None);
    }
    write_zip(conn, data_dir, &path)?;
    let mut dailies: Vec<String> = std::fs::read_dir(folder)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| is_daily_name(n) && path.file_name().is_some_and(|new| new != n.as_str())) // never the one just written
        .collect();
    dailies.sort(); // the date order is the name order
    for old in &dailies[..dailies.len().saturating_sub(KEEP_DAILY - 1)] {
        let _ = std::fs::remove_file(folder.join(old)); // a copy that stays is harmless
    }
    Ok(Some(path))
}

struct Staged {
    schema: usize,
    tables: Map<String, Value>,
    covers: Vec<(String, Vec<u8>)>,
}

fn bad<E>(_: E) -> BackupError {
    BackupError::NotABackup
}

/// Reads the whole zip, covers included (reading to the end checks each checksum). Writes nothing.
/// A zip that cannot be read to the end is not a backup.
fn read_zip(path: &Path) -> Result<Staged, BackupError> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(bad)?;
    let mut json = vec![];
    archive.by_name(JSON_NAME).map_err(bad)?.read_to_end(&mut json).map_err(bad)?;
    let root: Value = serde_json::from_slice(&json).map_err(bad)?;
    if root.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(BackupError::NotABackup);
    }
    let schema = root.get("schema").and_then(Value::as_u64).filter(|&n| n >= 1).ok_or(BackupError::NotABackup)?;
    if schema > db::LATEST as u64 {
        return Err(BackupError::NewerApp { found: usize::try_from(schema).unwrap_or(usize::MAX) });
    }
    let tables = root.get("tables").and_then(Value::as_object).ok_or(BackupError::NotABackup)?.clone();
    let mut covers = vec![];
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(bad)?;
        let name = entry.name().map_err(bad)?.strip_prefix("covers/").filter(|n| is_cover_name(n)).map(str::to_owned);
        if let Some(name) = name {
            let mut data = vec![];
            entry.read_to_end(&mut data).map_err(bad)?;
            covers.push((name, data));
        }
    }
    Ok(Staged { schema: schema as usize, tables, covers })
}

/// Builds the backup in memory at its own version, brings it to the latest and reads every work
/// the way the app does. SQLite accepts values the app cannot read, so only that read proves it.
fn stage(schema: usize, tables: &Map<String, Value>) -> Result<Map<String, Value>, BackupError> {
    let build = || -> Result<Map<String, Value>, BackupError> {
        let mut mem = Connection::open_in_memory()?;
        mem.pragma_update(None, "foreign_keys", false)?; // rows come in any order; checked below
        db::migrate(&mut mem, schema)?;
        let tx = mem.transaction()?;
        load(&tx, tables)?;
        tx.commit()?;
        db::migrate(&mut mem, db::LATEST)?;
        if mem.prepare("PRAGMA foreign_key_check")?.query([])?.next()?.is_some() {
            return Err(BackupError::NotABackup);
        }
        let settings = crate::settings::load(&mem).map_err(|_| BackupError::NotABackup)?;
        for card in works::list(&mem).map_err(|_| BackupError::NotABackup)? {
            works::get_with(&mem, card.id, &settings).map_err(|_| BackupError::NotABackup)?;
        }
        crate::calendar::list(&mem, None).map_err(|_| BackupError::NotABackup)?;
        journal::page(&mem, &works::MediaType::ALL, None, usize::MAX).map_err(|_| BackupError::NotABackup)?;
        dump(&mem)
    };
    build().map_err(|e| match e {
        BackupError::Unsupported(_) | BackupError::Io(_) => e,
        _ => BackupError::NotABackup,
    })
}

/// `<folder>/<base>.zip`, or `<base>-2.zip`, `-3`... when taken: a copy is never overwritten.
pub(crate) fn unused_name(folder: &Path, base: &str) -> PathBuf {
    let mut path = folder.join(format!("{base}.zip"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = folder.join(format!("{base}-{n}.zip"));
    }
    path
}

/// Order: check everything, save the current list, put the covers in, then one transaction.
/// Answers where the current list was saved: always `<data>/backups`, whatever folder the person chose.
pub fn restore(conn: &mut Connection, data_dir: &Path, zip: &Path, now: NaiveDateTime) -> Result<PathBuf, BackupError> {
    let staged = read_zip(zip)?;
    let rows = stage(staged.schema, &staged.tables)?;
    ensure_dirs(data_dir)?;
    let base = format!("before-restore-{}", now.format("%Y-%m-%d-%H%M%S"));
    let copy = unused_name(&data_dir.join("backups"), &base);
    write_zip(conn, data_dir, &copy)?;
    for (name, data) in &staged.covers {
        write_atomic(&data_dir.join("covers").join(name), |mut f| {
            f.write_all(data)?;
            Ok(f)
        })?;
    }
    let tx = conn.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?; // lasts until this transaction ends
    for table in table_names(&tx)? {
        tx.execute(&format!("DELETE FROM {}", quote(&table)), [])?;
    }
    load(&tx, &rows)?;
    tx.commit()?;
    Ok(copy)
}

/// The folder chosen by the person, which must exist, or `<data>/backups`, created when it is the default.
pub fn target_folder(chosen: Option<&Path>, data_dir: &Path) -> Result<PathBuf, BackupError> {
    match chosen {
        Some(folder) if folder.is_dir() => Ok(folder.to_owned()),
        Some(folder) => Err(BackupError::FolderMissing(folder.to_owned())),
        None => {
            let folder = data_dir.join("backups");
            std::fs::create_dir_all(&folder)?;
            Ok(folder)
        }
    }
}

/// A copy the person asked for: `mylarplist-manual-<date>-<time>.zip` in `folder`, never over another file.
pub fn manual(conn: &Connection, data_dir: &Path, folder: &Path, now: NaiveDateTime) -> Result<PathBuf, BackupError> {
    let path = unused_name(folder, &format!("mylarplist-manual-{}", now.format("%Y-%m-%d-%H%M%S")));
    write_zip(conn, data_dir, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;
    use chrono::NaiveDate;
    use std::io::Write;

    fn at(day: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    fn now() -> NaiveDateTime {
        at(4, 10, 30, 0)
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn new_work(title: &str, status: works::Status, topics: &[&str]) -> works::NewWork {
        works::NewWork {
            media_type: works::MediaType::Movie,
            title: title.into(),
            year: Some(1999),
            creator: "Someone".into(),
            synopsis: "Line one\nLine \"two\" 進撃".into(),
            topics: topics.iter().map(|t| t.to_string()).collect(),
            status,
            finished_on: Some(NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()),
            finished_now: false,
        }
    }

    fn titles(conn: &Connection) -> Vec<String> {
        let mut t: Vec<String> = works::list(conn).unwrap().into_iter().map(|c| c.title).collect();
        t.sort();
        t
    }

    fn populate(conn: &mut Connection) {
        let a = works::create(conn, &new_work("Alpha", works::Status::Planned, &["Grief", "Horror"]), now()).unwrap();
        works::set_score(conn, a, Some(88), now()).unwrap();
        let b = works::create(conn, &new_work("Beta", works::Status::Finished, &["Horror"]), now()).unwrap();
        works::start_again(conn, b, now()).unwrap();
        conn.execute("UPDATE pass SET finished_time = '13:45' WHERE work_id = ?1 AND id = (SELECT min(id) FROM pass WHERE work_id = ?1)", [b]).unwrap();
        works::set_tags(conn, a, &["DVD".into(), "Owned".into()], now()).unwrap();
        crate::tags::set_color(conn, "dvd", Some("#12ab9f")).unwrap();
        settings::save(conn, &settings::Settings::default()).unwrap();
    }

    /// Every file under `dir`, relative, sorted.
    fn files(dir: &Path) -> Vec<String> {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, base, out);
                } else {
                    out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut out = vec![];
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    /// Every file and folder under `dir`, relative, sorted: empty folders count.
    fn tree(dir: &Path) -> Vec<String> {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    out.push(format!("{rel}/"));
                    walk(&p, base, out);
                } else {
                    out.push(rel);
                }
            }
        }
        let mut out = vec![];
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    fn make_zip(path: &Path, json: Option<&Value>, extra: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        if let Some(j) = json {
            z.start_file("mylarplist.json", SimpleFileOptions::default()).unwrap();
            z.write_all(&serde_json::to_vec(j).unwrap()).unwrap();
        }
        for (name, data) in extra {
            z.start_file(*name, stored).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    fn good_json(conn: &Connection) -> Value {
        json!({ "app": "MyLarpList", "schema": db::LATEST, "tables": dump(conn).unwrap() })
    }

    #[test]
    fn cover_names() {
        for ok in ["own-1.png", "own-12-3.jpg", "own--.webp"] {
            assert!(is_cover_name(ok), "{ok}");
        }
        for bad in ["own-.png", "own-1.exe", "own-1.PNG", "own-a.png", "x-1.png", "own-1.png.exe", "../own-1.png", "sub/own-1.png", "own-1", "own-1.png/"] {
            assert!(!is_cover_name(bad), "{bad}");
        }
    }

    #[test]
    fn round_trip_keeps_everything() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        std::fs::create_dir(a.path().join("covers")).unwrap();
        let cover: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
        std::fs::write(a.path().join("covers/own-1.png"), &cover).unwrap();
        std::fs::write(a.path().join("covers/other.png"), b"not ours").unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("export.zip");
        write_zip(&conn, a.path(), &zip).unwrap();
        assert_eq!(files(out.path()), ["export.zip"]);

        let (b, mut other) = setup();
        restore(&mut other, b.path(), &zip, now()).unwrap();
        let (x, y) = (dump(&conn).unwrap(), dump(&other).unwrap());
        for t in ["work", "topic", "work_topic", "tag", "work_tag", "pass", "event", "settings"] {
            assert!(!x[t].as_array().unwrap().is_empty(), "{t} should have rows");
        }
        assert_eq!(x, y);
        assert_eq!(std::fs::read(b.path().join("covers/own-1.png")).unwrap(), cover);
        assert!(!b.path().join("covers/other.png").exists());
        for c in works::list(&other).unwrap() {
            works::get(&other, c.id).unwrap();
        }
    }

    #[test]
    fn tags_and_collections_survive_a_backup() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        let ids: Vec<i64> = works::list(&conn).unwrap().iter().map(|w| w.id).collect();
        let saga = crate::collections::create(&conn, "Saga", "In order.\nSecond line.", now()).unwrap();
        crate::collections::create(&conn, "Empty", "", now()).unwrap();
        for w in [ids[1], ids[0]] {
            crate::collections::add(&conn, saga, w).unwrap();
        }
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("export.zip");
        write_zip(&conn, a.path(), &zip).unwrap();
        let (b, mut other) = setup();
        restore(&mut other, b.path(), &zip, now()).unwrap();
        assert_eq!(crate::tags::all(&other).unwrap().iter().map(|t| (t.name.as_str(), t.color.as_deref())).collect::<Vec<_>>(), [("DVD", Some("#12ab9f")), ("Owned", None)]);
        let cards = crate::collections::list(&other).unwrap();
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Empty", "Saga"]);
        assert_eq!(cards[1].description, "In order.\nSecond line.");
        assert_eq!(cards[1].work_ids, [ids[1], ids[0]]);
        assert!(cards[0].work_ids.is_empty());
    }

    #[test]
    fn schedules_survive_a_backup_and_one_that_cannot_be_read_is_no_backup() {
        use crate::calendar::{add, list, Repeat, Rule};
        let (a, mut conn) = setup();
        populate(&mut conn);
        let work_id = works::list(&conn).unwrap()[0].id;
        let rule = Rule { work_id: Some(work_id), title: String::new(), repeat: Repeat::Weekly, weekdays: vec![0], every_days: None, time: Some("00:00".into()), zone: "Asia/Tokyo".into(), starts_on: now().date(), ends_on: None, paused_on: None, paused_until: None };
        add(&conn, &rule, now()).unwrap();
        let zip = a.path().join("x.zip");
        write_zip(&conn, a.path(), &zip).unwrap();
        let (b, mut other) = setup();
        restore(&mut other, b.path(), &zip, now()).unwrap();
        assert_eq!(list(&other, None).unwrap(), list(&conn, None).unwrap());
        conn.execute("UPDATE schedule SET starts_on = 'soon'", []).unwrap();
        write_zip(&conn, a.path(), &zip).unwrap();
        assert!(matches!(restore(&mut other, b.path(), &zip, now()), Err(BackupError::NotABackup)));
        assert_eq!(list(&other, None).unwrap().len(), 1);
    }

    #[test]
    fn covers_are_stored_as_they_are_and_the_list_is_compressed() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        std::fs::create_dir(a.path().join("covers")).unwrap();
        std::fs::write(a.path().join("covers/own-1.png"), [0u8; 5000]).unwrap();
        let zip = a.path().join("x.zip");
        write_zip(&conn, a.path(), &zip).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        assert_eq!(archive.by_name("covers/own-1.png").unwrap().compression(), zip::CompressionMethod::Stored);
        assert_eq!(archive.by_name(JSON_NAME).unwrap().compression(), zip::CompressionMethod::Deflated);
    }

    #[test]
    fn covers_compressed_by_older_copies_are_restored() {
        let (a, mut conn) = setup();
        let cover: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
        let zip = a.path().join("old.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        z.start_file(JSON_NAME, SimpleFileOptions::default()).unwrap();
        z.write_all(&serde_json::to_vec(&good_json(&conn)).unwrap()).unwrap();
        // Copies made before covers were stored as they are have them deflated, like the list.
        z.start_file("covers/own-1.png", SimpleFileOptions::default()).unwrap();
        z.write_all(&cover).unwrap();
        z.finish().unwrap();
        restore(&mut conn, a.path(), &zip, now()).unwrap();
        assert_eq!(std::fs::read(a.path().join("covers/own-1.png")).unwrap(), cover);
    }

    #[test]
    fn restore_replaces_and_saves_first() {
        let (a, mut conn_a) = setup();
        works::create(&mut conn_a, &new_work("Only A", works::Status::Planned, &[]), now()).unwrap();
        let (b, mut conn_b) = setup();
        works::create(&mut conn_b, &new_work("Only B", works::Status::Planned, &[]), now()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip_b = out.path().join("b.zip");
        write_zip(&conn_b, b.path(), &zip_b).unwrap();

        let copy = restore(&mut conn_a, a.path(), &zip_b, now()).unwrap();
        assert_eq!(titles(&conn_a), ["Only B"]);
        let saved = files(&a.path().join("backups"));
        assert_eq!(saved, ["before-restore-2026-12-04-103000.zip"]);
        assert_eq!(copy, a.path().join("backups").join(&saved[0]));

        let (c, mut conn_c) = setup();
        restore(&mut conn_c, c.path(), &a.path().join("backups").join(&saved[0]), now()).unwrap();
        assert_eq!(titles(&conn_c), ["Only A"]);
    }

    #[test]
    fn two_restores_in_one_second_keep_both_copies() {
        let (a, mut conn) = setup();
        works::create(&mut conn, &new_work("Mine", works::Status::Planned, &[]), now()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("x.zip");
        write_zip(&conn, a.path(), &zip).unwrap();
        restore(&mut conn, a.path(), &zip, now()).unwrap();
        works::create(&mut conn, &new_work("Newer", works::Status::Planned, &[]), now()).unwrap();
        restore(&mut conn, a.path(), &zip, now()).unwrap();
        let saved = files(&a.path().join("backups"));
        assert_eq!(saved.len(), 2, "{saved:?}");
        let mut titles_in: Vec<Vec<String>> = vec![];
        for s in &saved {
            let (d, mut c) = setup();
            restore(&mut c, d.path(), &a.path().join("backups").join(s), now()).unwrap();
            titles_in.push(titles(&c));
        }
        titles_in.sort();
        assert_eq!(titles_in, [vec!["Mine".to_string()], vec!["Mine".to_string(), "Newer".to_string()]]);
    }

    #[test]
    fn bad_files_change_nothing() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        let src = good_json(&conn);
        let out = tempfile::tempdir().unwrap();
        let mut cases: Vec<(String, std::path::PathBuf)> = vec![];
        let mut add = |name: &str, json: Option<Value>| {
            let p = out.path().join(format!("{name}.zip"));
            make_zip(&p, json.as_ref(), &[("covers/own-9.png", b"cover bytes")]);
            cases.push((name.into(), p));
        };
        let with = |f: &dyn Fn(&mut Value)| {
            let mut j = src.clone();
            f(&mut j);
            Some(j)
        };
        add("no_json", None);
        add("other_app", with(&|j| j["app"] = json!("Other")));
        add("no_app", with(&|j| { j.as_object_mut().unwrap().remove("app"); }));
        add("no_schema", with(&|j| { j.as_object_mut().unwrap().remove("schema"); }));
        for (n, v) in [("schema_text", json!("1")), ("schema_float", json!(1.5)), ("schema_zero", json!(0)), ("schema_neg", json!(-1)), ("schema_null", json!(null))] {
            add(n, with(&|j| j["schema"] = v.clone()));
        }
        add("empty_tables", with(&|j| j["tables"] = json!({})));
        add("no_pass_table", with(&|j| { j["tables"].as_object_mut().unwrap().remove("pass"); }));
        add("no_score_column", with(&|j| { j["tables"]["work"][0].as_object_mut().unwrap().remove("score"); }));
        add("no_tables", with(&|j| { j.as_object_mut().unwrap().remove("tables"); }));
        add("tables_array", with(&|j| j["tables"] = json!([])));
        add("table_x", with(&|j| j["tables"]["x"] = json!([{ "id": 1 }])));
        add("column_x", with(&|j| j["tables"]["work"][0]["x"] = json!(1)));
        add("score_500", with(&|j| j["tables"]["work"][0]["score"] = json!(500)));
        add("score_50_5", with(&|j| j["tables"]["work"][0]["score"] = json!(50.5)));
        add("bad_date_text", with(&|j| j["tables"]["pass"][0]["started_on"] = json!("banana")));
        add("bad_date_13_45", with(&|j| j["tables"]["work"][0]["added_on"] = json!("2026-13-45")));
        add("bad_media_type", with(&|j| j["tables"]["work"][0]["media_type"] = json!("painting")));
        add("orphan_work_topic", with(&|j| j["tables"]["work_topic"].as_array_mut().unwrap().push(json!({ "work_id": 999, "topic_id": 1, "position": 0 }))));
        add("orphan_pass", with(&|j| j["tables"]["pass"].as_array_mut().unwrap().push(json!({ "id": 999, "work_id": 12345 }))));
        add("duplicate_id", with(&|j| { let r = j["tables"]["work"][0].clone(); j["tables"]["work"].as_array_mut().unwrap().push(r) }));
        add("value_array", with(&|j| j["tables"]["work"][0]["title"] = json!(["a"])));
        add("value_object", with(&|j| j["tables"]["work"][0]["title"] = json!({ "a": 1 })));
        add("value_bool", with(&|j| j["tables"]["work"][0]["title"] = json!(true)));
        add("null_title", with(&|j| j["tables"]["work"][0]["title"] = json!(null)));
        add("row_not_object", with(&|j| j["tables"]["work"][0] = json!(5)));
        add("rows_not_array", with(&|j| j["tables"]["work"] = json!({})));
        // not zips at all, and a zip cut in half
        let text = out.path().join("text.zip");
        std::fs::write(&text, "hello, I am a text file").unwrap();
        cases.push(("text".into(), text));
        let whole = out.path().join("whole.zip");
        make_zip(&whole, Some(&src), &[("covers/own-9.png", &[7u8; 20000])]);
        let bytes = std::fs::read(&whole).unwrap();
        let half = out.path().join("half.zip");
        std::fs::write(&half, &bytes[..bytes.len() / 2]).unwrap();
        cases.push(("half".into(), half));
        // a cover whose bytes were damaged: caught by the checksum
        let damaged = out.path().join("damaged.zip");
        let mut b = bytes.clone();
        let at = b.windows(100).position(|w| w == [7u8; 100]).unwrap();
        b[at + 50] = 8;
        std::fs::write(&damaged, &b).unwrap();
        cases.push(("damaged_cover".into(), damaged));
        let missing = out.path().join("missing.zip");
        cases.push(("missing_file".into(), missing));

        let before_dump = dump(&conn).unwrap();
        let before_files = tree(a.path());
        // the untouched good file works, so the cases above fail for their own reason
        let ok = out.path().join("ok.zip");
        make_zip(&ok, Some(&src), &[]);
        for (name, path) in &cases {
            let r = restore(&mut conn, a.path(), path, now());
            if name == "missing_file" {
                assert!(matches!(r, Err(BackupError::Io(_))), "{name}: {r:?}");
            } else {
                assert!(matches!(r, Err(BackupError::NotABackup)), "{name}: {r:?}");
            }
            assert_eq!(dump(&conn).unwrap(), before_dump, "{name} changed the list");
            assert_eq!(tree(a.path()), before_files, "{name} changed the folder");
        }
        restore(&mut conn, a.path(), &ok, now()).unwrap();
    }

    #[test]
    fn restore_reads_the_journal_back() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        let before = dump(&conn).unwrap();
        // a bad date, the same on a hidden event, and a bad time
        for (i, (column, value, shown)) in [("on_date", "2026-13-40", 1), ("on_date", "2026-13-40", 0), ("at_time", "25:99", 1), ("at_time", "soon", 0)].into_iter().enumerate() {
            let mut src = good_json(&conn);
            let mut row = src["tables"]["event"][0].clone();
            row["id"] = json!(9999);
            row["on_date"] = json!("2026-12-01");
            row[column] = json!(value);
            row["in_journal"] = json!(shown);
            src["tables"]["event"].as_array_mut().unwrap().push(row);
            let zip = a.path().join(format!("bad-event-{i}.zip"));
            make_zip(&zip, Some(&src), &[]);
            assert!(matches!(restore(&mut conn, a.path(), &zip, now()), Err(BackupError::NotABackup)), "{column} {value} {shown}");
            assert_eq!(dump(&conn).unwrap(), before);
        }
    }

    #[test]
    fn newer_backup_is_refused() {
        let (a, mut conn) = setup();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("n.zip");
        let mut j = good_json(&conn);
        j["schema"] = json!(999);
        make_zip(&zip, Some(&j), &[]);
        assert!(matches!(restore(&mut conn, a.path(), &zip, now()), Err(BackupError::NewerApp { found: 999 })));
    }

    #[test]
    fn odd_cover_names_are_ignored() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let mut conn = db::open(&data).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("odd.zip");
        let j = good_json(&conn);
        make_zip(&zip, Some(&j), &[
            ("covers/../../evil.png", b"x"),
            ("covers/own-1.exe", b"x"),
            ("covers/sub/own-2.png", b"x"),
            ("own-3.png", b"x"),
            ("covers/own-4.png", b"fine"),
            ("covers/", b""),
        ]);
        restore(&mut conn, &data, &zip, now()).unwrap();
        assert_eq!(files(&data.join("covers")), ["own-4.png"]);
        assert!(!root.path().join("evil.png").exists());
        assert!(files(root.path()).iter().all(|f| f.starts_with("data/")));
    }

    #[test]
    fn daily_once_per_day() {
        let (a, conn) = setup();
        let folder = tempfile::tempdir().unwrap();
        let first = daily(&conn, a.path(), folder.path(), now()).unwrap().unwrap();
        assert_eq!(first, folder.path().join("mylarplist-2026-12-04.zip"));
        assert!(first.exists());
        assert!(daily(&conn, a.path(), folder.path(), at(4, 23, 0, 0)).unwrap().is_none());
        assert!(daily(&conn, a.path(), folder.path(), at(5, 0, 1, 0)).unwrap().is_some());
    }

    #[test]
    fn keeps_ten_daily_copies() {
        let (a, conn) = setup();
        let folder = tempfile::tempdir().unwrap();
        for f in ["before-restore-2026-12-01-000000.zip", "foto.zip", "mylarplist-notes.zip", "mylarplist-2026-12-04 (1).zip", "mylarplist-2026-1-4.zip"] {
            std::fs::write(folder.path().join(f), "keep").unwrap();
        }
        for day in 1..=12 {
            daily(&conn, a.path(), folder.path(), at(day, 9, 0, 0)).unwrap();
        }
        let left = files(folder.path());
        let dailies: Vec<&String> = left.iter().filter(|f| f.starts_with("mylarplist-2026-12-") && !f.contains(' ')).collect();
        let expected: Vec<String> = (3..=12).map(|d| format!("mylarplist-2026-12-{d:02}.zip")).collect();
        assert_eq!(dailies, expected.iter().collect::<Vec<_>>());
        for f in ["before-restore-2026-12-01-000000.zip", "foto.zip", "mylarplist-notes.zip", "mylarplist-2026-12-04 (1).zip", "mylarplist-2026-1-4.zip"] {
            assert!(left.contains(&f.to_string()), "{f} was deleted");
        }
    }

    #[test]
    fn missing_folder_is_an_error() {
        let (a, conn) = setup();
        let nope = a.path().join("nope");
        assert!(matches!(daily(&conn, a.path(), &nope, now()), Err(BackupError::FolderMissing(p)) if p == nope));
        assert!(!nope.exists());
        assert!(matches!(write_zip(&conn, a.path(), &nope.join("x.zip")), Err(BackupError::Io(_))));
        assert!(!nope.exists());
    }

    #[test]
    fn write_zip_and_restore_create_their_folders() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let conn = db::open(&data).unwrap();
        assert!(!data.join("backups").exists() && !data.join("covers").exists());
        write_zip(&conn, &data, &root.path().join("x.zip")).unwrap();
        assert!(data.join("backups").is_dir() && data.join("covers").is_dir());
    }

    #[test]
    fn the_backup_never_holds_a_catalog() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let conn = db::open(&data).unwrap();
        std::fs::create_dir_all(data.join("catalogs/downloads")).unwrap();
        std::fs::write(data.join("catalogs/imdb.db"), b"not a list").unwrap();
        std::fs::write(data.join("catalogs/downloads/title.basics.tsv.gz"), b"x").unwrap();
        let zip_path = root.path().join("x.zip");
        write_zip(&conn, &data, &zip_path).unwrap();
        let zip = zip::ZipArchive::new(std::fs::File::open(zip_path).unwrap()).unwrap();
        let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
        assert!(names.iter().all(|n| !n.contains("catalogs")), "{names:?}");
    }

    #[test]
    fn half_written_copy_never_appears() {
        let (a, mut conn) = setup();
        populate(&mut conn);
        let out = tempfile::tempdir().unwrap();
        write_zip(&conn, a.path(), &out.path().join("ok.zip")).unwrap();
        assert_eq!(files(out.path()), ["ok.zip"]);

        // a failure leaves no .part and does not touch what was at the destination
        let dest = out.path().join("dir.zip");
        std::fs::create_dir(&dest).unwrap();
        std::fs::write(dest.join("inside"), "x").unwrap();
        assert!(write_zip(&conn, a.path(), &dest).is_err());
        assert_eq!(files(out.path()), ["dir.zip/inside", "ok.zip"]);

        // an old copy survives a failed rewrite: here the data cannot be saved
        conn.execute_batch("CREATE TABLE blobby (x); INSERT INTO blobby VALUES (x'00ff')").unwrap();
        let old = out.path().join("old.zip");
        std::fs::write(&old, "previous good copy").unwrap();
        assert!(matches!(write_zip(&conn, a.path(), &old), Err(BackupError::Unsupported(_))));
        assert_eq!(std::fs::read(&old).unwrap(), b"previous good copy");
        assert!(files(out.path()).iter().all(|f| !f.ends_with(".part")));
    }

    #[test]
    fn restore_stops_when_the_safety_copy_cannot_be_written() {
        let (a, mut conn) = setup();
        works::create(&mut conn, &new_work("Mine", works::Status::Planned, &[]), now()).unwrap();
        let (b, mut other) = setup();
        works::create(&mut other, &new_work("Theirs", works::Status::Planned, &[]), now()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("t.zip");
        write_zip(&other, b.path(), &zip).unwrap();
        make_zip(&out.path().join("c.zip"), Some(&good_json(&other)), &[("covers/own-5.png", b"c")]);
        std::fs::write(a.path().join("backups"), "a file, not a folder").unwrap();
        assert!(restore(&mut conn, a.path(), &out.path().join("c.zip"), now()).is_err());
        assert_eq!(titles(&conn), ["Mine"]);
        assert!(!a.path().join("covers/own-5.png").exists());
    }

    #[test]
    fn update_saves_a_copy_first() {
        let m1 = db::MIGRATIONS[0];
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_with(dir.path(), &[m1]).unwrap();
        assert!(!dir.path().join("backups").exists(), "a new file needs no copy");
        // by hand: `create` writes columns that version 1 does not have
        conn.execute_batch("INSERT INTO work (media_type, title, status, added_on, changed_at) VALUES ('movie', 'Kept', 'planned', '2026-12-04', '2026-12-04 10:30:00'); INSERT INTO pass (work_id) VALUES (1)").unwrap();
        drop(conn);
        drop(db::open_with(dir.path(), &[m1]).unwrap());
        assert!(!dir.path().join("backups").exists(), "no update, no copy");

        let both = [m1, "CREATE TABLE extra (id INTEGER)"];
        let conn = db::open_with(dir.path(), &both).unwrap();
        assert_eq!(db::version(&conn).unwrap(), 2);
        let saved = files(&dir.path().join("backups"));
        assert_eq!(saved.len(), 1);
        assert!(saved[0].starts_with("before-update-v1-") && saved[0].ends_with(".zip"), "{saved:?}");

        let (other, mut oc) = setup();
        restore(&mut oc, other.path(), &dir.path().join("backups").join(&saved[0]), now()).unwrap();
        assert_eq!(titles(&oc), ["Kept"]);
    }

    #[test]
    fn failed_copy_blocks_the_update() {
        let m1 = db::MIGRATIONS[0];
        let dir = tempfile::tempdir().unwrap();
        drop(db::open_with(dir.path(), &[m1]).unwrap());
        std::fs::write(dir.path().join("backups"), "a file, not a folder").unwrap();
        let r = db::open_with(dir.path(), &[m1, "CREATE TABLE extra (id INTEGER)"]);
        assert!(matches!(r, Err(db::OpenError::Backup(_))));
        let conn = db::open_with(dir.path(), &[m1]).unwrap();
        assert_eq!(db::version(&conn).unwrap(), 1);
    }

    #[test]
    fn a_database_ahead_of_the_list_is_newer() {
        let m1 = db::MIGRATIONS[0];
        let dir = tempfile::tempdir().unwrap();
        drop(db::open_with(dir.path(), &[m1, "CREATE TABLE extra (id INTEGER)"]).unwrap());
        assert!(matches!(db::open_with(dir.path(), &[m1]), Err(db::OpenError::Newer { found: 2 })));
    }

    fn old_dailies(folder: &Path, days: impl Iterator<Item = String>) {
        for d in days {
            std::fs::write(folder.join(format!("mylarplist-{d}.zip")), "old").unwrap();
        }
    }

    fn daily_count(folder: &Path) -> usize {
        files(folder).iter().filter(|f| f.starts_with("mylarplist-2") && f.len() == "mylarplist-2026-12-04.zip".len()).count()
    }

    #[test]
    fn daily_never_deletes_the_copy_it_just_wrote() {
        let (a, conn) = setup();
        // the clock is behind the newest copies
        let behind = tempfile::tempdir().unwrap();
        old_dailies(behind.path(), (1..=10).map(|d| format!("2026-12-{d:02}")));
        let p = daily(&conn, a.path(), behind.path(), NaiveDate::from_ymd_opt(2020, 1, 1).unwrap().and_hms_opt(9, 0, 0).unwrap()).unwrap().unwrap();
        assert!(p.exists());
        assert_eq!(daily_count(behind.path()), 10);
        // every copy is dated in the future
        let ahead = tempfile::tempdir().unwrap();
        old_dailies(ahead.path(), (10..=19).map(|d| format!("2030-01-{d:02}")));
        let p = daily(&conn, a.path(), ahead.path(), now()).unwrap().unwrap();
        assert!(p.exists());
        assert_eq!(daily_count(ahead.path()), 10);
    }

    #[test]
    fn old_daily_copies_stay_when_the_new_one_fails() {
        let (a, conn) = setup();
        let folder = tempfile::tempdir().unwrap();
        old_dailies(folder.path(), (1..=10).map(|d| format!("2026-11-{d:02}")));
        std::fs::write(a.path().join("backups"), "a file, not a folder").unwrap();
        assert!(daily(&conn, a.path(), folder.path(), now()).is_err());
        assert_eq!(daily_count(folder.path()), 10);
    }

    #[test]
    fn decimals_survive_dump_json_and_load() {
        let make = || {
            let c = Connection::open_in_memory().unwrap();
            c.execute_batch("CREATE TABLE r (id INTEGER PRIMARY KEY, x REAL)").unwrap();
            c
        };
        let a = make();
        let mut values = vec![0.1, 8.7, 1.0 / 3.0, 1.0, -0.0001234567890123];
        values.extend((1..4000).map(|i| (i as f64).sqrt() * 1.37 / 7.0));
        for (i, v) in values.iter().enumerate() {
            a.execute("INSERT INTO r (id, x) VALUES (?1, ?2)", rusqlite::params![i as i64, v]).unwrap();
        }
        let text = serde_json::to_string(&Value::Object(dump(&a).unwrap())).unwrap();
        let parsed: Map<String, Value> = serde_json::from_str(&text).unwrap();
        let b = make();
        load(&b, &parsed).unwrap();
        let back: Vec<f64> = b.prepare("SELECT x FROM r ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
        let wrong = values.iter().zip(&back).filter(|(x, y)| x.to_bits() != y.to_bits()).count();
        assert_eq!(wrong, 0, "{wrong} of {} decimals changed", values.len());
    }

    #[test]
    fn a_failed_safety_copy_stops_the_restore() {
        let (a, mut conn) = setup();
        works::create(&mut conn, &new_work("Mine", works::Status::Planned, &[]), now()).unwrap();
        conn.execute("UPDATE work SET review = x'00ff'", []).unwrap(); // the live list cannot be saved
        let (b, other) = setup();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("t.zip");
        make_zip(&zip, Some(&good_json(&other)), &[("covers/own-5.png", b"c")]);
        let _ = b;
        let before = tree(a.path());
        assert!(matches!(restore(&mut conn, a.path(), &zip, now()), Err(BackupError::Unsupported(_))));
        assert_eq!(titles(&conn), ["Mine"]);
        assert_eq!(tree(a.path()).iter().filter(|f| f.contains("covers/own-")).count(), 0, "{:?} vs {before:?}", tree(a.path()));
        assert!(!files(a.path()).iter().any(|f| f.starts_with("backups/") && f.ends_with(".zip")));
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_write_keeps_the_old_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let (a, mut conn) = setup();
        populate(&mut conn);
        std::fs::create_dir(a.path().join("covers")).unwrap();
        let cover = a.path().join("covers/own-1.png");
        std::fs::write(&cover, b"cover").unwrap();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("keep.zip");
        std::fs::write(&dest, "previous good copy").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&cover).unwrap(); // cannot be opened by anyone else
        assert!(write_zip(&conn, a.path(), &dest).is_err());
        drop(held);
        assert_eq!(std::fs::read(&dest).unwrap(), b"previous good copy");
        assert_eq!(files(out.path()), ["keep.zip"]);
    }

    #[test]
    fn restore_is_one_transaction() {
        let (a, mut conn) = setup();
        works::create(&mut conn, &new_work("Mine", works::Status::Planned, &[]), now()).unwrap();
        let (b, mut other) = setup();
        works::create(&mut other, &new_work("Theirs", works::Status::Planned, &[]), now()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip = out.path().join("t.zip");
        write_zip(&other, b.path(), &zip).unwrap();
        conn.execute_batch("CREATE TEMP TRIGGER no_work BEFORE INSERT ON work BEGIN SELECT RAISE(ABORT, 'no'); END").unwrap();
        let before = dump(&conn).unwrap();
        assert!(matches!(restore(&mut conn, a.path(), &zip, now()), Err(BackupError::Sql(_))));
        assert_eq!(dump(&conn).unwrap(), before);
    }

    #[test]
    fn a_second_update_from_the_same_version_keeps_the_first_copy() {
        let m1 = db::MIGRATIONS[0];
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open_with(dir.path(), &[m1]).unwrap();
        // by hand: `create` writes columns that version 1 does not have
        conn.execute_batch("INSERT INTO work (media_type, title, status, added_on, changed_at) VALUES ('movie', 'Kept', 'planned', '2026-12-04', '2026-12-04 10:30:00'); INSERT INTO pass (work_id) VALUES (1)").unwrap();
        drop(conn);
        let v1 = std::fs::read(dir.path().join(db::FILE)).unwrap();
        drop(db::open_with(dir.path(), &[m1, "CREATE TABLE extra (id INTEGER)"]).unwrap());
        // go back to version 1 and update again the same day
        for f in std::fs::read_dir(dir.path()).unwrap() {
            let p = f.unwrap().path();
            if p.file_name().unwrap().to_string_lossy().starts_with(db::FILE) {
                std::fs::remove_file(p).unwrap();
            }
        }
        std::fs::write(dir.path().join(db::FILE), v1).unwrap();
        drop(db::open_with(dir.path(), &[m1, "CREATE TABLE extra (id INTEGER)"]).unwrap());
        assert_eq!(files(&dir.path().join("backups")).len(), 2);
    }

    #[test]
    fn restores_a_version_1_backup() {
        let fixture = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/v1-backup.zip"));
        let (dir, mut conn) = setup();
        restore(&mut conn, dir.path(), fixture, now()).unwrap();
        assert_eq!(titles(&conn), ["Book 📚 <b>bold</b>", "Dropped one", "Pokémon: O Filme", "進撃の巨人"]);
        let counts: Vec<i64> = ["work", "pass", "event", "topic", "work_topic"].map(|t| conn.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap()).to_vec();
        assert_eq!(counts, [4, 5, 5, 64, 2]);
        let id_of = |title: &str| -> i64 { conn.query_row("SELECT id FROM work WHERE title = ?1", [title], |r| r.get(0)).unwrap() };
        let passes: i64 = conn.query_row("SELECT count(*) FROM pass WHERE work_id = ?1", [id_of("Pokémon: O Filme")], |r| r.get(0)).unwrap();
        assert_eq!(passes, 2);
        let cover = works::get(&conn, id_of("Pokémon: O Filme")).unwrap().cover.unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(fixture).unwrap()).unwrap();
        let mut original = vec![];
        archive.by_name(&format!("covers/{cover}")).unwrap().read_to_end(&mut original).unwrap();
        assert_eq!(std::fs::read(dir.path().join("covers").join(&cover)).unwrap(), original);
        assert_eq!(works::get(&conn, id_of("進撃の巨人")).unwrap().topics.len(), 2);
        let dropped: i64 = conn.query_row("SELECT count(*) FROM event WHERE kind = 'dropped' AND work_id = ?1", [id_of("Dropped one")], |r| r.get(0)).unwrap();
        assert_eq!(dropped, 1);
        let s = settings::load(&conn).unwrap();
        assert_eq!(s.score_format, settings::ScoreFormat::Letters);
        assert_eq!(s.tiers.iter().find(|t| t.key == "great").unwrap().name, "Very good");
        assert_eq!(db::version(&conn).unwrap(), db::LATEST);
    }

    #[test]
    fn a_stage_a_backup_restores_after_migration_003() {
        let (dir, mut conn) = setup();
        let mut old = Connection::open_in_memory().unwrap();
        db::migrate(&mut old, 2).unwrap();
        old.execute("INSERT INTO work (media_type, title, status, added_on, changed_at) VALUES ('movie', 'Old one', 'planned', '2026-01-01', '2026-01-01T00:00:00')", []).unwrap();
        let zip = dir.path().join("stage-a.zip");
        write_zip(&old, dir.path(), &zip).unwrap();
        populate(&mut conn);
        restore(&mut conn, dir.path(), &zip, now()).unwrap();
        assert_eq!(titles(&conn), ["Old one"]);
        assert_eq!(db::version(&conn).unwrap(), db::LATEST);
        assert_eq!(conn.query_row("SELECT count(*) FROM source_status", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn work_extra_rides_in_a_backup_and_a_v1_backup_still_restores() {
        let (dir, mut conn) = setup();
        restore(&mut conn, dir.path(), Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/v1-backup.zip")), now()).unwrap();
        assert_eq!(db::version(&conn).unwrap(), db::LATEST);
        let id: i64 = conn.query_row("SELECT id FROM work LIMIT 1", [], |r| r.get(0)).unwrap();
        conn.execute("INSERT INTO news (work_id, said, found_on) VALUES (?1, 'New season', '2026-12-07')", [id]).unwrap();
        conn.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'trailer', 'tmdb', '{\"url\":\"https://www.youtube.com/watch?v=abc\",\"name\":\"Trailer\"}', '2026-12-07')", [id]).unwrap();
        let zip = dir.path().join("with-news.zip");
        write_zip(&conn, dir.path(), &zip).unwrap();
        conn.execute("DELETE FROM work", []).unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM news", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(conn.query_row("SELECT count(*) FROM work_extra", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        restore(&mut conn, dir.path(), &zip, now()).unwrap();
        assert_eq!(conn.query_row("SELECT said FROM news", [], |r| r.get::<_, String>(0)).unwrap(), "New season");
        assert_eq!(works::get(&conn, id).unwrap().trailer.map(|t| (t.source, t.fetched_on.to_string(), t.data.name)), Some(("tmdb".into(), "2026-12-07".into(), "Trailer".into())));
    }

    #[test]
    fn a_schema_5_backup_restores_and_its_works_from_a_source_are_fetched_again() {
        let (dir, mut conn) = setup();
        let mut old = Connection::open_in_memory().unwrap();
        db::migrate(&mut old, 5).unwrap();
        old.execute(
            "INSERT INTO work (media_type, title, status, added_on, changed_at, source, fetched_at, checked_at) VALUES ('series', 'From a Source', 'planned', '2026-01-01', '2026-01-01 00:00:00', 'tvmaze', '2026-01-01 00:00:00', '2026-12-01 00:00:00')",
            [],
        )
        .unwrap();
        let zip = dir.path().join("schema-5.zip");
        write_zip(&old, dir.path(), &zip).unwrap();
        restore(&mut conn, dir.path(), &zip, now()).unwrap();
        assert_eq!(titles(&conn), ["From a Source"]);
        assert_eq!(conn.query_row("SELECT checked_at FROM work", [], |r| r.get::<_, Option<String>>(0)).unwrap(), None);
        assert_eq!(conn.query_row("SELECT count(*) FROM work_extra", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn a_backup_from_before_migration_004_restores() {
        let (dir, mut conn) = setup();
        let mut old = Connection::open_in_memory().unwrap();
        db::migrate(&mut old, 3).unwrap();
        old.execute("INSERT INTO work (media_type, title, status, added_on, changed_at) VALUES ('movie', 'Old one', 'planned', '2026-01-01', '2026-01-01T00:00:00')", []).unwrap();
        let zip = dir.path().join("schema-3.zip");
        write_zip(&old, dir.path(), &zip).unwrap();
        populate(&mut conn);
        restore(&mut conn, dir.path(), &zip, now()).unwrap();
        assert_eq!(titles(&conn), ["Old one"]);
        let w = works::get(&conn, works::list(&conn).unwrap()[0].id).unwrap();
        assert_eq!((w.source, w.original_title, w.ratings.len()), (None, None, 0));
    }

    #[test]
    fn codes_and_ratings_survive_a_backup() {
        let (dir, mut conn) = setup();
        let d = crate::found::Details {
            source: "tmdb".into(), code: "1".into(), media_type: works::MediaType::Movie, title: "From a Source".into(), original_title: None, year: None, creator: String::new(),
            synopsis: String::new(), synopsis_pt: false, older: vec![], article: None, lead: false, cover: None, genres: vec![], total: None, volumes: None, release: None, latest: None, latest_from: None, codes: vec![("imdb".into(), "tt1".into())],
            ratings: vec![crate::found::Rating { origin: "imdb".into(), value: 8.5, out_of: 10, shown: "8.5/10".into(), votes: Some(10), via: None, on: None, certified: false }],
            extras: vec![],
            episodes: None,
        };
        works::create_from_source(&mut conn, &d, now()).unwrap();
        let zip = dir.path().join("with-codes.zip");
        write_zip(&conn, dir.path(), &zip).unwrap();
        conn.execute("DELETE FROM work", []).unwrap();
        restore(&mut conn, dir.path(), &zip, now()).unwrap();
        assert_eq!(conn.query_row("SELECT count(*) FROM work_code", [], |r| r.get::<_, i64>(0)).unwrap(), 2);
        assert_eq!(conn.query_row("SELECT value FROM external_rating", [], |r| r.get::<_, f64>(0)).unwrap(), 8.5);
    }

    #[test]
    fn a_new_type_can_be_stored() {
        let (_dir, mut conn) = setup();
        let mut new = new_work("Chess", works::Status::Planned, &[]);
        new.media_type = works::MediaType::BoardGame;
        let id = works::create(&mut conn, &new, now()).unwrap();
        assert_eq!(works::get(&conn, id).unwrap().media_type, works::MediaType::BoardGame);
        let text: String = conn.query_row("SELECT media_type FROM work WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(text, "board_game");
        assert_eq!(works::MediaType::ALL.len(), 12);
    }

    #[test]
    fn target_folder_default_is_created_and_chosen_must_exist() {
        let data = tempfile::tempdir().unwrap();
        let default = target_folder(None, data.path()).unwrap();
        assert_eq!(default, data.path().join("backups"));
        assert!(default.is_dir());
        let elsewhere = tempfile::tempdir().unwrap();
        assert_eq!(target_folder(Some(elsewhere.path()), data.path()).unwrap(), elsewhere.path());
        let missing = elsewhere.path().join("not-here");
        assert!(matches!(target_folder(Some(&missing), data.path()), Err(BackupError::FolderMissing(_))));
        assert!(!missing.exists());
    }

    #[test]
    fn manual_copy_is_named_by_time_and_never_overwrites() {
        let (a, conn) = setup();
        let folder = tempfile::tempdir().unwrap();
        let first = manual(&conn, a.path(), folder.path(), at(4, 9, 5, 7)).unwrap();
        assert_eq!(first, folder.path().join("mylarplist-manual-2026-12-04-090507.zip"));
        let second = manual(&conn, a.path(), folder.path(), at(4, 9, 5, 7)).unwrap();
        assert_eq!(second, folder.path().join("mylarplist-manual-2026-12-04-090507-2.zip"));
        assert_eq!(files(folder.path()).len(), 2);
        // a manual copy is not a daily one, so the daily cleanup never touches it
        assert!(!is_daily_name("mylarplist-manual-2026-12-04-090507.zip"));
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        let errors = [
            BackupError::FolderMissing("C:/x".into()),
            BackupError::NotABackup,
            BackupError::NewerApp { found: 9 },
            BackupError::Unsupported("work.cover".into()),
            BackupError::Io(std::io::Error::other("disk full")),
            BackupError::Zip(zip::result::ZipError::FileNotFound),
            BackupError::Json(serde_json::from_str::<Value>("{").unwrap_err()),
            BackupError::Sql(rusqlite::Error::QueryReturnedNoRows),
        ];
        for e in &errors {
            whole_sentence(e);
        }
    }
}
