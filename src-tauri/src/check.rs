//! The check at open, and when a key is saved: in a thread of its own, brings the works whose check is due up to date through Sync, one at a time, the most late first.
//! The TVmaze and TMDB lists of what changed spare the call for a work they say did not change. They carry nothing of the person.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection};
use tauri::{Emitter, Manager};

use crate::catalog::Catalogs;
use crate::commands::{self, locked, text, AppState};
use crate::found::Release;
use crate::net::{Fetch, NetError};
use crate::news;
use crate::settings;
use crate::sources::{count_call, kitsu, order, tmdb, tvmaze, SOURCES};
use crate::sync;
use crate::vault::Vault;
use crate::works::{self, MediaType};

/// TMDB data this old is fetched again, whatever the lists say.
const KEEP_DAYS: i64 = 150;
/// The TVmaze windows, the smallest first.
const WINDOWS: [(&str, i64); 3] = [("day", 1), ("week", 7), ("month", 30)];
/// How often a long check has the screen read the list again.
const TELL_EVERY: std::time::Duration = std::time::Duration::from_secs(5);
/// The longest span TMDB's lists of what changed answer. A day at each end is the margin for their UTC dates.
const TMDB_DAYS: i64 = 14;

/// How many days go by between two checks of a work.
pub fn days(t: MediaType, release: Option<Release>) -> i64 {
    use MediaType::*;
    match (t, release) {
        (BoardGame, _) | (_, Some(Release::Ended)) => 30,
        (_, Some(Release::Upcoming)) => 3,
        // Without a known state, a work that comes out in parts is checked as one coming out.
        (Series | Anime | Manga | Podcast, _) => 1,
        (Book | Comic | Music | Audiobook, _) => 7,
        (Movie | Game | Video, _) => 30,
    }
}

/// A series the person finished is looked at every week, also when it ended: it may have been brought back. Only where the lists of what changed spare the call.
fn days_of(t: MediaType, release: Option<Release>, source: &str, finished: bool) -> i64 {
    let days = days(t, release);
    if finished && t == MediaType::Series && matches!(source, "tvmaze" | "tmdb") { days.min(7) } else { days }
}

/// A work whose check is due.
#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub work_id: i64,
    pub source: String,
    /// Its code at `source`.
    pub code: String,
    pub checked_at: Option<NaiveDateTime>,
    /// It holds TMDB data fetched 150 days ago or more, and TMDB is ready: it is fetched, whatever the lists say.
    pub keep_by: bool,
    pub cover: Option<String>,
}

fn stamp(s: Option<String>) -> Option<NaiveDateTime> {
    s.and_then(|s| NaiveDateTime::parse_from_str(&s, works::STAMP).ok())
}

/// The works from a Source whose check is due: the never checked first, then the most late.
/// A work with no last check that was fetched today waits for another day: a Source or a picture did not answer, or a daily cap was spent,
/// and asking at every opening would spend the calls of the others.
/// A Dropped work is left out of the rhythm, but its TMDB data is still renewed.
pub fn due(conn: &Connection, now: NaiveDateTime, tmdb_ready: bool) -> Result<Vec<Due>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT w.id, w.media_type, w.release, w.source, c.code, w.checked_at, w.fetched_at, w.status = 'dropped', w.cover,
                w.source = 'tmdb' OR EXISTS (SELECT 1 FROM work_code t WHERE t.work_id = w.id AND t.source = 'tmdb'),
                (SELECT r.fetched_on FROM external_rating r WHERE r.work_id = w.id AND r.origin = 'tmdb'),
                (SELECT min(x.fetched_on) FROM work_extra x WHERE x.work_id = w.id AND x.source = 'tmdb'), w.status = 'finished'
         FROM work w JOIN work_code c ON c.work_id = w.id AND c.source = w.source
         ORDER BY w.id",
    )?;
    let old = |age: Duration| age >= Duration::days(KEEP_DAYS);
    let old_day = |on: Option<String>| on.is_some_and(|on| NaiveDate::parse_from_str(&on, "%Y-%m-%d").map_or(true, |on| old(now.date() - on)));
    let mut due = stmt
        .query_map([], |r| {
            let (t, release): (MediaType, Option<Release>) = (works::from_text(r.get(1)?)?, r.get::<_, Option<String>>(2)?.map(works::from_text).transpose()?);
            let (last, fetched_at, dropped, tmdb_work) = (r.get::<_, Option<String>>(5)?, stamp(r.get(6)?), r.get::<_, bool>(7)?, r.get::<_, bool>(9)?);
            let tried = last.is_none() && fetched_at.is_some_and(|f| f.date() == now.date());
            let checked_at = stamp(last);
            let (source, finished): (String, bool) = (r.get(3)?, r.get(12)?);
            // An import only has its title and codes: until a Source completes it, a dropped one is asked for too.
            let bare = fetched_at.is_none();
            // Each part by its own date: the work by its fetch, a TMDB rating and the oldest TMDB section by their own day (an unreadable one counts as old).
            let day_old = old_day(r.get(10)?) || old_day(r.get(11)?);
            // Only a ready TMDB can renew its data: without it, the work would be fetched at every opening for nothing.
            let keep_by = tmdb_ready && (day_old || (tmdb_work && fetched_at.is_none_or(|f| old(now - f))));
            // How far past its day the check is; never checked is the latest of all.
            let late = checked_at.map_or(i64::MAX, |c| (now - c - Duration::days(days_of(t, release, &source, finished))).num_seconds());
            Ok((!tried && (late >= 0 && (!dropped || bare) || keep_by), late, Due { work_id: r.get(0)?, source, code: r.get(4)?, checked_at, keep_by, cover: r.get(8)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    due.retain(|(due, ..)| *due);
    due.sort_by_key(|(_, late, _)| std::cmp::Reverse(*late));
    Ok(due.into_iter().map(|(.., d)| d).collect())
}

/// The lists of what changed, each with what it covers: the days of the TVmaze window and the TMDB `start_date`,
/// which is a day before the first check it covers.
/// `None`: no list, so the works of that Source are fetched.
pub struct Lists {
    pub tvmaze: Option<(HashSet<String>, i64)>,
    pub tmdb: Option<(HashSet<String>, NaiveDate)>,
}

/// Whether a TVmaze window of `days` covers a check: TVmaze keeps its lists up to an hour, so with that hour to spare.
fn in_window(now: NaiveDateTime, checked: NaiveDateTime, days: i64) -> bool {
    now - checked + Duration::hours(1) <= Duration::days(days)
}

/// What to fetch, and what only gets `checked_at`: a work a list covers since its last check, and leaves out, did not change.
/// A work whose `src-…` cover file is gone (after restoring a copy) is fetched all the same, so the cover comes back.
pub fn to_fetch(due: &[Due], lists: &Lists, now: NaiveDateTime, data_dir: &Path) -> (Vec<i64>, Vec<i64>) {
    let unchanged = |d: &Due| {
        let cover_gone = d.cover.as_deref().is_some_and(|c| sync::missing(data_dir, Some(c)));
        let Some(c) = d.checked_at.filter(|_| !d.keep_by && !cover_gone) else { return false };
        match d.source.as_str() {
            "tvmaze" => lists.tvmaze.as_ref().is_some_and(|(codes, days)| in_window(now, c, *days) && !codes.contains(&d.code)),
            // TMDB dates are UTC: a local check on the start date itself may be the day before there.
            "tmdb" => lists.tmdb.as_ref().is_some_and(|(codes, from)| c.date() > *from && !codes.contains(&d.code)),
            _ => false,
        }
    };
    let (skip, fetch): (Vec<&Due>, Vec<&Due>) = due.iter().partition(|d| unchanged(d));
    let ids = |list: Vec<&Due>| list.into_iter().map(|d| d.work_id).collect();
    (ids(fetch), ids(skip))
}

/// The smallest window that covers the oldest check of the last month. A list that does not come is no list.
fn tvmaze_list(f: &dyn Fetch, due: &[Due], now: NaiveDateTime) -> Option<(HashSet<String>, i64)> {
    let oldest = due.iter().filter(|d| d.source == "tvmaze" && !d.keep_by).filter_map(|d| d.checked_at).filter(|c| in_window(now, *c, 30)).min()?;
    let (since, days) = WINDOWS.into_iter().find(|(_, days)| in_window(now, oldest, *days))?;
    Some((tvmaze::updates(f, since).ok()?, days))
}

/// From the day before the oldest check of the last 12 days to the day after today, since TMDB's dates are UTC and the check's are local:
/// east of UTC a check is still the day before there, west of it already the day after. The span stays within 14 days.
/// Read past its first page only while the pages left are fewer than the works it speaks for: each page is a call,
/// so beyond that fetching each work costs less.
fn tmdb_list(f: &dyn Fetch, key: &str, due: &[Due], now: NaiveDateTime) -> Result<Option<(HashSet<String>, NaiveDate)>, NetError> {
    let (limit, to) = (now.date() - Duration::days(TMDB_DAYS - 2), now.date() + Duration::days(1));
    let covered: Vec<&Due> = due.iter().filter(|d| d.source == "tmdb" && !d.keep_by && d.checked_at.is_some_and(|c| c.date() >= limit)).collect();
    let Some(from) = covered.iter().filter_map(|d| d.checked_at).min().map(|c| c.date() - Duration::days(1)) else { return Ok(None) };
    let kinds: BTreeSet<&str> = covered.iter().filter_map(|d| d.code.split_once('/')).map(|(kind, _)| kind).collect();
    let (mut codes, mut pages) = (HashSet::new(), vec![]);
    for kind in kinds {
        let (first, total) = tmdb::changes(f, Some(key), kind, from, to, 1)?;
        codes.extend(first);
        pages.push((kind, total));
    }
    // With no kind asked there is no list: nothing may be stamped without a call. Page 1 of each kind is already paid.
    if pages.is_empty() || pages.iter().map(|(_, n)| u64::from(n.saturating_sub(1))).sum::<u64>() >= covered.len() as u64 {
        return Ok(None);
    }
    for (kind, total) in pages {
        for page in 2..=total {
            codes.extend(tmdb::changes(f, Some(key), kind, from, to, page)?.0);
        }
    }
    Ok(Some((codes, from)))
}

/// Whether the check runs now: the list opened, the app is online and the setting is on.
pub fn wanted(conn: &Mutex<Result<Connection, String>>, offline: bool) -> bool {
    !offline && locked(conn, |c| settings::load(c).map_err(text)).is_ok_and(|s| s.check_at_open)
}

/// The steps of a Sync, as the button runs them: the type, its Catalog with no lock, the plan, the calls with no lock, the write.
/// Answers whether it wrote into the work. The Sources in `busy` are not asked, and one that asks to slow down now joins them.
fn sync_one(conn: &Mutex<Result<Connection, String>>, f: &dyn Fetch, vault: &dyn Vault, catalogs: &Catalogs, data_dir: &Path, id: i64, now: NaiveDateTime, busy: &mut Vec<&'static str>) -> Result<bool, String> {
    let (s, t) = locked(conn, |c| Ok((settings::load(c).map_err(text)?, works::media_type_of(c, id).map_err(text)?)))?;
    // Turned off while the check runs: the works left wait for an opening with it on.
    let Some(t) = t.filter(|_| s.check_at_open) else { return Ok(false) };
    let catalog = order::plan_catalog(&s, catalogs, t);
    let plan = locked(conn, |c| sync::plan_sync(c, vault, &s, catalog, data_dir, id, now.date(), busy).map_err(text))?;
    let fetched = sync::run_sync(f, catalogs, &plan);
    busy.extend(fetched.failed.iter().filter(|(_, e)| matches!(e, NetError::Busy)).map(|(def, _)| def.id));
    if matches!(fetched.details, Err(NetError::Busy)) {
        busy.push(plan.plan.source().id);
    }
    locked(conn, |c| sync::finish_sync(c, data_dir, &plan, fetched, now).map(|_| true).map_err(text))
}

/// The body of the check. The list is locked to read what is due, to write `checked_at` and for each work's plan and write; never during a call.
/// `wrote` is told of each Sync that wrote into a work: a `checked_at` alone is nothing the list on screen shows.
pub fn check_all(conn: &Mutex<Result<Connection, String>>, f: &dyn Fetch, vault: &dyn Vault, catalogs: &Catalogs, data_dir: &Path, now: NaiveDateTime, mut wrote: impl FnMut()) -> Result<(), String> {
    let (due, tmdb_key) = locked(conn, |c| {
        let s = settings::load(c).map_err(text)?;
        // Turned off while this check waited for the one before it.
        if !s.check_at_open {
            return Ok((vec![], None));
        }
        let tmdb_ready = SOURCES.iter().find(|d| d.id == "tmdb").map(|def| order::ready(c, vault, &s, def)).transpose().map_err(text)?.flatten().is_some();
        let mut due = due(c, now, tmdb_ready).map_err(text)?;
        let mut ready = HashMap::new();
        for def in SOURCES.iter().filter(|def| due.iter().any(|d| d.source == def.id)) {
            if let Some(asked) = order::ready(c, vault, &s, def).map_err(text)? {
                ready.insert(def.id, asked);
            }
        }
        // A Source that is off, or has no key, gets no call: its works wait in silence.
        due.retain(|d| ready.contains_key(d.source.as_str()));
        Ok((due, ready.get("tmdb").and_then(|a| a.key()).map(str::to_owned)))
    })?;
    let (tmdb, failed) = match tmdb_key.as_deref().map(|key| tmdb_list(f, key, &due, now)) {
        Some(Err(e)) => (None, Some(e)),
        Some(Ok(list)) => (list, None),
        None => (None, None),
    };
    let (fetch, unchanged) = to_fetch(&due, &Lists { tvmaze: tvmaze_list(f, &due, now), tmdb }, now, data_dir);
    locked(conn, |c| {
        if let (Some(e), Some(def)) = (failed, SOURCES.iter().find(|d| d.id == "tmdb")) {
            // A refused key marks TMDB, as an add does; no answer writes nothing. The sentence has no screen to go to.
            let _ = order::failure(c, def, e, now);
        }
        let tx = c.transaction().map_err(text)?;
        for d in due.iter().filter(|d| unchanged.contains(&d.work_id)) {
            // Only the work that still owns the code: a deleted work's id may be another's by now.
            // And only while its last check is the one that was read: a key saved meanwhile made it due again.
            tx.execute(
                "UPDATE work SET checked_at = ?1 WHERE id = ?2 AND id = (SELECT work_id FROM work_code WHERE source = ?3 AND code = ?4) AND checked_at IS ?5",
                params![now.format(works::STAMP).to_string(), d.work_id, d.source, d.code, d.checked_at.map(|c| c.format(works::STAMP).to_string())],
            )
            .map_err(text)?;
        }
        tx.commit().map_err(text)
    })?;
    let mut busy: Vec<&'static str> = vec![];
    for id in fetch {
        let source = due.iter().find(|d| d.work_id == id).map_or("", |d| d.source.as_str());
        // A Source that asked to slow down is left alone until the next opening.
        if busy.contains(&source) {
            continue;
        }
        // One work that fails, or was deleted meanwhile, never stops the others: it is checked again at the next opening.
        if sync_one(conn, f, vault, catalogs, data_dir, id, now, &mut busy) == Ok(true) {
            wrote();
        }
    }
    Ok(())
}

/// Asks Kitsu, once a week for each anime the person finished, whether a sequel came out since. Only codes go. `wrote` is told when one did.
fn look_for_sequels(conn: &Mutex<Result<Connection, String>>, f: &dyn Fetch, vault: &dyn Vault, now: NaiveDateTime, mut wrote: impl FnMut()) -> Result<(), String> {
    let Some(kitsu) = SOURCES.iter().find(|d| d.id == "kitsu") else { return Ok(()) };
    let due = locked(conn, |c| news::due(c, now.date()).map_err(text))?;
    for some in due.chunks(kitsu::SEQUELS) {
        let adult = locked(conn, |c| {
            let s = settings::load(c).map_err(text)?;
            let on = s.check_at_open && order::ready(c, vault, &s, kitsu).map_err(text)?.is_some();
            if on {
                count_call(c, kitsu.id, now.date()).map_err(text)?;
            }
            Ok(on.then_some(s.show_adult))
        })?;
        let Some(adult) = adult else { return Ok(()) };
        let codes: Vec<String> = some.iter().map(|d| d.code.clone()).collect();
        // Without an answer they stay due, for the next opening.
        let sequels = kitsu::sequels(f, &codes, adult).map_err(text)?;
        if locked(conn, |c| news::add_sequels(c, some, &sequels, now.date()).map_err(text))? > 0 {
            wrote();
        }
    }
    Ok(())
}

/// Starts the check in a thread of its own, once the app state is managed. One at a time: a key saved during a check starts another after it.
pub fn start(app: tauri::AppHandle) {
    static ONE: Mutex<()> = Mutex::new(());
    std::thread::spawn(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let state = app.state::<AppState>();
        // The screen read the list before the check wrote, so it reads it again: now and then in a long check, and at its end.
        let (mut told, mut left) = (Instant::now(), false);
        let wrote = || {
            left = told.elapsed() < TELL_EVERY;
            if !left {
                let _ = app.emit("checked", ());
                told = Instant::now();
            }
        };
        // A failed check is tried again at the next opening.
        let _ = check_all(&state.conn, state.fetch.as_ref(), state.vault.as_ref(), &state.catalogs, &state.data_dir, commands::now(), wrote);
        let _ = look_for_sequels(&state.conn, state.fetch.as_ref(), state.vault.as_ref(), commands::now(), || left = true);
        if left {
            let _ = app.emit("checked", ());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::Details;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::{MediaType::*, Status};
    use Release::*;

    const TMDB_KEY: &str = "0123456789abcdef0123456789abcdef";
    const SHOW: &str = "https://api.tvmaze.com/shows/";
    const EMBED: &str = "?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const UPDATES_WEEK: &str = "https://api.tvmaze.com/updates/shows?since=week";
    const TMDB_DETAILS: &str = "?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
    // Checks two days ago are on 2026-12-06: the list starts the day before, and ends the day after today.
    const TV_CHANGES: &str = "https://api.themoviedb.org/3/tv/changes?start_date=2026-12-05&end_date=2026-12-09&page=1&api_key=";

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap().and_hms_opt(10, 0, 0).unwrap()
    }

    fn stamp(at: NaiveDateTime) -> String {
        at.format(works::STAMP).to_string()
    }

    fn setup() -> (tempfile::TempDir, Mutex<Result<Connection, String>>, MemoryVault, Catalogs) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        let cat = Catalogs::new(dir.path().join("catalogs"));
        (dir, Mutex::new(Ok(conn)), MemoryVault::default(), cat)
    }

    fn sql<T>(conn: &Mutex<Result<Connection, String>>, f: impl FnOnce(&mut Connection) -> T) -> T {
        locked(conn, |c| Ok(f(c))).unwrap()
    }

    /// A work from `source`, fetched 60 days ago and checked `ago` before now (never when `None`), with an own cover so none is fetched.
    fn work(c: &mut Connection, t: MediaType, source: &str, code: &str, release: Option<Release>, ago: Option<Duration>) -> i64 {
        let d = Details { title: format!("Work {code}"), release, ..order::empty(source, code, t) };
        let works::Created::New(id) = works::create_from_source(c, &d, now() - Duration::days(60)).unwrap() else { panic!() };
        works::set_cover(c, id, Some("own-1-1.png"), now()).unwrap();
        c.execute("UPDATE work SET checked_at = ?2 WHERE id = ?1", params![id, ago.map(|a| stamp(now() - a))]).unwrap();
        id
    }

    /// (fetched_at, checked_at)
    fn stamps(conn: &Mutex<Result<Connection, String>>, id: i64) -> (Option<String>, Option<String>) {
        sql(conn, |c| c.query_row("SELECT fetched_at, checked_at FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap())
    }

    /// Whether a Sync wrote.
    fn run(conn: &Mutex<Result<Connection, String>>, dir: &Path, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch) -> bool {
        let mut wrote = false;
        check_all(conn, f, vault, cat, dir, now(), || wrote = true).unwrap();
        wrote
    }

    fn set(codes: &[&str]) -> HashSet<String> {
        codes.iter().map(|c| c.to_string()).collect()
    }

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    /// TVmaze off: a TMDB series is then synced by TMDB alone, as TVmaze comes before it in the order and would fill it.
    fn tmdb_alone(conn: &Mutex<Result<Connection, String>>) {
        sql(conn, |c| {
            let mut s = crate::settings::load(c).unwrap();
            s.sources_off = vec!["tvmaze".into()];
            crate::settings::save(c, &s).unwrap();
        });
    }

    #[test]
    fn days_follow_the_table() {
        let cases = [
            (Series, Some(Ended), 30),
            (BoardGame, None, 30),
            (BoardGame, Some(Upcoming), 30),
            (Movie, Some(Upcoming), 3),
            (Book, Some(Upcoming), 3),
            (Anime, Some(Running), 1),
            (Manga, None, 1),
            (Podcast, Some(Running), 1),
            (Book, Some(Running), 7),
            (Comic, None, 7),
            (Music, Some(Running), 7),
            (Audiobook, None, 7),
            (Movie, Some(Running), 30),
            (Game, None, 30),
            (Video, Some(Running), 30),
            // Without a known state, a series is checked as one on air, and a film as one that is out.
            (Series, None, 1),
            (Movie, None, 30),
        ];
        for (t, release, n) in cases {
            assert_eq!(days(t, release), n, "{t:?} {release:?}");
        }
    }

    #[test]
    fn due_skips_dropped_and_hand_made_works_and_orders_the_most_late_first() {
        let (_d, conn, ..) = setup();
        let ids = sql(&conn, |c| {
            let new = works::NewWork { media_type: Movie, title: "Mine".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
            works::create(c, &new, now()).unwrap();
            let dropped = work(c, Series, "tvmaze", "9104", Some(Running), None);
            works::set_status(c, dropped, Status::Dropped, now()).unwrap();
            let never = work(c, Series, "tvmaze", "9101", Some(Running), None);
            let two_late = work(c, Series, "tvmaze", "9102", Some(Running), Some(Duration::days(3)));
            let ten_late = work(c, Movie, "tmdb", "movie/603", Some(Ended), Some(Duration::days(40)));
            work(c, Series, "tvmaze", "169", Some(Running), Some(Duration::hours(12)));
            let one_late = work(c, Book, "openlibrary", "OL1W", None, Some(Duration::days(8)));
            [never, ten_late, two_late, one_late]
        });
        let due = sql(&conn, |c| due(c, now(), true).unwrap());
        assert_eq!(due.iter().map(|d| d.work_id).collect::<Vec<_>>(), ids);
        assert_eq!(due[1], Due { work_id: ids[1], source: "tmdb".into(), code: "movie/603".into(), checked_at: Some(now() - Duration::days(40)), keep_by: false, cover: Some("own-1-1.png".into()) });
        assert_eq!(due[0].checked_at, None);
    }

    #[test]
    fn tmdb_data_older_than_150_days_is_due_even_when_the_list_says_nothing_changed() {
        let (_d, conn, ..) = setup();
        let yesterday = Some(Duration::days(1));
        let ids = sql(&conn, |c| {
            let by_source = work(c, Movie, "tmdb", "movie/603", Some(Ended), yesterday);
            let by_code = work(c, Series, "tvmaze", "169", Some(Ended), yesterday);
            c.execute("INSERT INTO work_code (work_id, source, code) VALUES (?1, 'tmdb', 'tv/1396')", [by_code]).unwrap();
            let by_rating = work(c, Series, "tvmaze", "9101", Some(Ended), yesterday);
            c.execute("INSERT INTO external_rating (work_id, origin, value, out_of, shown, fetched_on) VALUES (?1, 'tmdb', 8, 10, '8/10', '2026-01-01')", [by_rating]).unwrap();
            let kept = work(c, Movie, "tmdb", "movie/9301", Some(Ended), yesterday);
            let not_tmdb = work(c, Series, "tvmaze", "9102", Some(Ended), yesterday);
            let fetched = |id: i64, ago: i64| c.execute("UPDATE work SET fetched_at = ?2 WHERE id = ?1", params![id, stamp(now() - Duration::days(ago))]).unwrap();
            for id in [by_source, by_code, by_rating] {
                fetched(id, 150);
            }
            fetched(kept, 149);
            fetched(not_tmdb, 200);
            [by_source, by_code, by_rating]
        });
        let due = sql(&conn, |c| due(c, now(), true).unwrap());
        assert_eq!(due.iter().map(|d| (d.work_id, d.keep_by)).collect::<Vec<_>>(), ids.map(|id| (id, true)));
        // Both lists cover the last check and leave every work out: they are fetched all the same.
        let lists = Lists { tvmaze: Some((set(&[]), 1)), tmdb: Some((set(&[]), day(6))) };
        assert_eq!(to_fetch(&due, &lists, now(), Path::new("")), (ids.to_vec(), vec![]));
    }

    #[test]
    fn a_tmdb_rating_is_timed_by_its_own_day_and_brings_back_a_dropped_work_while_tmdb_is_ready() {
        let (_d, conn, ..) = setup();
        let ids = sql(&conn, |c| {
            // Finished shows checked yesterday and fetched yesterday: only their TMDB rating can make them due.
            let rated = |c: &mut Connection, code: &str, days_old: i64, status: Status| {
                let id = work(c, Series, "tvmaze", code, Some(Ended), Some(Duration::days(1)));
                c.execute("UPDATE work SET fetched_at = ?2 WHERE id = ?1", params![id, stamp(now() - Duration::days(1))]).unwrap();
                let on = (now().date() - Duration::days(days_old)).to_string();
                c.execute("INSERT INTO external_rating (work_id, origin, value, out_of, shown, fetched_on) VALUES (?1, 'tmdb', 8, 10, '8/10', ?2)", params![id, on]).unwrap();
                works::set_status(c, id, status, now()).unwrap();
                id
            };
            let dropped_old = rated(c, "9101", 150, Status::Dropped);
            rated(c, "9102", 149, Status::Dropped);
            let fetched_fresh = rated(c, "9103", 150, Status::InProgress);
            [dropped_old, fetched_fresh]
        });
        let due_by = |ready| sql(&conn, |c| due(c, now(), ready).unwrap()).into_iter().map(|d| (d.work_id, d.keep_by)).collect::<Vec<_>>();
        assert_eq!(due_by(true), ids.map(|id| (id, true)));
        // TMDB not ready: nothing could renew its data, so nothing is due by it.
        assert_eq!(due_by(false), []);
    }

    #[test]
    fn tmdb_sections_older_than_150_days_make_the_work_due() {
        let (_d, conn, ..) = setup();
        let old = sql(&conn, |c| {
            // Finished shows checked and fetched yesterday: only a TMDB section can make them due.
            let with_section = |c: &mut Connection, code: &str, days_old: &[i64]| {
                let id = work(c, Series, "tvmaze", code, Some(Ended), Some(Duration::days(1)));
                c.execute("UPDATE work SET fetched_at = ?2 WHERE id = ?1", params![id, stamp(now() - Duration::days(1))]).unwrap();
                for (kind, days) in ["cast", "trailer"].into_iter().zip(days_old) {
                    let on = (now().date() - Duration::days(*days)).to_string();
                    c.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, ?2, 'tmdb', '[]', ?3)", params![id, kind, on]).unwrap();
                }
                id
            };
            with_section(c, "9102", &[149]);
            // The oldest section counts.
            with_section(c, "9101", &[1, 150])
        });
        assert_eq!(sql(&conn, |c| due(c, now(), true).unwrap()).into_iter().map(|d| (d.work_id, d.keep_by)).collect::<Vec<_>>(), [(old, true)]);
    }

    fn due_one(work_id: i64, source: &str, code: &str, ago: Option<Duration>) -> Due {
        Due { work_id, source: source.into(), code: code.into(), checked_at: ago.map(|a| now() - a), keep_by: false, cover: None }
    }

    #[test]
    fn a_work_whose_source_cover_file_is_gone_is_fetched_whatever_the_lists_say() {
        // After restoring a copy on another computer: the covers from a Source are not in it.
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("covers")).unwrap();
        std::fs::write(d.path().join("covers").join("src-2-1.png"), b"png").unwrap();
        let with = |id: i64, cover: &str| Due { cover: Some(cover.into()), ..due_one(id, "tvmaze", &id.to_string(), Some(Duration::days(2))) };
        // An own cover is never fetched again, even when its file is gone.
        let due = [with(1, "src-1-1.png"), with(2, "src-2-1.png"), with(3, "own-3-1.png")];
        let week = Lists { tvmaze: Some((set(&[]), 7)), tmdb: None };
        assert_eq!(to_fetch(&due, &week, now(), d.path()), (vec![1], vec![2, 3]));
    }

    #[test]
    fn the_tvmaze_list_decides_only_inside_its_window() {
        let due = [
            due_one(1, "tvmaze", "1", Some(Duration::days(2))),
            due_one(2, "tvmaze", "2", Some(Duration::days(40))),
            due_one(3, "tvmaze", "3", Some(Duration::days(2))),
            due_one(4, "tvmaze", "4", None),
            due_one(5, "kitsu", "5", Some(Duration::days(2))),
        ];
        let week = Lists { tvmaze: Some((set(&["3"]), 7)), tmdb: None };
        assert_eq!(to_fetch(&due, &week, now(), Path::new("")), (vec![2, 3, 4, 5], vec![1]));
        // A day does not reach back two days.
        let a_day = Lists { tvmaze: Some((set(&["3"]), 1)), tmdb: None };
        assert_eq!(to_fetch(&due, &a_day, now(), Path::new("")).1, Vec::<i64>::new());
        // TVmaze keeps its lists up to an hour: a week covers a check 7 days less an hour ago, not one 7 days ago.
        let edge = [due_one(6, "tvmaze", "6", Some(Duration::days(7) - Duration::hours(1))), due_one(7, "tvmaze", "7", Some(Duration::days(7)))];
        assert_eq!(to_fetch(&edge, &week, now(), Path::new("")), (vec![7], vec![6]));
        // So a check a whole day ago asks the week's list, and one 30 days ago no list at all: Recorded panics on any other call.
        let weeks = Recorded::new(&[(UPDATES_WEEK, 200, Some("tvmaze-updates.json"))]);
        assert_eq!(tvmaze_list(&weeks, &[due_one(1, "tvmaze", "1", Some(Duration::days(1)))], now()).map(|(_, days)| days), Some(7));
        assert_eq!(tvmaze_list(&Recorded::new(&[]), &[due_one(1, "tvmaze", "1", Some(Duration::days(30)))], now()), None);

        // The whole check: the oldest check inside a month is 5 days ago, so the week's list is asked.
        let (d, conn, vault, cat) = setup();
        let (skipped, listed, old) = sql(&conn, |c| {
            (
                work(c, Series, "tvmaze", "9103", Some(Running), Some(Duration::days(2))),
                work(c, Series, "tvmaze", "9101", Some(Running), Some(Duration::days(5))),
                work(c, Series, "tvmaze", "9102", Some(Running), Some(Duration::days(40))),
            )
        });
        // Show 9103 is not recorded: a call for it would panic.
        let rec = Recorded::new(&[
            (UPDATES_WEEK, 200, Some("tvmaze-updates.json")),
            (&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json")),
            (&format!("{SHOW}9102{EMBED}"), 200, Some("tvmaze-show-to-be-determined.json")),
        ]);
        run(&conn, d.path(), &vault, &cat, &rec);
        let (fresh, before) = (Some(stamp(now())), Some(stamp(now() - Duration::days(60))));
        assert_eq!(stamps(&conn, skipped), (before, fresh.clone()));
        assert_eq!(stamps(&conn, listed), (fresh.clone(), fresh.clone()));
        assert_eq!(stamps(&conn, old), (fresh.clone(), fresh));
    }

    #[test]
    fn the_tmdb_list_is_dropped_when_it_costs_more_pages_than_works() {
        let (d, conn, vault, cat) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        tmdb_alone(&conn);
        let (a, b) = sql(&conn, |c| (work(c, Series, "tmdb", "tv/1396", Some(Running), Some(Duration::days(2))), work(c, Series, "tmdb", "tv/9201", Some(Running), Some(Duration::days(2)))));
        let (fresh, old) = (Some(stamp(now())), Some(stamp(now() - Duration::days(60))));
        let back = |conn: &Mutex<Result<Connection, String>>| {
            sql(conn, |c| c.execute("UPDATE work SET checked_at = ?1, fetched_at = ?2", params![stamp(now() - Duration::days(2)), stamp(now() - Duration::days(60))]).unwrap());
        };
        let tv = |id: &str| format!("https://api.themoviedb.org/3/tv/{id}{TMDB_DETAILS}");

        // Two pages for two works: one page left costs less than two works, so page 2 is read; 9201 is on it, 1396 is not.
        let rec = Recorded::new(&[
            (TV_CHANGES, 200, Some("tmdb-tv-changes-two-pages.json")),
            (&TV_CHANGES.replace("page=1", "page=2"), 200, Some("tmdb-tv-changes-page-2.json")),
            (&tv("9201"), 200, Some("tmdb-tv-returning.json")),
        ]);
        run(&conn, d.path(), &vault, &cat, &rec);
        assert_eq!(stamps(&conn, a), (old.clone(), fresh.clone()));
        assert_eq!(stamps(&conn, b), (fresh.clone(), fresh.clone()));

        // Three pages for two works: the two pages left cost as much as the works, so page 2 is never asked and both are fetched.
        back(&conn);
        let rec = Recorded::new(&[(TV_CHANGES, 200, Some("tmdb-tv-changes-three-pages.json")), (&tv("1396"), 200, Some("tmdb-tv-details.json")), (&tv("9201"), 200, Some("tmdb-tv-returning.json"))]);
        run(&conn, d.path(), &vault, &cat, &rec);
        assert_eq!((stamps(&conn, a), stamps(&conn, b)), ((fresh.clone(), fresh.clone()), (fresh.clone(), fresh)));

        // A refused key marks TMDB, as an add does, and nothing more is asked.
        back(&conn);
        run(&conn, d.path(), &vault, &cat, &Recorded::new(&[(TV_CHANGES, 401, Some("tmdb-invalid-key-example.json"))]));
        assert_eq!((stamps(&conn, a), stamps(&conn, b)), ((old.clone(), Some(stamp(now() - Duration::days(2)))), (old, Some(stamp(now() - Duration::days(2))))));
        let refused: bool = sql(&conn, |c| c.query_row("SELECT auth_failed FROM source_status WHERE source = 'tmdb'", [], |r| r.get(0)).unwrap());
        assert!(refused);
    }

    #[test]
    fn the_tmdb_list_starts_a_day_before_the_oldest_check_for_its_dates_are_utc() {
        // A list from the 5th covers checks from the 6th on: a check late on the 5th may be the 4th in UTC.
        let due = [due_one(1, "tmdb", "tv/1", Some(now() - day(5).and_hms_opt(23, 0, 0).unwrap())), due_one(2, "tmdb", "tv/2", Some(now() - day(6).and_hms_opt(0, 30, 0).unwrap()))];
        let lists = Lists { tvmaze: None, tmdb: Some((set(&[]), day(5))) };
        assert_eq!(to_fetch(&due, &lists, now(), Path::new("")), (vec![1], vec![2]));

        // The whole check: a check at 00:30 on 26 November, 12 days ago, starts the list on the 25th; it ends on 9 December: 14 days.
        // Neither is on the list. A check on the 25th is older than 12 days: it is not covered, and is fetched.
        let (d, conn, vault, cat) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        tmdb_alone(&conn);
        let (covered, older) = sql(&conn, |c| {
            let at = |d: u32, h: u32, m: u32| Some(now() - NaiveDate::from_ymd_opt(2026, 11, d).unwrap().and_hms_opt(h, m, 0).unwrap());
            (work(c, Series, "tmdb", "tv/9202", Some(Running), at(26, 0, 30)), work(c, Series, "tmdb", "tv/1396", Some(Running), at(25, 10, 0)))
        });
        let rec = Recorded::new(&[
            ("https://api.themoviedb.org/3/tv/changes?start_date=2026-11-25&end_date=2026-12-09&page=1&api_key=", 200, Some("tmdb-tv-changes.json")),
            (&format!("https://api.themoviedb.org/3/tv/1396{TMDB_DETAILS}"), 200, Some("tmdb-tv-details.json")),
        ]);
        run(&conn, d.path(), &vault, &cat, &rec);
        let (fresh, old) = (Some(stamp(now())), Some(stamp(now() - Duration::days(60))));
        assert_eq!(stamps(&conn, covered), (old, fresh.clone()));
        assert_eq!(stamps(&conn, older), (fresh.clone(), fresh));
    }

    #[test]
    fn the_tmdb_list_ends_the_day_after_today_for_an_evening_check_west_of_utc() {
        // At 22:00 on the 8th west of UTC, it is already the 9th in UTC: a change made since is on the list that ends on the 9th.
        let (d, conn, vault, cat) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        tmdb_alone(&conn);
        let evening = day(8).and_hms_opt(22, 0, 0).unwrap();
        let (listed, unlisted) = sql(&conn, |c| (work(c, Series, "tmdb", "tv/9201", Some(Running), Some(Duration::days(2))), work(c, Series, "tmdb", "tv/9202", Some(Running), Some(Duration::days(2)))));
        let rec = Recorded::new(&[
            ("https://api.themoviedb.org/3/tv/changes?start_date=2026-12-05&end_date=2026-12-09&page=1&api_key=", 200, Some("tmdb-tv-changes.json")),
            (&format!("https://api.themoviedb.org/3/tv/9201{TMDB_DETAILS}"), 200, Some("tmdb-tv-returning.json")),
        ]);
        check_all(&conn, &rec, &vault, &cat, d.path(), evening, || ()).unwrap();
        let at = Some(stamp(evening));
        assert_eq!(stamps(&conn, listed), (at.clone(), at.clone()));
        assert_eq!(stamps(&conn, unlisted), (Some(stamp(now() - Duration::days(60))), at));
    }

    #[test]
    fn a_tmdb_code_without_a_kind_asks_no_list_and_stamps_nothing() {
        let due = [due_one(1, "tmdb", "1396", Some(Duration::days(2)))];
        // Recorded panics on any call: none is made.
        assert_eq!(tmdb_list(&Recorded::new(&[]), TMDB_KEY, &due, now()), Ok(None));
    }

    #[test]
    fn tvmaze_updates_and_tmdb_changes_read_their_codes() {
        let movies = "https://api.themoviedb.org/3/movie/changes?start_date=2026-12-01&end_date=2026-12-08&page=1&api_key=";
        let tv_page_2 = "https://api.themoviedb.org/3/tv/changes?start_date=2026-12-01&end_date=2026-12-08&page=2&api_key=";
        let rec = Recorded::new(&[
            (UPDATES_WEEK, 200, Some("tvmaze-updates.json")),
            ("https://api.tvmaze.com/updates/shows?since=day", 200, Some("not-json-example.html")),
            (movies, 200, Some("tmdb-movie-changes.json")),
            (tv_page_2, 200, Some("tmdb-tv-changes-three-pages.json")),
        ]);
        assert_eq!(tvmaze::updates(&rec, "week").unwrap(), set(&["169", "9101"]));
        assert_eq!(tvmaze::updates(&rec, "day").unwrap_err(), NetError::Unreadable);
        // A result without an id is passed over.
        assert_eq!(tmdb::changes(&rec, Some(TMDB_KEY), "movie", day(1), day(8), 1).unwrap(), (set(&["movie/603", "movie/9301"]), 1));
        assert_eq!(tmdb::changes(&rec, Some(TMDB_KEY), "tv", day(1), day(8), 2).unwrap(), (set(&["tv/9201"]), 3));
        // Without a key nothing is asked.
        assert_eq!(tmdb::changes(&rec, None, "tv", day(1), day(8), 1).unwrap_err(), NetError::Refused);
    }

    #[test]
    fn the_check_says_whether_a_sync_wrote() {
        let (d, conn, vault, cat) = setup();
        assert!(!run(&conn, d.path(), &vault, &cat, &Recorded::new(&[])), "nothing is due");
        // Left out of the week's list: only `checked_at` is written, which the list on screen does not show.
        sql(&conn, |c| work(c, Series, "tvmaze", "9103", Some(Running), Some(Duration::days(2))));
        assert!(!run(&conn, d.path(), &vault, &cat, &Recorded::new(&[(UPDATES_WEEK, 200, Some("tvmaze-updates.json"))])));
        // On the list: fetched, and the Sync wrote.
        sql(&conn, |c| work(c, Series, "tvmaze", "9101", Some(Running), Some(Duration::days(2))));
        let rec = Recorded::new(&[(UPDATES_WEEK, 200, Some("tvmaze-updates.json")), (&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json"))]);
        assert!(run(&conn, d.path(), &vault, &cat, &rec));
    }

    #[test]
    fn a_movie_from_imdb_gets_its_cover_and_people_once_tmdb_has_a_key() {
        let (d, conn, vault, cat) = setup();
        let id = sql(&conn, |c| {
            let id = work(c, Movie, "imdb", "tt0133093", Some(Ended), Some(Duration::days(1)));
            works::set_cover(c, id, None, now()).unwrap();
            id
        });
        assert!(!run(&conn, d.path(), &vault, &cat, &Recorded::new(&[])), "checked yesterday: not due for a month");
        sql(&conn, |c| crate::sources::finish_key_test(c, &vault, "tmdb", TMDB_KEY, now(), Ok(())).unwrap());
        let rec = Recorded::new(&[
            ("https://api.themoviedb.org/3/find/tt0133093?external_source=imdb_id&api_key=", 200, Some("tmdb-find-movie-hand.json")),
            (&format!("https://api.themoviedb.org/3/movie/603{TMDB_DETAILS}"), 200, Some("tmdb-movie-details.json")),
            ("https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg", 200, Some("image-example.png")),
        ]);
        assert!(run(&conn, d.path(), &vault, &cat, &rec));
        let w = sql(&conn, |c| works::get(c, id).unwrap());
        assert!(w.cover.is_some_and(|c| c.starts_with("src-")) && w.cast.is_some() && w.crew.is_some());
        assert!(!run(&conn, d.path(), &vault, &cat, &Recorded::new(&[])), "once");
    }

    #[test]
    fn a_work_is_checked_again_the_next_day_when_tmdb_or_its_picture_fails_for_now() {
        const FIND: &str = "https://api.themoviedb.org/3/find/tt0133093?external_source=imdb_id&api_key=";
        const COVER: &str = "https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg";
        let (d, conn, vault, cat) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let id = sql(&conn, |c| {
            let id = work(c, Movie, "imdb", "tt0133093", Some(Ended), None);
            works::set_cover(c, id, None, now()).unwrap();
            id
        });
        let details = format!("https://api.themoviedb.org/3/movie/603{TMDB_DETAILS}");
        let found = (FIND, 200, Some("tmdb-find-movie-hand.json"));
        for (failing, checked) in [
            (vec![(FIND, 200, None)], false),
            (vec![(FIND, 500, Some("not-json-example.html"))], false),
            // A code TMDB does not know, or an answer that is not a picture, does not pass by itself: it waits for its month.
            (vec![(FIND, 404, Some("not-json-example.html"))], true),
            (vec![found, (details.as_str(), 200, Some("tmdb-movie-details.json")), (COVER, 503, Some("not-json-example.html"))], false),
            (vec![found, (details.as_str(), 200, Some("tmdb-movie-details.json")), (COVER, 200, Some("not-json-example.html"))], true),
        ] {
            sql(&conn, |c| c.execute("UPDATE work SET checked_at = ?1, fetched_at = ?1", [stamp(now() - Duration::days(40))]).unwrap());
            run(&conn, d.path(), &vault, &cat, &Recorded::new(&failing));
            let due_in = |days| sql(&conn, |c| !due(c, now() + Duration::days(days), true).unwrap().is_empty());
            assert_eq!((stamps(&conn, id).1.is_some(), due_in(0), due_in(1)), (checked, false, !checked), "{failing:?}");
        }
        // A key saved the same day does not wait.
        sql(&conn, |c| c.execute("UPDATE work SET checked_at = NULL", []).unwrap());
        sql(&conn, |c| crate::sources::finish_key_test(c, &vault, "mdblist", "abc", now(), Ok(())).unwrap());
        assert_eq!(sql(&conn, |c| due(c, now(), true).unwrap().len()), 1);
    }

    /// Saves the TMDB key while the call to the address with this text is out, as the person may during a check.
    struct SavesKey<'a>(&'a Mutex<Result<Connection, String>>, &'a MemoryVault, &'a str, Recorded);
    impl Fetch for SavesKey<'_> {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<crate::net::Reply, NetError> {
            if url.contains(self.2) {
                sql(self.0, |c| crate::sources::finish_key_test(c, self.1, "tmdb", TMDB_KEY, now(), Ok(())).unwrap());
            }
            self.3.get(url, headers)
        }
        fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<crate::net::Reply, NetError> {
            self.3.post_json(url, headers, body)
        }
    }

    #[test]
    fn a_key_saved_during_a_check_leaves_its_works_due() {
        // 9101 is on the list of what changed and is fetched; 9103 is not, and only its last check would be written.
        // The second one was never checked, as after another key.
        for (code, during, ago) in [("9101", "/shows/9101", Some(Duration::days(2))), ("9101", "/shows/9101", None), ("9103", "/updates/", Some(Duration::days(2)))] {
            let (d, conn, vault, cat) = setup();
            sql(&conn, |c| work(c, Series, "tvmaze", code, Some(Running), ago));
            let rec = Recorded::new(&[(UPDATES_WEEK, 200, Some("tvmaze-updates.json")), (&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json"))]);
            run(&conn, d.path(), &vault, &cat, &SavesKey(&conn, &vault, during, rec));
            assert!(sql(&conn, |_| vault.get("tmdb").unwrap().is_some()), "{during} was not asked");
            assert_eq!(sql(&conn, |c| due(c, now(), true).unwrap().len()), 1, "{code} {ago:?}");
        }
    }

    #[test]
    fn a_check_that_waited_asks_nothing_once_the_check_is_off() {
        let (d, conn, vault, cat) = setup();
        sql(&conn, |c| {
            work(c, Series, "tvmaze", "9101", Some(Running), Some(Duration::days(2)));
            let mut s = crate::settings::load(c).unwrap();
            s.check_at_open = false;
            crate::settings::save(c, &s).unwrap();
        });
        // Any call would panic.
        assert!(!run(&conn, d.path(), &vault, &cat, &Recorded::new(&[])));
    }

    #[test]
    fn the_check_skips_works_whose_source_is_not_ready() {
        let (d, conn, vault, cat) = setup();
        let (series, movie) = sql(&conn, |c| {
            let mut s = crate::settings::load(c).unwrap();
            s.sources_off = vec!["tvmaze".into()];
            crate::settings::save(c, &s).unwrap();
            (work(c, Series, "tvmaze", "169", Some(Running), Some(Duration::days(2))), work(c, Movie, "tmdb", "movie/603", None, None))
        });
        // TVmaze is off and TMDB has no key: any call would panic.
        run(&conn, d.path(), &vault, &cat, &Recorded::new(&[]));
        assert_eq!(stamps(&conn, series).1, Some(stamp(now() - Duration::days(2))));
        assert_eq!(stamps(&conn, movie).1, None);
        let counted: i64 = sql(&conn, |c| c.query_row("SELECT count(*) FROM source_status", [], |r| r.get(0)).unwrap());
        assert_eq!(counted, 0);
    }

    #[test]
    fn the_check_does_not_run_offline_or_when_turned_off() {
        let (_d, conn, ..) = setup();
        assert!(wanted(&conn, false));
        assert!(!wanted(&conn, true));
        sql(&conn, |c| {
            let mut s = crate::settings::load(c).unwrap();
            s.check_at_open = false;
            crate::settings::save(c, &s).unwrap();
        });
        assert!(!wanted(&conn, false));
        // A list that could not be opened: nothing runs, nothing is asked, nothing is made in the data folder.
        let failed = Mutex::new(Err("Nope.".to_owned()));
        assert!(!wanted(&failed, false));
        let empty = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(empty.path().join("catalogs"));
        assert_eq!(check_all(&failed, &Recorded::new(&[]), &MemoryVault::default(), &cat, empty.path(), now(), || ()), Err("Nope.".to_owned()));
        assert_eq!(std::fs::read_dir(empty.path()).unwrap().count(), 0);
    }

    /// Turns the check off in Settings before its first call is answered, as the person may while it runs.
    struct TurnsOff<'a>(&'a Mutex<Result<Connection, String>>, Recorded);
    impl Fetch for TurnsOff<'_> {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<crate::net::Reply, NetError> {
            sql(self.0, |c| {
                let mut s = crate::settings::load(c).unwrap();
                s.check_at_open = false;
                crate::settings::save(c, &s).unwrap();
            });
            self.1.get(url, headers)
        }
        fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<crate::net::Reply, NetError> {
            self.1.post_json(url, headers, body)
        }
    }

    #[test]
    fn turning_the_check_off_while_it_runs_stops_it() {
        let (d, conn, vault, cat) = setup();
        // Never checked, so no list is asked, and they go in the order they were added.
        let (first, second) = sql(&conn, |c| (work(c, Series, "tvmaze", "9101", Some(Running), None), work(c, Series, "tvmaze", "9102", Some(Running), None)));
        // 9102 is not recorded: a call for it would panic.
        let rec = TurnsOff(&conn, Recorded::new(&[(&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json"))]));
        assert!(run(&conn, d.path(), &vault, &cat, &rec));
        assert_eq!((stamps(&conn, first).1, stamps(&conn, second).1), (Some(stamp(now())), None));
    }

    #[test]
    fn one_failed_work_does_not_stop_the_check() {
        let (d, conn, vault, cat) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        // Never checked, so they go in the order they were added, and no list is asked.
        let ids = sql(&conn, |c| {
            [
                work(c, Series, "tvmaze", "9101", Some(Running), None),
                work(c, Series, "tvmaze", "9102", Some(Running), None),
                work(c, Movie, "tmdb", "movie/603", Some(Upcoming), None),
                work(c, Movie, "tmdb", "movie/9301", Some(Upcoming), None),
                work(c, Series, "tvmaze", "169", Some(Running), None),
            ]
        });
        let rec = Recorded::new(&[
            (&format!("{SHOW}9101{EMBED}"), 200, None),
            (&format!("{SHOW}9102{EMBED}"), 500, Some("not-json-example.html")),
            (&format!("https://api.themoviedb.org/3/movie/603{TMDB_DETAILS}"), 401, Some("tmdb-invalid-key-example.json")),
            // 9301 is not recorded: once the key is refused, TMDB is not asked again.
            (&format!("{SHOW}169{EMBED}"), 200, Some("tvmaze-show-breaking-bad.json")),
        ]);
        run(&conn, d.path(), &vault, &cat, &rec);
        let checked: Vec<Option<String>> = ids.iter().map(|id| stamps(&conn, *id).1).collect();
        assert_eq!(checked, [None, None, None, None, Some(stamp(now()))]);
        assert_eq!(sql(&conn, |c| works::get(c, ids[4]).unwrap()).latest.as_deref(), Some("62"));
        // No answer writes nothing; a refused key marks the Source.
        let status = |source: &str| sql(&conn, |c| c.query_row("SELECT problem, auth_failed FROM source_status WHERE source = ?1", [source], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, bool>(1)?))).unwrap());
        assert_eq!(status("tvmaze"), (None, false));
        assert!(status("tmdb").1);
    }

    #[test]
    fn a_source_that_asked_to_slow_down_is_left_alone_until_the_next_opening() {
        let (d, conn, vault, cat) = setup();
        let ids = sql(&conn, |c| ["9101", "9102", "169"].map(|code| work(c, Series, "tvmaze", code, Some(Running), None)));
        // The two others are not recorded: asking for them would panic.
        run(&conn, d.path(), &vault, &cat, &Recorded::new(&[(&format!("{SHOW}9101{EMBED}"), 429, Some("not-json-example.html"))]));
        assert_eq!(ids.map(|id| stamps(&conn, id).1), [None, None, None]);
    }

    #[test]
    fn a_source_that_asked_to_slow_down_is_not_asked_to_complete_other_works_either() {
        let (d, conn, vault, cat) = setup();
        let ids = sql(&conn, |c| {
            crate::settings::save(c, &crate::settings::Settings { sources_off: vec!["neodb".into(), "wikipedia".into()], ..Default::default() }).unwrap();
            ["11", "12"].map(|code| {
                let id = work(c, Podcast, "podcastindex", code, Some(Running), None);
                c.execute("INSERT INTO work_code (work_id, source, code) VALUES (?1, 'itunes', ?2)", params![id, format!("70{code}")]).unwrap();
                id
            })
        });
        // The other one is not recorded: asking for it would panic.
        run(&conn, d.path(), &vault, &cat, &Recorded::new(&[("https://itunes.apple.com/lookup?id=7011&entity=podcastEpisode&limit=200&country=BR&lang=en_us", 429, Some("not-json-example.html"))]));
        assert_eq!(ids.map(|id| stamps(&conn, id).1), [None, None], "both wait for another day");
        assert!(ids.iter().all(|id| stamps(&conn, *id).0.is_some()));
        let calls: i64 = sql(&conn, |c| c.query_row("SELECT calls FROM source_status WHERE source = 'itunes'", [], |r| r.get(0)).unwrap());
        assert_eq!(calls, 1, "a call that is not made does not count toward the cap of the day");
    }

    #[test]
    fn a_finished_series_that_ended_is_looked_at_every_week_where_a_list_of_changes_spares_the_call() {
        let (_d, conn, _v, _c) = setup();
        let week = Some(Duration::days(8));
        let ids = sql(&conn, |c| {
            let ids = [work(c, Series, "tvmaze", "1", Some(Ended), week), work(c, Series, "tvmaze", "2", Some(Ended), week), work(c, Series, "wikipedia", "3", Some(Ended), week), work(c, Movie, "tmdb", "movie/4", Some(Ended), week)];
            c.execute("UPDATE work SET status = 'finished' WHERE id <> ?1", [ids[1]]).unwrap();
            ids
        });
        let due: Vec<i64> = sql(&conn, |c| due(c, now(), true).unwrap()).into_iter().map(|d| d.work_id).collect();
        assert_eq!(due, [ids[0]]);
    }

    #[test]
    fn sequels_are_looked_for_once_a_week_and_never_with_kitsu_off() {
        let (_d, conn, vault, _c) = setup();
        sql(&conn, |c| {
            for code in ["anime/1376", "anime/7442"] {
                let id = work(c, Anime, "kitsu", code, Some(Ended), Some(Duration::days(1)));
                c.execute("UPDATE work SET status = 'finished', added_on = '2017-01-01' WHERE id = ?1", [id]).unwrap();
            }
        });
        let url = "https://kitsu.app/api/edge/anime?filter%5Bid%5D=1376,7442&page%5Blimit%5D=20&include=mediaRelationships.destination&fields%5BmediaRelationships%5D=role,destination";
        let rec = Recorded::new(&[(url, 200, Some("kitsu-sequels.json"))]);
        let none = Recorded::new(&[]); // panics on any call
        let look = |f: &dyn Fetch, at| {
            let mut told = 0;
            look_for_sequels(&conn, f, &vault, at, || told += 1).unwrap();
            told
        };
        sql(&conn, |c| crate::settings::save(c, &crate::settings::Settings { sources_off: vec!["kitsu".into()], ..Default::default() }).unwrap());
        assert_eq!(look(&none, now()), 0);
        sql(&conn, |c| crate::settings::save(c, &Default::default()).unwrap());
        assert_eq!(look(&rec, now()), 1);
        assert_eq!(sql(&conn, |c| news::list(c, now().date()).unwrap()).into_iter().map(|n| n.found.unwrap().title).collect::<Vec<_>>(), ["Attack on Titan Season 2"]);
        assert_eq!(look(&none, now() + Duration::days(6)), 0);
        assert_eq!(look(&rec, now() + Duration::days(7)), 0, "the same sequel is not told twice");
    }
}
