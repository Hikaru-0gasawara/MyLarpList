//! What Discover brings of itself: the candidates of the suggestions and the new releases of each type, asked once a day, and the works the person hid.
//! The lists are kept in files outside the list, one for each type: they are not the person's, so no copy has them. The order, the reasons and the warnings are of the screen (`suggest.ts`), so a new Score needs nothing from here.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{Duration, NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::catalog::{find, CatalogDef, CatalogError, Catalogs};
use crate::found::Found;
use crate::net::{Fetch, NetError};
use crate::settings::Settings;
use crate::sources::lists::{giving, Filter, Listed, Wanted};
use crate::sources::order::{self, Asked};
use crate::sources::text::{fold, same_name};
use crate::sources::{is_source, SourceError};
use crate::topics;
use crate::vault::Vault;
use crate::works::{self, MediaType};

/// How many liked works, and how many topics, the candidates of a type are asked by.
const LIKED: usize = 5;
const TOPICS: usize = 4;
/// The most of one list of releases.
const RELEASES: usize = 50;
/// A list older than this is not shown any more, not even when nobody answers.
pub(crate) const KEPT_DAYS: i64 = 30;

/// A work that may be suggested.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub found: Found,
    /// The works of the list that a Source takes it for alike to.
    pub because: Vec<i64>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Suggested {
    /// When the Sources were asked. `None`: never, or nobody could be.
    pub asked_at: Option<NaiveDateTime>,
    pub found: Vec<Candidate>,
    pub problem: Option<String>,
}

/// One list of what is new: "new", "soon" or "chapters".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseList {
    pub kind: String,
    pub source: String,
    pub found: Vec<Found>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Releases {
    pub asked_at: Option<NaiveDateTime>,
    pub lists: Vec<ReleaseList>,
    pub problem: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Kept<T> {
    pub asked_at: NaiveDateTime,
    /// Some list did not come, and what it had said before is still here: the next opening asks again.
    #[serde(default)]
    pub partial: bool,
    pub lists: T,
}

impl<T> Kept<T> {
    pub fn fresh(&self, now: NaiveDateTime) -> bool {
        !self.partial && now - self.asked_at < Duration::days(1)
    }
}

fn file(data_dir: &Path, what: &str, t: MediaType) -> PathBuf {
    data_dir.join("discover").join(format!("{what}-{}.json", works::to_text(&t)))
}

/// What was kept of the last time. One that is not there, too old, or not readable, is none: it is asked again.
pub(crate) fn kept<T: DeserializeOwned>(data_dir: &Path, what: &str, t: MediaType, now: NaiveDateTime) -> Option<Kept<T>> {
    kept_for(data_dir, what, t, now, KEPT_DAYS)
}

/// The same, not older than these days.
pub(crate) fn kept_for<T: DeserializeOwned>(data_dir: &Path, what: &str, t: MediaType, now: NaiveDateTime, days: i64) -> Option<Kept<T>> {
    let kept: Kept<T> = serde_json::from_slice(&std::fs::read(file(data_dir, what, t)).ok()?).ok()?;
    (kept.asked_at <= now && now - kept.asked_at < Duration::days(days)).then_some(kept)
}

/// A list that cannot be kept is only asked for again.
pub(crate) fn keep<T: Serialize>(data_dir: &Path, what: &str, t: MediaType, lists: Kept<T>) {
    let path = file(data_dir, what, t);
    let _ = std::fs::create_dir_all(data_dir.join("discover"));
    let _ = serde_json::to_vec(&lists).map(|json| std::fs::write(path, json));
}

/// Whether a result is shown: neither adult ones without the setting, nor Japanese animation among the series while the anime type is on.
pub(crate) fn shown(f: &Found, settings: &Settings, anime_on: bool) -> bool {
    (settings.show_adult || !f.adult) && !(anime_on && f.only_anime())
}

/// The candidates kept for a type, and whether they are from today.
pub fn kept_suggested(data_dir: &Path, settings: &Settings, anime_on: bool, t: MediaType, now: NaiveDateTime) -> Option<(Suggested, bool)> {
    let kept: Kept<Vec<Candidate>> = kept(data_dir, "suggested", t, now)?;
    let fresh = kept.fresh(now);
    let found = kept.lists.into_iter().filter(|c| shown(&c.found, settings, anime_on)).collect();
    Some((Suggested { asked_at: Some(kept.asked_at), found, problem: None }, fresh))
}

/// The same for the releases. Of the albums, thousands a month, only those of the artists in the list as it is now.
pub fn kept_releases(conn: &Connection, data_dir: &Path, settings: &Settings, anime_on: bool, t: MediaType, now: NaiveDateTime) -> Option<(Releases, bool)> {
    let kept: Kept<Vec<ReleaseList>> = kept(data_dir, "releases", t, now)?;
    let fresh = kept.fresh(now);
    let artists = if t == MediaType::Music { Some(artists(conn).ok()?) } else { None };
    let here = |f: &Found| shown(f, settings, anime_on) && artists.as_ref().is_none_or(|all| each_artist(&f.creator).any(|a| all.contains(&a)));
    let lists = kept.lists.into_iter().map(|l| ReleaseList { found: l.found.into_iter().filter(here).take(RELEASES).collect(), ..l }).collect();
    Some((Releases { asked_at: Some(kept.asked_at), lists, problem: None }, fresh))
}

enum Ask {
    Live(Asked, Listed, Wanted),
    Catalog(&'static CatalogDef, Filter),
}

/// One list to ask for. Holds keys: never serialized.
pub struct Job {
    ask: Ask,
    /// The liked work it starts from.
    because: Option<i64>,
}

pub enum Failed {
    Net(NetError),
    Catalog(CatalogError),
}

type Answer = (Job, Result<Vec<Found>, Failed>);

/// What to ask for the candidates of a type: what is alike to the liked works, the topics the person likes the most, and what is rated best. Every call is counted.
/// `known`: the Catalog of the type on this computer, which answers a topic in place of a Source, so that nothing leaves.
/// `liked` and `wanted` come from the screen, the best first. A Source is only asked with a code it gave, or with its own word for a topic.
pub fn plan_suggested(conn: &Connection, vault: &dyn Vault, settings: &Settings, known: Option<&'static CatalogDef>, t: MediaType, liked: &[i64], wanted: &[String], today: NaiveDate) -> Result<Vec<Job>, SourceError> {
    let mut jobs = vec![];
    for &id in liked.iter().take(LIKED) {
        let codes: Vec<(String, String)> = conn
            .prepare_cached("SELECT c.source, c.code FROM work_code c JOIN work w ON w.id = c.work_id WHERE w.id = ?1 AND (w.media_type = ?2 OR w.anime_film AND ?2 IN ('movie', 'anime'))")?
            .query_map(params![id, works::to_text(&t)], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let alike = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| Wanted::Like(code.clone()));
        jobs.extend(live(conn, vault, settings, t, today, alike)?.map(|ask| Job { ask, because: Some(id) }));
    }
    let mut asked = 0;
    for topic in wanted {
        if asked == TOPICS {
            break;
        }
        let ask = match known.filter(|def| find::genre(def, topic).is_some()) {
            Some(def) => Some(Ask::Catalog(def, Filter { topic: Some(topic.clone()), ..Default::default() })),
            None => live(conn, vault, settings, t, today, |_| Some(Wanted::Topic(topic.clone())))?,
        };
        asked += usize::from(ask.is_some());
        jobs.extend(ask.map(|ask| Job { ask, because: None }));
    }
    let best = match known {
        Some(def) => Some(Ask::Catalog(def, Filter { best: true, ..Default::default() })),
        None => live(conn, vault, settings, t, today, |_| Some(Wanted::Best))?,
    };
    jobs.extend(best.map(|ask| Job { ask, because: None }));
    Ok(jobs)
}

/// The lists of releases a ready Source has of the type.
pub fn plan_releases(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate) -> Result<Vec<Job>, SourceError> {
    let mut jobs = vec![];
    for wanted in [Wanted::New(today), Wanted::Soon(today), Wanted::Chapters] {
        jobs.extend(live(conn, vault, settings, t, today, |_| Some(wanted.clone()))?.map(|ask| Job { ask, because: None }));
    }
    Ok(jobs)
}

/// The first ready Source, in the person's order, that gives what `wanted` says of it.
fn live(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate, wanted: impl Fn(&str) -> Option<Wanted>) -> Result<Option<Ask>, SourceError> {
    let list = |id: &str| wanted(id).and_then(|w| Some((giving(id, t, &w)?, w)));
    let asked = match order::first_ready(conn, vault, settings, t, today, |id| list(id).is_some()) {
        // Its calls of today are spent: this list waits for tomorrow, and the others go on.
        Err(SourceError::DailyCap(_)) => None,
        other => other?,
    };
    Ok(asked.and_then(|asked| list(asked.source()).map(|(listed, w)| Ask::Live(asked, listed, w))))
}

/// All the calls, at the same time: those to one site still wait their turn there. Needs no lock, and never runs on the async thread.
pub fn run(f: &dyn Fetch, catalogs: &Catalogs, settings: &Settings, t: MediaType, jobs: Vec<Job>) -> Vec<Answer> {
    let adult = settings.show_adult;
    let one = |job: Job| {
        let answer = match &job.ask {
            Ask::Live(asked, listed, wanted) => listed(f, asked.key(), t, wanted, 1, adult).map(|(found, _)| found).map_err(Failed::Net),
            Ask::Catalog(def, filter) => find::listed(catalogs, def, t, adult, filter, 100).map_err(Failed::Catalog),
        };
        (job, answer)
    };
    std::thread::scope(|scope| {
        let calls: Vec<_> = jobs.into_iter().map(|job| scope.spawn(|| one(job))).collect();
        calls.into_iter().filter_map(|call| call.join().ok()).collect()
    })
}

/// Marks a refused key, and says the first thing that went wrong. The answers that came are kept.
fn sort_out(conn: &Connection, answers: Vec<Answer>, now: NaiveDateTime) -> Result<(Vec<(Job, Vec<Found>)>, Option<String>), SourceError> {
    let (mut came, mut problem) = (vec![], None);
    for (job, answer) in answers {
        let failed = match answer {
            Ok(found) => {
                came.push((job, found));
                continue;
            }
            // A liked work that the Source no longer has is alike to nothing: asking again would not help.
            Err(Failed::Net(NetError::Status(404 | 410))) if matches!(job.ask, Ask::Live(_, _, Wanted::Like(_))) => continue,
            Err(failed) => failed,
        };
        let said = match (failed, &job.ask) {
            (Failed::Net(e), Ask::Live(asked, ..)) => match order::asked_failure(conn, asked, e, now) {
                e @ SourceError::Sql(_) => return Err(e),
                e => e.to_string(),
            },
            (Failed::Net(e), _) => e.to_string(),
            (Failed::Catalog(e), _) => e.to_string(),
        };
        problem.get_or_insert(said);
    }
    Ok((came, problem))
}

/// Whether both are one work, which two Sources have under two codes.
fn same(a: &Found, b: &Found) -> bool {
    (a.source == b.source && a.code == b.code) || (same_name(&a.title) == same_name(&b.title) && a.year == b.year)
}

/// The candidates of a type, each once, also when it comes from two lists.
/// They are kept for the day when every list came. Otherwise those of the last time stay with the ones that came.
pub fn finish_suggested(conn: &Connection, data_dir: &Path, settings: &Settings, anime_on: bool, t: MediaType, answers: Vec<Answer>, now: NaiveDateTime) -> Result<Suggested, SourceError> {
    let (came, problem) = sort_out(conn, answers, now)?;
    let last = || kept_suggested(data_dir, settings, anime_on, t, now).map(|(s, _)| s).unwrap_or_default();
    if came.is_empty() {
        return Ok(Suggested { problem, ..last() });
    }
    let mut all: Vec<Candidate> = vec![];
    for (job, found) in came {
        let topic = match &job.ask {
            Ask::Live(_, _, Wanted::Topic(topic)) | Ask::Catalog(_, Filter { topic: Some(topic), .. }) => Some(topic),
            _ => None,
        };
        for mut f in found {
            // Not every Source says the topics of a work in its lists, but it has the one it was asked for.
            f.topics.extend(topic.cloned());
            match all.iter_mut().find(|c| same(&c.found, &f)) {
                Some(c) => {
                    c.found.topics.extend(f.topics);
                    c.because.extend(job.because.filter(|id| !c.because.contains(id)));
                }
                None => all.push(Candidate { found: f, because: job.because.into_iter().collect() }),
            }
        }
    }
    topics::known(conn, all.iter_mut().map(|c| &mut c.found))?;
    // Without a topic nor a work it is alike to, there is nothing to tell the person's taste by.
    all.retain(|c| !c.found.topics.is_empty() || !c.because.is_empty());
    let mut asked_at = now;
    if let Some(before) = problem.as_ref().and_then(|_| kept::<Vec<Candidate>>(data_dir, "suggested", t, now)) {
        asked_at = before.asked_at;
        for old in before.lists {
            match all.iter_mut().find(|c| same(&c.found, &old.found)) {
                Some(c) => {
                    c.because.extend(old.because.into_iter().filter(|id| !c.because.contains(id)).collect::<Vec<_>>());
                    // A Catalog has no pictures, and a picture comes with the Source that serves it.
                    if c.found.thumb.is_none() && old.found.thumb.is_some() {
                        c.found = Found { topics: std::mem::take(&mut c.found.topics), ..old.found };
                    }
                }
                None => all.push(old),
            }
        }
    }
    keep(data_dir, "suggested", t, Kept { asked_at, partial: problem.is_some(), lists: &all });
    Ok(Suggested { problem, ..last() })
}

/// The releases of a type, kept as the candidates are. All the albums are: an artist may enter the list later in the day.
pub fn finish_releases(conn: &Connection, data_dir: &Path, settings: &Settings, anime_on: bool, t: MediaType, answers: Vec<Answer>, now: NaiveDateTime) -> Result<Releases, SourceError> {
    let (came, problem) = sort_out(conn, answers, now)?;
    let last = || kept_releases(conn, data_dir, settings, anime_on, t, now).map(|(r, _)| r).unwrap_or_default();
    if came.is_empty() {
        return Ok(Releases { problem, ..last() });
    }
    let mut lists = vec![];
    for (job, mut found) in came {
        let Ask::Live(asked, _, wanted) = &job.ask else { continue };
        let kind = match wanted {
            Wanted::Soon(_) => "soon",
            Wanted::Chapters => "chapters",
            _ => "new",
        };
        if t != MediaType::Music {
            found.truncate(RELEASES);
        }
        topics::known(conn, found.iter_mut())?;
        lists.push(ReleaseList { kind: kind.into(), source: asked.source().into(), found });
    }
    let mut asked_at = now;
    if let Some(before) = problem.as_ref().and_then(|_| kept::<Vec<ReleaseList>>(data_dir, "releases", t, now)) {
        asked_at = before.asked_at;
        for old in before.lists {
            if !lists.iter().any(|l| l.kind == old.kind) {
                lists.push(old);
            }
        }
        lists.sort_by_key(|l| ["new", "soon", "chapters"].iter().position(|kind| *kind == l.kind));
    }
    keep(data_dir, "releases", t, Kept { asked_at, partial: problem.is_some(), lists: &lists });
    Ok(Releases { problem, ..last() })
}

/// Who a release is by: the names in "Milton Nascimento & Lô Borges", and the whole of it.
pub(crate) fn each_artist(creator: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::once(creator).chain(creator.split(['&', ',']).flat_map(|name| name.split(" feat. "))).map(|name| fold(name.trim())).filter(|name| !name.is_empty())
}

/// Who made the music of the list, each name whole: "Earth, Wind & Fire" is one band, and "Fire" is another.
pub(crate) fn artists(conn: &Connection) -> rusqlite::Result<HashSet<String>> {
    let creators: Vec<String> = conn.prepare("SELECT DISTINCT creator FROM work WHERE media_type = 'music' AND status <> 'dropped'")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    // "Various Artists" signs hundreds a month.
    Ok(creators.iter().map(|c| fold(c.trim())).filter(|name| !name.is_empty() && name != "various artists").collect())
}

/// The queue at the top of Discover: a few suggestions, seen one at a time. The screen makes it and says when it is over (`queue.ts`); here it is only kept, beside the lists it is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    pub made_on: NaiveDate,
    pub items: Vec<Candidate>,
    /// How many were seen.
    pub at: usize,
    /// The ones that were passed over, by "source/code", and when: they stay out of the queues for a while.
    pub skipped: HashMap<String, NaiveDate>,
}

fn queue_file(data_dir: &Path) -> PathBuf {
    data_dir.join("discover").join("queue.json")
}

/// One that is not there, or not readable, is none: the screen makes another.
pub fn queue(data_dir: &Path) -> Option<Queue> {
    serde_json::from_slice(&std::fs::read(queue_file(data_dir)).ok()?).ok()
}

pub fn keep_queue(data_dir: &Path, queue: &Queue) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir.join("discover"))?;
    std::fs::write(queue_file(data_dir), serde_json::to_vec(queue)?)
}

/// Hides a work from Discover: it goes to "Not interested".
pub fn hide(conn: &Connection, f: &Found, now: NaiveDateTime) -> Result<(), SourceError> {
    if !is_source(&f.source) || f.code.trim().is_empty() || f.title.trim().is_empty() {
        return Err(SourceError::Said("This work does not come from a Source."));
    }
    conn.execute(
        "INSERT OR IGNORE INTO hidden (source, code, media_type, title, year, creator, thumb, hidden_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![f.source, f.code, works::to_text(&f.media_type), f.title, f.year, f.creator, f.thumb, now.format(works::STAMP).to_string()],
    )?;
    Ok(())
}

pub fn unhide(conn: &Connection, source: &str, code: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM hidden WHERE source = ?1 AND code = ?2", [source, code])?;
    Ok(())
}

/// "Not interested", the last hidden first.
pub fn hidden(conn: &Connection) -> rusqlite::Result<Vec<Found>> {
    conn.prepare("SELECT source, code, media_type, title, year, creator, thumb FROM hidden ORDER BY hidden_at DESC, rowid DESC")?
        .query_map([], |r| Ok(Found { source: r.get(0)?, code: r.get(1)?, media_type: works::from_text(r.get(2)?)?, title: r.get(3)?, year: r.get(4)?, creator: r.get(5)?, thumb: r.get(6)?, adult: false, anime_like: false, topics: vec![], on: None }))?
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::find::catalogs_with;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::MediaType::{Anime, Manga, Movie, Music, Series};

    const MAL: &str = "https://api.myanimelist.net/v2/anime";
    const FIELDS: &str = "id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres";
    const KITSU: &str = "https://kitsu.app/api/edge/anime";
    const KITSU_PAGE: &str = "&include=categories&fields%5Bcategories%5D=title&page%5Blimit%5D=20&page%5Boffset%5D=0";

    fn now() -> NaiveDateTime {
        "2026-12-22T10:00:00".parse().unwrap()
    }

    struct App {
        dir: tempfile::TempDir,
        conn: Connection,
        vault: MemoryVault,
        catalogs: Catalogs,
        settings: Settings,
    }

    impl App {
        fn new() -> App {
            let dir = tempfile::tempdir().unwrap();
            let conn = crate::db::open(dir.path()).unwrap();
            let catalogs = Catalogs::new(dir.path().join("catalogs"));
            App { conn, vault: MemoryVault::default(), catalogs, settings: Settings::default(), dir }
        }

        fn liked(&self, id: i64, t: &str, creator: &str, codes: &[(&str, &str)]) {
            self.conn.execute("INSERT INTO work (id, media_type, title, creator, status, added_on, changed_at) VALUES (?1, ?2, 'Work ' || ?1, ?3, 'finished', '2026-06-01', '2026-06-01 09:00:00')", params![id, t, creator]).unwrap();
            for (source, code) in codes {
                self.conn.execute("INSERT INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code]).unwrap();
            }
        }

        fn suggest(&self, f: &dyn Fetch, t: MediaType, liked: &[i64], topics: &[&str]) -> Suggested {
            let topics: Vec<String> = topics.iter().map(|t| t.to_string()).collect();
            let known = order::plan_known(&self.settings, &self.catalogs, t);
            let jobs = plan_suggested(&self.conn, &self.vault, &self.settings, known, t, liked, &topics, now().date()).unwrap();
            let answers = run(f, &self.catalogs, &self.settings, t, jobs);
            finish_suggested(&self.conn, self.dir.path(), &self.settings, false, t, answers, now()).unwrap()
        }

        fn releases(&self, f: &dyn Fetch, t: MediaType) -> Releases {
            let jobs = plan_releases(&self.conn, &self.vault, &self.settings, t, now().date()).unwrap();
            let answers = run(f, &self.catalogs, &self.settings, t, jobs);
            finish_releases(&self.conn, self.dir.path(), &self.settings, false, t, answers, now()).unwrap()
        }

        fn calls(&self, source: &str) -> i64 {
            self.conn.query_row("SELECT ifnull(sum(calls), 0) FROM source_status WHERE source = ?1", [source], |r| r.get(0)).unwrap()
        }
    }

    #[test]
    fn candidates_come_from_the_liked_works_the_topics_and_the_best_each_once() {
        let a = App::new();
        a.vault.set("myanimelist", "mal-id").unwrap();
        a.liked(1, "anime", "", &[("myanimelist", "anime/7")]);
        a.liked(2, "manga", "", &[("myanimelist", "manga/9")]);
        let alike = format!("{MAL}/7?fields=recommendations%7B{FIELDS}%7D");
        let best = format!("{MAL}/ranking?ranking_type=all&fields={FIELDS}&limit=50&offset=0&nsfw=false");
        let horror = format!("{KITSU}?filter%5Bcategories%5D=horror&sort=popularityRank{KITSU_PAGE}");
        let rec = Recorded::new(&[(&alike, 200, Some("myanimelist-alike-hand.json")), (&best, 200, Some("myanimelist-alike-hand.json")), (&horror, 200, Some("kitsu-season.json"))]);
        // The manga is of another type, and no Source has a word for the person's own topic: neither is asked for. The best of MyAnimeList answers in a shape it does not read here.
        let s = a.suggest(&rec, Anime, &[1, 2], &["My own topic", "Horror"]);
        assert_eq!((a.calls("myanimelist"), a.calls("kitsu")), (2, 1));
        assert!(s.problem.is_some());
        let first = &s.found[0];
        assert_eq!((first.found.title.as_str(), &first.because, &first.found.topics), ("Example Anime", &vec![1], &vec!["Sci-fi".to_string(), "Psychological".into()]));
        assert_eq!(s.found.len(), 5);
        assert!(s.found[2..].iter().all(|c| c.because.is_empty() && c.found.topics.contains(&"Horror".to_string())), "each has the topic it was asked for");
        // They are kept, as they came, no longer than a month. As one list did not come, the next opening asks again.
        let kept = |at: &str| kept_suggested(a.dir.path(), &a.settings, false, Anime, at.parse().unwrap()).map(|(s, today)| (s.found.len(), today));
        assert_eq!((kept("2026-12-22T10:00:00"), kept("2027-01-21T09:59:59"), kept("2027-01-21T10:00:00")), (Some((5, false)), Some((5, false)), None));
        assert_eq!(kept("2026-12-22T09:00:00"), None, "a clock that went back asks again");
        // When nobody answers, those of the last time stay, and the reason is said.
        let silent = Recorded::new(&[(&alike, 200, None), (&best, 200, None), (&horror, 500, Some("kitsu-season.json"))]);
        let s = a.suggest(&silent, Anime, &[1], &["Horror"]);
        assert_eq!((s.found.len(), s.asked_at, s.problem.is_some()), (5, Some(now()), true));
        // A refused key is marked, as in a search.
        let refused = Recorded::new(&[(&alike, 401, Some("kitsu-season.json")), (&best, 401, Some("kitsu-season.json")), (&horror, 200, Some("kitsu-season.json"))]);
        a.suggest(&refused, Anime, &[1], &["Horror"]);
        assert!(order::ready(&a.conn, &a.vault, &a.settings, crate::sources::SOURCES.iter().find(|d| d.id == "myanimelist").unwrap()).unwrap().is_none());
    }

    #[test]
    fn a_list_that_does_not_come_loses_nothing_of_the_last_time_and_is_asked_again() {
        let a = App::new();
        a.liked(1, "anime", "", &[("kitsu", "anime/7")]);
        let old = |title: &str| Candidate { found: Found { source: "myanimelist".into(), code: format!("anime/{title}"), media_type: Anime, title: title.into(), year: Some(2020), creator: String::new(), thumb: None, adult: false, anime_like: false, topics: vec!["Drama".into()], on: None }, because: vec![1] };
        let yesterday = now() - Duration::days(1) - Duration::hours(1);
        let season = Recorded::new(&[(&format!("{KITSU}?filter%5Bcategories%5D=horror&sort=popularityRank{KITSU_PAGE}"), 200, Some("kitsu-season.json")), (&format!("{KITSU}?sort=ratingRank{KITSU_PAGE}"), 200, Some("kitsu-season.json"))]);
        let again = a.suggest(&season, Anime, &[], &["Horror"]).found[0].found.clone(); // also in the list that comes today
        let again = Candidate { found: Found { source: "myanimelist".into(), code: "anime/again".into(), topics: vec![], ..again }, because: vec![1] };
        keep(a.dir.path(), "suggested", Anime, Kept { asked_at: yesterday, partial: false, lists: vec![old("Alike One"), old("Alike Two"), again] });
        let horror = format!("{KITSU}?filter%5Bcategories%5D=horror&sort=popularityRank{KITSU_PAGE}");
        let best = format!("{KITSU}?sort=ratingRank{KITSU_PAGE}");
        let half = Recorded::new(&[(&horror, 200, Some("kitsu-season.json")), (&best, 500, Some("kitsu-season.json"))]);
        let s = a.suggest(&half, Anime, &[1], &["Horror"]);
        assert_eq!((s.found.len(), s.asked_at, s.problem.is_some()), (5, Some(yesterday), true));
        assert_eq!(s.found.iter().filter(|c| c.because == [1]).count(), 3, "one that also came today keeps its reason");
        // Once every list comes, the old ones go, and nobody is asked for a day.
        let whole = Recorded::new(&[(&horror, 200, Some("kitsu-season.json")), (&best, 200, Some("kitsu-season.json"))]);
        assert_eq!(a.suggest(&whole, Anime, &[1], &["Horror"]).found.len(), 3);
        let kept = |at: &str| kept_suggested(a.dir.path(), &a.settings, false, Anime, at.parse().unwrap()).unwrap().1;
        assert!(kept("2026-12-23T09:59:59") && !kept("2026-12-23T10:00:00"));
    }

    #[test]
    fn a_liked_work_its_source_no_longer_has_is_no_problem() {
        let a = App::new();
        a.vault.set("myanimelist", "mal-id").unwrap();
        a.liked(1, "anime", "", &[("myanimelist", "anime/7")]);
        let alike = format!("{MAL}/7?fields=recommendations%7B{FIELDS}%7D");
        let best = format!("{MAL}/ranking?ranking_type=all&fields={FIELDS}&limit=50&offset=0&nsfw=false");
        let horror = format!("{KITSU}?filter%5Bcategories%5D=horror&sort=popularityRank{KITSU_PAGE}");
        let rec = Recorded::new(&[(&alike, 404, Some("kitsu-season.json")), (&best, 200, Some("myanimelist-search-anime.json")), (&horror, 200, Some("kitsu-season.json"))]);
        let s = a.suggest(&rec, Anime, &[1], &["Horror"]);
        assert_eq!((s.problem, s.found.len()), (None, 3));
    }

    #[test]
    fn a_catalog_on_this_computer_answers_the_topics_and_the_best_so_nothing_leaves() {
        let mut a = App::new();
        let (_c, catalogs) = catalogs_with(&["imdb"]);
        a.catalogs = catalogs;
        let conn = Connection::open(a.catalogs.path("imdb")).unwrap();
        conn.execute("UPDATE work SET genres = 'Horror', votes = 5000, rating = 8 WHERE media_type = 'movie'", []).unwrap();
        let s = a.suggest(&Recorded::new(&[]), Movie, &[], &["Horror", "Samurai"]); // panics on any call
        assert!(s.problem.is_none() && !s.found.is_empty() && s.found.iter().all(|c| c.found.source == "imdb" && c.found.topics == ["Horror"]));
        assert!(s.found.iter().all(|c| !c.found.adult));
    }

    #[test]
    fn of_the_new_albums_only_those_of_the_artists_in_the_list_are_shown() {
        let a = App::new();
        let url = "https://api.listenbrainz.org/1/explore/fresh-releases/?release_date=2026-12-22&days=30&sort=release_date&past=true&future=false";
        let rec = Recorded::new(&[(url, 200, Some("musicbrainz-fresh.json"))]);
        assert_eq!(a.releases(&rec, Music).lists[0].found.len(), 0);
        // An artist who enters the list later in the day is looked up in what was kept. A part of a band's name is not one.
        a.liked(1, "music", "1911atnl", &[]);
        a.liked(2, "music", "Various Artists", &[]);
        a.liked(3, "music", "Example, Goose & Fire", &[]);
        let (r, today) = kept_releases(&a.conn, a.dir.path(), &a.settings, false, Music, now()).unwrap();
        assert!(today);
        assert_eq!((r.lists.len(), r.lists[0].kind.as_str(), r.lists[0].source.as_str()), (1, "new", "musicbrainz"));
        assert_eq!(r.lists[0].found.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["Déjà Entendu", "Life on Earth"]);
    }

    #[test]
    fn the_releases_of_a_type_are_the_lists_its_sources_have_and_one_that_fails_costs_only_itself() {
        let a = App::new();
        let new = format!("{KITSU}?filter%5Bseason%5D=fall&filter%5BseasonYear%5D=2026&sort=popularityRank{KITSU_PAGE}");
        let soon = format!("{KITSU}?filter%5Bseason%5D=winter&filter%5BseasonYear%5D=2027&sort=popularityRank{KITSU_PAGE}");
        let rec = Recorded::new(&[(&new, 200, Some("kitsu-season.json")), (&soon, 500, Some("kitsu-season.json"))]);
        let r = a.releases(&rec, Anime);
        assert_eq!((r.lists.iter().map(|l| (l.kind.as_str(), l.found.len())).collect::<Vec<_>>(), r.problem.is_some(), a.calls("kitsu")), (vec![("new", 3)], true, 2));
        assert!(r.lists[0].found[0].topics.contains(&"Action".to_string()));
        let (kept, today) = kept_releases(&a.conn, a.dir.path(), &a.settings, false, Anime, now()).unwrap();
        assert_eq!((kept.lists, today), (r.lists.clone(), false));
        // The list that did not come this time is the one of the last.
        let rec = Recorded::new(&[(&new, 500, Some("kitsu-season.json")), (&soon, 200, Some("kitsu-season.json"))]);
        let r = a.releases(&rec, Anime);
        assert_eq!(r.lists.iter().map(|l| (l.kind.as_str(), l.found.len())).collect::<Vec<_>>(), [("new", 3), ("soon", 3)]);
        // A file that cannot be read is asked again.
        std::fs::write(file(a.dir.path(), "releases", Anime), "{").unwrap();
        assert!(kept_releases(&a.conn, a.dir.path(), &a.settings, false, Anime, now()).is_none());
    }

    #[test]
    fn what_is_kept_follows_the_settings_of_now() {
        let a = App::new();
        let codes = |t: MediaType, adult, anime_on| {
            let f = |code: &str, adult, anime_like| Found { source: "tmdb".into(), code: code.into(), media_type: t, title: code.into(), year: None, creator: String::new(), thumb: None, adult, anime_like, topics: vec!["Drama".into()], on: None };
            let all = [f("1", false, false), f("2", true, false), f("3", false, true)].map(|found| Candidate { found, because: vec![] });
            keep(a.dir.path(), "suggested", t, Kept { asked_at: now(), partial: false, lists: &all[..] });
            kept_suggested(a.dir.path(), &Settings { show_adult: adult, ..Settings::default() }, anime_on, t, now()).unwrap().0.found.into_iter().map(|c| c.found.code).collect::<Vec<_>>()
        };
        assert_eq!((codes(Series, false, true), codes(Series, true, false).len()), (vec!["1".to_string()], 3));
        assert_eq!(codes(Movie, false, true), ["1", "3"], "an anime film is a movie too");
    }

    #[test]
    fn the_queue_comes_back_as_it_was_left_and_a_broken_one_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(queue(dir.path()), None);
        let found = Found { source: "tmdb".into(), code: "movie/1".into(), media_type: Movie, title: "Example".into(), year: Some(1999), creator: String::new(), thumb: None, adult: false, anime_like: false, topics: vec!["Drama".into()], on: None };
        let q = Queue { made_on: "2026-12-23".parse().unwrap(), items: vec![Candidate { found, because: vec![4] }], at: 1, skipped: HashMap::from([("tmdb/movie/1".to_string(), "2026-12-23".parse().unwrap())]) };
        keep_queue(dir.path(), &q).unwrap();
        assert_eq!(queue(dir.path()), Some(q));
        std::fs::write(queue_file(dir.path()), "{").unwrap();
        assert_eq!(queue(dir.path()), None);
    }

    #[test]
    fn a_hidden_work_goes_to_the_shelf_and_comes_back() {
        let a = App::new();
        let f = |source: &str, code: &str| Found { source: source.into(), code: code.into(), media_type: Manga, title: "Example".into(), year: Some(1999), creator: "Someone".into(), thumb: Some("https://uploads.mangadex.org/a.jpg".into()), adult: false, anime_like: false, topics: vec![], on: None };
        hide(&a.conn, &f("mangadex", "1"), now()).unwrap();
        hide(&a.conn, &f("mangadex", "2"), now() + Duration::minutes(1)).unwrap();
        hide(&a.conn, &f("mangadex", "1"), now() + Duration::minutes(2)).unwrap(); // twice is once
        assert_eq!(hidden(&a.conn).unwrap(), [f("mangadex", "2"), f("mangadex", "1")]);
        unhide(&a.conn, "mangadex", "2").unwrap();
        assert_eq!(hidden(&a.conn).unwrap().len(), 1);
        assert!(hide(&a.conn, &f("nowhere", "1"), now()).is_err() && hide(&a.conn, &f("mangadex", " "), now()).is_err());
    }
}
