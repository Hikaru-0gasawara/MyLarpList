//! Sync: brings one work up to date from its Sources, never touching what the person recorded.
//! Three steps, like an add: plan with the list locked, fetch with no lock, write with the list locked.
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension};

use crate::catalog::{self, CatalogDef, Catalogs};
use crate::covers;
use crate::found::Release;
use crate::net::Fetch;
use crate::settings::Settings;
use crate::sources::order::{self, AddPlan, Fetched};
use crate::sources::{KeyKind, SourceError, SOURCES};
use crate::vault::Vault;
use crate::works::{self, MediaType, Status};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("This work was made by hand, so it has nothing to sync.")]
    HandMade,
    #[error("{0} is off. Turn it on in Settings › Sources to sync this work.")]
    Off(&'static str),
    #[error("{0} needs its key. Add it in Settings › Sources.")]
    NoKey(&'static str),
    /// Deleted since the plan: the check at open passes over it in silence.
    #[error("This work is not in your list any more.")]
    Gone,
    #[error("{0}")]
    Source(#[from] SourceError),
}

impl From<rusqlite::Error> for SyncError {
    fn from(e: rusqlite::Error) -> Self {
        SyncError::Source(e.into())
    }
}

/// What a Sync asks. Holds keys: never serialized.
pub struct SyncPlan {
    pub work_id: i64,
    pub plan: AddPlan,
    /// The work has no cover, or its `src-…` file is gone.
    pub need_cover: bool,
    /// Its cover came from Wikipedia: one from another Source takes its place.
    small_cover: bool,
    /// As the list had it: a key saved during the calls changes it, and then the work stays due.
    checked_at: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Synced {
    /// What changed, in one sentence.
    pub said: String,
    /// The release, the latest or the total changed.
    pub changed: bool,
}

/// What the sentence compares.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub release: Option<Release>,
    pub latest: Option<String>,
    pub total: Option<u32>,
}

/// A cover is missing when there is none, or when its `src-…` file is gone (after restoring a copy). An `own-…` one never is.
pub(crate) fn missing(data_dir: &Path, cover: Option<&str>) -> bool {
    cover.is_none_or(|c| c.starts_with("src-") && !data_dir.join("covers").join(c).is_file())
}

/// The work's Source and its code there, asked the same way an add asks: the base, then who fills gaps, every call counted.
/// `catalog` is what `plan_catalog` answered for the work's type (see `works::media_type_of`), worked out with no list lock.
/// The Catalog is the base when it is downloaded, or when the Source only exists as a Catalog. The Sources in `busy` complete nothing.
pub fn plan_sync(conn: &Connection, vault: &dyn Vault, settings: &Settings, catalog: Option<&'static CatalogDef>, data_dir: &Path, work_id: i64, today: NaiveDate, busy: &[&str]) -> Result<SyncPlan, SyncError> {
    let (kind, source, cover, checked_at, small_cover): (String, Option<String>, Option<String>, Option<String>, bool) =
        conn.query_row("SELECT media_type, source, cover, checked_at, cover_small FROM work WHERE id = ?1", [work_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?.ok_or(SyncError::Gone)?;
    let t: MediaType = works::from_text(kind)?;
    let source = source.ok_or(SyncError::HandMade)?;
    let code: String = conn.query_row("SELECT code FROM work_code WHERE work_id = ?1 AND source = ?2", params![work_id, source], |r| r.get(0)).optional()?.ok_or(SyncError::HandMade)?;
    if let Some(def) = SOURCES.iter().find(|d| d.id == source) {
        if settings.sources_off.iter().any(|o| o == def.id) {
            return Err(SyncError::Off(def.name));
        }
        // An unreadable vault counts as no key, as everywhere else.
        if def.key == KeyKind::Key && vault.get(def.id).ok().flatten().is_none() {
            return Err(SyncError::NoKey(def.name));
        }
    }
    // An answer worked out for another type would attach the wrong Catalog.
    let catalog = catalog.filter(|c| catalog::for_type(t).is_some_and(|own| own.id == c.id));
    let mut plan = order::plan_fetch(conn, vault, settings, catalog, t, &source, &code, None, today, busy)?;
    // Without its Catalog on disk, a manami work is still asked for by its Kitsu and MyAnimeList codes.
    plan.known = conn.prepare("SELECT source, code FROM work_code WHERE work_id = ?1 AND source <> ?2")?.query_map(params![work_id, source], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(SyncPlan { work_id, plan, need_cover: missing(data_dir, cover.as_deref()), small_cover, checked_at })
}

/// The calls of a Sync. Needs no lock.
pub fn run_sync(f: &dyn Fetch, catalogs: &Catalogs, p: &SyncPlan) -> Fetched {
    order::run_fetch(f, catalogs, &p.plan, |from| p.need_cover || p.small_cover && !order::small(from))
}

fn snapshot(conn: &Connection, id: i64) -> rusqlite::Result<Option<(MediaType, Status, Option<String>, Snapshot)>> {
    conn.query_row("SELECT media_type, status, cover, release, latest, total FROM work WHERE id = ?1", [id], |r| {
        let release = r.get::<_, Option<String>>(3)?.map(works::from_text).transpose()?;
        Ok((works::from_text(r.get(0)?)?, works::from_text(r.get(1)?)?, r.get(2)?, Snapshot { release, latest: r.get(4)?, total: r.get(5)? }))
    })
    .optional()
}

/// Marks refused keys, then writes what came back in one transaction, reading the work as it is now.
/// A work deleted since the plan is `Gone`, even when its id was given to another work since.
/// A finished work that comes back (Ended → Running or Upcoming) or whose total grows gets a line in "New for you".
/// It counts as checked only when nothing is left to ask again (see `Fetched::later`), and otherwise as never checked but fetched today (see `check::due`).
pub fn finish_sync(conn: &mut Connection, data_dir: &Path, p: &SyncPlan, fetched: Fetched, now: NaiveDateTime) -> Result<Synced, SyncError> {
    // Read before the failures are used up: the sections of a Source that failed, or was not asked, are kept.
    let answered: Vec<&str> = p.plan.sources().into_iter().filter(|s| !fetched.skipped.contains(s) && !fetched.failed.iter().any(|(def, _)| def.id == *s)).collect();
    for (def, e) in fetched.failed {
        // Only a refused key is written; the Sync goes on without this Source.
        let _ = order::failure(conn, def, e, now);
    }
    let tx = conn.transaction()?;
    // SQLite gives a deleted id to the next work: the work is the one that still owns the code it was planned with.
    let owner: Option<i64> = tx.query_row("SELECT work_id FROM work_code WHERE source = ?1 AND code = ?2", params![p.plan.source().id, p.plan.code()], |r| r.get(0)).optional()?;
    let Some((t, status, cover, before)) = snapshot(&tx, p.work_id)?.filter(|_| owner == Some(p.work_id)) else { return Err(SyncError::Gone) };
    let d = match fetched.details {
        Ok(d) => d,
        Err(e) => {
            let e = order::failure(&tx, p.plan.source(), e, now);
            tx.commit()?;
            return Err(e.into());
        }
    };
    // The person may have chosen a cover since the plan: only a cover still missing, or still small, is replaced.
    let still_small: bool = tx.query_row("SELECT cover_small FROM work WHERE id = ?1", [p.work_id], |r| r.get(0))?;
    let small = order::small(fetched.cover_from);
    let saved = fetched.cover.filter(|_| missing(data_dir, cover.as_deref()) || still_small && !small).and_then(|(bytes, ext)| covers::save_source_cover(data_dir, p.work_id, &bytes, ext, now).ok());
    let written = (|| {
        works::refresh_from_source(&tx, p.work_id, &d, saved.as_deref(), now, &answered)?;
        if saved.is_some() {
            works::set_cover_small(&tx, p.work_id, small)?;
        }
        let checked = (!fetched.later).then(|| now.format(works::STAMP).to_string());
        tx.execute("UPDATE work SET checked_at = ?1 WHERE id = ?2 AND checked_at IS ?3", params![checked, p.work_id, p.checked_at])?;
        let (.., after) = snapshot(&tx, p.work_id)?.ok_or(SyncError::Gone)?;
        let said = sentence(t, &before, &after, saved.is_some());
        let came_back = before.release == Some(Release::Ended) && matches!(after.release, Some(Release::Running | Release::Upcoming));
        let grew = t.comes_out() && matches!((before.total, after.total), (Some(b), Some(a)) if a > b);
        if status == Status::Finished && (came_back || grew) {
            tx.execute("INSERT INTO news (work_id, said, found_on) VALUES (?1, ?2, ?3)", params![p.work_id, said, now.date().to_string()])?;
        }
        Ok::<_, SyncError>(Synced { said, changed: before != after })
    })();
    let done = written.and_then(|synced| {
        tx.commit()?;
        Ok(synced)
    });
    // The file of the cover that lost: the new one when nothing was written, else the old one.
    let lost = if done.is_err() { saved } else { cover.filter(|old| saved.as_ref().is_some_and(|new| new != old)) };
    if let Some(name) = lost {
        covers::remove(data_dir, &name);
    }
    done
}

/// 1,131: the separator the screen uses.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How many new, when the latest grew: `Some(None)` when it grew but cannot be counted (a chapter like "12.5").
/// A latest first known, or one that went back, is not growth.
fn growth(before: Option<&str>, after: Option<&str>) -> Option<Option<u64>> {
    let (b, a) = (before?.trim(), after?.trim());
    let number = |s: &str| s.parse::<f64>().ok().filter(|x| x.is_finite());
    if number(a)? <= number(b)? {
        return None;
    }
    Some(a.parse::<u64>().ok().zip(b.parse::<u64>().ok()).map(|(a, b)| a - b))
}

/// What changed, in one sentence: new episodes or chapters, the release, the total, then the cover. "Nothing new" when nothing did.
pub fn sentence(t: MediaType, before: &Snapshot, after: &Snapshot, cover_came: bool) -> String {
    let aired = matches!(t, MediaType::Series | MediaType::Anime | MediaType::Podcast);
    let mut parts = vec![];
    let grew = growth(before.latest.as_deref(), after.latest.as_deref());
    if let Some(n) = grew {
        let latest = after.latest.as_deref().unwrap_or_default().trim();
        let shown = latest.parse::<u64>().map_or_else(|_| latest.to_owned(), grouped);
        parts.push(match (aired, n) {
            (true, Some(1)) => "1 new episode".to_owned(),
            (true, Some(n)) => format!("{} new episodes", grouped(n)),
            (true, None) => "New episodes".to_owned(),
            (false, Some(1)) => format!("1 new chapter, latest is {shown}"),
            (false, Some(n)) => format!("{} new chapters, latest is {shown}", grouped(n)),
            (false, None) => format!("New chapters, latest is {shown}"),
        });
    }
    if before.release != after.release {
        if let Some(r) = after.release {
            parts.push(format!(
                "Status: {}",
                match (r, aired) {
                    (Release::Upcoming, _) => "not out yet",
                    (Release::Running, true) => "airing",
                    (Release::Running, false) if t == MediaType::Game => "in early access",
                    (Release::Ended, false) if !matches!(t, MediaType::Manga | MediaType::Comic | MediaType::Book) => "out",
                    (Release::Running, false) => "publishing",
                    (Release::Ended, true) => "finished airing",
                    (Release::Ended, false) => "finished",
                }
            ));
        }
    }
    // A new episode or chapter says enough: the new total is not named with it.
    if let Some(n) = after.total.filter(|n| t.comes_out() && grew.is_none() && before.total != Some(*n)) {
        parts.push(format!("Now {} in total", grouped(n.into())));
    }
    if cover_came {
        parts.push("Cover added".to_owned());
    }
    // Every part starts with a capital or a digit, so the sentence does too.
    if parts.is_empty() { "Nothing new".to_owned() } else { parts.join("; ") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::Details;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::MediaType::*;

    const TMDB_KEY: &str = "0123456789abcdef0123456789abcdef";
    const TVMAZE_SHOW: &str = "https://api.tvmaze.com/shows/169?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_RUNNING: &str = "https://api.tvmaze.com/shows/9101?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_TBD: &str = "https://api.tvmaze.com/shows/9102?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_COVER: &str = "https://static.tvmaze.com/uploads/images/original_untouched/501/1253519.jpg";
    const TMDB_FIND: &str = "https://api.themoviedb.org/3/find/tt0903747?external_source=imdb_id&api_key=";
    const TMDB_TV: &str = "https://api.themoviedb.org/3/tv/1396?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
    const TMDB_MOVIE: &str = "https://api.themoviedb.org/3/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
    const TMDB_MOVIE_COVER: &str = "https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg";

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    fn now() -> NaiveDateTime {
        today().and_hms_opt(10, 0, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection, MemoryVault, Catalogs) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        let cat = Catalogs::new(dir.path().join("catalogs"));
        cat.make_downloads().unwrap();
        (dir, conn, MemoryVault::default(), cat)
    }

    fn change(conn: &Connection, f: impl FnOnce(&mut Settings)) {
        let mut s = crate::settings::load(conn).unwrap();
        f(&mut s);
        crate::settings::save(conn, &s).unwrap();
    }

    /// Adds a work the way the add command does, today.
    fn add(conn: &mut Connection, dir: &Path, vault: &MemoryVault, cat: &Catalogs, rec: &Recorded, t: MediaType, source: &str, code: &str) -> i64 {
        let s = crate::settings::load(conn).unwrap();
        let plan = order::plan_add(conn, vault, &s, order::plan_catalog(&s, cat, t), t, source, code, today()).unwrap();
        let fetched = order::run_add(rec, cat, &plan);
        let gathered = order::gather(conn, &plan, fetched, now()).unwrap();
        order::save(conn, dir, gathered, now()).unwrap().id
    }

    fn breaking_bad(conn: &mut Connection, dir: &Path, vault: &MemoryVault, cat: &Catalogs) -> i64 {
        add(conn, dir, vault, cat, &Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]), Series, "tvmaze", "169")
    }

    /// The steps of a Sync, as the command runs them: the work's type and its Catalog first.
    fn plan(conn: &Connection, dir: &Path, vault: &MemoryVault, cat: &Catalogs, id: i64) -> Result<SyncPlan, SyncError> {
        let s = crate::settings::load(conn).unwrap();
        let catalog = works::media_type_of(conn, id).unwrap().and_then(|t| order::plan_catalog(&s, cat, t));
        plan_sync(conn, vault, &s, catalog, dir, id, today(), &[])
    }

    fn sync(conn: &mut Connection, dir: &Path, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch, id: i64) -> Result<Synced, SyncError> {
        let p = plan(conn, dir, vault, cat, id)?;
        let fetched = run_sync(f, cat, &p);
        finish_sync(conn, dir, &p, fetched, now())
    }

    fn codes_of(conn: &Connection, id: i64) -> Vec<(String, String)> {
        conn.prepare("SELECT source, code FROM work_code WHERE work_id = ?1 ORDER BY source").unwrap().query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap()
    }

    fn covers(dir: &Path) -> Vec<String> {
        match std::fs::read_dir(dir.join("covers")) {
            Ok(r) => r.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(),
            Err(_) => vec![],
        }
    }

    fn news(conn: &Connection, id: i64) -> Vec<(String, String)> {
        conn.prepare("SELECT said, found_on FROM news WHERE work_id = ?1 ORDER BY id").unwrap().query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap()
    }

    fn calls(conn: &Connection, source: &str) -> i64 {
        conn.query_row("SELECT coalesce(max(calls), 0) FROM source_status WHERE source = ?1", [source], |r| r.get(0)).unwrap()
    }

    #[test]
    fn sync_refreshes_release_latest_total_ratings_and_fetched_at_and_never_the_persons_fields() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let at = now() - chrono::Duration::hours(1);
        works::set_score(&mut conn, id, Some(90), at).unwrap();
        works::set_review(&mut conn, id, "Mine.", at).unwrap();
        works::set_progress(&mut conn, id, 30, at).unwrap();
        let edit = works::WorkEdit { title: "Breaking Bad".into(), year: Some(2008), creator: "Vince Gilligan".into(), synopsis: "Mine too.".into(), topics: vec!["Crime".into(), "Mine".into()] };
        works::edit(&mut conn, id, &edit, at).unwrap();
        works::set_tags(&mut conn, id, &["Rewatch".into()], at).unwrap();
        let shelf = crate::collections::create(&conn, "Favourites", "", at).unwrap();
        crate::collections::add(&conn, shelf, id).unwrap();
        // What the Source said a while ago.
        conn.execute(
            "UPDATE work SET release = 'running', latest = '60', latest_from = 'tmdb', latest_on = '2026-01-01', total = NULL, fetched_at = '2026-01-01 00:00:00', checked_at = '2026-01-01 00:00:00' WHERE id = ?1",
            [id],
        )
        .unwrap();
        conn.execute("UPDATE external_rating SET shown = '1.0/10', value = 1, fetched_on = '2026-01-01' WHERE work_id = ?1", [id]).unwrap();
        let before = works::get(&conn, id).unwrap();
        let card = |conn: &Connection| works::list(conn).unwrap().into_iter().find(|c| c.id == id).unwrap();
        let changed_at = card(&conn).changed_at;

        // The cover is there, so it is not asked for: Recorded panics on any other address.
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json"))]);
        let synced = sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!(synced, Synced { said: "2 new episodes; Status: finished airing".into(), changed: true });

        let w = works::get(&conn, id).unwrap();
        assert_eq!((w.release, w.latest.as_deref(), w.total), (Some(Release::Ended), Some("62"), Some(62)));
        let (from, on): (String, String) = conn.query_row("SELECT latest_from, latest_on FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((from.as_str(), on.as_str()), ("tvmaze", "2026-12-08"));
        assert_eq!(w.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.fetched_on)).collect::<Vec<_>>(), [("tvmaze", "9.2/10", today())]);
        let stamps: (String, String) = conn.query_row("SELECT fetched_at, checked_at FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(stamps, ("2026-12-08 10:00:00".to_string(), "2026-12-08 10:00:00".to_string()));
        // Everything the person recorded is as it was.
        assert_eq!((w.score, w.review.as_str(), w.status, w.synopsis.as_str()), (before.score, before.review.as_str(), before.status, "Mine too."));
        assert_eq!((w.passes, w.topics, w.tags, w.cover), (before.passes, before.topics, before.tags, before.cover));
        assert_eq!(crate::collections::get(&conn, shelf).unwrap().work_ids, [id]);
        assert_eq!(card(&conn).changed_at, changed_at, "a Sync is not something the person did");
        assert!(news(&conn, id).is_empty(), "the work is in progress");
    }

    #[test]
    fn sync_fills_empty_text_fields_and_keeps_filled_ones() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        conn.execute("UPDATE work SET title = 'My title', original_title = ' ', year = NULL, creator = ' ', synopsis = 'My synopsis.' WHERE id = ?1", [id]).unwrap();
        // TVmaze has no original title: TMDB fills it.
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TMDB_FIND, 200, Some("tmdb-find-tv.json")), (TMDB_TV, 200, Some("tmdb-tv-details-pt.json"))]);
        sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        let w = works::get(&conn, id).unwrap();
        assert_eq!((w.title.as_str(), w.original_title.as_deref(), w.year, w.creator.as_str(), w.synopsis.as_str()), ("My title", Some("Breaking Bad"), Some(2008), "Vince Gilligan", "My synopsis."));
        // Filled ones stay, even when the Source says something else.
        conn.execute("UPDATE work SET original_title = 'Mine', year = 1999, creator = 'Someone' WHERE id = ?1", [id]).unwrap();
        sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        let w = works::get(&conn, id).unwrap();
        assert_eq!((w.original_title.as_deref(), w.year, w.creator.as_str()), (Some("Mine"), Some(1999), "Someone"));
    }

    #[test]
    fn a_total_below_the_progress_is_not_taken() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        works::set_total(&mut conn, id, Some(100), now()).unwrap();
        works::set_progress(&mut conn, id, 70, now()).unwrap();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json"))]);
        let synced = sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!((works::get(&conn, id).unwrap().total, synced.said.as_str()), (Some(100), "Nothing new"));
        // At or above the progress, it is taken.
        works::set_progress(&mut conn, id, 62, now()).unwrap();
        let synced = sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!((works::get(&conn, id).unwrap().total, synced.said.as_str()), (Some(62), "Now 62 in total"));
    }

    #[test]
    fn a_code_another_work_owns_is_skipped() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        assert_eq!(codes_of(&conn, id), [("imdb".to_string(), "tt0903747".to_string()), ("tvmaze".to_string(), "169".to_string())]);
        // Another work already has the TMDB code, and this one lost its IMDb code.
        let other = Details { title: "Other".into(), ..order::empty("tmdb", "tv/1396", Series) };
        let works::Created::New(other) = works::create_from_source(&mut conn, &other, now()).unwrap() else { panic!() };
        conn.execute("DELETE FROM work_code WHERE work_id = ?1 AND source = 'imdb'", [id]).unwrap();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TMDB_FIND, 200, Some("tmdb-find-tv.json")), (TMDB_TV, 200, Some("tmdb-tv-details-pt.json"))]);
        sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!(codes_of(&conn, id), [("imdb".to_string(), "tt0903747".to_string()), ("tvmaze".to_string(), "169".to_string())]);
        assert_eq!(codes_of(&conn, other), [("tmdb".to_string(), "tv/1396".to_string())]);
        // The rest of the Sync is written.
        let w = works::get(&conn, id).unwrap();
        assert_eq!(w.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["tvmaze", "tmdb"]);
    }

    #[test]
    fn a_manami_work_still_syncs_by_its_other_codes_once_the_catalog_is_gone() {
        // Added while the manami Catalog was on disk; it is not any more.
        let (d, mut conn, vault, cat) = setup();
        let codes = vec![("kitsu".to_string(), "anime/94".to_string()), ("myanimelist".to_string(), "anime/94".to_string())];
        let added = Details { title: "Anime".into(), release: Some(Release::Running), codes, ..order::empty("manami", "7", Anime) };
        let works::Created::New(id) = works::create_from_source(&mut conn, &added, now()).unwrap() else { panic!() };
        works::set_cover(&mut conn, id, Some("own-1-1.png"), now()).unwrap();
        // MyAnimeList has no key: only Kitsu is asked, by its code. Recorded panics on any other address.
        let rec = Recorded::new(&[("https://kitsu.app/api/edge/anime/94?include=categories,mappings", 200, Some("kitsu-anime-finished-hand.json"))]);
        let synced = sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!(synced, Synced { said: "Status: finished airing; Now 26 in total".into(), changed: true });
        let w = works::get(&conn, id).unwrap();
        assert_eq!((w.release, w.total), (Some(Release::Ended), Some(26)));
        assert_eq!(calls(&conn, "kitsu"), 1);
    }

    #[test]
    fn a_work_deleted_during_the_check_is_left_alone() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        // No cover, so one is fetched; TMDB brings a code and a rating.
        let old = works::set_cover(&mut conn, id, None, now()).unwrap().unwrap();
        crate::covers::remove(d.path(), &old);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
            (TMDB_FIND, 200, Some("tmdb-find-tv.json")),
            (TMDB_TV, 200, Some("tmdb-tv-details-pt.json")),
        ]);
        let p = plan(&conn, d.path(), &vault, &cat, id).unwrap();
        assert!(p.need_cover);
        let fetched = run_sync(&rec, &cat, &p);
        // TVmaze brought a cast, and none of it is written.
        assert!(fetched.details.as_ref().unwrap().extras.iter().any(|(_, e)| e.kind() == "cast"));
        works::delete(&mut conn, id).unwrap();
        assert!(matches!(finish_sync(&mut conn, d.path(), &p, fetched, now()), Err(SyncError::Gone)));
        assert!(covers(d.path()).is_empty());
        for table in ["work", "work_code", "external_rating", "news", "work_extra"] {
            let n: i64 = conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap();
            assert_eq!(n, 0, "{table}");
        }
        assert_eq!(SyncError::Gone.to_string(), "This work is not in your list any more.");
    }

    #[test]
    fn a_sync_never_writes_into_a_new_work_that_took_the_deleted_ones_id() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let p = plan(&conn, d.path(), &vault, &cat, id).unwrap();
        let fetched = run_sync(&Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json"))]), &cat, &p);
        works::delete(&mut conn, id).unwrap();
        let other = Details { title: "Other".into(), release: Some(Release::Ended), total: Some(3), ..order::empty("tvmaze", "9101", Series) };
        let works::Created::New(reused) = works::create_from_source(&mut conn, &other, now()).unwrap() else { panic!() };
        works::set_status(&mut conn, reused, Status::Finished, now()).unwrap();
        assert_eq!(reused, id, "SQLite gave the deleted id to the new work");
        assert!(matches!(finish_sync(&mut conn, d.path(), &p, fetched, now()), Err(SyncError::Gone)));
        let w = works::get(&conn, reused).unwrap();
        assert_eq!(codes_of(&conn, reused), [("tvmaze".to_string(), "9101".to_string())]);
        assert_eq!((w.title.as_str(), w.release, w.latest, w.total, w.ratings.len()), ("Other", Some(Release::Ended), None, Some(3), 0));
        assert!(news(&conn, reused).is_empty());
    }

    #[test]
    fn a_deleted_work_is_gone_even_when_its_source_failed() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let p = plan(&conn, d.path(), &vault, &cat, id).unwrap();
        let fetched = run_sync(&Recorded::new(&[(TVMAZE_SHOW, 500, Some("not-json-example.html"))]), &cat, &p);
        works::delete(&mut conn, id).unwrap();
        assert!(matches!(finish_sync(&mut conn, d.path(), &p, fetched, now()), Err(SyncError::Gone)));
        // The same failure for a work still listed is said.
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let e = sync(&mut conn, d.path(), &vault, &cat, &Recorded::new(&[(TVMAZE_SHOW, 500, Some("not-json-example.html"))]), id).unwrap_err();
        assert_eq!(e.to_string(), "The site answered with an error (status 500). Try again later.");
    }

    #[test]
    fn a_missing_source_cover_comes_back_and_an_own_cover_stays() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let old = works::get(&conn, id).unwrap().cover.unwrap();
        // As after restoring a copy: the work names a `src-…` file that is not there.
        std::fs::remove_file(d.path().join("covers").join(&old)).unwrap();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]);
        sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        let cover = works::get(&conn, id).unwrap().cover.unwrap();
        assert!(cover.starts_with(&format!("src-{id}-")), "{cover}");
        assert_eq!(covers(d.path()), [cover], "the file is back");
        // An own cover is never replaced, even when its file is gone.
        works::set_cover(&mut conn, id, Some("own-1-1.png"), now()).unwrap();
        let no_cover = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json"))]);
        sync(&mut conn, d.path(), &vault, &cat, &no_cover, id).unwrap();
        assert_eq!(works::get(&conn, id).unwrap().cover.as_deref(), Some("own-1-1.png"));
    }

    #[test]
    fn a_better_synopsis_and_cover_take_the_place_of_what_a_source_gave_and_never_of_the_persons() {
        let (d, mut conn, vault, cat) = setup();
        let id = breaking_bad(&mut conn, d.path(), &vault, &cat);
        let old = works::get(&conn, id).unwrap();
        // A Sync that brings a text over the one of the add, and a cover from this Source.
        let mut minute = 0;
        let mut bring = |conn: &mut Connection, synopsis: &str, cover_from: &'static str| {
            minute += 1;
            let p = plan(conn, d.path(), &vault, &cat, id).unwrap();
            let article = (synopsis == "A better text.").then(|| "https://en.wikipedia.org/wiki/Show".to_string());
            let details = Details { title: "Show".into(), synopsis: synopsis.into(), older: vec![old.synopsis.clone()], article, ..order::empty("tvmaze", "169", Series) };
            let cover = Some((std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/net/image-example.png")).unwrap(), "png"));
            finish_sync(conn, d.path(), &p, Fetched { details: Ok(details), later: false, failed: vec![], skipped: vec![], cover, cover_from }, now() + chrono::Duration::minutes(minute)).unwrap();
            works::get(conn, id).unwrap()
        };
        let first = bring(&mut conn, "A better text.", "tvmaze");
        assert_eq!((first.synopsis.as_str(), &first.cover), ("A better text.", &old.cover), "a cover that is there stays");
        // The cover is a small one from Wikipedia: another Source replaces it, once, and its file goes.
        works::set_cover_small(&conn, id, true).unwrap();
        let small = bring(&mut conn, "Another text.", "wikipedia");
        assert_eq!((small.cover, small.synopsis.as_str(), small.article), (old.cover.clone(), "Another text.", None), "no one wrote the one from Wikipedia here");
        let large = bring(&mut conn, "A third text.", "tmdb");
        assert_eq!(large.synopsis, "Another text.", "it is no longer the text of the add");
        assert!(large.cover != old.cover && covers(d.path()) == [large.cover.clone().unwrap()]);
        assert_eq!(bring(&mut conn, "", "tmdb").cover, large.cover);
        // What the person wrote or chose stays.
        works::set_cover_small(&conn, id, true).unwrap();
        works::set_cover(&mut conn, id, Some("own-1-1.png"), now()).unwrap();
        works::edit(&mut conn, id, &works::WorkEdit { title: "Show".into(), year: None, creator: String::new(), synopsis: "Mine.".into(), topics: vec![] }, now()).unwrap();
        let mine = bring(&mut conn, "A better text.", "tmdb");
        assert_eq!((mine.synopsis.as_str(), mine.cover.as_deref()), ("Mine.", Some("own-1-1.png")));
        assert_eq!((first.article.as_deref(), mine.article), (Some("https://en.wikipedia.org/wiki/Show"), None), "the link goes with the text");
    }

    #[test]
    fn sync_of_a_work_whose_source_is_off_calls_nothing_and_says_so() {
        let (d, mut conn, vault, cat) = setup();
        let none = Recorded::new(&[]); // panics on any call
        let series = breaking_bad(&mut conn, d.path(), &vault, &cat);
        change(&conn, |s| s.sources_off = vec!["tvmaze".into()]);
        let e = sync(&mut conn, d.path(), &vault, &cat, &none, series).unwrap_err();
        assert_eq!(e.to_string(), "TVmaze is off. Turn it on in Settings › Sources to sync this work.");
        assert_eq!(calls(&conn, "tvmaze"), 1, "only the add's call, made today");
        // A Source whose key was removed.
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_MOVIE, 200, Some("tmdb-movie-details.json")), (TMDB_MOVIE_COVER, 200, Some("image-example.png"))]);
        let movie = add(&mut conn, d.path(), &vault, &cat, &rec, Movie, "tmdb", "movie/603");
        vault.remove("tmdb").unwrap();
        let e = sync(&mut conn, d.path(), &vault, &cat, &none, movie).unwrap_err();
        assert_eq!(e.to_string(), "TMDB needs its key. Add it in Settings › Sources.");
        assert_eq!(calls(&conn, "tmdb"), 1);
        // A work made by hand.
        let new = works::NewWork { media_type: Movie, title: "Mine".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let hand = works::create(&mut conn, &new, now()).unwrap();
        let e = sync(&mut conn, d.path(), &vault, &cat, &none, hand).unwrap_err();
        assert_eq!(e.to_string(), "This work was made by hand, so it has nothing to sync.");
        // A work deleted before the plan.
        assert!(matches!(sync(&mut conn, d.path(), &vault, &cat, &none, 999), Err(SyncError::Gone)));
    }

    fn snap(release: Option<Release>, latest: Option<&str>, total: Option<u32>) -> Snapshot {
        Snapshot { release, latest: latest.map(str::to_owned), total }
    }

    #[test]
    fn the_sentence_names_each_change() {
        use Release::*;
        let cases: [(MediaType, Snapshot, Snapshot, &str); 21] = [
            (Manga, snap(Some(Running), Some("1129"), None), snap(Some(Running), Some("1131"), None), "2 new chapters, latest is 1,131"),
            (Manga, snap(Some(Running), Some("1130"), None), snap(Some(Running), Some("1131"), None), "1 new chapter, latest is 1,131"),
            (Manga, snap(Some(Running), Some("12"), None), snap(Some(Running), Some("12.5"), None), "New chapters, latest is 12.5"),
            (Series, snap(Some(Running), Some("10"), Some(12)), snap(Some(Ended), Some("10"), Some(12)), "Status: finished airing"),
            (Series, snap(Some(Running), Some("9"), Some(12)), snap(Some(Ended), Some("12"), Some(12)), "3 new episodes; Status: finished airing"),
            (Anime, snap(Some(Running), Some("11"), Some(12)), snap(Some(Running), Some("12"), Some(12)), "1 new episode"),
            (Series, snap(Some(Running), Some("10"), Some(12)), snap(Some(Running), Some("10"), Some(24)), "Now 24 in total"),
            // A new episode says enough: the new total is not named.
            (Series, snap(Some(Running), Some("10"), Some(12)), snap(Some(Running), Some("11"), Some(24)), "1 new episode"),
            (Series, snap(Some(Running), Some("10"), Some(12)), snap(Some(Running), Some("10"), Some(12)), "Nothing new"),
            (Series, snap(Some(Ended), None, None), snap(Some(Upcoming), None, None), "Status: not out yet"),
            (Manga, snap(Some(Upcoming), None, None), snap(Some(Running), None, None), "Status: publishing"),
            (Book, snap(Some(Running), None, None), snap(Some(Ended), None, None), "Status: finished"),
            (Anime, snap(None, None, None), snap(Some(Running), None, Some(1200)), "Status: airing; Now 1,200 in total"),
            (Podcast, snap(None, Some("2100"), Some(2100)), snap(None, Some("2103"), Some(2103)), "3 new episodes"),
            (Podcast, snap(None, None, None), snap(Some(Ended), None, None), "Status: finished airing"),
            (Game, snap(Some(Upcoming), None, None), snap(Some(Running), None, None), "Status: in early access"),
            (Game, snap(Some(Running), None, None), snap(Some(Ended), None, None), "Status: out"),
            (Comic, snap(Some(Running), None, Some(50)), snap(Some(Running), None, Some(52)), "Now 52 in total"),
            // Hours and pages do not come out one by one.
            (Game, snap(Some(Ended), None, Some(40)), snap(Some(Ended), None, Some(45)), "Nothing new"),
            (Book, snap(None, None, Some(300)), snap(None, None, Some(320)), "Nothing new"),
            // A latest first known, or one that went back, is not news.
            (Manga, snap(Some(Running), None, None), snap(Some(Running), Some("50"), None), "Nothing new"),
        ];
        for (t, before, after, said) in cases {
            assert_eq!(sentence(t, &before, &after, false), said, "{t:?} {before:?} → {after:?}");
        }
        for (from, to) in [("50", "49"), ("50", "NaN"), ("50", "Chapter 51")] {
            assert_eq!(sentence(Manga, &snap(None, Some(from), None), &snap(None, Some(to), None), false), "Nothing new", "{from} → {to}");
        }
        let same = snap(Some(Running), Some("10"), Some(12));
        assert_eq!(sentence(Series, &same, &same, true), "Cover added");
        assert_eq!(sentence(Series, &same, &snap(Some(Running), Some("11"), Some(12)), true), "1 new episode; Cover added");
    }

    /// A work from TVmaze with an own cover (so no cover is fetched), its release and total as the Source said them before.
    fn tracked(conn: &mut Connection, code: &str, release: Release, total: u32, status: Status) -> i64 {
        let d = Details { title: "Show".into(), release: Some(release), total: Some(total), ..order::empty("tvmaze", code, Series) };
        let works::Created::New(id) = works::create_from_source(conn, &d, now()).unwrap() else { panic!() };
        works::set_cover(conn, id, Some("own-1-1.png"), now()).unwrap();
        works::set_status(conn, id, status, now()).unwrap();
        id
    }

    #[test]
    fn a_finished_book_keeps_its_pages_and_a_finished_series_gets_its_new_episodes() {
        for (t, source, kept) in [(MediaType::Book, "openlibrary", 412), (Series, "tvmaze", 416)] {
            let (_d, mut conn, ..) = setup();
            let mut d = Details { title: "Whole".into(), total: Some(412), ..order::empty(source, "1", t) };
            let works::Created::New(id) = works::create_from_source(&mut conn, &d, now()).unwrap() else { panic!() };
            works::set_status(&mut conn, id, Status::Finished, now()).unwrap();
            d.total = Some(416);
            let tx = conn.transaction().unwrap();
            works::refresh_from_source(&tx, id, &d, None, now(), &[]).unwrap();
            tx.commit().unwrap();
            assert_eq!(works::get(&conn, id).unwrap().total, Some(kept), "{t:?}");
        }
    }

    #[test]
    fn the_codes_saved_with_a_work_are_asked_too() {
        let (d, mut conn, vault, cat) = setup();
        let comic = Details { title: "Watchmen".into(), codes: vec![("comicvine".into(), "7001".into())], ..order::empty("gcd", "3172", MediaType::Comic) };
        let works::Created::New(id) = works::create_from_source(&mut conn, &comic, now()).unwrap() else { panic!() };
        works::set_cover(&mut conn, id, Some("own-1-1.png"), now()).unwrap();
        vault.set("comicvine", "example").unwrap();
        // Its key came after the work, and the GCD never gives its code.
        let gcd = |path: &str| format!("https://www.comics.org/api/v2/{path}format=json");
        let vine = |path: &str| format!("https://comicvine.gamespot.com/api/{path}&format=json&api_key=");
        let rec = Recorded::new(&[
            (&gcd("series/3172/?"), 200, Some("gcd-series-watchmen.json")),
            (&gcd("issues/?series=3172&variant_of=false&page_size=200&"), 200, Some("gcd-issues-watchmen.json")),
            (&gcd("issues/41815/?"), 200, Some("gcd-issue-watchmen.json")),
            (&vine("volume/4050-7001/?field_list=name,aliases,deck,description,publisher,start_year,count_of_issues,image,first_issue,issues,characters"), 200, Some("comicvine-volume-bare-hand.json")),
            (&vine("issues/?filter=volume%3A7001&sort=cover_date:asc&field_list=id,cover_date"), 404, Some("comicvine-issues-hand.json")),
        ]);
        sync(&mut conn, d.path(), &vault, &cat, &rec, id).unwrap();
        assert_eq!(works::get(&conn, id).unwrap().synopsis, "Only a deck.");
    }

    /// (kind, source, fetched_on) of the work's sections, by kind.
    fn sections(conn: &Connection, id: i64) -> Vec<[String; 3]> {
        conn.prepare("SELECT kind, source, fetched_on FROM work_extra WHERE work_id = ?1 ORDER BY kind").unwrap().query_map([id], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?])).unwrap().map(Result::unwrap).collect()
    }

    #[test]
    fn sync_replaces_the_sections_of_the_sources_that_answered_and_keeps_those_of_a_filler_that_failed() {
        use crate::found::{Extra, Fact, Offer, OfferKind, Person, Watch};
        let (d, mut conn, vault, cat) = setup();
        let id = tracked(&mut conn, "169", Release::Ended, 62, Status::InProgress);
        for (kind, source, json) in [
            ("cast", "tvmaze", r#"[{"name":"Old","role":"","photo":null}]"#),
            ("watch", "tmdb", r#"{"country":"BR","offers":[{"kind":"stream","name":"Netflix","logo":null}]}"#),
            ("trailer", "tmdb", r#"{"url":"https://www.youtube.com/watch?v=old","name":"Old"}"#),
            ("facts", "tmdb", r#"[{"key":"runtime","value":"47 min"}]"#),
        ] {
            conn.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, ?2, ?3, ?4, '2026-01-01')", params![id, kind, source, json]).unwrap();
        }
        vault.set("tmdb", TMDB_KEY).unwrap();
        let tmdb = SOURCES.iter().find(|s| s.id == "tmdb").unwrap();
        let facts = || ("tvmaze".to_string(), Extra::Facts(vec![Fact { key: "network".into(), value: "AMC".into() }]));
        // What the Sources brought, by hand: no call is made.
        let sync_with = |conn: &mut Connection, extras: Vec<(String, Extra)>, failed: Vec<(_, crate::net::NetError)>| {
            let p = plan(conn, d.path(), &vault, &cat, id).unwrap();
            assert_eq!(p.plan.sources(), ["tvmaze", "tmdb", "wikipedia"]);
            let details = Details { title: "Show".into(), extras, ..order::empty("tvmaze", "169", Series) };
            finish_sync(conn, d.path(), &p, Fetched { details: Ok(details), later: !failed.is_empty(), failed, skipped: vec![], cover: None, cover_from: "tvmaze" }, now()).unwrap();
        };
        let section = |kind: &str, source: &str, on: &str| [kind.to_string(), source.to_string(), on.to_string()];
        // TMDB is down; TVmaze answered with no cast, and with facts where TMDB's were.
        sync_with(&mut conn, vec![facts()], vec![(tmdb, crate::net::NetError::NoAnswer)]);
        assert_eq!(sections(&conn, id), [section("facts", "tvmaze", "2026-12-08"), section("trailer", "tmdb", "2026-01-01"), section("watch", "tmdb", "2026-01-01")]);
        // A crew of two from TMDB is not lost to the creator alone that TVmaze names, while TMDB is down.
        let crew = |names: &[&str]| Extra::Crew(names.iter().map(|n| Person { name: n.to_string(), role: "Writer".into(), photo: None }).collect());
        sync_with(&mut conn, vec![("tmdb".into(), crew(&["Vince Gilligan", "Peter Gould"]))], vec![]);
        sync_with(&mut conn, vec![("tvmaze".into(), crew(&["Vince Gilligan"]))], vec![(tmdb, crate::net::NetError::NoAnswer)]);
        assert_eq!(sections(&conn, id), [section("crew", "tmdb", "2026-12-08")]);
        // Once TMDB answers without one, TVmaze's is all there is.
        sync_with(&mut conn, vec![("tvmaze".into(), crew(&["Vince Gilligan"]))], vec![]);
        assert_eq!(sections(&conn, id), [section("crew", "tvmaze", "2026-12-08")]);
        conn.execute("DELETE FROM work_extra", []).unwrap();
        // TMDB answered, with a cast, where to watch and no trailer. TVmaze's empty cast counts as none, so TMDB's is kept.
        let watch = Extra::Watch(vec![Watch { country: "BR".into(), offers: vec![Offer { kind: OfferKind::Free, name: "Pluto TV".into(), logo: None }] }]);
        let cast = Extra::Cast(vec![Person { name: "Bryan Cranston".into(), role: "Walter White".into(), photo: None }]);
        let base = Details { extras: vec![facts(), ("tvmaze".into(), Extra::Cast(vec![]))], ..order::empty("tvmaze", "169", Series) };
        let more = Details { extras: vec![("tmdb".into(), cast), ("tmdb".into(), watch)], ..order::empty("tmdb", "tv/1396", Series) };
        sync_with(&mut conn, order::merge(base, more, "BR").extras, vec![]);
        assert_eq!(sections(&conn, id), [section("cast", "tmdb", "2026-12-08"), section("facts", "tvmaze", "2026-12-08"), section("watch", "tmdb", "2026-12-08")]);
    }

    #[test]
    fn a_finished_work_that_comes_back_or_grows_writes_news() {
        let (d, mut conn, vault, cat) = setup();
        let rec = Recorded::new(&[
            (TVMAZE_RUNNING, 200, Some("tvmaze-show-running.json")),
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_TBD, 200, Some("tvmaze-show-to-be-determined.json")),
        ]);
        // Ended → Running.
        let back = tracked(&mut conn, "9101", Release::Ended, 3, Status::Finished);
        sync(&mut conn, d.path(), &vault, &cat, &rec, back).unwrap();
        assert_eq!(news(&conn, back), [("Status: airing".to_string(), "2026-12-08".to_string())]);
        // 60 → 62.
        let grown = tracked(&mut conn, "169", Release::Ended, 60, Status::Finished);
        sync(&mut conn, d.path(), &vault, &cat, &rec, grown).unwrap();
        assert_eq!(news(&conn, grown), [("Now 62 in total".to_string(), "2026-12-08".to_string())]);
        // Nothing new is not news, even for a finished work.
        sync(&mut conn, d.path(), &vault, &cat, &rec, grown).unwrap();
        assert_eq!(news(&conn, grown).len(), 1);
        // A work the person is still on is not news either.
        let watching = tracked(&mut conn, "9102", Release::Ended, 1, Status::InProgress);
        sync(&mut conn, d.path(), &vault, &cat, &rec, watching).unwrap();
        assert_eq!(works::get(&conn, watching).unwrap().release, Some(Release::Running));
        assert!(news(&conn, watching).is_empty());
    }
}
