//! The cinemas that the person writes, such as the one of a museum. They tell nobody what they show, so the person says which movies are there.
use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::collections::MAX_NAME;
use crate::works;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OwnCinema {
    pub id: i64,
    pub name: String,
    /// "BR".
    pub country: String,
    /// "São Paulo, SP". `None`: it is there in every city.
    pub city: Option<String>,
    /// The movies it shows. One whose last day in theaters went by is not there any more.
    pub works: Vec<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A cinema needs a name.")]
    EmptyName,
    #[error("The name of a cinema can have up to 80 characters.")]
    NameTooLong,
    #[error("Another cinema of yours already has that name here.")]
    NameInUse,
    #[error("That cinema or movie could not be found. It may have been deleted.")]
    NotFound,
    #[error(transparent)]
    Work(#[from] works::Error),
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

/// By name, ignoring case.
pub fn list(conn: &Connection, today: NaiveDate) -> Result<Vec<OwnCinema>, Error> {
    let mut all = conn
        .prepare("SELECT id, name, country, city FROM cinema")?
        .query_map([], |r| Ok(OwnCinema { id: r.get(0)?, name: r.get(1)?, country: r.get(2)?, city: r.get(3)?, works: vec![] }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut shown = conn.prepare("SELECT w.id FROM cinema_work c JOIN work w ON w.id = c.work_id WHERE c.cinema_id = ?1 AND (w.theaters_until IS NULL OR w.theaters_until >= ?2) ORDER BY w.id")?;
    for cinema in &mut all {
        cinema.works = shown.query_map(params![cinema.id, today.to_string()], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    }
    all.sort_by_cached_key(|c| c.name.to_lowercase());
    Ok(all)
}

/// The name as it is stored. Two cities may have a cinema of the same name.
fn checked(conn: &Connection, own: Option<i64>, name: &str, country: &str, city: Option<&str>) -> Result<String, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::EmptyName);
    }
    if name.chars().count() > MAX_NAME {
        return Err(Error::NameTooLong);
    }
    let key = name.to_lowercase();
    let there = conn
        .prepare("SELECT id, name FROM cinema WHERE country = ?1 AND city IS ?2")?
        .query_map(params![country, city], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if there.iter().any(|(id, n)| Some(*id) != own && n.to_lowercase() == key) {
        return Err(Error::NameInUse);
    }
    Ok(name.to_owned())
}

pub fn add(conn: &Connection, name: &str, country: &str, city: Option<&str>) -> Result<(), Error> {
    let name = checked(conn, None, name, country, city)?;
    conn.execute("INSERT INTO cinema (name, country, city) VALUES (?1, ?2, ?3)", params![name, country, city])?;
    Ok(())
}

pub fn rename(conn: &Connection, id: i64, name: &str) -> Result<(), Error> {
    let (country, city): (String, Option<String>) = conn
        .query_row("SELECT country, city FROM cinema WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| if e == rusqlite::Error::QueryReturnedNoRows { Error::NotFound } else { e.into() })?;
    let name = checked(conn, Some(id), name, &country, city.as_deref())?;
    conn.execute("UPDATE cinema SET name = ?2 WHERE id = ?1", params![id, name])?;
    Ok(())
}

/// The movies stay; only the links go.
pub fn delete(conn: &Connection, id: i64) -> Result<(), Error> {
    if conn.execute("DELETE FROM cinema WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Says that a movie is, or is not, in a cinema. One that comes back loses the last day of the other time, which would hide it.
pub fn show(conn: &mut Connection, id: i64, work_id: i64, on: bool, now: NaiveDateTime) -> Result<(), Error> {
    let tx = conn.transaction()?;
    if !tx.query_row("SELECT EXISTS (SELECT 1 FROM cinema c, work w WHERE c.id = ?1 AND w.id = ?2 AND (w.media_type = 'movie' OR w.anime_film))", [id, work_id], |r| r.get::<_, bool>(0))? {
        return Err(Error::NotFound);
    }
    if on {
        tx.execute("INSERT OR IGNORE INTO cinema_work (cinema_id, work_id) VALUES (?1, ?2)", [id, work_id])?;
        if tx.execute("UPDATE work SET theaters_until = NULL WHERE id = ?1 AND theaters_until < ?2", params![work_id, now.date().to_string()])? > 0 {
            works::touch(&tx, work_id, now)?;
        }
    } else {
        tx.execute("DELETE FROM cinema_work WHERE cinema_id = ?1 AND work_id = ?2", [id, work_id])?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar;
    use crate::works::{MediaType, NewWork, Status};

    const SP: Option<&str> = Some("São Paulo, SP");

    fn now() -> NaiveDateTime {
        "2026-12-24T10:30:00".parse().unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(c: &mut Connection, media_type: MediaType, title: &str) -> i64 {
        let new = NewWork { media_type, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        works::create(c, &new, now()).unwrap()
    }

    fn all(c: &Connection) -> Vec<(String, Vec<i64>)> {
        list(c, now().date()).unwrap().into_iter().map(|x| (x.name, x.works)).collect()
    }

    #[test]
    fn a_cinema_has_a_name_of_its_own_in_its_city() {
        let (_d, c) = setup();
        add(&c, "  MASP ", "BR", SP).unwrap();
        add(&c, "Ática", "BR", SP).unwrap();
        for (name, country, city, ok) in [("masp", "BR", SP, false), ("MASP", "BR", None, true), ("MASP", "BR", Some("Olinda, PE"), true), ("MASP", "PT", None, true), ("ática", "BR", SP, false)] {
            assert_eq!(add(&c, name, country, city).is_ok(), ok, "{name} {country} {city:?}");
        }
        assert!(matches!(add(&c, " ", "BR", SP), Err(Error::EmptyName)));
        assert!(matches!(add(&c, &"é".repeat(81), "BR", SP), Err(Error::NameTooLong)));
        let masp = list(&c, now().date()).unwrap().into_iter().find(|x| x.name == "MASP" && x.city.as_deref() == SP).unwrap();
        assert_eq!((masp.country.as_str(), masp.works.len()), ("BR", 0));
        assert!(matches!(rename(&c, masp.id, "ÁTICA"), Err(Error::NameInUse)));
        rename(&c, masp.id, "Masp").unwrap(); // the same cinema, another case
        assert!(matches!(rename(&c, 99, "X"), Err(Error::NotFound)));
        delete(&c, masp.id).unwrap();
        assert!(matches!(delete(&c, masp.id), Err(Error::NotFound)));
        // The settings may still have the number of the one that went away.
        add(&c, "New", "BR", SP).unwrap();
        assert!(list(&c, now().date()).unwrap().iter().all(|x| x.id != masp.id));
    }

    #[test]
    fn a_movie_is_in_a_cinema_until_its_last_day_and_may_come_back() {
        let (_d, mut c) = setup();
        let (movie, book) = (work(&mut c, MediaType::Movie, "A"), work(&mut c, MediaType::Book, "B"));
        add(&c, "MASP", "BR", SP).unwrap();
        let id = list(&c, now().date()).unwrap()[0].id;
        for (cinema, work) in [(id, book), (id, 99), (99, movie)] {
            assert!(matches!(show(&mut c, cinema, work, true, now()), Err(Error::NotFound)));
        }
        let until = |c: &mut Connection, day: &str| calendar::set_theaters_until(c, movie, Some(day.parse().unwrap()), now()).unwrap();
        until(&mut c, "2026-12-24");
        show(&mut c, id, movie, true, now()).unwrap();
        show(&mut c, id, movie, true, now()).unwrap();
        assert_eq!(all(&c), [("MASP".into(), vec![movie])]);
        assert!(works::get(&c, movie).unwrap().theaters_until.is_some(), "the last day is today, so it stays");
        until(&mut c, "2026-12-23");
        assert_eq!(all(&c), [("MASP".into(), vec![])]);
        show(&mut c, id, movie, true, now()).unwrap();
        assert_eq!(all(&c), [("MASP".into(), vec![movie])]);
        assert_eq!(works::get(&c, movie).unwrap().theaters_until, None);
        show(&mut c, id, movie, false, now()).unwrap();
        assert_eq!(all(&c), [("MASP".into(), vec![])]);
        // Neither a work nor a cinema that is deleted leaves anything behind.
        show(&mut c, id, movie, true, now()).unwrap();
        c.execute("DELETE FROM work WHERE id = ?1", [movie]).unwrap();
        assert_eq!(all(&c), [("MASP".into(), vec![])]);
    }
}
