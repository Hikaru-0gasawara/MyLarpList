//! The Source order of each Media Type: the first ready Source answers a search, and the ready Sources after it only fill what is missing when a work is added.
//! Like the key test, each operation has three steps: plan with the list locked, ask the Sources with no lock, write with the list locked.
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{count_call, kitsu, mangadex, mangaupdates, mdblist, myanimelist, openlibrary, record, tmdb, tvmaze, KeyKind, SourceDef, SourceError, SOURCES};
use crate::covers;
use crate::found::{Details, Found};
use crate::net::{fetch_image, Fetch, NetError};
use crate::settings::Settings;
use crate::vault::Vault;
use crate::works::{self, Created, MediaType};

type Search = fn(&dyn Fetch, Option<&str>, MediaType, &str, bool) -> Result<Vec<Found>, NetError>;
type Read = fn(&dyn Fetch, Option<&str>, MediaType, &str) -> Result<Details, NetError>;
type Lookup = fn(&dyn Fetch, Option<&str>, MediaType, &[(String, String)]) -> Result<Option<Details>, NetError>;

// The roles. `imdb` and `manami` are Catalogs: they arrive in B3, and the order skips them.
/// The Sources that answer a search and read the whole record of a result.
static ANSWER: [(&str, Search, Read); 7] = [
    ("tmdb", tmdb::search, tmdb::details),
    ("tvmaze", tvmaze::search, tvmaze::details),
    ("myanimelist", myanimelist::search, myanimelist::details),
    ("kitsu", kitsu::search, kitsu::details),
    ("mangadex", mangadex::search, mangadex::details),
    ("mangaupdates", mangaupdates::search, mangaupdates::details),
    ("openlibrary", openlibrary::search, openlibrary::details),
];
/// The Sources that fill gaps: they find the work by a code another Source gave.
static COMPLETE: [(&str, Lookup); 4] = [("tmdb", tmdb::lookup), ("tvmaze", tvmaze::lookup), ("myanimelist", myanimelist::lookup), ("mdblist", mdblist::lookup)];

fn answering(id: &str) -> Option<(Search, Read)> {
    ANSWER.iter().find(|a| a.0 == id).map(|a| (a.1, a.2))
}

fn completing(id: &str) -> Option<Lookup> {
    COMPLETE.iter().find(|c| c.0 == id).map(|c| c.1)
}

/// A ready Source and the key read from the vault. Never serialized, never shown.
pub struct Asked {
    def: &'static SourceDef,
    key: Option<String>,
}

impl Asked {
    pub fn source(&self) -> &'static str {
        self.def.id
    }
}

/// What an add asks: the Source of the result, the ready Sources after it that fill gaps, and those over their daily cap. Holds keys: never serialized.
pub struct AddPlan {
    t: MediaType,
    code: String,
    answer: Asked,
    read: Read,
    fill: Vec<(Asked, Lookup)>,
    /// The work already listed under the result's own code: nothing is asked.
    existing: Option<i64>,
}

/// What the calls of an add brought back.
pub struct Fetched {
    details: Result<Details, NetError>,
    /// The Sources that fill gaps and failed.
    failed: Vec<(&'static SourceDef, NetError)>,
    cover: Option<(Vec<u8>, &'static str)>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Added {
    pub id: i64,
    pub existing: bool,
    /// The Sources that would have filled gaps but did not answer.
    pub missed: Vec<String>,
}

/// Whether the anime type is on: then Japanese animation leaves the movie and series results.
pub fn anime_on(s: &Settings) -> bool {
    s.menu_types.iter().any(|x| x.key == "anime" && x.shown)
}

/// Japanese animation leaves the movie and series results only when the anime type is on and a Source can search anime.
pub fn hides_anime(conn: &Connection, vault: &dyn Vault, s: &Settings) -> Result<bool, SourceError> {
    if !anime_on(s) {
        return Ok(false);
    }
    for def in in_order(s, MediaType::Anime).into_iter().filter(|d| answering(d.id).is_some()) {
        if ready(conn, vault, s, def)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The Sources of the type, in the person's order.
fn in_order(settings: &Settings, t: MediaType) -> Vec<&'static SourceDef> {
    settings.source_order.get(&t).into_iter().flatten().filter_map(|id| SOURCES.iter().find(|d| d.id == id)).collect()
}

/// Ready: on, with its key saved when it needs one, and no refused key. Answers it with that key.
fn ready(conn: &Connection, vault: &dyn Vault, settings: &Settings, def: &'static SourceDef) -> Result<Option<Asked>, SourceError> {
    let refused: Option<bool> = conn.query_row("SELECT auth_failed FROM source_status WHERE source = ?1", [def.id], |r| r.get(0)).optional()?;
    if refused == Some(true) || settings.sources_off.iter().any(|o| o == def.id) {
        return Ok(None);
    }
    let key = match def.key {
        KeyKind::None => None,
        // An unreadable vault counts as no key, as on the Sources cards.
        KeyKind::Key => match vault.get(def.id).ok().flatten() {
            Some(key) => Some(key),
            None => return Ok(None),
        },
    };
    Ok(Some(Asked { def, key }))
}

/// What a failed call says. A Source whose saved key is refused (401 or 403) is also marked as needing attention.
fn failure(conn: &Connection, def: &SourceDef, e: NetError, now: NaiveDateTime) -> SourceError {
    match e {
        NetError::Status(code @ (401 | 403)) if def.key == KeyKind::Key => match record(conn, def.id, now, Some(&format!("The site refused the saved key (status {code}).")), true) {
            Ok(()) => SourceError::Refused(format!("{} refused the saved key. Check it in Settings › Sources.", def.name)),
            Err(db) => db,
        },
        e => e.into(),
    }
}

/// The first ready Source of the type that answers, in the person's order, with its call counted. `None`: no Source of the type is ready.
pub fn plan_search(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate) -> Result<Option<Asked>, SourceError> {
    for def in in_order(settings, t).into_iter().filter(|d| answering(d.id).is_some()) {
        if let Some(asked) = ready(conn, vault, settings, def)? {
            count_call(conn, def.id, today)?;
            return Ok(Some(asked));
        }
    }
    Ok(None)
}

/// The search call. Needs no lock.
pub fn run_search(f: &dyn Fetch, asked: &Asked, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
    let (search, _) = answering(asked.def.id).ok_or(NetError::Refused)?;
    search(f, asked.key.as_deref(), t, text, adult)
}

/// Drops what is already in the list, and Japanese animation while the anime type is on. A failure names the Source.
pub fn finish_search(conn: &Connection, asked: &Asked, result: Result<Vec<Found>, NetError>, anime_on: bool, now: NaiveDateTime) -> Result<Vec<Found>, SourceError> {
    let found = result.map_err(|e| match failure(conn, asked.def, e, now) {
        SourceError::Net(NetError::Said(s)) => SourceError::Said(s),
        SourceError::Net(e) => SourceError::Search(asked.def.name, e),
        other => other,
    })?;
    let have = works::codes_in_list(conn)?;
    Ok(found.into_iter().filter(|f| !(anime_on && f.anime_like) && !have.contains(&(f.source.clone(), f.code.clone()))).collect())
}

/// The Source of the result, and the ready Sources after it in the order that fill gaps. Every call is counted; one over its daily cap is left out.
pub fn plan_add(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, source: &str, code: &str, today: NaiveDate) -> Result<AddPlan, SourceError> {
    let listed = conn.query_row("SELECT work_id FROM work_code WHERE source = ?1 AND code = ?2", [source, code], |r| r.get(0)).optional()?;
    let order = in_order(settings, t);
    let at = order.iter().position(|d| d.id == source).ok_or(SourceError::Said("That Source does not serve this type of work."))?;
    let (def, (_, read)) = (order[at], answering(source).ok_or(SourceError::Said("That Source does not search for works."))?);
    let answer = ready(conn, vault, settings, def)?.ok_or_else(|| SourceError::Refused(format!("{} is not ready any more. Check it in Settings › Sources.", def.name)))?;
    let mut plan = AddPlan { t, code: code.to_owned(), answer, read, fill: vec![], existing: listed };
    if listed.is_some() {
        return Ok(plan);
    }
    count_call(conn, def.id, today)?;
    for def in order.into_iter().skip(at + 1) {
        let Some(lookup) = completing(def.id) else { continue };
        let Some(asked) = ready(conn, vault, settings, def)? else { continue };
        match count_call(conn, def.id, today) {
            Ok(()) => plan.fill.push((asked, lookup)),
            // Over its daily cap: left out, and not "missed", since it was never asked.
            Err(SourceError::DailyCap(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(plan)
}

/// The calls of an add, with no lock: the details of the result, then each Source that fills gaps, by the codes gathered so far, then the cover.
pub fn run_add(f: &dyn Fetch, plan: &AddPlan) -> Fetched {
    if plan.existing.is_some() {
        return Fetched { details: Err(NetError::NoAnswer), failed: vec![], cover: None };
    }
    let mut d = match (plan.read)(f, plan.answer.key.as_deref(), plan.t, &plan.code) {
        Ok(d) => d,
        Err(e) => return Fetched { details: Err(e), failed: vec![], cover: None },
    };
    // A cover is only fetched from a site of the Source that gave it.
    let mut cover_from = plan.answer.def.id;
    let mut failed = vec![];
    for (asked, lookup) in &plan.fill {
        let codes: Vec<(String, String)> = std::iter::once((d.source.clone(), d.code.clone())).chain(d.codes.iter().cloned()).collect();
        match lookup(f, asked.key.as_deref(), plan.t, &codes) {
            Ok(Some(more)) => {
                if d.cover.is_none() && more.cover.is_some() {
                    cover_from = asked.def.id;
                }
                d = merge(d, more);
            }
            Ok(None) => {}
            Err(e) => failed.push((asked.def, e)),
        }
    }
    let cover = d.cover.as_deref().and_then(|url| fetch_image(f, cover_from, url).ok());
    Fetched { details: Ok(d), failed, cover }
}

/// Marks refused keys, then saves the work with all that was gathered, and its cover as `src-…`. When the result's Source failed, no work is saved.
pub fn finish_add(conn: &mut Connection, data_dir: &Path, plan: &AddPlan, fetched: Fetched, now: NaiveDateTime) -> Result<Added, SourceError> {
    if let Some(id) = plan.existing {
        return Ok(Added { id, existing: true, missed: vec![] });
    }
    let mut missed: Vec<String> = vec![];
    for (def, e) in fetched.failed {
        // Only a refused key is written; the add goes on without this Source.
        let _ = failure(conn, def, e, now);
        missed.push(def.id.to_owned());
    }
    let d = fetched.details.map_err(|e| failure(conn, plan.answer.def, e, now))?;
    let id = match works::create_from_source(conn, &d, now)? {
        Created::Existing(id) => return Ok(Added { id, existing: true, missed: vec![] }),
        Created::New(id) => id,
    };
    // A cover that cannot be saved leaves the work without one.
    if let Some((bytes, ext)) = fetched.cover {
        if let Ok(name) = covers::save_source_cover(data_dir, id, &bytes, ext, now) {
            if works::set_cover(conn, id, Some(&name), now).is_err() {
                covers::remove(data_dir, &name);
            }
        }
    }
    Ok(Added { id, existing: false, missed })
}

/// Fills only what `base` lacks, but a Portuguese synopsis replaces one that is not.
/// Adds the codes of Sources `base` has no code for, and the ratings of new origins. `base` keeps its own Source and code.
pub fn merge(mut base: Details, more: Details) -> Details {
    if base.title.is_empty() {
        base.title = more.title;
    }
    base.original_title = base.original_title.or(more.original_title);
    base.year = base.year.or(more.year);
    if base.creator.is_empty() {
        base.creator = more.creator;
    }
    if !more.synopsis.is_empty() && (base.synopsis.is_empty() || (more.synopsis_pt && !base.synopsis_pt)) {
        base.synopsis = more.synopsis;
        base.synopsis_pt = more.synopsis_pt;
    }
    base.cover = base.cover.or(more.cover);
    if base.genres.is_empty() {
        base.genres = more.genres;
    }
    base.total = base.total.or(more.total);
    for (source, code) in std::iter::once((more.source, more.code)).chain(more.codes) {
        if !code.trim().is_empty() && source != base.source && !base.codes.iter().any(|(s, _)| *s == source) {
            base.codes.push((source, code));
        }
    }
    for r in more.ratings {
        if !base.ratings.iter().any(|b| b.origin == r.origin) {
            base.ratings.push(r);
        }
    }
    base
}

/// A search thumbnail, saved in `<data>/search`: answers its file name. An address already saved is not fetched again.
pub fn thumb(f: &dyn Fetch, data_dir: &Path, source: &str, url: &str) -> Result<String, String> {
    if let Some(name) = covers::find_thumb(data_dir, url) {
        return Ok(name);
    }
    let (bytes, ext) = fetch_image(f, source, url).map_err(|e| e.to_string())?;
    covers::save_thumb(data_dir, url, &bytes, ext).map_err(|_| "The thumbnail could not be saved.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::{self, MediaType::*};

    const TMDB_KEY: &str = "0123456789abcdef0123456789abcdef";
    const MDB_KEY: &str = "mdb-SEGREDO-key";

    const TVMAZE_SEARCH: &str = "https://api.tvmaze.com/search/shows?q=breaking%20bad";
    const TVMAZE_SHOW: &str = "https://api.tvmaze.com/shows/169?embed%5B%5D=episodes&embed%5B%5D=crew";
    const TVMAZE_BARE: &str = "https://api.tvmaze.com/shows/170?embed%5B%5D=episodes&embed%5B%5D=crew";
    const TVMAZE_COVER: &str = "https://static.tvmaze.com/uploads/images/original_untouched/501/1253519.jpg";
    const TMDB_SEARCH_TV: &str = "https://api.themoviedb.org/3/search/tv?query=breaking%20bad&include_adult=false&language=en-US&page=1&api_key=";
    const TMDB_SEARCH_MOVIE: &str = "https://api.themoviedb.org/3/search/movie?query=matrix&include_adult=false&language=en-US&page=1&api_key=";
    const TMDB_FIND: &str = "https://api.themoviedb.org/3/find/tt0903747?external_source=imdb_id&api_key=";
    const TMDB_FIND_BARE: &str = "https://api.themoviedb.org/3/find/tt0000170?external_source=imdb_id&api_key=";
    const TMDB_TV: &str = "https://api.themoviedb.org/3/tv/1396?append_to_response=external_ids,translations,credits&language=en-US&api_key=";
    const TMDB_TV_COVER: &str = "https://image.tmdb.org/t/p/w500/ggFHVNu6YYI5L9pCfOacjizRGt.jpg";
    const TMDB_MOVIE: &str = "https://api.themoviedb.org/3/movie/603?append_to_response=external_ids,translations,credits&language=en-US&api_key=";
    const TMDB_MOVIE_COVER: &str = "https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg";
    // The MDBList answer only gives ratings, so the movie's answer stands for the show's too.
    const MDB_SHOW: &str = "https://api.mdblist.com/imdb/show/tt0903747?apikey=";
    const MDB_MOVIE: &str = "https://api.mdblist.com/imdb/movie/tt0133093?apikey=";

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
    }

    fn now() -> NaiveDateTime {
        today().and_hms_opt(10, 0, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Connection, MemoryVault) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn, MemoryVault::default())
    }

    fn settings(conn: &Connection) -> Settings {
        crate::settings::load(conn).unwrap()
    }

    fn change(conn: &Connection, f: impl FnOnce(&mut Settings)) {
        let mut s = settings(conn);
        f(&mut s);
        crate::settings::save(conn, &s).unwrap();
    }

    /// The three steps of a search, as the command runs them. `None`: no Source of the type is ready.
    fn search(conn: &Connection, vault: &MemoryVault, f: &dyn Fetch, t: MediaType, text: &str) -> Result<Option<Vec<Found>>, SourceError> {
        let s = settings(conn);
        let Some(asked) = plan_search(conn, vault, &s, t, today())? else { return Ok(None) };
        let result = run_search(f, &asked, t, text, s.show_adult);
        finish_search(conn, &asked, result, hides_anime(conn, vault, &s)?, now()).map(Some)
    }

    /// The three steps of an add, as the command runs them.
    fn add(conn: &mut Connection, dir: &Path, vault: &MemoryVault, f: &dyn Fetch, t: MediaType, source: &str, code: &str) -> Result<Added, SourceError> {
        let plan = plan_add(conn, vault, &settings(conn), t, source, code, today())?;
        let fetched = run_add(f, &plan);
        finish_add(conn, dir, &plan, fetched, now())
    }

    fn asked_by(conn: &Connection, vault: &MemoryVault, t: MediaType) -> Option<&'static str> {
        plan_search(conn, vault, &settings(conn), t, today()).unwrap().map(|a| a.source())
    }

    fn calls(conn: &Connection, source: &str) -> i64 {
        conn.query_row("SELECT coalesce(max(calls), 0) FROM source_status WHERE source = ?1", [source], |r| r.get(0)).unwrap()
    }

    fn attention(conn: &Connection, source: &str) -> bool {
        conn.query_row("SELECT coalesce(max(auth_failed), 0) FROM source_status WHERE source = ?1", [source], |r| r.get(0)).unwrap()
    }

    fn codes_of(conn: &Connection, id: i64) -> Vec<(String, String)> {
        conn.prepare("SELECT source, code FROM work_code WHERE work_id = ?1 ORDER BY source").unwrap().query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap()
    }

    fn files(dir: &Path, folder: &str) -> Vec<String> {
        match std::fs::read_dir(dir.join(folder)) {
            Ok(r) => r.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(),
            Err(_) => vec![],
        }
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn the_first_ready_source_answers_the_search() {
        let (_d, conn, vault) = setup();
        let rec = Recorded::new(&[(TVMAZE_SEARCH, 200, Some("tvmaze-search-breaking-bad.json")), (TMDB_SEARCH_TV, 200, Some("tmdb-search-tv.json"))]);
        let found = search(&conn, &vault, &rec, Series, "breaking bad").unwrap().unwrap();
        assert_eq!(found.iter().map(|f| (f.source.as_str(), f.code.as_str())).collect::<Vec<_>>(), [("tvmaze", "169"), ("tvmaze", "27845"), ("tvmaze", "1003")]);
        assert_eq!((calls(&conn, "tvmaze"), calls(&conn, "tmdb")), (1, 0));
        change(&conn, |s| s.sources_off = vec!["tvmaze".into()]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let found = search(&conn, &vault, &rec, Series, "breaking bad").unwrap().unwrap();
        assert_eq!(found.iter().map(|f| (f.source.as_str(), f.code.as_str())).collect::<Vec<_>>(), [("tmdb", "tv/1396")]);
        assert_eq!((calls(&conn, "tvmaze"), calls(&conn, "tmdb")), (1, 1));
    }

    #[test]
    fn off_keyless_or_refused_sources_are_skipped() {
        let (_d, conn, vault) = setup();
        // A Catalog (manami) never answers; MyAnimeList has no key yet.
        change(&conn, |s| *s.source_order.get_mut(&Anime).unwrap() = vec!["manami".into(), "myanimelist".into(), "kitsu".into()]);
        assert_eq!(asked_by(&conn, &vault, Anime), Some("kitsu"));
        vault.set("myanimelist", "mal-id").unwrap();
        assert_eq!(asked_by(&conn, &vault, Anime), Some("myanimelist"));
        change(&conn, |s| s.sources_off = vec!["myanimelist".into()]);
        assert_eq!(asked_by(&conn, &vault, Anime), Some("kitsu"));
        // A refused key leaves only IMDb (a Catalog) and MDBList (which only fills gaps).
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        assert_eq!(asked_by(&conn, &vault, Movie), Some("tmdb"));
        conn.execute("UPDATE source_status SET auth_failed = 1 WHERE source = 'tmdb'", []).unwrap();
        assert_eq!(asked_by(&conn, &vault, Movie), None);
    }

    #[test]
    fn no_ready_source_answers_none() {
        let (_d, conn, vault) = setup();
        let none = Recorded::new(&[]); // panics on any call
        assert!(search(&conn, &vault, &none, Movie, "matrix").unwrap().is_none());
        assert!(search(&conn, &vault, &none, Game, "zelda").unwrap().is_none());
        let rows: i64 = conn.query_row("SELECT count(*) FROM source_status", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0, "no call was counted");
    }

    #[test]
    fn the_sources_after_the_answer_only_fill_what_is_missing() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        let rec = Recorded::new(&[
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TMDB_FIND, 200, Some("tmdb-find-tv.json")),
            (TMDB_TV, 200, Some("tmdb-tv-details-pt.json")),
            (MDB_SHOW, 200, Some("mdblist-imdb-movie.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        assert_eq!((added.existing, added.missed.len()), (false, 0));
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.source.as_deref(), w.original_title.as_deref()), ("Breaking Bad", Some("tvmaze"), Some("Breaking Bad")));
        assert_eq!((w.synopsis.as_str(), w.creator.as_str(), w.total), ("Um professor de química entra para o crime.", "Vince Gilligan", Some(62)));
        let ratings: Vec<_> = w.ratings.iter().map(|r| (r.origin.as_str(), r.via.as_deref())).collect();
        assert_eq!(
            ratings,
            [("tvmaze", None), ("tmdb", None), ("imdb", Some("mdblist")), ("rotten_tomatoes", Some("mdblist")), ("metacritic", Some("mdblist")), ("letterboxd", Some("mdblist"))]
        );
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tmdb", "tv/1396"), ("tvmaze", "169")]));
        assert_eq!(calls(&conn, "mdblist"), 1);
        let shown = serde_json::to_string(&(&added, &w)).unwrap();
        assert!(!shown.contains(TMDB_KEY) && !shown.contains(MDB_KEY), "no key in what the screen gets");

        // The same rules the other way round: the base keeps its own Source, code and Portuguese synopsis.
        let tmdb_d = crate::sources::tmdb::details(&rec, Some(TMDB_KEY), Series, "tv/1396").unwrap();
        let tvmaze_d = crate::sources::tvmaze::details(&rec, None, Series, "169").unwrap();
        let m = merge(tmdb_d, tvmaze_d);
        assert_eq!((m.source.as_str(), m.code.as_str(), m.title.as_str(), m.synopsis_pt), ("tmdb", "tv/1396", "Breaking Bad (TMDB)", true));
        assert_eq!(m.codes, pairs(&[("imdb", "tt0903747"), ("tvmaze", "169")]));
        assert_eq!(m.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["tmdb", "tvmaze"]);
    }

    #[test]
    fn a_completing_source_that_fails_is_named_in_missed_and_the_work_is_added() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        let rec = Recorded::new(&[
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TMDB_FIND, 500, Some("not-json-example.html")),
            (MDB_SHOW, 401, Some("tmdb-invalid-key-example.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        assert_eq!((added.existing, added.missed.clone()), (false, vec!["tmdb".to_string(), "mdblist".to_string()]));
        assert_eq!(works::get(&conn, added.id).unwrap().title, "Breaking Bad");
        // Only a refused key needs attention; a site that is down does not.
        assert!(attention(&conn, "mdblist") && !attention(&conn, "tmdb"));
    }

    #[test]
    fn the_answer_failing_fails_the_add_and_writes_nothing() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        // Nothing else is recorded: a call to a Source that fills gaps would panic.
        let rec = Recorded::new(&[(TVMAZE_SHOW, 500, Some("not-json-example.html")), (TMDB_MOVIE, 401, Some("tmdb-invalid-key-example.json"))]);
        let e = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").err().unwrap();
        assert_eq!(e.to_string(), "The site answered with an error (status 500). Try again later.");
        let e = add(&mut conn, d.path(), &vault, &rec, Movie, "tmdb", "movie/603").err().unwrap();
        assert_eq!(e.to_string(), "TMDB refused the saved key. Check it in Settings › Sources.");
        assert!(attention(&conn, "tmdb"));
        assert!(works::list(&conn).unwrap().is_empty() && files(d.path(), "covers").is_empty());
        // Now the Source of the result is not ready: the add is refused before any call.
        let e = add(&mut conn, d.path(), &vault, &rec, Movie, "tmdb", "movie/603").err().unwrap();
        assert_eq!(e.to_string(), "TMDB is not ready any more. Check it in Settings › Sources.");
        for (t, source) in [(Movie, "tvmaze"), (Movie, "imdb"), (Movie, "nope")] {
            assert!(plan_add(&conn, &vault, &settings(&conn), t, source, "1", today()).is_err(), "{source}");
        }
    }

    #[test]
    fn works_already_in_the_list_are_not_found_again() {
        let (d, mut conn, vault) = setup();
        let rec = Recorded::new(&[
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
            (TVMAZE_SEARCH, 200, Some("tvmaze-search-breaking-bad.json")),
        ]);
        add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        let found = search(&conn, &vault, &rec, Series, "breaking bad").unwrap().unwrap();
        assert_eq!(found.iter().map(|f| f.code.as_str()).collect::<Vec<_>>(), ["27845", "1003"]);
    }

    #[test]
    fn japanese_animation_is_left_out_of_series_while_anime_is_on() {
        let (_d, conn, vault) = setup();
        let rec = Recorded::new(&[("https://api.tvmaze.com/search/shows?q=cowboy", 200, Some("tvmaze-search-anime.json"))]);
        let titles = |conn: &Connection| search(conn, &vault, &rec, Series, "cowboy").unwrap().unwrap().into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert!(anime_on(&settings(&conn)));
        assert_eq!(titles(&conn), ["Cartoon Example"]);
        change(&conn, |s| s.menu_types.iter_mut().filter(|x| x.key == "anime").for_each(|x| x.shown = false));
        assert!(!anime_on(&settings(&conn)));
        assert_eq!(titles(&conn), ["Cowboy Example", "Genre Example", "Cartoon Example"]);
    }

    #[test]
    fn japanese_animation_stays_when_no_anime_source_is_ready() {
        let (_d, conn, vault) = setup();
        let rec = Recorded::new(&[("https://api.tvmaze.com/search/shows?q=cowboy", 200, Some("tvmaze-search-anime.json"))]);
        change(&conn, |s| s.sources_off = vec!["kitsu".into()]);
        assert!(anime_on(&settings(&conn)));
        let titles: Vec<_> = search(&conn, &vault, &rec, Series, "cowboy").unwrap().unwrap().into_iter().map(|f| f.title).collect();
        assert_eq!(titles, ["Cowboy Example", "Genre Example", "Cartoon Example"]);
    }

    #[test]
    fn a_short_mal_query_is_said_once() {
        let (_d, conn, vault) = setup();
        vault.set("myanimelist", "mal-id").unwrap();
        let e = search(&conn, &vault, &Recorded::new(&[]), Anime, "ab").unwrap_err();
        assert_eq!(e.to_string(), "MyAnimeList needs at least 3 letters to search.");
    }

    #[test]
    fn a_work_already_listed_under_the_result_code_is_answered_without_a_call() {
        let (d, mut conn, vault) = setup();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]);
        let first = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        let none = Recorded::new(&[]); // panics on any call
        let again = add(&mut conn, d.path(), &vault, &none, Series, "tvmaze", "169").unwrap();
        assert_eq!(again, Added { id: first.id, existing: true, missed: vec![] });
        assert_eq!(calls(&conn, "tvmaze"), 1, "no call was counted either");
    }

    #[test]
    fn a_refused_key_during_search_marks_the_source_as_needing_attention() {
        let (_d, conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_SEARCH_MOVIE, 401, Some("tmdb-invalid-key-example.json")), (TVMAZE_SEARCH, 403, Some("not-json-example.html"))]);
        let e = search(&conn, &vault, &rec, Movie, "matrix").unwrap_err();
        assert_eq!(e.to_string(), "TMDB refused the saved key. Check it in Settings › Sources.");
        assert!(!format!("{e:?}").contains(TMDB_KEY));
        let card = crate::sources::sources_state(&conn, &vault, &[]).unwrap().into_iter().find(|s| s.id == "tmdb").unwrap();
        assert!(card.auth_failed && card.problem.is_some());
        assert!(search(&conn, &vault, &rec, Movie, "matrix").unwrap().is_none(), "no other Source answers movies");
        // Saving a key that works clears the mark.
        let ok = Recorded::new(&[("https://api.themoviedb.org/3/configuration?api_key=", 200, Some("tmdb-configuration-example.json"))]);
        crate::sources::save_key(&conn, &ok, &vault, "tmdb", TMDB_KEY, now()).unwrap();
        assert!(!attention(&conn, "tmdb"));
        assert_eq!(asked_by(&conn, &vault, Movie), Some("tmdb"));
        // A Source with no key is never marked: a 403 is only a failed search, named.
        let e = search(&conn, &vault, &rec, Series, "breaking bad").unwrap_err();
        assert_eq!(e.to_string(), "TVmaze could not be searched. The site answered with an error (status 403). Try again later.");
        assert!(!attention(&conn, "tvmaze"));
    }

    #[test]
    fn adding_twice_answers_the_same_work() {
        let (d, mut conn, vault) = setup();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]);
        let first = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        let second = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap();
        assert_eq!(second, Added { id: first.id, existing: true, missed: vec![] });
        assert!(!first.existing);
        assert_eq!((works::list(&conn).unwrap().len(), files(d.path(), "covers").len()), (1, 1));
    }

    #[test]
    fn the_cover_is_saved_as_a_source_cover_and_a_bad_image_leaves_none() {
        let (d, mut conn, vault) = setup();
        let rec = Recorded::new(&[
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
            (TVMAZE_BARE, 200, Some("tvmaze-show-no-image.json")),
            (TMDB_FIND_BARE, 200, Some("tmdb-find-tv.json")),
            (TMDB_TV, 200, Some("tmdb-tv-details-pt.json")),
            (TMDB_TV_COVER, 200, Some("image-example.png")),
            (TMDB_MOVIE, 200, Some("tmdb-movie-details.json")),
            (TMDB_MOVIE_COVER, 200, Some("not-json-example.html")),
        ]);
        let id = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "169").unwrap().id;
        let cover = works::get(&conn, id).unwrap().cover.unwrap();
        assert!(cover.starts_with(&format!("src-{id}-")) && cover.ends_with(".png"), "{cover}");
        assert_eq!(files(d.path(), "covers"), [cover]);
        // A show with no image of its own takes the cover of the Source that filled the gap, from that Source's site.
        vault.set("tmdb", TMDB_KEY).unwrap();
        let bare = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "170").unwrap().id;
        assert!(works::get(&conn, bare).unwrap().cover.unwrap().starts_with(&format!("src-{bare}-")));
        // A reply that is not an image leaves the work without a cover.
        let movie = add(&mut conn, d.path(), &vault, &rec, Movie, "tmdb", "movie/603").unwrap().id;
        assert_eq!(works::get(&conn, movie).unwrap().cover, None);
        assert_eq!(files(d.path(), "covers").len(), 2);
    }

    #[test]
    fn mdblist_completions_count_toward_its_daily_cap() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        let entries = [(TMDB_MOVIE, 200, Some("tmdb-movie-details.json")), (TMDB_MOVIE_COVER, 200, Some("image-example.png")), (MDB_MOVIE, 200, Some("mdblist-imdb-movie.json"))];
        let first = add(&mut conn, d.path(), &vault, &Recorded::new(&entries), Movie, "tmdb", "movie/603").unwrap();
        assert_eq!((first.missed.len(), calls(&conn, "tmdb"), calls(&conn, "mdblist")), (0, 1, 1));
        conn.execute("UPDATE source_status SET calls = 1000 WHERE source = 'mdblist'", []).unwrap();
        works::delete(&mut conn, first.id).unwrap();
        // Over the cap MDBList is not called (it is not recorded here), and it is not named in `missed`.
        let again = add(&mut conn, d.path(), &vault, &Recorded::new(&entries[..2]), Movie, "tmdb", "movie/603").unwrap();
        assert!(again.missed.is_empty());
        assert!(works::get(&conn, again.id).unwrap().ratings.iter().all(|r| r.via.is_none()));
        assert_eq!((calls(&conn, "tmdb"), calls(&conn, "mdblist")), (2, 1000));
    }

    #[test]
    fn a_thumb_from_a_site_the_source_does_not_use_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let none = Recorded::new(&[]); // panics on any call
        let url = "https://static.tvmaze.com/uploads/images/medium_portrait/501/1253519.jpg";
        assert!(thumb(&none, d.path(), "tmdb", url).is_err());
        assert!(thumb(&none, d.path(), "imdb", url).is_err());
        assert!(files(d.path(), "search").is_empty());
        let name = thumb(&Recorded::new(&[(url, 200, Some("image-example.png"))]), d.path(), "tvmaze", url).unwrap();
        assert!(name.ends_with(".png") && d.path().join("search").join(&name).is_file(), "{name}");
        // An address already saved is not fetched again.
        assert_eq!(thumb(&none, d.path(), "tvmaze", url).unwrap(), name);
    }

    #[derive(serde::Deserialize)]
    struct Known {
        r#type: MediaType,
        title: String,
        year: i32,
    }

    fn known_works() -> Vec<Known> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/known-works.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn known_works_list_is_well_formed() {
        let list = known_works();
        assert!((95..=110).contains(&list.len()), "{} works", list.len());
        for t in [Movie, Series, Anime, Manga, Book] {
            assert!(list.iter().filter(|k| k.r#type == t).count() >= 15, "{t:?}");
        }
        let mut seen = std::collections::HashSet::new();
        for k in &list {
            assert!(seen.insert(format!("{:?} {}", k.r#type, k.title.to_lowercase())), "{} is listed twice", k.title);
        }
    }

    /// Lowercase, no accents of the Latin alphabet and no punctuation: "Amélie" is "amelie", "Steins;Gate" is "steinsgate".
    fn fold(text: &str) -> String {
        text.to_lowercase()
            .chars()
            .map(|c| match c {
                'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                c => c,
            })
            .filter(|c| c.is_alphanumeric())
            .collect()
    }

    /// Uses the internet, so it never runs with the normal suite. The person runs it on purpose:
    ///   cargo test --manifest-path src-tauri/Cargo.toml known_works_are_found_live -- --ignored --nocapture
    /// Movies need TMDB: set MYLARPLIST_TMDB_KEY in the same terminal first, or they are skipped. The Windows vault is never read.
    #[test]
    #[ignore]
    fn known_works_are_found_live() {
        let web = crate::net::Web::new(env!("CARGO_PKG_VERSION"), false);
        let tmdb_key = std::env::var("MYLARPLIST_TMDB_KEY").ok().filter(|k| !k.trim().is_empty());
        let (mut checked, mut missed) = (0, Vec::new());
        for k in known_works() {
            let (source, key): (Search, Option<&str>) = match k.r#type {
                Series => (tvmaze::search, None),
                Anime => (kitsu::search, None),
                Manga => (mangadex::search, None),
                Book => (openlibrary::search, None),
                Movie if tmdb_key.is_some() => (tmdb::search, tmdb_key.as_deref()),
                _ => continue,
            };
            checked += 1;
            let found = match source(&web, key, k.r#type, &k.title, false) {
                Ok(list) => list.iter().take(5).any(|f| fold(&f.title) == fold(&k.title) && f.year.is_some_and(|y| (y - k.year).abs() <= 1)),
                Err(e) => {
                    println!("{:?} {}: {e}", k.r#type, k.title);
                    false
                }
            };
            if !found {
                missed.push(format!("{:?}: {} ({})", k.r#type, k.title, k.year));
            }
        }
        if tmdb_key.is_none() {
            println!("Movies skipped: set MYLARPLIST_TMDB_KEY in this terminal to check them with TMDB.");
        }
        println!("{} of {checked} found; missing:
{}", checked - missed.len(), missed.join("
"));
        assert!(missed.len() * 10 <= checked, "{} of {checked} were not found", missed.len());
    }
}
