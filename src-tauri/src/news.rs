//! "New for you": what came out of a work since the person finished it. It stays until they open or close it, and never changes a Status.
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

use crate::found::Found;

/// How many days go by between two looks for the sequels of an anime.
const EVERY: i64 = 7;
/// The day the work was finished for the last time. Without one, the day it was added.
const SINCE: &str = "ifnull((SELECT max(finished_on) FROM pass WHERE work_id = w.id), w.added_on)";

#[derive(Debug, PartialEq, Serialize)]
pub struct News {
    pub id: i64,
    pub work_id: i64,
    pub said: String,
    pub found_on: String,
    /// The sequel, which is not in the list.
    pub found: Option<Found>,
}

/// Writes the seasons that began since the person finished the series. From the days of the episodes, so it needs no Source, and a season told of months before counts on its day.
pub(crate) fn seasons_out(conn: &Connection, today: NaiveDate) -> rusqlite::Result<()> {
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO news (work_id, said, found_on, key)
             SELECT w.id, 'Season ' || max(p.season) || ' is out', max(p.aired_on), 'season/' || max(p.season)
             FROM work w JOIN part p ON p.work_id = w.id AND p.unit = 'episode' AND p.season > 1 AND p.number = 1
             WHERE w.status = 'finished' AND w.media_type = 'series' AND p.aired_on <= ?1 AND p.aired_on > {SINCE}
             GROUP BY w.id"
        ),
        [today.to_string()],
    )?;
    Ok(())
}

/// What is not closed yet, the newest first: of each finished work the last thing, and each sequel that did not enter the list meanwhile.
pub fn list(conn: &Connection, today: NaiveDate) -> rusqlite::Result<Vec<News>> {
    seasons_out(conn, today)?;
    let mut stmt = conn.prepare(
        "SELECT n.id, n.work_id, n.said, n.found_on, n.found FROM news n JOIN work w ON w.id = n.work_id
         WHERE n.closed = 0 AND w.status = 'finished'
           AND (n.found IS NOT NULL OR n.id = (SELECT m.id FROM news m WHERE m.work_id = n.work_id AND m.found IS NULL ORDER BY m.found_on DESC, m.id DESC LIMIT 1))
           AND NOT EXISTS (SELECT 1 FROM work_code c WHERE n.found IS NOT NULL AND c.source = json_extract(n.found, '$.source') AND c.code = json_extract(n.found, '$.code'))
         ORDER BY n.found_on DESC, n.id DESC",
    )?;
    let all = stmt.query_map([], |r| Ok(News { id: r.get(0)?, work_id: r.get(1)?, said: r.get(2)?, found_on: r.get(3)?, found: r.get::<_, Option<String>>(4)?.and_then(|j| serde_json::from_str(&j).ok()) }))?.collect();
    all
}

/// Closes one, and with it what was said before it of the same work.
pub fn close(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE news SET closed = 1 WHERE id = ?1 OR (found IS NULL AND work_id = (SELECT work_id FROM news WHERE id = ?1 AND found IS NULL))", [id])?;
    Ok(())
}

/// A finished anime whose sequels were not looked for this week.
#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub work_id: i64,
    /// At Kitsu.
    pub code: String,
    since: String,
}

pub fn due(conn: &Connection, today: NaiveDate) -> rusqlite::Result<Vec<Due>> {
    conn.prepare(&format!(
        "SELECT w.id, c.code, {SINCE} FROM work w JOIN work_code c ON c.work_id = w.id AND c.source = 'kitsu'
         WHERE w.status = 'finished' AND w.media_type = 'anime' AND (w.sequels_at IS NULL OR w.sequels_at <= ?1) ORDER BY w.id"
    ))?
    .query_map([(today - Duration::days(EVERY)).to_string()], |r| Ok(Due { work_id: r.get(0)?, code: r.get(1)?, since: r.get(2)? }))?
    .collect()
}

/// Writes the sequels that came out since each was finished, and that these were looked for today. Answers how many are new.
pub fn add_sequels(conn: &mut Connection, asked: &[Due], sequels: &[(String, Found)], today: NaiveDate) -> rusqlite::Result<usize> {
    let tx = conn.transaction()?;
    let mut new = 0;
    for d in asked {
        // Only the work that still owns the code: a deleted work's id may be another's by now.
        if tx.execute("UPDATE work SET sequels_at = ?1 WHERE id = ?2 AND id = (SELECT work_id FROM work_code WHERE source = 'kitsu' AND code = ?3)", params![today.to_string(), d.work_id, d.code])? == 0 {
            continue;
        }
        for (_, found) in sequels.iter().filter(|(code, f)| *code == d.code && f.on.as_ref().is_some_and(|on| *on > d.since && *on <= today.to_string())) {
            let json = serde_json::to_string(found).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
            new += tx.execute("INSERT OR IGNORE INTO news (work_id, said, found_on, key, found) VALUES (?1, 'The sequel is out', ?2, ?3, ?4)", params![d.work_id, found.on, format!("{}/{}", found.source, found.code), json])?;
        }
    }
    tx.commit()?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::MediaType::Anime;

    fn day(d: &str) -> NaiveDate {
        d.parse().unwrap()
    }

    /// A list with these works: (title, type, status, finished on). Their ids go from 1.
    fn list_of(works: &[(&str, &str, &str, Option<&str>)]) -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        for (i, (title, t, status, on)) in works.iter().enumerate() {
            conn.execute("INSERT INTO work (id, media_type, title, status, added_on, changed_at) VALUES (?1, ?2, ?3, ?4, '2026-06-01', '2026-06-01 09:00:00')", params![i as i64 + 1, t, title, status]).unwrap();
            conn.execute("INSERT INTO pass (work_id, finished_on) VALUES (?1, ?2)", params![i as i64 + 1, on]).unwrap();
        }
        (dir, conn)
    }

    fn first_episode(conn: &Connection, work: i64, season: i64, on: &str) {
        conn.execute("INSERT INTO part (work_id, unit, season, number, aired_on) VALUES (?1, 'episode', ?2, 1, ?3)", params![work, season, on]).unwrap();
    }

    fn said(conn: &Connection, today: &str) -> Vec<(i64, String)> {
        list(conn, day(today)).unwrap().into_iter().map(|n| (n.work_id, n.said)).collect()
    }

    #[test]
    fn a_season_is_news_on_its_day_only_for_who_finished_the_series_before() {
        let (_d, conn) = list_of(&[("Before", "series", "finished", Some("2026-06-10")), ("After", "series", "finished", Some("2026-12-10")), ("Watching", "series", "in_progress", None), ("No Day", "series", "finished", None)]);
        for work in 1..=4 {
            first_episode(&conn, work, 1, "2025-01-01");
            first_episode(&conn, work, 2, "2026-12-01");
            first_episode(&conn, work, 3, "2027-01-15");
        }
        assert!(said(&conn, "2026-11-30").is_empty());
        // Of the one finished with no day, what counts is when it entered the list.
        assert_eq!(said(&conn, "2026-12-22"), [(4, "Season 2 is out".to_string()), (1, "Season 2 is out".to_string())]);
        // Closed, it does not come back; the next season is news again, and then of who finished the second one too.
        let id = list(&conn, day("2026-12-22")).unwrap().iter().find(|n| n.work_id == 1).unwrap().id;
        close(&conn, id).unwrap();
        assert_eq!(said(&conn, "2026-12-23"), [(4, "Season 2 is out".to_string())]);
        let all: Vec<i64> = said(&conn, "2027-01-15").into_iter().map(|(work, s)| { assert_eq!(s, "Season 3 is out"); work }).collect();
        assert_eq!(all, [4, 2, 1]);
        // Watching it again takes it out of the list.
        conn.execute("UPDATE work SET status = 'in_progress' WHERE id = 1", []).unwrap();
        assert_eq!(said(&conn, "2027-01-15").len(), 2);
    }

    #[test]
    fn a_season_the_person_went_back_for_is_not_news_when_they_finish_again() {
        use crate::works::{set_status, start_again, Status};
        let (_d, mut conn) = list_of(&[("Again", "series", "finished", Some("2026-06-10")), ("By Status", "series", "finished", Some("2026-06-10")), ("Left", "series", "finished", Some("2026-06-10"))]);
        for work in 1..=3 {
            first_episode(&conn, work, 2, "2026-12-01");
        }
        assert_eq!(said(&conn, "2026-12-02").len(), 3);
        let at = |d: &str| day(d).and_hms_opt(9, 0, 0).unwrap();
        start_again(&mut conn, 1, at("2026-12-03")).unwrap();
        set_status(&mut conn, 2, Status::InProgress, at("2026-12-03")).unwrap();
        for work in [1, 2] {
            set_status(&mut conn, work, Status::Finished, at("2026-12-20")).unwrap();
        }
        assert_eq!(said(&conn, "2026-12-22"), [(3, "Season 2 is out".to_string())]);
        // Nor when it began while they were at it, and no screen had told of it.
        first_episode(&conn, 2, 3, "2026-12-28");
        set_status(&mut conn, 2, Status::InProgress, at("2026-12-26")).unwrap();
        set_status(&mut conn, 2, Status::Finished, at("2026-12-30")).unwrap();
        assert_eq!(said(&conn, "2026-12-31"), [(3, "Season 2 is out".to_string())]);
        first_episode(&conn, 2, 4, "2027-01-15");
        assert_eq!(said(&conn, "2027-01-15")[0], (2, "Season 4 is out".to_string()), "the next one is news");
    }

    #[test]
    fn closing_the_last_thing_said_of_a_work_closes_what_came_before() {
        let (_d, conn) = list_of(&[("A", "series", "finished", Some("2026-06-10"))]);
        conn.execute_batch("INSERT INTO news (work_id, said, found_on) VALUES (1, '1 new episode', '2026-12-01'), (1, '3 new episodes', '2026-12-08')").unwrap();
        let all = list(&conn, day("2026-12-22")).unwrap();
        assert_eq!((all.len(), all[0].said.as_str()), (1, "3 new episodes"));
        close(&conn, all[0].id).unwrap();
        assert!(list(&conn, day("2026-12-22")).unwrap().is_empty());
    }

    fn sequel(code: &str, on: &str) -> Found {
        Found { source: "kitsu".into(), code: code.into(), media_type: Anime, title: format!("Sequel {code}"), year: None, creator: String::new(), thumb: None, adult: false, anime_like: false, topics: vec![], on: Some(on.into()) }
    }

    #[test]
    fn the_sequels_of_a_finished_anime_are_news_once_and_leave_when_they_enter_the_list() {
        let (_d, mut conn) = list_of(&[("Finished", "anime", "finished", Some("2026-06-10")), ("Dropped", "anime", "dropped", None), ("No Code", "anime", "finished", None)]);
        conn.execute_batch("INSERT INTO work_code (work_id, source, code) VALUES (1, 'kitsu', 'anime/1'), (2, 'kitsu', 'anime/2')").unwrap();
        let today = day("2026-12-22");
        let asked = due(&conn, today).unwrap();
        assert_eq!(asked.iter().map(|d| (d.work_id, d.code.as_str())).collect::<Vec<_>>(), [(1, "anime/1")]);
        let of = |code: &str, on: &str| ("anime/1".to_string(), sequel(code, on));
        // One from before the person finished it, one that is out, one of today, and one still to come.
        let found = [of("anime/10", "2026-06-10"), of("anime/11", "2026-10-01"), of("anime/12", "2026-12-22"), of("anime/13", "2026-12-23"), ("anime/9".into(), sequel("anime/14", "2026-10-01"))];
        assert_eq!(add_sequels(&mut conn, &asked, &found, today).unwrap(), 2);
        let codes = |conn: &Connection| list(conn, today).unwrap().into_iter().map(|n| n.found.unwrap().code).collect::<Vec<_>>();
        assert_eq!(codes(&conn), ["anime/12", "anime/11"]);
        // Asked again only after a week, and told once.
        assert!(due(&conn, day("2026-12-28")).unwrap().is_empty());
        assert_eq!(due(&conn, day("2026-12-29")).unwrap().len(), 1);
        assert_eq!(add_sequels(&mut conn, &asked, &found, day("2026-12-29")).unwrap(), 1, "only the one that came out meanwhile");
        let last = list(&conn, today).unwrap().pop().unwrap();
        close(&conn, last.id).unwrap();
        assert_eq!(codes(&conn), ["anime/13", "anime/12"], "closing one sequel leaves the others");
        conn.execute("INSERT INTO work_code (work_id, source, code) VALUES (3, 'kitsu', 'anime/12')", []).unwrap();
        assert_eq!(codes(&conn), ["anime/13"]);
    }
}
