//! The Parts of a work: the pieces that can have a Score of their own. None of them ever changes the Score of the work.
use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::found::Episode;
use crate::works::{self, date, from_text, to_text, touch, Error, MediaType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartUnit {
    Episode,
    Volume,
    Act,
    Chapter,
    Issue,
    Track,
}

impl PartUnit {
    fn fits(self, t: MediaType) -> bool {
        use MediaType::*;
        match self {
            PartUnit::Episode => matches!(t, Series | Anime | Podcast),
            PartUnit::Volume => t == Manga,
            PartUnit::Act => t == Book,
            PartUnit::Chapter => matches!(t, Manga | Book | Audiobook),
            PartUnit::Issue => t == Comic,
            PartUnit::Track => t == Music,
        }
    }
}

/// Where a part is in its work. A work with no seasons has everything in season 1; season 0 is the specials.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub unit: PartUnit,
    pub season: u32,
    pub number: u32,
}

/// Where a volume of a manga is sold: each country gets them at its own time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edition {
    Original,
    Br,
    Pt,
    En,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    #[serde(flatten)]
    pub place: Place,
    pub title: String,
    pub aired_on: Option<NaiveDate>,
    /// What the public gave it, out of 10.
    pub rating: Option<f64>,
    pub source: Option<String>,
    pub score: Option<u8>,
    pub review: String,
    /// The person has this volume on their shelf.
    pub owned: bool,
}

const SEASON_MAX: u32 = 9_999;
const NUMBER_MAX: u32 = 1_000_000;
/// How many parts a person can make at once.
pub const COUNT_MAX: u32 = 2_000;

pub fn list(conn: &Connection, id: i64) -> rusqlite::Result<Vec<Part>> {
    conn.prepare("SELECT unit, season, number, title, aired_on, rating, source, score, review, owned FROM part WHERE work_id = ?1 ORDER BY unit, season, number")?
        .query_map([id], |r| {
            Ok(Part {
                place: Place { unit: from_text(r.get(0)?)?, season: r.get(1)?, number: r.get(2)? },
                title: r.get(3)?,
                aired_on: date(r.get(4)?)?,
                rating: r.get(5)?,
                source: r.get(6)?,
                score: r.get(7)?,
                review: r.get(8)?,
                owned: r.get(9)?,
            })
        })?
        .collect()
}

fn check(conn: &Connection, id: i64, at: Place) -> Result<(), Error> {
    let t = works::media_type_of(conn, id)?.ok_or(Error::NotFound)?;
    if !at.unit.fits(t) || at.season > SEASON_MAX || !(1..=NUMBER_MAX).contains(&at.number) {
        return Err(Error::BadPart);
    }
    Ok(())
}

/// A part the person never touched, and that no Source told of, has no row until now.
pub fn set_score(conn: &mut Connection, id: i64, at: Place, score: Option<u8>, now: NaiveDateTime) -> Result<(), Error> {
    if score.is_some_and(|s| s > 100) {
        return Err(Error::BadScore);
    }
    check(conn, id, at)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO part (work_id, unit, season, number, score) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (work_id, unit, season, number) DO UPDATE SET score = excluded.score",
        params![id, to_text(&at.unit), at.season, at.number, score],
    )?;
    touch(&tx, id, now)?;
    Ok(tx.commit()?)
}

pub fn set_review(conn: &mut Connection, id: i64, at: Place, review: &str, now: NaiveDateTime) -> Result<(), Error> {
    check(conn, id, at)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO part (work_id, unit, season, number, review) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (work_id, unit, season, number) DO UPDATE SET review = excluded.review",
        params![id, to_text(&at.unit), at.season, at.number, review],
    )?;
    touch(&tx, id, now)?;
    Ok(tx.commit()?)
}

/// Marks the volumes with these numbers as owned, or not. Only a volume is a thing on a shelf.
pub fn set_owned(conn: &mut Connection, id: i64, numbers: &[u32], owned: bool, now: NaiveDateTime) -> Result<(), Error> {
    for &number in numbers {
        check(conn, id, Place { unit: PartUnit::Volume, season: 1, number })?;
    }
    let tx = conn.transaction()?;
    {
        let mut put = tx.prepare(
            "INSERT INTO part (work_id, unit, season, number, owned) VALUES (?1, 'volume', 1, ?2, ?3)
             ON CONFLICT (work_id, unit, season, number) DO UPDATE SET owned = excluded.owned",
        )?;
        // One past the count of the work was made known by its mark alone, as of an edition with more volumes than the original, and goes with it.
        let mut drop = tx.prepare(
            "DELETE FROM part WHERE work_id = ?1 AND unit = 'volume' AND number = ?2 AND owned = 0 AND source IS NULL AND score IS NULL AND trim(review) = ''
             AND number > (SELECT volumes FROM work WHERE id = ?1)",
        )?;
        for number in numbers {
            put.execute(params![id, number, owned])?;
            drop.execute(params![id, number])?;
        }
    }
    touch(&tx, id, now)?;
    Ok(tx.commit()?)
}

/// The edition of a manga that the person follows, and how many volumes of it are out, when they say. `count` 0 takes that number away.
pub fn follow(conn: &mut Connection, id: i64, edition: Edition, count: Option<u32>, now: NaiveDateTime) -> Result<(), Error> {
    if count.is_some_and(|n| n > COUNT_MAX) {
        return Err(Error::BadPart);
    }
    check(conn, id, Place { unit: PartUnit::Volume, season: 1, number: 1 })?;
    let edition = to_text(&edition);
    let tx = conn.transaction()?;
    tx.execute("UPDATE work SET edition = ?2 WHERE id = ?1", params![id, edition])?;
    if let Some(count) = count {
        tx.execute("DELETE FROM volume_out WHERE work_id = ?1 AND edition = ?2", params![id, edition])?;
        tx.execute("INSERT INTO volume_out (work_id, edition, count) SELECT ?1, ?2, ?3 WHERE ?3 > 0", params![id, edition, count])?;
    }
    touch(&tx, id, now)?;
    Ok(tx.commit()?)
}

/// How many parts a season has, said by the person. One with a score or a review, or owned, never goes, nor does one from a Source.
pub fn set_count(conn: &mut Connection, id: i64, unit: PartUnit, season: u32, count: u32, now: NaiveDateTime) -> Result<(), Error> {
    if count > COUNT_MAX {
        return Err(Error::BadPart);
    }
    check(conn, id, Place { unit, season, number: 1 })?;
    let tx = conn.transaction()?;
    if unit == PartUnit::Volume {
        // From now on no Source changes it, until the person takes it away with 0.
        tx.execute("UPDATE work SET volumes = ?2, volumes_own = ?2 IS NOT NULL WHERE id = ?1", params![id, Some(count).filter(|n| *n > 0)])?;
    }
    let unit = to_text(&unit);
    {
        let mut add = tx.prepare("INSERT OR IGNORE INTO part (work_id, unit, season, number) VALUES (?1, ?2, ?3, ?4)")?;
        for number in 1..=count {
            add.execute(params![id, unit, season, number])?;
        }
    }
    tx.execute("DELETE FROM part WHERE work_id = ?1 AND unit = ?2 AND season = ?3 AND number > ?4 AND source IS NULL AND score IS NULL AND trim(review) = '' AND owned = 0", params![id, unit, season, count])?;
    touch(&tx, id, now)?;
    Ok(tx.commit()?)
}

/// What a Source says of the episodes, inside the caller's transaction. It never touches a score or a review,
/// and an episode the Source no longer has stays only when it has one of them.
pub(crate) fn write(tx: &Transaction, id: i64, t: MediaType, source: &str, episodes: &[Episode]) -> rusqlite::Result<()> {
    // What the type calls the pieces it is listened to, watched or read by.
    let Some(unit) = [PartUnit::Episode, PartUnit::Track, PartUnit::Issue].into_iter().find(|u| u.fits(t)).or((t == MediaType::Audiobook).then_some(PartUnit::Chapter)) else { return Ok(()) };
    if episodes.is_empty() {
        return Ok(());
    }
    let unit = to_text(&unit);
    tx.execute("DELETE FROM part WHERE work_id = ?1 AND unit = ?2 AND source IS NOT NULL AND score IS NULL AND trim(review) = ''", params![id, unit])?;
    let mut put = tx.prepare(
        "INSERT INTO part (work_id, unit, season, number, title, aired_on, rating, source, airs_at) VALUES (?1, ?8, ?2, ?3, ?4, ?5, ?6, ?7, ?9)
         ON CONFLICT (work_id, unit, season, number) DO UPDATE SET title = excluded.title, aired_on = excluded.aired_on, airs_at = excluded.airs_at, rating = excluded.rating, source = excluded.source",
    )?;
    for e in episodes.iter().filter(|e| e.season <= SEASON_MAX && (1..=NUMBER_MAX).contains(&e.number)) {
        let rating = e.rating.filter(|r| (0.0..=10.0).contains(r));
        put.execute(params![id, e.season, e.number, e.title, e.aired_on.map(|d| d.to_string()), rating, source, unit, e.airs_at.map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{NewWork, Status};

    fn now() -> NaiveDateTime {
        "2026-12-21T12:00:00".parse().unwrap()
    }

    fn setup(t: MediaType) -> (tempfile::TempDir, Connection, i64) {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(dir.path()).unwrap();
        let new = NewWork { media_type: t, title: "A".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let id = works::create(&mut conn, &new, now()).unwrap();
        (dir, conn, id)
    }

    fn episode(season: u32, number: u32, title: &str) -> Episode {
        Episode { season, number, title: title.into(), aired_on: "2010-05-23".parse().ok(), airs_at: None, rating: Some(7.8) }
    }

    const FLY: Place = Place { unit: PartUnit::Episode, season: 3, number: 10 };

    #[test]
    fn a_part_keeps_its_score_and_review_and_the_work_its_own() {
        let (_d, mut c, id) = setup(MediaType::Series);
        works::set_score(&mut c, id, Some(90), now()).unwrap();
        set_score(&mut c, id, FLY, Some(67), now()).unwrap();
        set_review(&mut c, id, FLY, "Slow.", now()).unwrap();
        let work = works::get(&c, id).unwrap();
        assert_eq!((work.score, work.parts.len()), (Some(90), 1));
        assert_eq!((work.parts[0].place, work.parts[0].score, work.parts[0].review.as_str()), (FLY, Some(67), "Slow."));
        set_score(&mut c, id, FLY, None, now()).unwrap();
        assert_eq!((list(&c, id).unwrap()[0].score, list(&c, id).unwrap()[0].review.as_str()), (None, "Slow."));
        works::delete(&mut c, id).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM part", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn what_does_not_fit_the_type_is_refused() {
        let (_d, mut c, id) = setup(MediaType::Manga);
        assert!(matches!(set_score(&mut c, id, FLY, Some(1), now()), Err(Error::BadPart)));
        let volume = Place { unit: PartUnit::Volume, season: 1, number: 1 };
        assert!(matches!(set_score(&mut c, id, Place { number: 0, ..volume }, Some(1), now()), Err(Error::BadPart)));
        assert!(matches!(set_score(&mut c, id, volume, Some(101), now()), Err(Error::BadScore)));
        assert!(matches!(set_score(&mut c, 999, volume, Some(1), now()), Err(Error::NotFound)));
        assert!(matches!(set_count(&mut c, id, PartUnit::Volume, 1, COUNT_MAX + 1, now()), Err(Error::BadPart)));
        assert!(list(&c, id).unwrap().is_empty());
    }

    #[test]
    fn the_edition_that_is_followed_keeps_how_many_of_it_are_out() {
        let (_d, mut c, id) = setup(MediaType::Manga);
        follow(&mut c, id, Edition::Br, None, now()).unwrap();
        follow(&mut c, id, Edition::Br, Some(12), now()).unwrap();
        follow(&mut c, id, Edition::En, Some(3), now()).unwrap();
        let work = works::get(&c, id).unwrap();
        assert_eq!((work.edition.as_deref(), work.volumes_out), (Some("en"), vec![("br".to_string(), 12), ("en".into(), 3)]));
        follow(&mut c, id, Edition::Br, Some(0), now()).unwrap();
        assert_eq!(works::get(&c, id).unwrap().volumes_out, [("en".to_string(), 3)]);
        assert!(matches!(follow(&mut c, id, Edition::Br, Some(COUNT_MAX + 1), now()), Err(Error::BadPart)));
        assert!(matches!(follow(&mut c, 999, Edition::Br, None, now()), Err(Error::NotFound)));
        let (_d, mut c, id) = setup(MediaType::Movie);
        assert!(matches!(follow(&mut c, id, Edition::Br, None, now()), Err(Error::BadPart)));
    }

    #[test]
    fn a_smaller_count_never_takes_a_part_with_a_score_or_a_review() {
        let (_d, mut c, id) = setup(MediaType::Manga);
        let at = |number| Place { unit: PartUnit::Volume, season: 1, number };
        set_count(&mut c, id, PartUnit::Volume, 1, 8, now()).unwrap();
        set_score(&mut c, id, at(7), Some(80), now()).unwrap();
        set_review(&mut c, id, at(5), "Good.", now()).unwrap();
        set_count(&mut c, id, PartUnit::Volume, 1, 3, now()).unwrap();
        assert_eq!(list(&c, id).unwrap().iter().map(|p| p.place.number).collect::<Vec<_>>(), [1, 2, 3, 5, 7]);
    }

    #[test]
    fn the_volumes_the_person_has_are_marked_many_at_once_and_stay() {
        let (_d, mut c, id) = setup(MediaType::Manga);
        set_count(&mut c, id, PartUnit::Volume, 1, 3, now()).unwrap();
        assert_eq!(works::get(&c, id).unwrap().volumes, Some(3), "the work says how many there are");
        // A Source that knows of another edition does not change it, until the person takes it away.
        let from_source = |c: &mut Connection| {
            let d = crate::found::Details { volumes: Some(27), ..crate::sources::order::empty("mangadex", "x", MediaType::Manga) };
            let tx = c.transaction().unwrap();
            works::refresh_from_source(&tx, id, &d, None, now(), &[]).unwrap();
            tx.commit().unwrap();
            works::get(c, id).unwrap().volumes
        };
        assert_eq!(from_source(&mut c), Some(3));
        set_count(&mut c, id, PartUnit::Volume, 1, 0, now()).unwrap();
        assert_eq!(from_source(&mut c), Some(27));
        set_count(&mut c, id, PartUnit::Volume, 1, 3, now()).unwrap();
        set_owned(&mut c, id, &[1, 3, 9], true, now()).unwrap();
        set_owned(&mut c, id, &[3], false, now()).unwrap();
        set_count(&mut c, id, PartUnit::Volume, 1, 1, now()).unwrap();
        let owned = |c: &Connection| list(c, id).unwrap().iter().map(|p| (p.place.number, p.owned)).collect::<Vec<_>>();
        assert_eq!(owned(&c), [(1, true), (9, true)]);
        // Past the count, a mark that is taken away leaves nothing behind, and one with a score stays.
        set_owned(&mut c, id, &[7, 8], true, now()).unwrap();
        set_score(&mut c, id, Place { unit: PartUnit::Volume, season: 1, number: 8 }, Some(70), now()).unwrap();
        set_owned(&mut c, id, &[1, 7, 8], false, now()).unwrap();
        assert_eq!(owned(&c), [(1, false), (8, false), (9, true)]);
        set_owned(&mut c, id, &[1], true, now()).unwrap();
        set_score(&mut c, id, Place { unit: PartUnit::Volume, season: 1, number: 8 }, None, now()).unwrap();
        set_owned(&mut c, id, &[8], false, now()).unwrap();
        // One that does not fit refuses them all.
        assert!(matches!(set_owned(&mut c, id, &[1, 0], false, now()), Err(Error::BadPart)));
        assert_eq!(owned(&c), [(1, true), (9, true)]);
        let (_d, mut c, id) = setup(MediaType::Book);
        assert!(matches!(set_owned(&mut c, id, &[1], true, now()), Err(Error::BadPart)));
    }

    #[test]
    fn a_source_never_touches_a_score_and_what_it_dropped_stays_only_with_one() {
        let (_d, mut c, id) = setup(MediaType::Series);
        let from = |c: &mut Connection, list: &[Episode]| {
            let tx = c.transaction().unwrap();
            write(&tx, id, MediaType::Series, "tvmaze", list).unwrap();
            tx.commit().unwrap();
        };
        from(&mut c, &[episode(1, 1, "Pilot"), episode(1, 2, "Old name"), episode(1, 3, "Gone"), episode(1, 4, "Gone too")]);
        set_score(&mut c, id, Place { unit: PartUnit::Episode, season: 1, number: 2 }, Some(50), now()).unwrap();
        set_score(&mut c, id, Place { unit: PartUnit::Episode, season: 1, number: 3 }, Some(60), now()).unwrap();
        from(&mut c, &[episode(1, 1, "Pilot"), episode(1, 2, "New name"), Episode { rating: Some(70.0), ..episode(2, 1, "Next") }]);
        let got = list(&c, id).unwrap();
        assert_eq!(got.iter().map(|p| (p.place.season, p.place.number, p.title.as_str(), p.score)).collect::<Vec<_>>(), [(1, 1, "Pilot", None), (1, 2, "New name", Some(50)), (1, 3, "Gone", Some(60)), (2, 1, "Next", None)]);
        assert_eq!((got[0].rating, got[3].rating), (Some(7.8), None), "a rating out of the scale is dropped");
        from(&mut c, &[]);
        assert_eq!(list(&c, id).unwrap().len(), 4, "a Source that says nothing takes nothing away");
    }
}
