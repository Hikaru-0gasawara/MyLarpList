use chrono::NaiveDateTime;
use rusqlite::{params, Connection};
use serde::Serialize;

pub(crate) const MAX_NAME: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CollectionCard {
    pub id: i64,
    pub name: String,
    pub description: String,
    /// In the order of the collection. The screen drops the works of types that are off.
    pub work_ids: Vec<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A collection needs a name.")]
    EmptyName,
    #[error("A collection name can have up to 80 characters.")]
    NameTooLong,
    #[error("Another collection already has that name.")]
    NameInUse,
    #[error("That collection or work could not be found. It may have been deleted.")]
    NotFound,
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

/// The name as it is stored. SQLite NOCASE folds ASCII only, so repeats are also looked for by Rust's lowercase.
fn checked(conn: &Connection, own: Option<i64>, name: &str) -> Result<String, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::EmptyName);
    }
    if name.chars().count() > MAX_NAME {
        return Err(Error::NameTooLong);
    }
    let key = name.to_lowercase();
    let rows = conn.prepare("SELECT id, name FROM collection")?.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    if rows.iter().any(|(id, n)| Some(*id) != own && n.to_lowercase() == key) {
        return Err(Error::NameInUse);
    }
    Ok(name.to_owned())
}

fn exists(conn: &Connection, table: &str, id: i64) -> rusqlite::Result<bool> {
    conn.query_row(&format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"), [id], |r| r.get(0))
}

fn ids(conn: &Connection, id: i64) -> rusqlite::Result<Vec<i64>> {
    conn.prepare("SELECT work_id FROM collection_work WHERE collection_id = ?1 ORDER BY position")?.query_map([id], |r| r.get(0))?.collect()
}

pub fn create(conn: &Connection, name: &str, description: &str, now: NaiveDateTime) -> Result<i64, Error> {
    let name = checked(conn, None, name)?;
    conn.execute("INSERT INTO collection (name, description, created_at) VALUES (?1, ?2, ?3)", params![name, description, now.format("%Y-%m-%d %H:%M:%S").to_string()])?;
    Ok(conn.last_insert_rowid())
}

pub fn edit(conn: &Connection, id: i64, name: &str, description: &str) -> Result<(), Error> {
    if !exists(conn, "collection", id)? {
        return Err(Error::NotFound);
    }
    let name = checked(conn, Some(id), name)?;
    conn.execute("UPDATE collection SET name = ?2, description = ?3 WHERE id = ?1", params![id, name, description])?;
    Ok(())
}

/// The works stay; only the links go.
pub fn delete(conn: &Connection, id: i64) -> Result<(), Error> {
    if conn.execute("DELETE FROM collection WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub fn get(conn: &Connection, id: i64) -> Result<CollectionCard, Error> {
    let (name, description) = conn
        .query_row("SELECT name, description FROM collection WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| if e == rusqlite::Error::QueryReturnedNoRows { Error::NotFound } else { e.into() })?;
    Ok(CollectionCard { id, name, description, work_ids: ids(conn, id)? })
}

/// By name, ignoring case.
pub fn list(conn: &Connection) -> Result<Vec<CollectionCard>, Error> {
    let all = conn.prepare("SELECT id FROM collection")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    let mut cards = all.into_iter().map(|id| get(conn, id)).collect::<Result<Vec<_>, _>>()?;
    cards.sort_by_cached_key(|c| c.name.to_lowercase());
    Ok(cards)
}

/// At the end. A work that is already there stays where it is.
pub fn add(conn: &Connection, id: i64, work_id: i64) -> Result<(), Error> {
    if !exists(conn, "collection", id)? || !exists(conn, "work", work_id)? {
        return Err(Error::NotFound);
    }
    conn.execute(
        "INSERT OR IGNORE INTO collection_work (collection_id, work_id, position) VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM collection_work WHERE collection_id = ?1))",
        params![id, work_id],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, id: i64, work_id: i64) -> Result<(), Error> {
    if conn.execute("DELETE FROM collection_work WHERE collection_id = ?1 AND work_id = ?2", params![id, work_id])? == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Puts the work at `index` of the whole order (past the end means last) and numbers the positions again from 0.
pub fn move_to(conn: &Connection, id: i64, work_id: i64, index: usize) -> Result<(), Error> {
    let mut order = ids(conn, id)?;
    let from = order.iter().position(|w| *w == work_id).ok_or(Error::NotFound)?;
    order.remove(from);
    order.insert(index.min(order.len()), work_id);
    let tx = conn.unchecked_transaction()?;
    for (position, w) in order.iter().enumerate() {
        tx.execute("UPDATE collection_work SET position = ?3 WHERE collection_id = ?1 AND work_id = ?2", params![id, w, position as i64])?;
    }
    tx.commit()?;
    Ok(())
}

/// The collections a work is in, by name.
pub fn of_work(conn: &Connection, work_id: i64) -> Result<Vec<(i64, String)>, Error> {
    let mut found = conn
        .prepare("SELECT c.id, c.name FROM collection c JOIN collection_work w ON w.collection_id = c.id WHERE w.work_id = ?1")?
        .query_map([work_id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    found.sort_by_cached_key(|(_, n)| n.to_lowercase());
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, MediaType, NewWork, Status};
    use chrono::NaiveDate;

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 5).unwrap().and_hms_opt(9, 0, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(conn: &mut Connection, title: &str) -> i64 {
        let new = NewWork { media_type: MediaType::Movie, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        works::create(conn, &new, now()).unwrap()
    }

    fn order(conn: &Connection, id: i64) -> Vec<i64> {
        get(conn, id).unwrap().work_ids
    }

    #[test]
    fn a_work_in_two_collections_keeps_each_order() {
        let (_d, mut c) = setup();
        let (a, b, x) = (work(&mut c, "A"), work(&mut c, "B"), work(&mut c, "X"));
        let one = create(&c, "One", "", now()).unwrap();
        let two = create(&c, "Two", "Second", now()).unwrap();
        for w in [a, b, x] {
            add(&c, one, w).unwrap();
        }
        for w in [x, a] {
            add(&c, two, w).unwrap();
        }
        assert_eq!(order(&c, one), [a, b, x]);
        assert_eq!(order(&c, two), [x, a]);
        assert_eq!(of_work(&c, a).unwrap(), [(one, "One".to_string()), (two, "Two".to_string())]);
        assert_eq!(of_work(&c, b).unwrap(), [(one, "One".to_string())]);
        assert_eq!(list(&c).unwrap().iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
        remove(&c, one, a).unwrap();
        assert_eq!(order(&c, one), [b, x]);
        assert_eq!(order(&c, two), [x, a]);
        assert!(matches!(remove(&c, one, a), Err(Error::NotFound)));
    }

    #[test]
    fn move_to_puts_it_there() {
        let (_d, mut c) = setup();
        let (a, b, d) = (work(&mut c, "A"), work(&mut c, "B"), work(&mut c, "C"));
        let id = create(&c, "Saga", "", now()).unwrap();
        for w in [a, b, d] {
            add(&c, id, w).unwrap();
        }
        move_to(&c, id, d, 0).unwrap();
        assert_eq!(order(&c, id), [d, a, b]);
        move_to(&c, id, d, 99).unwrap();
        assert_eq!(order(&c, id), [a, b, d]);
        move_to(&c, id, a, 1).unwrap();
        assert_eq!(order(&c, id), [b, a, d]);
        let positions: Vec<i64> = c.prepare("SELECT position FROM collection_work ORDER BY position").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(positions, [0, 1, 2]);
        assert!(matches!(move_to(&c, id, 999, 0), Err(Error::NotFound)));
    }

    #[test]
    fn adding_twice_changes_nothing() {
        let (_d, mut c) = setup();
        let (a, b) = (work(&mut c, "A"), work(&mut c, "B"));
        let id = create(&c, "Saga", "", now()).unwrap();
        add(&c, id, a).unwrap();
        add(&c, id, b).unwrap();
        add(&c, id, a).unwrap();
        assert_eq!(order(&c, id), [a, b]);
        assert!(matches!(add(&c, id, 999), Err(Error::NotFound)));
        assert!(matches!(add(&c, 999, a), Err(Error::NotFound)));
    }

    #[test]
    fn deleting_a_work_takes_it_out() {
        let (_d, mut c) = setup();
        let (a, b) = (work(&mut c, "A"), work(&mut c, "B"));
        let id = create(&c, "Saga", "", now()).unwrap();
        add(&c, id, a).unwrap();
        add(&c, id, b).unwrap();
        works::delete(&mut c, a).unwrap();
        assert_eq!(order(&c, id), [b]);
        delete(&c, id).unwrap();
        assert_eq!(works::list(&c).unwrap().len(), 1); // the works stay
        assert!(matches!(delete(&c, id), Err(Error::NotFound)));
        assert!(matches!(get(&c, id), Err(Error::NotFound)));
    }

    #[test]
    fn an_empty_collection_is_kept() {
        let (_d, mut c) = setup();
        let a = work(&mut c, "A");
        let id = create(&c, "Saga", "Nothing yet", now()).unwrap();
        add(&c, id, a).unwrap();
        remove(&c, id, a).unwrap();
        assert_eq!(list(&c).unwrap(), [CollectionCard { id, name: "Saga".into(), description: "Nothing yet".into(), work_ids: vec![] }]);
        edit(&c, id, " Saga 2 ", "More").unwrap();
        assert_eq!(get(&c, id).unwrap().name, "Saga 2");
        assert_eq!(get(&c, id).unwrap().description, "More");
    }

    #[test]
    fn names_are_unique_ignoring_case() {
        let (_d, c) = setup();
        let one = create(&c, "  Ação  ", "", now()).unwrap();
        let two = create(&c, "Two", "", now()).unwrap();
        assert_eq!(get(&c, one).unwrap().name, "Ação");
        assert!(matches!(create(&c, "ação", "", now()), Err(Error::NameInUse)));
        assert!(matches!(create(&c, "TWO", "", now()), Err(Error::NameInUse)));
        assert!(matches!(create(&c, "   ", "", now()), Err(Error::EmptyName)));
        assert!(matches!(create(&c, &"é".repeat(81), "", now()), Err(Error::NameTooLong)));
        create(&c, &"é".repeat(80), "", now()).unwrap(); // characters, not bytes
        assert!(matches!(edit(&c, two, "AÇÃO", ""), Err(Error::NameInUse)));
        edit(&c, two, "TWO", "").unwrap(); // its own name, another case
        assert!(matches!(edit(&c, 999, "X", ""), Err(Error::NotFound)));
    }
}
