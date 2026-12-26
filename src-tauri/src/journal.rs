//! The Journal: a day-by-day page of what happened to the works. Nothing is stored for it apart from the
//! `event` rows and the finished passes, so it is read back from those, one query for each kind of source.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::works::{date, from_text, Error, MediaType};

/// What happened, in the order a ticket lists it. The first four make a ticket; the last two are lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Finished,
    Dropped,
    Scored,
    Reviewed,
    Progress,
    Planned,
}

impl Kind {
    fn makes_ticket(self) -> bool {
        self <= Kind::Reviewed
    }
}

const REVIEW_CHARS: usize = 280;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub work_id: i64,
    pub title: String,
    pub media_type: MediaType,
    pub cover: Option<String>,
    pub kinds: Vec<Kind>,
    pub ticket: bool,
    pub score: Option<u8>,
    pub done: Option<u32>,
    pub total: Option<u32>,
    /// HH:MM of the latest thing that day; empty for the events of version 1 and for a finish whose date was chosen by hand.
    pub at: Option<String>,
    pub review: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub day: NaiveDate,
    pub entries: Vec<Entry>,
}

struct Info {
    title: String,
    media_type: MediaType,
    cover: Option<String>,
    total: Option<u32>,
    score: Option<u8>,
    review: String,
    last_review: Option<NaiveDate>,
}

/// What one work did on one day.
#[derive(Default)]
struct Acc {
    kinds: BTreeSet<Kind>,
    scored: Option<u8>,
    done: Option<u32>,
    at: Option<String>,
}

fn day(s: String) -> rusqlite::Result<NaiveDate> {
    Ok(date(Some(s))?.unwrap_or_default())
}

/// A time must be HH:MM, or the screen would draw NaN:NaN.
fn time(s: Option<String>) -> rusqlite::Result<Option<String>> {
    s.map(|s| chrono::NaiveTime::parse_from_str(&s, "%H:%M").map(|_| s).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))))
        .transpose()
}

fn infos(conn: &Connection, types: &[MediaType]) -> Result<HashMap<i64, Info>, Error> {
    let mut stmt = conn.prepare(
        "SELECT id, media_type, title, cover, total, score, review,
                (SELECT max(on_date) FROM event WHERE work_id = work.id AND kind = 'reviewed'), anime_film
         FROM work",
    )?;
    let rows = stmt.query_map([], |r| {
        let info = Info {
            media_type: from_text(r.get(1)?)?,
            title: r.get(2)?,
            cover: r.get(3)?,
            total: r.get(4)?,
            score: r.get(5)?,
            review: r.get(6)?,
            last_review: r.get::<_, Option<String>>(7)?.map(day).transpose()?,
        };
        Ok((r.get(0)?, info, r.get(8)?))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (id, info, anime_film) = row?;
        if types.iter().any(|t| info.media_type.is_in(anime_film, *t)) {
            out.insert(id, info);
        }
    }
    Ok(out)
}

/// Every score ever given, by work, oldest first. A hidden day still counts: it did happen.
fn score_history(conn: &Connection) -> Result<HashMap<i64, Vec<(NaiveDate, u8)>>, Error> {
    let mut out: HashMap<i64, Vec<(NaiveDate, u8)>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT work_id, on_date, score FROM event WHERE kind = 'scored' AND score IS NOT NULL ORDER BY on_date")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, day(r.get(1)?)?, r.get::<_, u8>(2)?)))? {
        let (id, on, score) = row?;
        out.entry(id).or_default().push((on, score));
    }
    Ok(out)
}

fn entry(id: i64, info: &Info, on: NaiveDate, acc: Acc, history: &HashMap<i64, Vec<(NaiveDate, u8)>>) -> Entry {
    let ticket = acc.kinds.iter().any(|k| k.makes_ticket());
    // A ticket takes in the progress and the planning of its day; without one, progress comes before planning.
    let kinds = if ticket {
        acc.kinds.iter().copied().filter(|k| k.makes_ticket()).collect()
    } else if acc.kinds.contains(&Kind::Progress) {
        vec![Kind::Progress]
    } else {
        vec![Kind::Planned]
    };
    let score = ticket
        .then(|| {
            acc.scored
                .or_else(|| history.get(&id).and_then(|h| h.iter().rev().find(|(d, _)| *d <= on)).map(|(_, s)| *s))
                .or(info.score)
        })
        .flatten();
    let review = (kinds.contains(&Kind::Reviewed) && info.last_review == Some(on) && !info.review.trim().is_empty())
        .then(|| info.review.chars().take(REVIEW_CHARS).collect());
    Entry { work_id: id, title: info.title.clone(), media_type: info.media_type, cover: info.cover.clone(), kinds, ticket, score, done: acc.done, total: info.total, at: acc.at, review }
}

/// Up to `days` days that have an entry, from `until` (included) backwards, newest first.
/// shortcut: every row is read and the days are cut in Rust, which is fine for a personal list; filter in SQL if one gets huge.
pub fn page(conn: &Connection, types: &[MediaType], until: Option<NaiveDate>, days: usize) -> Result<Vec<Day>, Error> {
    let works = infos(conn, types)?;
    let history = score_history(conn)?;
    let mut by_day: BTreeMap<NaiveDate, BTreeMap<i64, Acc>> = BTreeMap::new();
    let mut put = |work: i64, on: NaiveDate, kind: Kind, at: Option<String>, score: Option<u8>, done: Option<u32>| {
        if !works.contains_key(&work) {
            return;
        }
        let acc = by_day.entry(on).or_default().entry(work).or_default();
        acc.kinds.insert(kind);
        match kind {
            Kind::Scored => acc.scored = score,
            Kind::Progress => acc.done = done,
            _ => {}
        }
        acc.at = acc.at.take().max(at);
    };
    // Hidden rows are read too and skipped after: a restore must refuse a bad date wherever it is.
    let mut stmt = conn.prepare("SELECT work_id, kind, on_date, at_time, score, done, in_journal FROM event")?;
    let events = stmt.query_map([], |r| Ok((r.get(0)?, from_text::<Kind>(r.get(1)?)?, day(r.get(2)?)?, time(r.get(3)?)?, r.get(4)?, r.get(5)?, r.get::<_, bool>(6)?)))?;
    for row in events {
        let (work, kind, on, at, score, done, shown) = row?;
        if shown {
            put(work, on, kind, at, score, done);
        }
    }
    // A finish is not an event: it is the date of the pass, so correcting the date moves it. A pass without a date has no day.
    let mut stmt = conn.prepare("SELECT work_id, finished_on, finished_time, in_journal FROM pass WHERE finished_on IS NOT NULL")?;
    let finishes = stmt.query_map([], |r| Ok((r.get(0)?, day(r.get(1)?)?, time(r.get(2)?)?, r.get::<_, bool>(3)?)))?;
    for row in finishes {
        let (work, on, at, shown) = row?;
        if shown {
            put(work, on, Kind::Finished, at, None, None);
        }
    }
    Ok(by_day
        .into_iter()
        .rev()
        .filter(|(on, _)| until.is_none_or(|u| *on <= u))
        .take(days)
        .map(|(on, accs)| {
            let mut entries: Vec<Entry> = accs.into_iter().map(|(id, acc)| entry(id, &works[&id], on, acc, &history)).collect();
            // The latest time first, those without one at the end.
            entries.sort_by(|a, b| (a.at.is_none(), Reverse(&a.at), &a.title).cmp(&(b.at.is_none(), Reverse(&b.at), &b.title)));
            Day { day: on, entries }
        })
        .collect())
}

/// Takes the work off the Journal for that day: its events and its finished pass. Nothing is deleted.
pub fn hide(conn: &mut Connection, work_id: i64, on: NaiveDate) -> Result<(), Error> {
    let on = on.to_string();
    let tx = conn.transaction()?;
    tx.execute("UPDATE event SET in_journal = 0 WHERE work_id = ?1 AND on_date = ?2", params![work_id, on])?;
    tx.execute("UPDATE pass SET in_journal = 0 WHERE work_id = ?1 AND finished_on = ?2", params![work_id, on])?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, MediaType, NewWork, Status};
    use chrono::NaiveDateTime;
    use rusqlite::Connection;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        d(day).and_hms_opt(h, m, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(conn: &mut Connection, title: &str, media_type: MediaType, status: Status, now: NaiveDateTime) -> i64 {
        let new = NewWork { media_type, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status, finished_on: None, finished_now: false };
        works::create(conn, &new, now).unwrap()
    }

    fn all(conn: &Connection) -> Vec<Day> {
        page(conn, &MediaType::ALL, None, usize::MAX).unwrap()
    }

    fn days(pages: &[Day]) -> Vec<NaiveDate> {
        pages.iter().map(|p| p.day).collect()
    }

    #[test]
    fn finish_score_and_review_on_one_day_make_one_ticket() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Dune", MediaType::Book, Status::Planned, at(1, 9, 0));
        works::set_progress(&mut c, id, 45, at(5, 20, 0)).unwrap();
        works::set_status(&mut c, id, Status::Finished, at(5, 21, 7)).unwrap();
        works::set_score(&mut c, id, Some(80), at(5, 21, 8)).unwrap();
        works::set_review(&mut c, id, "Worth it.", at(5, 21, 9)).unwrap();
        let pages = all(&c);
        assert_eq!(days(&pages), [d(5), d(1)]);
        let [e] = &pages[0].entries[..] else { panic!("{:?}", pages[0]) };
        assert!(e.ticket);
        assert_eq!(e.kinds, [Kind::Finished, Kind::Scored, Kind::Reviewed]);
        assert_eq!((e.score, e.done, e.at.as_deref(), e.review.as_deref()), (Some(80), Some(45), Some("21:09"), Some("Worth it.")));
        assert_eq!(pages[1].entries[0].kinds, [Kind::Planned]);
    }

    #[test]
    fn progress_and_planned_are_one_line_per_work_and_day() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Berserk", MediaType::Manga, Status::Planned, at(1, 9, 0));
        works::set_progress(&mut c, id, 10, at(1, 9, 30)).unwrap(); // planned and progress on one day: one line
        works::set_progress(&mut c, id, 20, at(2, 9, 0)).unwrap();
        works::set_progress(&mut c, id, 25, at(2, 10, 0)).unwrap();
        let pages = all(&c);
        assert_eq!(days(&pages), [d(2), d(1)]);
        for (page, done, time) in [(&pages[0], 25, "10:00"), (&pages[1], 10, "09:30")] {
            let [e] = &page.entries[..] else { panic!("{page:?}") };
            assert!(!e.ticket);
            assert_eq!((e.kinds.clone(), e.done, e.at.as_deref(), e.score), (vec![Kind::Progress], Some(done), Some(time), None));
        }
    }

    #[test]
    fn a_corrected_finish_date_moves_the_ticket() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::InProgress, at(1, 9, 0));
        works::set_status(&mut c, id, Status::Finished, at(5, 21, 7)).unwrap();
        assert_eq!(days(&all(&c)), [d(5)]);
        let pass = works::get(&c, id).unwrap().passes[0].id;
        works::set_pass_dates(&mut c, id, pass, None, Some(d(3)), at(6, 9, 0)).unwrap();
        let pages = all(&c);
        assert_eq!(days(&pages), [d(3)]);
        assert_eq!(pages[0].entries[0].kinds, [Kind::Finished]);
        assert_eq!(pages[0].entries[0].at, None); // the time belonged to the day it was pressed
    }

    #[test]
    fn a_finish_without_a_date_is_not_shown() {
        let (_d, mut c) = setup();
        work(&mut c, "Heat", MediaType::Movie, Status::Finished, at(5, 9, 0));
        assert!(all(&c).is_empty());
    }

    #[test]
    fn the_ticket_score_is_the_one_given_that_day() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_score(&mut c, id, Some(60), at(1, 10, 0)).unwrap();
        works::set_status(&mut c, id, Status::Finished, at(2, 9, 0)).unwrap(); // no score that day: the last one given
        works::set_score(&mut c, id, Some(90), at(3, 9, 0)).unwrap();
        let other = work(&mut c, "Alien", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_status(&mut c, other, Status::Dropped, at(2, 9, 0)).unwrap();
        c.execute("UPDATE work SET score = 50 WHERE id = ?1", [other]).unwrap(); // no event at all: the current one
        let pages = all(&c);
        let score = |day: u32, title: &str| pages.iter().find(|p| p.day == d(day)).unwrap().entries.iter().find(|e| e.title == title).unwrap().score;
        assert_eq!(score(1, "Heat"), Some(60));
        assert_eq!(score(2, "Heat"), Some(60));
        assert_eq!(score(3, "Heat"), Some(90));
        assert_eq!(score(2, "Alien"), Some(50));
    }

    #[test]
    fn a_hidden_same_day_score_still_counts_for_the_ticket() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_score(&mut c, id, Some(60), at(1, 10, 0)).unwrap();
        works::set_score(&mut c, id, Some(90), at(3, 9, 0)).unwrap();
        hide(&mut c, id, d(3)).unwrap();
        works::set_review(&mut c, id, "Good.", at(3, 9, 5)).unwrap(); // brings the day back, without its score event
        works::set_score(&mut c, id, Some(40), at(6, 9, 0)).unwrap(); // the score now is another one
        let pages = all(&c);
        assert_eq!(pages.iter().find(|p| p.day == d(3)).unwrap().entries[0].score, Some(90));
    }

    #[test]
    fn a_finish_that_was_hidden_comes_back_when_its_date_is_set_or_corrected() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::InProgress, at(1, 9, 0));
        works::set_status(&mut c, id, Status::Finished, at(5, 21, 7)).unwrap();
        hide(&mut c, id, d(5)).unwrap();
        assert!(all(&c).is_empty());
        let pass = works::get(&c, id).unwrap().passes[0].id;
        works::set_pass_dates(&mut c, id, pass, None, Some(d(5)), at(6, 9, 0)).unwrap(); // the same date: still hidden
        assert!(all(&c).is_empty());
        works::set_pass_dates(&mut c, id, pass, None, Some(d(3)), at(6, 9, 0)).unwrap();
        assert_eq!(days(&all(&c)), [d(3)]);
        hide(&mut c, id, d(3)).unwrap();
        works::set_pass_dates(&mut c, id, pass, None, None, at(6, 9, 0)).unwrap();
        works::set_status(&mut c, id, Status::InProgress, at(6, 9, 5)).unwrap();
        works::set_status(&mut c, id, Status::Finished, at(7, 9, 0)).unwrap();
        assert_eq!(days(&all(&c)), [d(7)]);
    }

    #[test]
    fn hide_removes_the_entry_and_keeps_the_work() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_status(&mut c, id, Status::Finished, at(5, 21, 7)).unwrap();
        works::set_score(&mut c, id, Some(80), at(5, 21, 8)).unwrap();
        hide(&mut c, id, d(5)).unwrap();
        assert_eq!(days(&all(&c)), [d(1)]);
        let w = works::get(&c, id).unwrap();
        assert_eq!((w.score, w.passes[0].finished_on), (Some(80), Some(d(5))));
        let events: i64 = c.query_row("SELECT count(*) FROM event WHERE work_id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(events, 2); // planned and scored: nothing was deleted
    }

    #[test]
    fn doing_it_again_after_hiding_brings_the_entry_back() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Berserk", MediaType::Manga, Status::Planned, at(1, 9, 0));
        works::set_score(&mut c, id, Some(70), at(5, 9, 0)).unwrap();
        works::set_progress(&mut c, id, 3, at(5, 9, 5)).unwrap();
        works::set_status(&mut c, id, Status::Dropped, at(5, 9, 6)).unwrap();
        works::set_review(&mut c, id, "Meh", at(5, 9, 7)).unwrap();
        hide(&mut c, id, d(5)).unwrap();
        assert_eq!(days(&all(&c)), [d(1)]);
        works::set_score(&mut c, id, Some(90), at(5, 10, 0)).unwrap();
        let pages = all(&c);
        assert_eq!(days(&pages), [d(5), d(1)]);
        assert_eq!((pages[0].entries[0].score, pages[0].entries[0].at.as_deref()), (Some(90), Some("10:00")));
        // finishing again is a new pass, which starts in the Journal
        hide(&mut c, id, d(5)).unwrap();
        works::set_status(&mut c, id, Status::Finished, at(5, 11, 0)).unwrap();
        works::start_again(&mut c, id, at(5, 11, 5)).unwrap();
        works::set_status(&mut c, id, Status::Finished, at(5, 12, 0)).unwrap();
        assert!(all(&c)[0].entries[0].kinds.contains(&Kind::Finished));
    }

    #[test]
    fn clearing_the_review_takes_the_ticket_back() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_review(&mut c, id, "Good", at(5, 9, 0)).unwrap();
        assert_eq!(days(&all(&c)), [d(5), d(1)]);
        works::set_review(&mut c, id, "", at(5, 9, 5)).unwrap();
        assert_eq!(days(&all(&c)), [d(1)]);
        works::set_review(&mut c, id, "  ", at(6, 9, 5)).unwrap();
        assert_eq!(days(&all(&c)), [d(1)]);
    }

    #[test]
    fn new_events_carry_the_time() {
        let (_d, mut c) = setup();
        let id = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(5, 7, 15));
        works::set_score(&mut c, id, Some(70), at(5, 8, 20)).unwrap();
        works::set_status(&mut c, id, Status::Dropped, at(5, 9, 25)).unwrap();
        let e = &all(&c)[0].entries[0];
        assert_eq!(e.at.as_deref(), Some("09:25"));
        let times: Vec<Option<String>> = c.prepare("SELECT at_time FROM event ORDER BY at_time").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        assert_eq!(times, [Some("07:15".into()), Some("08:20".into()), Some("09:25".into())]);
    }

    #[test]
    fn types_filter_and_paging() {
        let (_d, mut c) = setup();
        let m = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_status(&mut c, m, Status::Finished, at(3, 9, 0)).unwrap();
        works::set_score(&mut c, m, Some(70), at(5, 9, 0)).unwrap();
        let b = work(&mut c, "Dune", MediaType::Book, Status::Planned, at(5, 9, 0));
        works::set_status(&mut c, b, Status::Dropped, at(7, 9, 0)).unwrap();
        let first = page(&c, &[MediaType::Movie], None, 2).unwrap();
        assert_eq!(days(&first), [d(5), d(3)]);
        assert!(first.iter().flat_map(|p| &p.entries).all(|e| e.media_type == MediaType::Movie));
        let next = page(&c, &[MediaType::Movie], Some(d(2)), 2).unwrap();
        assert_eq!(days(&next), [d(1)]);
        assert_eq!(days(&page(&c, &[MediaType::Movie], Some(d(3)), 5).unwrap()), [d(3), d(1)]); // `until` is included
        // An anime film is in both, and once in all.
        c.execute("UPDATE work SET anime_film = 1 WHERE id = ?1", [m]).unwrap();
        let anime = page(&c, &[MediaType::Anime], None, 5).unwrap();
        assert_eq!((days(&anime), &anime), (vec![d(5), d(3), d(1)], &page(&c, &[MediaType::Movie], None, 5).unwrap()));
        assert_eq!(page(&c, &[MediaType::Movie, MediaType::Anime], None, 5).unwrap(), anime);
    }

    #[test]
    fn events_from_version_1_have_no_time() {
        let (_d, mut c) = setup();
        let old = work(&mut c, "Heat", MediaType::Movie, Status::Planned, at(1, 9, 0));
        works::set_status(&mut c, old, Status::Dropped, at(5, 9, 0)).unwrap(); // the event has no time
        let new = work(&mut c, "Berserk", MediaType::Manga, Status::Planned, at(5, 7, 0));
        works::set_progress(&mut c, new, 3, at(5, 7, 30)).unwrap();
        c.execute("UPDATE event SET at_time = NULL WHERE work_id = ?1", [old]).unwrap(); // as version 1 left it
        let day = &all(&c)[0];
        let titles: Vec<_> = day.entries.iter().map(|e| (e.title.as_str(), e.at.as_deref())).collect();
        assert_eq!(titles, [("Berserk", Some("07:30")), ("Heat", None)]);
    }
}
