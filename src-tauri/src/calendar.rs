//! The Calendar: the Schedules the person set, and the dates the Sources gave.
//! The days of a Schedule are computed on the screen (see `calendar.ts`), which knows the time zones. None is stored.

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};

use crate::found::Fact;
use crate::parts::PartUnit;
use crate::works::{date, from_text, media_type_of, to_text, touch, Error, MediaType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    Weekly,
    Every,
    Once,
}

/// A Schedule as the person fills it in. Its days are days of `zone`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub work_id: Option<i64>,
    /// Empty with a work, which has its own.
    pub title: String,
    pub repeat: Repeat,
    /// 0 is Sunday.
    pub weekdays: Vec<u8>,
    pub every_days: Option<u32>,
    /// `HH:MM`; none is the whole day.
    pub time: Option<String>,
    pub zone: String,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    /// The day the pause was asked for: what came before it stays.
    pub paused_on: Option<NaiveDate>,
    /// The day it comes back, which counts.
    pub paused_until: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Schedule {
    pub id: i64,
    #[serde(flatten)]
    pub rule: Rule,
}

/// An episode or an issue with a day.
#[derive(Debug, PartialEq, Serialize)]
pub struct PartDate {
    pub work_id: i64,
    pub unit: PartUnit,
    pub season: u32,
    pub number: u32,
    pub on: NaiveDate,
    /// The exact moment, in UTC, when the Source told it.
    pub at: Option<String>,
    pub source: String,
}

/// The day a work comes out.
#[derive(Debug, PartialEq, Serialize)]
pub struct ReleaseDate {
    pub work_id: i64,
    pub on: NaiveDate,
    pub source: String,
}

/// An anime that is on the air, or is about to be: one episode a week after `airs`, in Japan's time. See `text::weekly`.
#[derive(Debug, PartialEq, Serialize)]
pub struct Airing {
    pub work_id: i64,
    pub airs: String,
    pub until: Option<NaiveDate>,
    pub source: String,
}

/// The last day of a movie in theaters, as the person wrote it.
#[derive(Debug, PartialEq, Serialize)]
pub struct LastDay {
    pub work_id: i64,
    pub on: NaiveDate,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Calendar {
    pub schedules: Vec<Schedule>,
    pub parts: Vec<PartDate>,
    pub releases: Vec<ReleaseDate>,
    pub airing: Vec<Airing>,
    pub theaters: Vec<LastDay>,
}

fn schedule(r: &Row) -> rusqlite::Result<Schedule> {
    let day = |i: &str| date(r.get(i)?);
    let rule = Rule {
        work_id: r.get("work_id")?,
        title: r.get("title")?,
        repeat: from_text(r.get("repeat")?)?,
        weekdays: r.get::<_, String>("weekdays")?.bytes().map(|b| b.wrapping_sub(b'0')).collect(),
        every_days: r.get("every_days")?,
        time: r.get("time")?,
        zone: r.get("zone")?,
        starts_on: from_text(r.get("starts_on")?)?,
        ends_on: day("ends_on")?,
        paused_on: day("paused_on")?,
        paused_until: day("paused_until")?,
    };
    Ok(Schedule { id: r.get("id")?, rule })
}

/// The Schedules of one work, or all of them.
pub fn list(conn: &Connection, work_id: Option<i64>) -> rusqlite::Result<Vec<Schedule>> {
    conn.prepare("SELECT * FROM schedule WHERE ?1 IS NULL OR work_id = ?1 ORDER BY id")?.query_map([work_id], schedule)?.collect()
}

fn check_days(days: &[Option<NaiveDate>]) -> Result<(), Error> {
    let (first, last) = (NaiveDate::from_ymd_opt(1900, 1, 1).unwrap(), NaiveDate::from_ymd_opt(2999, 12, 31).unwrap());
    if days.iter().flatten().any(|d| !(first..=last).contains(d)) {
        return Err(Error::BadSchedule("The dates must be from 1900 to 2999."));
    }
    Ok(())
}

/// The rule as it is stored: without what its way to repeat does not use.
fn checked(conn: &Connection, r: &Rule, now: NaiveDateTime) -> Result<Rule, Error> {
    let title = match r.work_id {
        Some(id) => media_type_of(conn, id)?.map(|_| String::new()).ok_or(Error::NotFound)?,
        None => Some(r.title.trim()).filter(|t| !t.is_empty()).ok_or(Error::EmptyTitle)?.to_owned(),
    };
    let mut weekdays = if r.repeat == Repeat::Weekly { r.weekdays.clone() } else { vec![] };
    weekdays.sort_unstable();
    weekdays.dedup();
    if r.repeat == Repeat::Weekly && (weekdays.is_empty() || weekdays.iter().any(|d| *d > 6)) {
        return Err(Error::BadSchedule("Pick at least one weekday."));
    }
    let every_days = r.every_days.filter(|_| r.repeat == Repeat::Every);
    if r.repeat == Repeat::Every && !every_days.is_some_and(|n| (1..=365).contains(&n)) {
        return Err(Error::BadSchedule("The number of days must be from 1 to 365."));
    }
    let time = r.time.as_deref().map(|t| NaiveTime::parse_from_str(t, "%H:%M").map(|t| t.format("%H:%M").to_string())).transpose().map_err(|_| Error::BadSchedule("That time cannot be read."))?;
    // Which zones exist is known to the screen, that offers them.
    if !(1..=64).contains(&r.zone.len()) || !r.zone.bytes().all(|b| b.is_ascii_alphanumeric() || b"_+-/".contains(&b)) {
        return Err(Error::BadSchedule("That time zone is not known."));
    }
    let (ends_on, paused_until) = if r.repeat == Repeat::Once { (None, None) } else { (r.ends_on, r.paused_until) };
    check_days(&[Some(r.starts_on), ends_on, paused_until])?;
    if ends_on.is_some_and(|end| end < r.starts_on) {
        return Err(Error::DatesReversed);
    }
    let paused_on = paused_until.map(|_| r.paused_on.unwrap_or(now.date()));
    Ok(Rule { work_id: r.work_id, title, repeat: r.repeat, weekdays, every_days, time, zone: r.zone.clone(), starts_on: r.starts_on, ends_on, paused_on, paused_until })
}

/// `id`: the one it takes the place of, or none for a new one.
fn write(conn: &Connection, id: Option<i64>, rule: &Rule, now: NaiveDateTime) -> Result<Schedule, Error> {
    let rule = checked(conn, rule, now)?;
    let text = |d: Option<NaiveDate>| d.map(|d| d.to_string());
    let weekdays: String = rule.weekdays.iter().map(|d| d.to_string()).collect();
    let row = params![id, rule.work_id, rule.title, to_text(&rule.repeat), weekdays, rule.every_days, rule.time, rule.zone, rule.starts_on.to_string(), text(rule.ends_on), text(rule.paused_on), text(rule.paused_until)];
    let sql = match id {
        Some(_) => "UPDATE schedule SET work_id = ?2, title = ?3, repeat = ?4, weekdays = ?5, every_days = ?6, time = ?7, zone = ?8, starts_on = ?9, ends_on = ?10, paused_on = ?11, paused_until = ?12 WHERE id = ?1",
        None => "INSERT INTO schedule (id, work_id, title, repeat, weekdays, every_days, time, zone, starts_on, ends_on, paused_on, paused_until) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    };
    if conn.execute(sql, row)? == 0 {
        return Err(Error::NoSchedule);
    }
    Ok(Schedule { id: id.unwrap_or_else(|| conn.last_insert_rowid()), rule })
}

pub fn add(conn: &Connection, rule: &Rule, now: NaiveDateTime) -> Result<Schedule, Error> {
    write(conn, None, rule, now)
}

pub fn save(conn: &Connection, id: i64, rule: &Rule, now: NaiveDateTime) -> Result<Schedule, Error> {
    write(conn, Some(id), rule, now)
}

pub fn delete(conn: &Connection, id: i64) -> Result<(), Error> {
    if conn.execute("DELETE FROM schedule WHERE id = ?1", [id])? == 0 {
        return Err(Error::NoSchedule);
    }
    Ok(())
}

/// Sets or clears the last day of a movie in theaters. Nothing else has one.
pub fn set_theaters_until(conn: &mut Connection, id: i64, until: Option<NaiveDate>, now: NaiveDateTime) -> Result<(), Error> {
    check_days(&[until])?;
    let tx = conn.transaction()?;
    if tx.execute("UPDATE work SET theaters_until = ?2 WHERE id = ?1 AND (media_type = 'movie' OR anime_film)", params![id, until.map(|d| d.to_string())])? == 0 {
        return Err(Error::NotFound);
    }
    touch(&tx, id, now)?;
    tx.commit()?;
    Ok(())
}

/// Every Schedule, and the dates the Sources gave from one day to another, of every work or of one. A Dropped work has none, and the screen leaves out its Schedules too.
pub fn read(conn: &Connection, from: NaiveDate, to: NaiveDate, work_id: Option<i64>) -> Result<Calendar, Error> {
    // Two days more on each side: the moment of an episode may fall on another day here than where it airs. The screen keeps the days it asked for.
    // shortcut: the date of an issue is often the one printed on its cover, a month or two after the real one, written as the first of the month. Those stay out, with a real first of the month too, until `part` says which kind of date it has.
    let (before, after) = (from.checked_sub_days(Days::new(2)).unwrap_or(from), to.checked_add_days(Days::new(2)).unwrap_or(to));
    let parts = conn
        .prepare(
            "SELECT p.work_id, p.unit, p.season, p.number, p.aired_on, p.airs_at, p.source FROM part p JOIN work w ON w.id = p.work_id
             WHERE p.aired_on BETWEEN ?1 AND ?2 AND p.source IS NOT NULL AND w.status <> 'dropped' AND NOT (p.unit = 'issue' AND (p.source = 'comicvine' OR p.aired_on LIKE '%-01')) AND (?3 IS NULL OR w.id = ?3)
             ORDER BY p.aired_on, p.work_id, p.unit, p.season, p.number",
        )?
        .query_map(params![before.to_string(), after.to_string(), work_id], |r| {
            Ok(PartDate { work_id: r.get(0)?, unit: from_text(r.get(1)?)?, season: r.get(2)?, number: r.get(3)?, on: from_text(r.get(4)?)?, at: r.get(5)?, source: r.get(6)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT w.id, w.media_type, w.release IN ('running','upcoming'), x.source, x.json FROM work w JOIN work_extra x ON x.work_id = w.id AND x.kind = 'facts'
         WHERE w.status <> 'dropped' AND (?1 IS NULL OR w.id = ?1) ORDER BY w.id",
    )?;
    let mut rows = stmt.query([work_id])?;
    let (mut releases, mut airing) = (vec![], vec![]);
    while let Some(r) = rows.next()? {
        let (work_id, source): (i64, String) = (r.get(0)?, r.get(3)?);
        // A section that cannot be read has no date, as it has no facts on the page of the work.
        let facts: Vec<Fact> = serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default();
        let fact = |key: &str| facts.iter().find(|f| f.key == key).map(|f| f.value.as_str());
        // "2027" or "2027-05" is no day.
        if let Some(on) = fact("start").and_then(|d| d.parse().ok()).filter(|d| (before..=after).contains(d)) {
            releases.push(ReleaseDate { work_id, on, source: source.clone() });
        }
        let on_air = r.get::<_, Option<bool>>(2)?.unwrap_or(false) && from_text::<MediaType>(r.get(1)?)? == MediaType::Anime;
        if let Some(airs) = fact("airs").filter(|_| on_air) {
            airing.push(Airing { work_id, airs: airs.to_owned(), until: fact("until").and_then(|d| d.parse().ok()), source });
        }
    }
    let theaters = conn
        .prepare("SELECT id, theaters_until FROM work WHERE theaters_until BETWEEN ?1 AND ?2 AND status <> 'dropped' AND (?3 IS NULL OR id = ?3) ORDER BY theaters_until, id")?
        .query_map(params![from.to_string(), to.to_string(), work_id], |r| Ok(LastDay { work_id: r.get(0)?, on: from_text(r.get(1)?)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Calendar { schedules: list(conn, work_id)?, parts, releases, airing, theaters })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, NewWork, Status};

    fn now() -> NaiveDateTime {
        "2026-12-22T12:00:00".parse().unwrap()
    }

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn work(c: &mut Connection, t: MediaType, status: Status) -> i64 {
        let new = NewWork { media_type: t, title: "A".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status, finished_on: None, finished_now: false };
        works::create(c, &new, now()).unwrap()
    }

    /// One Piece, every Sunday at midnight in Tokyo.
    fn sundays() -> Rule {
        Rule { work_id: None, title: "One Piece".into(), repeat: Repeat::Weekly, weekdays: vec![0], every_days: None, time: Some("00:00".into()), zone: "Asia/Tokyo".into(), starts_on: day("2026-12-01"), ends_on: None, paused_on: None, paused_until: None }
    }

    #[test]
    fn a_schedule_is_written_changed_and_deleted() {
        let (_d, c) = setup();
        let made = add(&c, &Rule { title: "  One Piece ".into(), weekdays: vec![3, 0, 3], time: Some("9:05".into()), every_days: Some(4), ..sundays() }, now()).unwrap();
        // Tidied, and without the days that a weekly one does not use.
        assert_eq!(made.rule, Rule { weekdays: vec![0, 3], time: Some("09:05".into()), ..sundays() });
        assert_eq!(list(&c, None).unwrap(), [made.clone()]);
        let every = Rule { repeat: Repeat::Every, every_days: Some(10), ends_on: Some(day("2027-03-01")), ..sundays() };
        let saved = save(&c, made.id, &every, now()).unwrap();
        assert_eq!(saved.rule, Rule { weekdays: vec![], ..every });
        assert_eq!(list(&c, None).unwrap(), [saved]);
        delete(&c, made.id).unwrap();
        assert!(matches!(delete(&c, made.id), Err(Error::NoSchedule)));
        assert!(matches!(save(&c, made.id, &sundays(), now()), Err(Error::NoSchedule)));
    }

    #[test]
    fn a_pause_starts_today_unless_it_already_had_a_day_and_one_date_has_neither_pause_nor_end() {
        let (_d, c) = setup();
        let paused = Rule { paused_until: Some(day("2027-01-31")), ..sundays() };
        assert_eq!(add(&c, &paused, now()).unwrap().rule.paused_on, Some(now().date()));
        let earlier = Rule { paused_on: Some(day("2026-12-05")), ..paused.clone() };
        assert_eq!(add(&c, &earlier, now()).unwrap().rule, earlier);
        let once = add(&c, &Rule { repeat: Repeat::Once, ends_on: Some(day("1999-01-01")), ..earlier }, now()).unwrap().rule;
        assert_eq!((once.ends_on, once.paused_on, once.paused_until, once.weekdays), (None, None, None, vec![]));
    }

    #[test]
    fn a_schedule_that_makes_no_sense_is_refused() {
        let (_d, c) = setup();
        let refused = |r: Rule| add(&c, &r, now()).unwrap_err().to_string();
        assert_eq!(refused(Rule { title: " ".into(), ..sundays() }), "The title cannot be empty.");
        assert_eq!(refused(Rule { work_id: Some(99), ..sundays() }), Error::NotFound.to_string());
        for weekdays in [vec![], vec![7]] {
            assert_eq!(refused(Rule { weekdays, ..sundays() }), "Pick at least one weekday.");
        }
        for every_days in [None, Some(0), Some(366)] {
            assert_eq!(refused(Rule { repeat: Repeat::Every, every_days, ..sundays() }), "The number of days must be from 1 to 365.");
        }
        assert_eq!(refused(Rule { time: Some("24:00".into()), ..sundays() }), "That time cannot be read.");
        for zone in ["", "Asia/Tokyo; x"] {
            assert_eq!(refused(Rule { zone: zone.into(), ..sundays() }), "That time zone is not known.");
        }
        assert_eq!(refused(Rule { ends_on: Some(day("2026-11-30")), ..sundays() }), "The end date is before the start date.");
        assert_eq!(refused(Rule { starts_on: day("0026-12-01"), ..sundays() }), "The dates must be from 1900 to 2999.");
        assert!(list(&c, None).unwrap().is_empty());
    }

    #[test]
    fn a_schedule_of_a_work_has_no_title_of_its_own_and_goes_with_it() {
        let (_d, mut c) = setup();
        let id = work(&mut c, MediaType::Manga, Status::InProgress);
        let made = add(&c, &Rule { work_id: Some(id), ..sundays() }, now()).unwrap();
        assert_eq!(made.rule.title, "");
        let other = add(&c, &sundays(), now()).unwrap();
        assert_eq!(list(&c, Some(id)).unwrap(), [made]);
        works::delete(&mut c, id).unwrap();
        assert_eq!(list(&c, None).unwrap(), [other]);
    }

    fn facts(c: &Connection, id: i64, release: Option<&str>, facts: &str) {
        c.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'facts', 'kitsu', ?2, '2026-12-20')", params![id, facts]).unwrap();
        c.execute("UPDATE work SET release = ?2 WHERE id = ?1", params![id, release]).unwrap();
    }

    #[test]
    fn the_dates_of_the_sources_are_those_of_the_days_asked_for() {
        let (_d, mut c) = setup();
        let (series, dropped) = (work(&mut c, MediaType::Series, Status::InProgress), work(&mut c, MediaType::Series, Status::Dropped));
        for id in [series, dropped] {
            for (n, on, at) in [(1, "2026-12-29", None), (2, "2026-12-31", Some("2027-01-01T02:00:00Z")), (3, "2027-01-20", None), (4, "2027-02-03", None)] {
                c.execute("INSERT INTO part (work_id, unit, season, number, aired_on, airs_at, source) VALUES (?1, 'episode', 2, ?2, ?3, ?4, 'tvmaze')", params![id, n, on, at]).unwrap();
            }
        }
        let january = |c: &Connection, id| read(c, day("2027-01-01"), day("2027-01-31"), id).unwrap();
        let parts = january(&c, None).parts;
        assert_eq!(parts.iter().map(|p| (p.work_id, p.number)).collect::<Vec<_>>(), [(series, 2), (series, 3)]);
        assert_eq!(parts[0], PartDate { work_id: series, unit: PartUnit::Episode, season: 2, number: 2, on: day("2026-12-31"), at: Some("2027-01-01T02:00:00Z".into()), source: "tvmaze".into() });

        let (game, vague) = (work(&mut c, MediaType::Game, Status::Planned), work(&mut c, MediaType::Game, Status::Planned));
        facts(&c, game, Some("upcoming"), r#"[{"key":"start","value":"2027-01-31"}]"#);
        facts(&c, vague, Some("upcoming"), r#"[{"key":"start","value":"2027-01"}]"#);
        assert_eq!(january(&c, None).releases, [ReleaseDate { work_id: game, on: day("2027-01-31"), source: "kitsu".into() }]);
        assert!(january(&c, Some(series)).releases.is_empty());

        // The date on the cover of an issue is not the day it comes out.
        let comic = work(&mut c, MediaType::Comic, Status::InProgress);
        for (n, on, source) in [(1, "2027-01-01", "gcd"), (2, "2027-01-13", "gcd"), (3, "2027-01-15", "comicvine")] {
            c.execute("INSERT INTO part (work_id, unit, season, number, aired_on, source) VALUES (?1, 'issue', 1, ?2, ?3, ?4)", params![comic, n, on, source]).unwrap();
        }
        assert_eq!(january(&c, Some(comic)).parts.iter().map(|p| p.number).collect::<Vec<_>>(), [2]);
        assert_eq!(january(&c, Some(series)).parts.len(), 2);
    }

    #[test]
    fn the_last_day_in_theaters_is_of_a_movie_and_shows_on_its_day() {
        let (_d, mut c) = setup();
        let (movie, dropped, series) = (work(&mut c, MediaType::Movie, Status::Planned), work(&mut c, MediaType::Movie, Status::Dropped), work(&mut c, MediaType::Series, Status::Planned));
        let last = day("2027-01-31");
        for id in [movie, dropped] {
            set_theaters_until(&mut c, id, Some(last), now()).unwrap();
        }
        assert_eq!(works::get(&c, movie).unwrap().theaters_until, Some(last));
        let theaters = |c: &Connection, to, id| read(c, day("2027-01-01"), day(to), id).unwrap().theaters;
        assert_eq!(theaters(&c, "2027-01-31", None), [LastDay { work_id: movie, on: last }]);
        assert!(theaters(&c, "2027-01-30", None).is_empty());
        assert!(theaters(&c, "2027-01-31", Some(series)).is_empty());
        assert!(matches!(set_theaters_until(&mut c, series, Some(last), now()), Err(Error::NotFound)));
        assert_eq!(set_theaters_until(&mut c, movie, Some(day("0027-01-31")), now()).unwrap_err().to_string(), "The dates must be from 1900 to 2999.");
        set_theaters_until(&mut c, movie, None, now()).unwrap();
        assert_eq!(works::get(&c, movie).unwrap().theaters_until, None);
    }

    #[test]
    fn only_an_anime_that_did_not_end_is_on_the_air() {
        let (_d, mut c) = setup();
        let week = r#"[{"key":"airs","value":"2026-10-04T00:30"},{"key":"until","value":"2026-12-27"}]"#;
        let running = work(&mut c, MediaType::Anime, Status::InProgress);
        facts(&c, running, Some("running"), week);
        for (t, status, release) in [(MediaType::Anime, Status::InProgress, Some("ended")), (MediaType::Anime, Status::Planned, None), (MediaType::Anime, Status::Dropped, Some("running")), (MediaType::Series, Status::Planned, Some("running"))] {
            let id = work(&mut c, t, status);
            facts(&c, id, release, week);
        }
        let airing = read(&c, day("2026-12-01"), day("2026-12-31"), None).unwrap().airing;
        assert_eq!(airing, [Airing { work_id: running, airs: "2026-10-04T00:30".into(), until: Some(day("2026-12-27")), source: "kitsu".into() }]);
    }
}
