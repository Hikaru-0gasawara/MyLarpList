//! Notes: what the person writes, draws and pastes about a work, as many as they want. The Review is one short text beside them.
//! `body` is the board of the Note as the screen wrote it (see `board.ts`). Rust only looks in it for the names of its photos.
use std::path::Path;
use std::time::Duration;

use chrono::NaiveDateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::covers;
use crate::works::{touch, Error, STAMP};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub changed_at: String,
}

/// The Notes of a work, the last one written first.
pub fn list(conn: &Connection, work_id: i64) -> Result<Vec<Note>, Error> {
    Ok(conn
        .prepare("SELECT id, title, body, changed_at FROM note WHERE work_id = ?1 ORDER BY changed_at DESC, id DESC")?
        .query_map([work_id], |r| Ok(Note { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, changed_at: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

/// A new Note, empty or with the text of one that was deleted a moment ago.
pub fn add(conn: &mut Connection, work_id: i64, title: &str, body: &str, now: NaiveDateTime) -> Result<Note, Error> {
    let changed_at = now.format(STAMP).to_string();
    let tx = conn.transaction()?;
    touch(&tx, work_id, now)?;
    tx.execute("INSERT INTO note (work_id, title, body, changed_at) VALUES (?1, ?2, ?3, ?4)", params![work_id, title, body, changed_at])?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(Note { id, title: title.to_owned(), body: body.to_owned(), changed_at })
}

/// SQLite gives the id of a deleted Note to the next one, so a Note is only written under its own work.
pub fn save(conn: &mut Connection, work_id: i64, id: i64, title: &str, body: &str, now: NaiveDateTime) -> Result<Note, Error> {
    let changed_at = now.format(STAMP).to_string();
    let tx = conn.transaction()?;
    touch(&tx, work_id, now)?;
    if tx.execute("UPDATE note SET title = ?3, body = ?4, changed_at = ?5 WHERE id = ?2 AND work_id = ?1", params![work_id, id, title, body, changed_at])? == 0 {
        return Err(Error::NoNote);
    }
    tx.commit()?;
    Ok(Note { id, title: title.to_owned(), body: body.to_owned(), changed_at })
}

/// Answers the Note as it was, for Undo.
pub fn delete(conn: &mut Connection, work_id: i64, id: i64, now: NaiveDateTime) -> Result<Note, Error> {
    let tx = conn.transaction()?;
    touch(&tx, work_id, now)?;
    let note = tx
        .query_row("DELETE FROM note WHERE id = ?2 AND work_id = ?1 RETURNING id, title, body, changed_at", [work_id, id], |r| Ok(Note { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, changed_at: r.get(3)? }))
        .optional()?
        .ok_or(Error::NoNote)?;
    tx.commit()?;
    Ok(note)
}

/// Tells the photos that no Note and no Canvas shows from every other file of `covers`.
pub fn unshown(conn: &Connection) -> rusqlite::Result<impl Fn(&str) -> bool> {
    let mut bodies: Vec<String> = vec![];
    for table in ["note", "canvas"] {
        // The copy made before an update is of a list that may have no such table yet.
        if conn.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = ?1)", [table], |r| r.get(0))? {
            bodies.extend(conn.prepare(&format!("SELECT body FROM {table} WHERE instr(body, 'own-')"))?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
        }
    }
    Ok(move |name: &str| covers::is_photo(name) && !bodies.iter().any(|b| b.contains(name)))
}

/// How long a photo stays after its Note is gone, or after a backup without it is restored.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Drops the photos that no Note shows, a month after they came. Only when the program opens: until it closes, Undo may still bring one back.
/// Not beside a list without works: that is a new one, in the place of a damaged one whose photos may still be wanted.
pub fn sweep_photos(conn: &Connection, data_dir: &Path) -> Result<(), Error> {
    if !conn.query_row("SELECT EXISTS (SELECT 1 FROM work)", [], |r| r.get::<_, bool>(0))? {
        return Ok(());
    }
    let unshown = unshown(conn)?;
    let Ok(files) = std::fs::read_dir(data_dir.join("covers")) else { return Ok(()) };
    let old = |f: &std::fs::DirEntry| f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age > KEPT));
    for name in files.flatten().filter(old).filter_map(|f| f.file_name().into_string().ok()).filter(|name| unshown(name)) {
        covers::remove(data_dir, &name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, MediaType, NewWork, Status};

    fn at(minute: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap().and_hms_opt(10, minute, 0).unwrap()
    }

    #[test]
    fn a_work_has_many_notes_each_written_and_deleted_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        let new = |title: &str| NewWork { media_type: MediaType::Manga, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let (one, two) = (works::create(&mut c, &new("One"), at(0)).unwrap(), works::create(&mut c, &new("Two"), at(0)).unwrap());
        let a = add(&mut c, one, "", "", at(1)).unwrap();
        let b = add(&mut c, one, "Masks", "Why does he wear one?", at(2)).unwrap();
        let long = "Longer than any review. ".repeat(5_000);
        assert_eq!(save(&mut c, one, a.id, "Volume 1", &long, at(3)).unwrap().body, long);
        // The last one written comes first, and the work counts them.
        assert_eq!(list(&c, one).unwrap().iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Volume 1", "Masks"]);
        assert_eq!((works::get(&c, one).unwrap().notes, works::get(&c, two).unwrap().notes), (2, 0));
        // Never under another work.
        assert!(matches!(save(&mut c, two, a.id, "x", "x", at(4)), Err(Error::NoNote)));
        assert!(matches!(delete(&mut c, two, a.id, at(4)), Err(Error::NoNote)));
        assert!(matches!(add(&mut c, 99, "", "", at(4)), Err(Error::NotFound)));
        assert_eq!(delete(&mut c, one, b.id, at(5)).unwrap().body, "Why does he wear one?");
        assert!(matches!(delete(&mut c, one, b.id, at(5)), Err(Error::NoNote)));
        works::delete(&mut c, one).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM note", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn the_sweep_drops_only_photos_that_no_note_shows() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        let new = NewWork { media_type: MediaType::Manga, title: "One".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let id = works::create(&mut c, &new, at(0)).unwrap();
        let png = b"\x89PNG\r\n\x1a\nA";
        let photo = |minute| covers::save_photo(dir.path(), id, png, at(minute)).unwrap();
        let (kept, dropped) = (photo(1), photo(2));
        assert!(matches!(covers::save_photo(dir.path(), id, b"MZ not an image", at(3)), Err(covers::CoverError::NotAnImage)));
        let source = dir.path().join("a.png");
        std::fs::write(&source, png).unwrap();
        let cover = covers::import(dir.path(), id, &source, at(4)).unwrap(); // in no Note, and in no work yet
        assert!(covers::is_photo(&kept) && !covers::is_photo(&cover) && crate::backup::is_cover_name(&kept));
        add(&mut c, id, "", &format!(r#"{{"items":[{{"file":"{kept}"}}]}}"#), at(5)).unwrap();
        let there = |name: &str| dir.path().join("covers").join(name).exists();
        // A backup made before the next opening does not carry the one that was taken off its Note.
        let zip = dir.path().join("a.zip");
        crate::backup::write_zip(&c, dir.path(), &zip).unwrap();
        let inside = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap().file_names().map(|n| n.unwrap().into_owned()).collect::<Vec<_>>();
        assert_eq!([&kept, &dropped, &cover].map(|name| inside.contains(&format!("covers/{name}"))), [true, false, true]);
        // A list without works is a new one beside the photos of another.
        let other = tempfile::tempdir().unwrap();
        // A new one stays a month, since the list may be an older one that was restored.
        sweep_photos(&c, dir.path()).unwrap();
        assert!(there(&dropped));
        for name in [&kept, &dropped, &cover] {
            let file = std::fs::File::options().write(true).open(dir.path().join("covers").join(name)).unwrap();
            file.set_modified(std::time::SystemTime::now() - KEPT - Duration::from_secs(60)).unwrap();
        }
        sweep_photos(&crate::db::open(other.path()).unwrap(), dir.path()).unwrap();
        assert!(there(&dropped));
        sweep_photos(&c, dir.path()).unwrap();
        assert_eq!([there(&kept), there(&dropped), there(&cover)], [true, false, true]);
    }
}
