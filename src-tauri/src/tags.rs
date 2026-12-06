use rusqlite::{params, Connection, Transaction};
use serde::Serialize;

use crate::settings::is_hex_color;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A tag needs a name.")]
    EmptyName,
    #[error("Another tag already has that name.")]
    NameInUse,
    #[error("A color is written as # and six digits or letters from a to f, like #12ab9f.")]
    BadColor,
    #[error("That tag could not be found. It may have been deleted.")]
    NotFound,
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

/// Every tag with its id. SQLite NOCASE folds ASCII only, so names are compared by Rust's lowercase instead.
fn rows(conn: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    conn.prepare("SELECT id, name FROM tag")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
}

fn find(conn: &Connection, name: &str) -> rusqlite::Result<Option<(i64, String)>> {
    let key = name.trim().to_lowercase();
    Ok(rows(conn)?.into_iter().find(|(_, n)| n.to_lowercase() == key))
}

/// Replaces a work's tags with `names`. Blank names and case-insensitive repeats are dropped,
/// and a name that already exists keeps the stored spelling.
pub fn set_for_work(tx: &Transaction, work_id: i64, names: &[String]) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM work_tag WHERE work_id = ?1", [work_id])?;
    let mut seen: Vec<String> = Vec::new();
    for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        let key = name.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        let id = match find(tx, name)? {
            Some((id, _)) => id,
            None => {
                tx.execute("INSERT INTO tag (name) VALUES (?1)", [name])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute("INSERT INTO work_tag (work_id, tag_id) VALUES (?1, ?2)", params![work_id, id])?;
        seen.push(key);
    }
    Ok(())
}

pub fn all(conn: &Connection) -> Result<Vec<Tag>, Error> {
    let mut tags = conn
        .prepare("SELECT name, color FROM tag")?
        .query_map([], |r| Ok(Tag { name: r.get(0)?, color: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tags.sort_by_cached_key(|t| t.name.to_lowercase());
    Ok(tags)
}

pub fn set_color(conn: &Connection, name: &str, color: Option<&str>) -> Result<(), Error> {
    if color.is_some_and(|c| !is_hex_color(c)) {
        return Err(Error::BadColor);
    }
    let (id, _) = find(conn, name)?.ok_or(Error::NotFound)?;
    conn.execute("UPDATE tag SET color = ?2 WHERE id = ?1", params![id, color])?;
    Ok(())
}

pub fn rename(conn: &Connection, old: &str, new: &str) -> Result<(), Error> {
    let new = new.trim();
    if new.is_empty() {
        return Err(Error::EmptyName);
    }
    let (id, _) = find(conn, old)?.ok_or(Error::NotFound)?;
    if find(conn, new)?.is_some_and(|(other, _)| other != id) {
        return Err(Error::NameInUse);
    }
    conn.execute("UPDATE tag SET name = ?2 WHERE id = ?1", params![id, new])?;
    Ok(())
}

/// The works keep everything else: only the links go.
pub fn delete(conn: &Connection, name: &str) -> Result<(), Error> {
    let (id, _) = find(conn, name)?.ok_or(Error::NotFound)?;
    conn.execute("DELETE FROM tag WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, MediaType, NewWork, Status};
    use chrono::NaiveDate;

    fn now() -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(conn: &mut Connection, title: &str, tags: &[&str]) -> i64 {
        let new = NewWork { media_type: MediaType::Movie, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let id = works::create(conn, &new, now()).unwrap();
        works::set_tags(conn, id, &tags.iter().map(|t| t.to_string()).collect::<Vec<_>>(), now()).unwrap();
        id
    }

    fn names(conn: &Connection) -> Vec<String> {
        all(conn).unwrap().into_iter().map(|t| t.name).collect()
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn tags_ignore_case_and_keep_the_first_spelling() {
        let (_d, mut c) = setup();
        let a = work(&mut c, "A", &["DVD"]);
        let b = work(&mut c, "B", &["dvd", " Dvd ", "  ", "ação", "Ação"]);
        assert_eq!(names(&c), ["ação", "DVD"]);
        assert_eq!(works::get(&c, a).unwrap().tags, ["DVD"]);
        assert_eq!(works::get(&c, b).unwrap().tags, ["ação", "DVD"]);
        assert_eq!(works::list(&c).unwrap().iter().find(|w| w.id == b).unwrap().tags, ["ação", "DVD"]);
    }

    #[test]
    fn rename_refuses_a_name_in_use() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "A", &["Owned", "Wishlist"]);
        assert!(matches!(rename(&c, "Owned", " wishlist "), Err(Error::NameInUse)));
        assert!(matches!(rename(&c, "Owned", "  "), Err(Error::EmptyName)));
        assert!(matches!(rename(&c, "Nope", "X"), Err(Error::NotFound)));
        rename(&c, "Owned", "OWNED").unwrap(); // the same tag, another case
        rename(&c, "wishlist", "  To buy ").unwrap();
        assert_eq!(works::get(&c, id).unwrap().tags, ["OWNED", "To buy"]);
    }

    #[test]
    fn deleting_a_tag_leaves_the_works() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "A", &["Owned", "Gift"]);
        delete(&c, "owned").unwrap();
        assert_eq!(works::get(&c, id).unwrap().tags, ["Gift"]);
        assert_eq!(count(&c, "work"), 1);
        assert!(matches!(delete(&c, "owned"), Err(Error::NotFound)));
    }

    #[test]
    fn color_must_be_hex() {
        let (_d, mut c) = setup();
        work(&mut c, "A", &["Owned"]);
        set_color(&c, "owned", Some("#12ab9f")).unwrap();
        assert_eq!(all(&c).unwrap(), [Tag { name: "Owned".into(), color: Some("#12ab9f".into()) }]);
        for bad in ["blue", "#12AB9F", "#12ab9", "12ab9f", "#12ab9g"] {
            assert!(matches!(set_color(&c, "Owned", Some(bad)), Err(Error::BadColor)), "{bad}");
        }
        set_color(&c, "Owned", None).unwrap();
        assert_eq!(all(&c).unwrap()[0].color, None);
    }

    #[test]
    fn deleting_a_work_removes_its_tags_links() {
        let (_d, mut c) = setup();
        let a = work(&mut c, "A", &["Owned"]);
        work(&mut c, "B", &["Owned"]);
        works::delete(&mut c, a).unwrap();
        assert_eq!(count(&c, "work_tag"), 1);
        assert_eq!(names(&c), ["Owned"]);
    }
}
