use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use rusqlite::params_from_iter;
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::Connection;
use serde_json::{json, Map, Number, Value};
use zip::write::SimpleFileOptions;

use crate::{db, works};

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("the folder does not exist: {0}")]
    FolderMissing(PathBuf),
    #[error("this file is not a MyLarpList backup")]
    NotABackup,
    #[error("this backup was made by a newer version of MyLarpList (data version {found})")]
    NewerApp { found: usize },
    #[error("{0} holds data that a backup cannot keep")]
    Unsupported(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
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

/// Inserts rows. A table or column the database does not have, or a value of a shape
/// the database never writes, is `NotABackup`. A column left out gets its default.
fn load(conn: &Connection, tables: &Map<String, Value>) -> Result<(), BackupError> {
    let known = table_names(conn)?;
    for (table, rows) in tables {
        if !known.contains(table) {
            return Err(BackupError::NotABackup);
        }
        let columns: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1)")?
            .query_map([table], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for row in rows.as_array().ok_or(BackupError::NotABackup)? {
            let (mut names, mut values) = (vec![], vec![]);
            for (col, v) in row.as_object().ok_or(BackupError::NotABackup)? {
                if !columns.contains(col) {
                    return Err(BackupError::NotABackup);
                }
                names.push(quote(col));
                values.push(to_sql(v).ok_or(BackupError::NotABackup)?);
            }
            let sql = if names.is_empty() {
                format!("INSERT INTO {} DEFAULT VALUES", quote(table))
            } else {
                format!("INSERT INTO {} ({}) VALUES ({})", quote(table), names.join(", "), vec!["?"; names.len()].join(", "))
            };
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

fn write_parts(conn: &Connection, data_dir: &Path, part: &Path) -> Result<(), BackupError> {
    let tables = dump(conn)?;
    let covers = own_covers(data_dir)?;
    let mut zip = zip::ZipWriter::new(std::fs::File::create(part)?);
    let options = SimpleFileOptions::default();
    zip.start_file(JSON_NAME, options)?;
    serde_json::to_writer(&mut zip, &json!({ "app": APP, "schema": db::version(conn)?, "tables": tables }))?;
    for (name, path) in covers {
        zip.start_file(format!("covers/{name}"), options)?;
        std::io::copy(&mut std::fs::File::open(path)?, &mut zip)?;
    }
    zip.finish()?.sync_all()?;
    Ok(())
}

/// Writes to `<dest>.part` and renames at the end, so `dest` is either the old file or a whole new one.
pub fn write_zip(conn: &Connection, data_dir: &Path, dest: &Path) -> Result<(), BackupError> {
    ensure_dirs(data_dir)?;
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = write_parts(conn, data_dir, &part).and_then(|()| Ok(std::fs::rename(&part, dest)?));
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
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
        .filter(|n| is_daily_name(n))
        .collect();
    dailies.sort(); // the date order is the name order
    for old in &dailies[..dailies.len().saturating_sub(KEEP_DAILY)] {
        let _ = std::fs::remove_file(folder.join(old)); // a copy that stays is harmless
    }
    Ok(Some(path))
}

struct Staged {
    schema: usize,
    tables: Map<String, Value>,
    covers: Vec<(String, Vec<u8>)>,
}

/// Reads the whole zip, covers included (reading to the end checks each checksum). Writes nothing.
/// A zip that cannot be read to the end is not a backup.
fn bad<E>(_: E) -> BackupError {
    BackupError::NotABackup
}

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
        for card in works::list(&mem).map_err(|_| BackupError::NotABackup)? {
            works::get(&mem, card.id).map_err(|_| BackupError::NotABackup)?;
        }
        dump(&mem)
    };
    build().map_err(|e| match e {
        BackupError::Unsupported(_) | BackupError::Io(_) => e,
        _ => BackupError::NotABackup,
    })
}

fn before_restore_path(data_dir: &Path, now: NaiveDateTime) -> PathBuf {
    let base = format!("before-restore-{}", now.format("%Y-%m-%d-%H%M%S"));
    let folder = data_dir.join("backups");
    let mut path = folder.join(format!("{base}.zip"));
    let mut n = 1;
    while path.exists() {
        n += 1; // two restores in one second must not overwrite the first copy
        path = folder.join(format!("{base}-{n}.zip"));
    }
    path
}

/// Order: check everything, save the current list, put the covers in, then one transaction.
pub fn restore(conn: &mut Connection, data_dir: &Path, zip: &Path, now: NaiveDateTime) -> Result<(), BackupError> {
    let staged = read_zip(zip)?;
    let rows = stage(staged.schema, &staged.tables)?;
    ensure_dirs(data_dir)?;
    write_zip(conn, data_dir, &before_restore_path(data_dir, now))?;
    for (name, data) in &staged.covers {
        let target = data_dir.join("covers").join(name);
        let part = target.with_extension("part");
        std::fs::write(&part, data)?;
        std::fs::rename(&part, &target)?;
    }
    let tx = conn.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?; // lasts until this transaction ends
    for table in table_names(&tx)? {
        tx.execute(&format!("DELETE FROM {}", quote(&table)), [])?;
    }
    load(&tx, &rows)?;
    tx.commit()?;
    Ok(())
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
        for t in ["work", "topic", "work_topic", "pass", "event", "settings"] {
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
    fn restore_replaces_and_saves_first() {
        let (a, mut conn_a) = setup();
        works::create(&mut conn_a, &new_work("Only A", works::Status::Planned, &[]), now()).unwrap();
        let (b, mut conn_b) = setup();
        works::create(&mut conn_b, &new_work("Only B", works::Status::Planned, &[]), now()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let zip_b = out.path().join("b.zip");
        write_zip(&conn_b, b.path(), &zip_b).unwrap();

        restore(&mut conn_a, a.path(), &zip_b, now()).unwrap();
        assert_eq!(titles(&conn_a), ["Only B"]);
        let saved = files(&a.path().join("backups"));
        assert_eq!(saved, ["before-restore-2026-12-04-103000.zip"]);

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
        add("no_tables", with(&|j| { j.as_object_mut().unwrap().remove("tables"); }));
        add("tables_array", with(&|j| j["tables"] = json!([])));
        add("table_x", with(&|j| j["tables"]["x"] = json!([{ "id": 1 }])));
        add("column_x", with(&|j| j["tables"]["work"][0]["x"] = json!(1)));
        add("score_500", with(&|j| j["tables"]["work"][0]["score"] = json!(500)));
        add("score_50_5", with(&|j| j["tables"]["work"][0]["score"] = json!(50.5)));
        add("bad_date_text", with(&|j| j["tables"]["pass"][0]["started_on"] = json!("banana")));
        add("bad_date_13_45", with(&|j| j["tables"]["work"][0]["added_on"] = json!("2026-13-45")));
        add("bad_media_type", with(&|j| j["tables"]["work"][0]["media_type"] = json!("podcast")));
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
        let before_files = files(a.path());
        // the untouched good file works, so the cases above fail for their own reason
        let ok = out.path().join("ok.zip");
        make_zip(&ok, Some(&src), &[]);
        for (name, path) in &cases {
            let r = restore(&mut conn, a.path(), path, now());
            assert!(r.is_err(), "{name} should fail");
            assert_eq!(dump(&conn).unwrap(), before_dump, "{name} changed the list");
            assert_eq!(files(a.path()), before_files, "{name} changed the folder");
        }
        restore(&mut conn, a.path(), &ok, now()).unwrap();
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
        let mut conn = db::open_with(dir.path(), &[m1]).unwrap();
        assert!(!dir.path().join("backups").exists(), "a new file needs no copy");
        works::create(&mut conn, &new_work("Kept", works::Status::Planned, &[]), now()).unwrap();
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
}
