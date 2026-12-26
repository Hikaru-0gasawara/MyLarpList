//! The Folders of the library: each stands among the works of one type, or of everything, looks as the person wants, and holds the works put in it.
use std::path::Path;

use chrono::NaiveDateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::collections::MAX_NAME;
use crate::covers::{self, CoverError};
use crate::settings::is_hex_color;
use crate::works::{from_text, to_text, MediaType};

const MAX_ICON: usize = 40; // bytes: an emoji of a family has 25

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folder {
    pub id: i64,
    /// `None`: it stands among everything.
    pub media_type: Option<MediaType>,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub cover: Option<String>,
}

/// What the person says of a Folder. Its picture goes apart.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Look {
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A folder needs a name.")]
    EmptyName,
    #[error("The name of a folder can have up to 80 characters.")]
    NameTooLong,
    #[error("Another folder here already has that name.")]
    NameInUse,
    #[error("That icon cannot be used. Choose a drawing, or one letter or emoji.")]
    BadIcon,
    #[error("A color is written as # and six digits or letters from a to f, like #12ab9f.")]
    BadColor,
    #[error("That folder or work could not be found. It may have been deleted.")]
    NotFound,
    #[error(transparent)]
    Cover(#[from] CoverError),
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

/// By name, ignoring case.
pub fn list(conn: &Connection) -> Result<Vec<Folder>, Error> {
    let mut all = conn
        .prepare("SELECT id, media_type, name, icon, color, cover FROM folder")?
        .query_map([], |r| Ok(Folder { id: r.get(0)?, media_type: r.get::<_, Option<String>>(1)?.map(from_text).transpose()?, name: r.get(2)?, icon: r.get(3)?, color: r.get(4)?, cover: r.get(5)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    all.sort_by_cached_key(|f| f.name.to_lowercase());
    Ok(all)
}

/// The look as it is stored. Two types may have a Folder of the same name.
fn checked(conn: &Connection, own: Option<i64>, place: Option<MediaType>, look: &Look) -> Result<Look, Error> {
    let name = look.name.trim();
    if name.is_empty() {
        return Err(Error::EmptyName);
    }
    if name.chars().count() > MAX_NAME {
        return Err(Error::NameTooLong);
    }
    if look.icon.as_deref().is_some_and(|i| i.trim().is_empty() || i.len() > MAX_ICON) {
        return Err(Error::BadIcon);
    }
    if look.color.as_deref().is_some_and(|c| !is_hex_color(c)) {
        return Err(Error::BadColor);
    }
    let key = name.to_lowercase();
    if list(conn)?.iter().any(|f| Some(f.id) != own && f.media_type == place && f.name.to_lowercase() == key) {
        return Err(Error::NameInUse);
    }
    Ok(Look { name: name.to_owned(), ..look.clone() })
}

/// Where a Folder stands.
fn place(conn: &Connection, id: i64) -> Result<Option<MediaType>, Error> {
    let found: Option<Option<String>> = conn.query_row("SELECT media_type FROM folder WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    Ok(found.ok_or(Error::NotFound)?.map(from_text).transpose()?)
}

/// Takes the work out of the other Folder of the same place, where it may have been: it is in one at a time, as a thing is. Answers whether it may be in this one.
fn put_in(conn: &Connection, id: i64, place: Option<MediaType>, work_id: i64) -> Result<bool, Error> {
    let place = place.map(|t| to_text(&t));
    let fits = "SELECT EXISTS (SELECT 1 FROM work WHERE id = ?1 AND (?2 IS NULL OR media_type = ?2 OR (anime_film AND ?2 IN ('movie', 'anime'))))";
    if !conn.query_row(fits, params![work_id, place], |r| r.get(0))? {
        return Ok(false);
    }
    conn.execute("DELETE FROM folder_work WHERE work_id = ?1 AND folder_id IN (SELECT id FROM folder WHERE media_type IS ?2)", params![work_id, place])?;
    conn.execute("INSERT INTO folder_work (folder_id, work_id) VALUES (?1, ?2)", [id, work_id])?;
    Ok(true)
}

/// Makes a Folder, or changes the one with this number, which stays where it stands. `works`: all that it holds from now on; one that was deleted meanwhile is left out.
pub fn save(conn: &mut Connection, id: Option<i64>, stands: Option<MediaType>, look: &Look, works: &[i64]) -> Result<i64, Error> {
    let tx = conn.transaction()?;
    let stands = id.map_or(Ok(stands), |id| place(&tx, id))?;
    let look = checked(&tx, id, stands, look)?;
    let id = match id {
        Some(id) => {
            tx.execute("UPDATE folder SET name = ?2, icon = ?3, color = ?4 WHERE id = ?1", params![id, look.name, look.icon, look.color])?;
            tx.execute("DELETE FROM folder_work WHERE folder_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute("INSERT INTO folder (media_type, name, icon, color) VALUES (?1, ?2, ?3, ?4)", params![stands.map(|t| to_text(&t)), look.name, look.icon, look.color])?;
            tx.last_insert_rowid()
        }
    };
    for work in works {
        put_in(&tx, id, stands, *work)?;
    }
    tx.commit()?;
    Ok(id)
}

/// Puts one work in a Folder, or takes it out.
pub fn put(conn: &mut Connection, id: i64, work_id: i64, on: bool) -> Result<(), Error> {
    let tx = conn.transaction()?;
    let stands = place(&tx, id)?;
    if !on {
        tx.execute("DELETE FROM folder_work WHERE folder_id = ?1 AND work_id = ?2", [id, work_id])?;
    } else if !put_in(&tx, id, stands, work_id)? {
        return Err(Error::NotFound);
    }
    tx.commit()?;
    Ok(())
}

/// The works stay in the list; only the Folder and its picture go.
pub fn delete(conn: &Connection, data_dir: &Path, id: i64) -> Result<(), Error> {
    let old: Option<String> = conn.query_row("DELETE FROM folder WHERE id = ?1 RETURNING cover", [id], |r| r.get(0)).optional()?.ok_or(Error::NotFound)?;
    if let Some(old) = old {
        covers::remove(data_dir, &old);
    }
    Ok(())
}

/// The picture of the person, or none, which draws the Folder from what is in it. The old file goes only after the new one is in the list.
pub fn set_cover(conn: &Connection, data_dir: &Path, id: i64, picture: Option<&[u8]>, now: NaiveDateTime) -> Result<(), Error> {
    let old: Option<String> = conn.query_row("SELECT cover FROM folder WHERE id = ?1", [id], |r| r.get(0)).optional()?.ok_or(Error::NotFound)?;
    let name = picture.map(|bytes| covers::save_own(data_dir, 0, bytes, now)).transpose()?;
    if let Err(e) = conn.execute("UPDATE folder SET cover = ?2 WHERE id = ?1", params![id, name]) {
        if let Some(name) = name {
            covers::remove(data_dir, &name);
        }
        return Err(e.into());
    }
    if let Some(old) = old {
        covers::remove(data_dir, &old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, NewWork, Status};
    use crate::{backup, db};

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    fn now() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 25).unwrap().and_hms_opt(9, 0, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(c: &mut Connection, media_type: MediaType, title: &str) -> i64 {
        let new = NewWork { media_type, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        works::create(c, &new, now()).unwrap()
    }

    fn look(name: &str) -> Look {
        Look { name: name.into(), icon: None, color: None }
    }

    /// The Folders of a work, as its card has them.
    fn of(c: &Connection, work: i64) -> Vec<i64> {
        works::list(c).unwrap().into_iter().find(|w| w.id == work).unwrap().folders
    }

    #[test]
    fn a_folder_has_a_name_of_its_own_among_the_works_where_it_stands() {
        let (_d, mut c) = setup();
        let mut add = |place, l: &Look| save(&mut c, None, place, l, &[]);
        let id = add(Some(MediaType::Movie), &look("  Ghibli ")).unwrap();
        assert!(matches!(add(Some(MediaType::Movie), &look("GHIBLI")), Err(Error::NameInUse)));
        add(Some(MediaType::Anime), &look("Ghibli")).unwrap();
        add(None, &look("Ghibli")).unwrap();
        assert!(matches!(add(None, &look(" ")), Err(Error::EmptyName)));
        assert!(matches!(add(None, &look(&"é".repeat(81))), Err(Error::NameTooLong)));
        for icon in ["", " ", &"x".repeat(41)] {
            assert!(matches!(add(None, &Look { icon: Some(icon.into()), ..look("X") }), Err(Error::BadIcon)), "{icon}");
        }
        assert!(matches!(add(None, &Look { color: Some("red;}".into()), ..look("X") }), Err(Error::BadColor)));
        // The same Folder, another case, with a look; the place that is sent does not move it.
        save(&mut c, Some(id), None, &Look { name: "ghibli".into(), icon: Some("👨‍👩‍👧‍👦".into()), color: Some("#12ab9f".into()) }, &[]).unwrap();
        assert_eq!(list(&c).unwrap().into_iter().find(|f| f.id == id), Some(Folder { id, media_type: Some(MediaType::Movie), name: "ghibli".into(), icon: Some("👨‍👩‍👧‍👦".into()), color: Some("#12ab9f".into()), cover: None }));
        assert!(matches!(save(&mut c, Some(99), None, &look("X"), &[]), Err(Error::NotFound)));
    }

    #[test]
    fn a_work_is_in_one_folder_of_each_place_that_its_type_fits() {
        let (d, mut c) = setup();
        let (film, movie, anime, book) = (work(&mut c, MediaType::Anime, "Your Name."), work(&mut c, MediaType::Movie, "Heat"), work(&mut c, MediaType::Anime, "Haikyu!!"), work(&mut c, MediaType::Book, "Emma"));
        c.execute("UPDATE work SET anime_film = 1 WHERE id = ?1", [film]).unwrap();
        let movies = save(&mut c, None, Some(MediaType::Movie), &look("A"), &[film, movie, anime, book, 999]).unwrap();
        assert_eq!([film, movie, anime, book].map(|w| of(&c, w).len()), [1, 1, 0, 0]);
        let animes = save(&mut c, None, Some(MediaType::Anime), &look("A"), &[film, anime]).unwrap();
        let all = save(&mut c, None, None, &look("A"), &[film, book]).unwrap();
        assert_eq!(of(&c, film), [movies, animes, all]);
        // Another Folder of the movies takes it out of the first, and leaves the ones of the other places.
        let other = save(&mut c, None, Some(MediaType::Movie), &look("B"), &[]).unwrap();
        put(&mut c, other, film, true).unwrap();
        put(&mut c, other, film, true).unwrap();
        assert_eq!(of(&c, film), [animes, all, other]);
        for (folder, work) in [(movies, book), (movies, 999), (999, film)] {
            assert!(matches!(put(&mut c, folder, work, true), Err(Error::NotFound)));
        }
        put(&mut c, other, film, false).unwrap();
        assert_eq!(of(&c, film), [animes, all]);
        // Saved without one, it is out; and neither a Folder nor a work that is deleted takes the other along.
        save(&mut c, Some(all), None, &look("A"), &[film]).unwrap();
        assert_eq!((of(&c, film), of(&c, book)), (vec![animes, all], vec![]));
        delete(&c, d.path(), all).unwrap();
        works::delete(&mut c, film).unwrap();
        assert!(matches!(delete(&c, d.path(), all), Err(Error::NotFound)));
        assert_eq!((list(&c).unwrap().len(), c.query_row("SELECT count(*) FROM folder_work", [], |r| r.get::<_, i64>(0)).unwrap()), (3, 2));
    }

    #[test]
    fn its_picture_is_replaced_removed_and_deleted_with_it_and_goes_into_a_copy() {
        let (d, mut c) = setup();
        let id = save(&mut c, None, None, &look("A"), &[]).unwrap();
        let files = || std::fs::read_dir(d.path().join("covers")).map_or(0, |x| x.count());
        assert!(matches!(set_cover(&c, d.path(), id, Some(b"text"), now()), Err(Error::Cover(CoverError::NotAnImage))));
        assert!(matches!(set_cover(&c, d.path(), 99, Some(PNG), now()), Err(Error::NotFound)));
        assert_eq!(files(), 0);
        set_cover(&c, d.path(), id, Some(PNG), now()).unwrap();
        set_cover(&c, d.path(), id, Some(PNG), now()).unwrap();
        let name = list(&c).unwrap()[0].cover.clone().unwrap();
        assert_eq!(files(), 1);
        // A Folder comes back from a copy as it was, picture and works too.
        let film = work(&mut c, MediaType::Movie, "Heat");
        put(&mut c, id, film, true).unwrap();
        let zip = d.path().join("copy.zip");
        backup::write_zip(&c, d.path(), &zip).unwrap();
        let (other, mut o) = setup();
        backup::restore(&mut o, other.path(), &zip, now()).unwrap();
        assert_eq!((list(&o).unwrap(), of(&o, film)), (list(&c).unwrap(), vec![id]));
        assert_eq!(std::fs::read(other.path().join("covers").join(&name)).unwrap(), PNG);
        set_cover(&c, d.path(), id, None, now()).unwrap();
        assert_eq!((files(), list(&c).unwrap()[0].cover.clone()), (0, None));
        set_cover(&c, d.path(), id, Some(PNG), now()).unwrap();
        delete(&c, d.path(), id).unwrap();
        assert_eq!(files(), 0);
    }
}
