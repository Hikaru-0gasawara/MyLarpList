//! The Canvas: sheets with a name of their own, for thoughts about several works at once. They belong to no work, unlike a Note.
//! `body` is the sheet as the screen wrote it (see `board.ts`). Rust only looks in it for the works on it, and `notes.rs` for its photos.
use std::collections::BTreeSet;

use chrono::NaiveDateTime;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;

use crate::notes::Note;
use crate::works::{Error, STAMP};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    pub id: i64,
    pub title: String,
    /// The works on it, in the order the sheet has them.
    pub work_ids: Vec<i64>,
}

const COLUMNS: &str = "id, title, body, changed_at";

fn note(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, changed_at: r.get(3)? })
}

/// The one opened last first.
pub fn list(conn: &Connection) -> Result<Vec<Sheet>, Error> {
    let mut works = conn.prepare("SELECT work_id FROM canvas_work WHERE canvas_id = ?1 ORDER BY rowid")?; // `place` writes them in the order of the sheet
    let mut all = conn.prepare("SELECT id, title FROM canvas ORDER BY used DESC")?.query_map([], |r| Ok(Sheet { id: r.get(0)?, title: r.get(1)?, work_ids: vec![] }))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for sheet in &mut all {
        sheet.work_ids = works.query_map([sheet.id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    }
    Ok(all)
}

/// The cards of works in a body.
fn cards(body: &mut Value) -> impl Iterator<Item = &mut Value> {
    let items = body.get_mut("items").and_then(Value::as_array_mut);
    items.into_iter().flatten().filter(|i| i["t"] == "work").filter_map(|i| i.get_mut("work"))
}

/// The body without the numbers of works that are gone: those cards only have their title.
fn living(conn: &Connection, id: i64, body: String) -> Result<String, Error> {
    let Ok(mut read) = serde_json::from_str::<Value>(&body) else { return Ok(body) };
    let there = conn.prepare("SELECT work_id FROM canvas_work WHERE canvas_id = ?1")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<BTreeSet<i64>>>()?;
    let mut gone = false;
    for work in cards(&mut read).filter(|w| w.as_i64().is_some_and(|w| !there.contains(&w))) {
        *work = Value::Null;
        gone = true;
    }
    Ok(if gone { read.to_string() } else { body })
}

fn read(conn: &Connection, id: i64) -> Result<Note, Error> {
    let found = conn.query_row(&format!("SELECT {COLUMNS} FROM canvas WHERE id = ?1"), [id], note).optional()?.ok_or(Error::NoCanvas)?;
    Ok(Note { body: living(conn, id, found.body)?, ..found })
}

/// Reads one, which is from now on the one opened last. On a full disk that is not remembered, and it is read all the same.
pub fn open(conn: &Connection, id: i64) -> Result<Note, Error> {
    let found = read(conn, id)?;
    let _ = conn.execute("UPDATE canvas SET used = (SELECT max(used) FROM canvas) + 1 WHERE id = ?1", [id]);
    Ok(found)
}

/// Says which works are on it. One that was deleted meanwhile is not.
fn place(conn: &Connection, id: i64, body: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM canvas_work WHERE canvas_id = ?1", [id])?;
    let Ok(mut read) = serde_json::from_str::<Value>(body) else { return Ok(()) };
    for work in cards(&mut read).filter_map(|w| w.as_i64()) {
        conn.execute("INSERT OR IGNORE INTO canvas_work (canvas_id, work_id) SELECT ?1, id FROM work WHERE id = ?2", [id, work])?;
    }
    Ok(())
}

/// A new one, empty or as one that was deleted a moment ago.
pub fn add(conn: &mut Connection, title: &str, body: &str, now: NaiveDateTime) -> Result<Note, Error> {
    let tx = conn.transaction()?;
    let sql = format!("INSERT INTO canvas (title, body, changed_at, used) VALUES (?1, ?2, ?3, (SELECT ifnull(max(used), 0) + 1 FROM canvas)) RETURNING {COLUMNS}");
    let made = tx.query_row(&sql, params![title, body, now.format(STAMP).to_string()], note)?;
    place(&tx, made.id, body)?;
    tx.commit()?;
    Ok(made)
}

pub fn save(conn: &mut Connection, id: i64, title: &str, body: &str, now: NaiveDateTime) -> Result<Note, Error> {
    let tx = conn.transaction()?;
    let sql = format!("UPDATE canvas SET title = ?2, body = ?3, changed_at = ?4 WHERE id = ?1 RETURNING {COLUMNS}");
    let saved = tx.query_row(&sql, params![id, title, body, now.format(STAMP).to_string()], note).optional()?.ok_or(Error::NoCanvas)?;
    place(&tx, id, body)?;
    tx.commit()?;
    Ok(saved)
}

/// Answers it as it was, for Undo.
pub fn delete(conn: &mut Connection, id: i64) -> Result<Note, Error> {
    let tx = conn.transaction()?;
    let was = read(&tx, id)?;
    tx.execute("DELETE FROM canvas WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(was)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, MediaType, NewWork, Status};
    use crate::{backup, covers, notes};

    fn at(minute: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap().and_hms_opt(10, minute, 0).unwrap()
    }

    fn work(c: &mut Connection, title: &str) -> i64 {
        let new = NewWork { media_type: MediaType::Anime, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        works::create(c, &new, at(0)).unwrap()
    }

    fn body(works: &[i64]) -> String {
        let items: Vec<_> = works.iter().enumerate().map(|(i, w)| serde_json::json!({ "t": "work", "id": i + 1, "x": 0.5, "y": 0, "w": 260, "h": 104, "work": w, "title": format!("Title of {w}") })).collect();
        serde_json::json!({ "v": 1, "items": items }).to_string()
    }

    fn on(c: &Connection, id: i64) -> Vec<Value> {
        let read: Value = serde_json::from_str(&open(c, id).unwrap().body).unwrap();
        read["items"].as_array().unwrap().iter().map(|i| i["work"].clone()).collect()
    }

    #[test]
    fn many_sheets_each_with_its_name_and_its_works_and_the_last_one_opened_comes_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        assert_eq!(list(&c).unwrap(), []);
        let a = add(&mut c, "Cyberpunk", "", at(1)).unwrap();
        let b = add(&mut c, "Best of 2026", "", at(1)).unwrap();
        let names = |c: &Connection| list(c).unwrap().into_iter().map(|s| s.title).collect::<Vec<_>>();
        assert_eq!(names(&c), ["Best of 2026", "Cyberpunk"], "a new one is open");
        open(&c, a.id).unwrap();
        assert_eq!(names(&c), ["Cyberpunk", "Best of 2026"]);
        let (akira, ghost) = (work(&mut c, "Akira"), work(&mut c, "Ghost in the Shell"));
        save(&mut c, a.id, "Cyberpunk", &body(&[ghost, akira, ghost]), at(1)).unwrap();
        assert_eq!(list(&c).unwrap().into_iter().map(|s| s.work_ids).collect::<Vec<_>>(), [vec![ghost, akira], vec![]], "each work once, in the order of the sheet");
        c.execute_batch("PRAGMA query_only = ON").unwrap(); // as on a full disk
        assert_eq!(open(&c, b.id).unwrap().title, "Best of 2026", "what was written can still be read");
        c.execute_batch("PRAGMA query_only = OFF").unwrap();
        let long = format!(r#"{{"v":1,"items":[{{"t":"text","text":"{}"}}]}}"#, "Longer than any review. ".repeat(5_000));
        assert_eq!(save(&mut c, b.id, "Best of the year", &long, at(2)).unwrap().body, long);
        assert_eq!(open(&c, b.id).unwrap(), Note { id: b.id, title: "Best of the year".into(), body: long.clone(), changed_at: "2026-12-24 10:02:00".into() });
        assert_eq!(delete(&mut c, b.id).unwrap().body, long);
        assert_eq!(list(&c).unwrap().iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Cyberpunk"]);
        for gone in [open(&c, b.id), save(&mut c, b.id, "", "", at(3)), delete(&mut c, b.id)] {
            assert!(matches!(gone, Err(Error::NoCanvas)));
        }
    }

    #[test]
    fn a_deleted_work_leaves_its_title_and_the_next_work_does_not_take_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        let (akira, ghost) = (work(&mut c, "Akira"), work(&mut c, "Ghost in the Shell"));
        let sheet = add(&mut c, "Cyberpunk", &body(&[akira, ghost, ghost]), at(1)).unwrap().id;
        assert_eq!(on(&c, sheet), [akira, ghost, ghost]);
        works::delete(&mut c, ghost).unwrap();
        assert_eq!(work(&mut c, "Dune"), ghost, "SQLite gave the number again");
        assert_eq!(on(&c, sheet), [Value::from(akira), Value::Null, Value::Null]);
        // What Undo of the sheet gets says the same, with the title and the place of each card.
        let was = delete(&mut c, sheet).unwrap();
        assert!(was.body.contains(&format!("Title of {ghost}")) && was.body.contains("0.5"));
        let again = add(&mut c, &was.title, &was.body, at(2)).unwrap().id;
        assert_eq!(on(&c, again), [Value::from(akira), Value::Null, Value::Null]);
        // A sheet saved with a work that is gone does not keep its number either.
        works::delete(&mut c, akira).unwrap();
        save(&mut c, again, "Cyberpunk", &body(&[akira]), at(3)).unwrap();
        assert_eq!(on(&c, again), [Value::Null]);
        // A body that is not a sheet stays as it is.
        save(&mut c, again, "Cyberpunk", "not a sheet", at(4)).unwrap();
        assert_eq!(open(&c, again).unwrap().body, "not a sheet");
    }

    #[test]
    fn the_sheets_and_their_photos_go_into_the_backups_and_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        let akira = work(&mut c, "Akira");
        let photo = |minute| covers::save_photo(dir.path(), 0, b"\x89PNG\r\n\x1a\nA", at(minute)).unwrap();
        let (kept, dropped) = (photo(1), photo(2));
        let items = serde_json::json!({ "v": 1, "items": [{ "t": "photo", "file": kept }, { "t": "work", "work": akira, "title": "Akira" }] }).to_string();
        let sheet = add(&mut c, "Cyberpunk", &items, at(3)).unwrap().id;
        let unshown = notes::unshown(&c).unwrap();
        assert_eq!([unshown(&kept), unshown(&dropped)], [false, true]);
        let zip = dir.path().join("a.zip");
        backup::write_zip(&c, dir.path(), &zip).unwrap();
        let other = tempfile::tempdir().unwrap();
        let mut d = crate::db::open(other.path()).unwrap();
        add(&mut d, "Of the list before", "", at(4)).unwrap();
        backup::restore(&mut d, other.path(), &zip, at(5)).unwrap();
        assert_eq!(list(&d).unwrap().iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Cyberpunk"]);
        assert_eq!(open(&d, sheet).unwrap().body, items);
        assert_eq!([&kept, &dropped].map(|name| other.path().join("covers").join(name).exists()), [true, false]);
    }
}
