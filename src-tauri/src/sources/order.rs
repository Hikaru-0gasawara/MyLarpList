//! The Source order of each Media Type: a downloaded Catalog answers a search first, then each ready Source, one per call; when a work is added, the other ready Sources only fill what is missing.
//! Like the key test, each operation has three steps: plan with the list locked, ask the Catalog and the Sources with no lock, write with the list locked.
use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{
    boardgamegeek, comicvine, count_call, gcd, igdb, itunes, kitsu, librivox, mangabaka, mangadex, mangaupdates, mdblist, musicbrainz, myanimelist, neodb, openlibrary, record, steam, synopsis, tmdb, tvmaze, vndb, wikipedia, youtube,
    KeyKind, SourceDef, SourceError, SOURCES,
};
use super::lists::{giving, Filter, Wanted};
use super::text::same_name;
use crate::catalog::find::{self, Hit};
use crate::catalog::{self, CatalogDef, Catalogs};
use crate::covers;
use crate::found::{shows, Details, Extra, Fact, Found, Person};
use crate::net::{fetch_image, serves, Fetch, NetError};
use crate::settings::Settings;
use crate::topics::{self, STARTER};
use crate::vault::Vault;
use crate::works::{self, Created, MediaType, Work};

/// The text, the page (from 1) and whether adult works count. Answers the page, and whether there is another.
type Search = fn(&dyn Fetch, Option<&str>, MediaType, &str, u32, bool) -> Result<(Vec<Found>, bool), NetError>;
/// The page (from 1) and whether adult works count. Answers the page, best known first, and whether there is another.
type Popular = fn(&dyn Fetch, Option<&str>, MediaType, u32, bool) -> Result<(Vec<Found>, bool), NetError>;
type Read = fn(&dyn Fetch, Option<&str>, MediaType, &str) -> Result<Details, NetError>;
/// The address of the small picture of the work with this code.
type Picture = fn(&dyn Fetch, Option<&str>, MediaType, &str) -> Result<Option<String>, NetError>;
/// The same for many works at once: the codes that have one, each with its address.
type Pictures = fn(&dyn Fetch, MediaType, &[String]) -> Result<Vec<(String, String)>, NetError>;
type Lookup = fn(&dyn Fetch, Option<&str>, MediaType, &[(String, String)]) -> Result<Option<Details>, NetError>;

// The roles. `imdb`, `manami` and `podcastindex` are only Catalogs: none of them answers live.
/// The Sources that answer a search and read the whole record of a result.
static ANSWER: [(&str, Search, Read); 19] = [
    ("tmdb", tmdb::search, tmdb::details),
    ("tvmaze", tvmaze::search, tvmaze::details),
    ("myanimelist", myanimelist::search, myanimelist::details),
    ("kitsu", kitsu::search, kitsu::details),
    ("mangadex", mangadex::search, mangadex::details),
    ("mangaupdates", mangaupdates::search, mangaupdates::details),
    ("openlibrary", openlibrary::search, openlibrary::details),
    ("mangabaka", mangabaka::search, mangabaka::details),
    ("igdb", igdb::search, igdb::details),
    ("steam", steam::search, steam::details),
    ("vndb", vndb::search, vndb::details),
    ("comicvine", comicvine::search, comicvine::details),
    ("gcd", gcd::search, gcd::details),
    ("musicbrainz", musicbrainz::search, musicbrainz::details),
    ("itunes", itunes::search, itunes::details),
    ("librivox", librivox::search, librivox::details),
    ("boardgamegeek", boardgamegeek::search, boardgamegeek::details),
    ("youtube", youtube::search, youtube::details),
    (wikipedia::ID, wikipedia::search, wikipedia::details),
];
/// The Sources that give a list of the best known works of a type.
static POPULAR: [(&str, Popular); 10] = [
    ("tmdb", tmdb::popular),
    ("myanimelist", myanimelist::popular),
    ("kitsu", kitsu::popular),
    ("openlibrary", openlibrary::popular),
    ("igdb", igdb::popular),
    ("steam", steam::popular),
    ("vndb", vndb::popular),
    ("musicbrainz", musicbrainz::popular),
    ("itunes", itunes::popular),
    ("boardgamegeek", boardgamegeek::popular),
];
/// The Sources that fill gaps: they find the work by a code another Source gave.
static COMPLETE: [(&str, Lookup); 17] = [
    ("tmdb", tmdb::lookup),
    ("tvmaze", tvmaze::lookup),
    ("myanimelist", myanimelist::lookup),
    ("mdblist", mdblist::lookup),
    ("kitsu", kitsu::lookup),
    ("openlibrary", openlibrary::lookup),
    ("mangadex", mangadex::lookup),
    ("mangabaka", mangabaka::lookup),
    ("igdb", igdb::lookup),
    ("steam", steam::lookup),
    ("vndb", vndb::lookup),
    ("comicvine", comicvine::lookup),
    ("musicbrainz", musicbrainz::lookup),
    ("itunes", itunes::lookup),
    ("boardgamegeek", boardgamegeek::lookup),
    ("neodb", neodb::lookup),
    (wikipedia::ID, wikipedia::lookup),
];
/// The title goes to a `Lookup` among the codes, under this name, for a Source that answers no search by code.
pub(crate) const TITLE: &str = "title";
/// So does whoever made it, to tell two works of one title apart.
pub(crate) const CREATOR: &str = "creator";
/// And its year, for the same reason: a remake has the title of the first one, and an album may have the name of another by the same artist.
pub(crate) const YEAR: &str = "year";

/// The Sources that give the picture of a Catalog result, and whose code each one asks with.
static PICTURE: [(&str, &str, Picture); 5] = [
    ("tmdb", "imdb", tmdb::picture),
    ("tvmaze", "imdb", tvmaze::picture),
    ("kitsu", "kitsu", kitsu::picture),
    ("openlibrary", "openlibrary", openlibrary::picture),
    (wikipedia::ID, "imdb", wikipedia::picture),
];

/// The Sources that take few calls, and give the pictures of all the results of a Catalog in one: the Catalog, and the Source.
static PICTURES: [(&str, &str, Pictures); 2] = [("vndb", "vndb", vndb::pictures), ("podcastindex", "itunes", itunes::pictures)];

/// A Source of the type that only fills gaps in it: TMDB has the anime among its series, and does not tell them apart in a search.
/// Its code is not the work's own either: the seasons of an anime are one series there, and each is a work here.
fn only_fills(id: &str, t: MediaType) -> bool {
    id == "tmdb" && t == MediaType::Anime
}

/// Wikipedia answers a search only of the types that no other Source without a key has whole. Of movies it is the last resort (see `plan_search`).
fn answers(id: &str, t: MediaType) -> bool {
    !only_fills(id, t) && (id != wikipedia::ID || matches!(t, MediaType::Movie | MediaType::Game | MediaType::BoardGame | MediaType::Comic))
}

fn answering(id: &str, t: MediaType) -> Option<(Search, Read)> {
    ANSWER.iter().find(|a| a.0 == id && answers(id, t)).map(|a| (a.1, a.2))
}

fn listing(id: &str, t: MediaType) -> Option<Popular> {
    POPULAR.iter().find(|p| p.0 == id && !only_fills(id, t)).map(|p| p.1)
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

    /// For the lists of what changed. Never leaves the crate.
    pub(crate) fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }
}

/// Where the record of the result comes from: its Source live, or a Catalog on this computer.
pub enum Base {
    Live(Asked, Read),
    Catalog(&'static CatalogDef),
}

/// Who fills the gaps: a ready Source by a code, or a downloaded Catalog by a code.
pub enum Fill {
    Live(Asked, Lookup),
    Catalog(&'static CatalogDef),
}

/// What an add asks: the base, then who fills gaps (those over their daily cap are left out). Holds keys: never serialized.
pub struct AddPlan {
    t: MediaType,
    code: String,
    base: Base,
    fill: Vec<Fill>,
    /// The work already listed under the result's own code: nothing is asked.
    existing: Option<i64>,
    /// A Sync's other codes, from the list: a Catalog base that gives no record starts from them.
    pub(crate) known: Vec<(String, String)>,
    /// Where to watch is kept for this country only (the settings' `watch_country`), so `merge` counts another as not sent.
    country: String,
    /// A Source that fills gaps was left out: its daily cap is spent, or it asked to slow down.
    capped: bool,
}

/// The Source a Catalog belongs to.
fn owner(def: &CatalogDef) -> &'static SourceDef {
    SOURCES.iter().find(|s| s.id == def.id).expect("every Catalog belongs to a Source")
}

impl AddPlan {
    /// The work already listed under the result's own code.
    pub fn existing(&self) -> Option<i64> {
        self.existing
    }

    /// The code of the result at its Source.
    pub(crate) fn code(&self) -> &str {
        &self.code
    }

    /// The Source of the result.
    pub(crate) fn source(&self) -> &'static SourceDef {
        match &self.base {
            Base::Live(asked, _) => asked.def,
            Base::Catalog(def) => owner(def),
        }
    }

    /// The Source of the result, then each that fills gaps.
    pub(crate) fn sources(&self) -> Vec<&'static str> {
        let fills = self.fill.iter().map(|f| match f {
            Fill::Live(asked, _) => asked.def.id,
            Fill::Catalog(def) => owner(def).id,
        });
        std::iter::once(self.source().id).chain(fills).collect()
    }
}

/// What the calls of an add brought back.
pub struct Fetched {
    pub(crate) details: Result<Details, NetError>,
    /// The Sources that fill gaps and failed.
    pub(crate) failed: Vec<(&'static SourceDef, NetError)>,
    /// Those that were not asked, since nothing they give was missing.
    pub(crate) skipped: Vec<&'static str>,
    pub(crate) cover: Option<(Vec<u8>, &'static str)>,
    /// The Source of the cover.
    pub(crate) cover_from: &'static str,
    /// A Source that fills gaps, or the cover, failed in a way that passes, or a daily cap is spent: the work has no `checked_at`, so it is checked another day.
    pub(crate) later: bool,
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
    for def in in_order(s, MediaType::Anime).into_iter().filter(|d| answering(d.id, MediaType::Anime).is_some()) {
        if ready(conn, vault, s, def)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The Sources of the type, in the person's order.
pub(crate) fn in_order(settings: &Settings, t: MediaType) -> Vec<&'static SourceDef> {
    settings.source_order.get(&t).into_iter().flatten().filter_map(|id| SOURCES.iter().find(|d| d.id == id)).collect()
}

/// Ready: on, with its key saved when it needs one, and no refused key. Answers it with that key.
pub(crate) fn ready(conn: &Connection, vault: &dyn Vault, settings: &Settings, def: &'static SourceDef) -> Result<Option<Asked>, SourceError> {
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

/// The same, for a Source that was ready a moment ago: that it is not any more is said in a sentence.
fn still_ready(conn: &Connection, vault: &dyn Vault, settings: &Settings, def: &'static SourceDef) -> Result<Asked, SourceError> {
    ready(conn, vault, settings, def)?.ok_or_else(|| SourceError::Refused(format!("{} is not ready any more. Check it in Settings › Sources.", def.name)))
}

/// What a failed call says. A Source whose saved key is refused (401 or 403) is also marked as needing attention.
pub(crate) fn failure(conn: &Connection, def: &SourceDef, e: NetError, now: NaiveDateTime) -> SourceError {
    match e {
        NetError::Status(code @ (401 | 403)) if def.key == KeyKind::Key => match record(conn, def.id, now, Some(&format!("The site refused the saved key (status {code}).")), true) {
            Ok(()) => SourceError::Refused(format!("{} refused the saved key. Check it in Settings › Sources.", def.name)),
            Err(db) => db,
        },
        e => e.into(),
    }
}

/// The same, of a Source that was asked for a list.
pub(crate) fn asked_failure(conn: &Connection, asked: &Asked, e: NetError, now: NaiveDateTime) -> SourceError {
    named_failure(conn, asked.def, e, now)
}

/// The same, for a whole operation: it names the Source, so the screen can say which one failed.
pub(crate) fn named_failure(conn: &Connection, def: &SourceDef, e: NetError, now: NaiveDateTime) -> SourceError {
    match failure(conn, def, e, now) {
        SourceError::Net(NetError::Said(s)) => SourceError::Said(s),
        SourceError::Net(e) => SourceError::Search(def.name, e),
        other => other,
    }
}

/// The first ready Source of the type that answers, in the person's order, with its call counted, passing over those in `skip`. `None`: no Source of the type is ready.
/// Every movie that Wikipedia has, TMDB and IMDb have too: it is only asked when neither was.
pub fn plan_search(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate, skip: &[String]) -> Result<Option<Asked>, SourceError> {
    first_ready(conn, vault, settings, t, today, |id| answering(id, t).is_some() && !skip.iter().any(|s| s == id) && (skip.is_empty() || t != MediaType::Movie || id != wikipedia::ID))
}

/// The first ready Source of the type, in the person's order, that is `wanted`, with its call counted.
pub(crate) fn first_ready(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate, wanted: impl Fn(&str) -> bool) -> Result<Option<Asked>, SourceError> {
    for def in in_order(settings, t).into_iter().filter(|d| wanted(d.id)) {
        if let Some(asked) = ready(conn, vault, settings, def)? {
            count_call(conn, def.id, today)?;
            return Ok(Some(asked));
        }
    }
    Ok(None)
}

/// The ready Sources of the type that are `wanted`, up to `most`, in the person's order, each with its call counted. One whose calls of today are spent is left out. One that `told` already counts among the most, and is not asked.
pub(crate) fn every_ready(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, today: NaiveDate, wanted: impl Fn(&str) -> bool, told: impl Fn(&str) -> bool, most: usize) -> Result<Vec<Asked>, SourceError> {
    let (mut all, mut left) = (vec![], most);
    for def in in_order(settings, t).into_iter().filter(|d| wanted(d.id)) {
        if left == 0 {
            break;
        }
        let Some(asked) = ready(conn, vault, settings, def)? else { continue };
        if !told(def.id) {
            match count_call(conn, def.id, today) {
                Err(SourceError::DailyCap(_)) => continue,
                other => all.extend(other.map(|()| asked).map(Some)?),
            }
        }
        left -= 1;
    }
    Ok(all)
}

/// The Source that gives one more page of what it answered, with its call counted.
pub fn plan_more(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, source: &str, today: NaiveDate) -> Result<Asked, SourceError> {
    let def = in_order(settings, t).into_iter().find(|d| d.id == source).ok_or(SourceError::Said("That Source does not serve this type of work."))?;
    let asked = still_ready(conn, vault, settings, def)?;
    count_call(conn, def.id, today)?;
    Ok(asked)
}

/// The search call, for one page. Needs no lock.
pub fn run_search(f: &dyn Fetch, asked: &Asked, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (search, _) = answering(asked.def.id, t).ok_or(NetError::Refused)?;
    search(f, asked.key.as_deref(), t, text, page, adult)
}

/// The ids, each once, in their order.
fn each_once(mut ids: Vec<i64>) -> Vec<i64> {
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(*id));
    ids
}

/// A live Source's answer. `before`: what the search asked until then (the Catalog, when it was searched). Japanese animation is left out while the anime type is on. A failure is said in `problem`, which names the Source.
pub fn finish_search(conn: &Connection, mut before: Vec<String>, asked: &Asked, result: Result<(Vec<Found>, bool), NetError>, anime_on: bool, now: NaiveDateTime) -> Result<SearchReply, SourceError> {
    before.push(asked.source().to_owned());
    let (found, more) = match result.map_err(|e| named_failure(conn, asked.def, e, now)) {
        Ok(found) => found,
        // The list itself could not be written.
        Err(e @ SourceError::Sql(_)) => return Err(e),
        // The next Source is still asked, so this is an answer too.
        Err(e) => return Ok(SearchReply { source: Some(asked.source()), catalog: false, found: vec![], in_list: vec![], more: false, asked: before, problem: Some(e.to_string()) }),
    };
    let have = works::codes_in_list(conn)?;
    let mut in_list = vec![];
    let found = found
        .into_iter()
        .filter(|f| {
            let work = have.get(&(f.source.clone(), f.code.clone()));
            in_list.extend(work);
            work.is_none() && !(anime_on && f.anime_like)
        })
        .collect();
    Ok(SearchReply { source: Some(asked.source()), catalog: false, found, in_list: each_once(in_list), more, asked: before, problem: None })
}

/// The Catalog of the type, when its Source is on and it is downloaded. Reads the Catalog's own file: never with the list locked, never on the async thread.
pub fn plan_catalog(settings: &Settings, catalogs: &Catalogs, t: MediaType) -> Option<&'static CatalogDef> {
    catalog::for_type(t).filter(|def| !settings.sources_off.iter().any(|o| o == def.id) && catalogs.installed(def.id).is_some())
}

/// What a search answers. `source` is the Source that answered, `None` when no Source of the type is ready; `catalog`: its Catalog, on this computer, answered.
/// `asked`: every Source this answer consulted, in order, which the next search of the same text and type skips.
#[derive(Debug, Serialize)]
pub struct SearchReply {
    pub source: Option<&'static str>,
    pub catalog: bool,
    pub found: Vec<Found>,
    /// The works of the list that the answer found, in its order, each once: they are not in `found`.
    pub in_list: Vec<i64>,
    /// The live Source has another page. A Catalog answers all at once.
    pub more: bool,
    pub asked: Vec<String>,
    /// Why the Source did not answer, in a sentence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// A Catalog in `asked` and `skip`. Not its bare id: the Open Library Catalog and the live Open Library share one, and skipping the Catalog must not skip the live search.
fn catalog_name(def: &CatalogDef) -> String {
    format!("catalog:{}", def.id)
}

/// The Catalog's turn in a search.
pub enum CatalogTurn {
    /// It found these: they answer, through `finish_catalog_search`.
    Found(&'static CatalogDef, Vec<Hit>),
    /// The first ready Source answers, after what was asked so far (the Catalog, when it was searched). With none ready, the second is the answer.
    Live(Vec<String>, Result<SearchReply, SourceError>),
}

/// The Catalog's turn in a search, before any live Source, unless it is in `skip`. Reads only the Catalog, so it runs with no list lock, off the async thread.
pub fn search_catalog(settings: &Settings, catalogs: &Catalogs, t: MediaType, text: &str, skip: &[String]) -> CatalogTurn {
    let Some(def) = plan_catalog(settings, catalogs, t).filter(|def| !skip.contains(&catalog_name(def))) else {
        return CatalogTurn::Live(vec![], Ok(SearchReply { source: None, catalog: false, found: vec![], in_list: vec![], more: false, asked: vec![], problem: None }));
    };
    let asked = vec![catalog_name(def)];
    match find::search(catalogs, def, t, text, settings.show_adult) {
        Ok(hits) if !hits.is_empty() => CatalogTurn::Found(def, hits),
        // It was searched: say it found nothing, not that no Source is ready.
        Ok(_) => CatalogTurn::Live(asked.clone(), Ok(SearchReply { source: Some(def.id), catalog: true, found: vec![], in_list: vec![], more: false, asked, problem: None })),
        // Its own sentence says how to get it back. It was asked: a live answer leaves it out of the next search, as it stays out of this one.
        Err(e) => CatalogTurn::Live(asked, Err(e.into())),
    }
}

/// The Catalog's answer. A result is already in the list by its own code or by any other code the Catalog knows for it.
pub fn finish_catalog_search(conn: &Connection, def: &'static CatalogDef, hits: Vec<Hit>) -> Result<SearchReply, SourceError> {
    let have = works::codes_in_list(conn)?;
    let mut in_list = vec![];
    let found = hits
        .into_iter()
        .filter(|h| {
            let before = in_list.len();
            in_list.extend(std::iter::once((h.found.source.clone(), h.found.code.clone())).chain(h.codes.iter().cloned()).filter_map(|c| have.get(&c)));
            in_list.len() == before
        })
        .map(|h| h.found)
        .collect();
    Ok(SearchReply { source: Some(def.id), catalog: true, found, in_list: each_once(in_list), more: false, asked: vec![catalog_name(def)], problem: None })
}

/// What a list of the best known works answers. The works already in the list stay in it.
#[derive(Debug, Serialize)]
pub struct DiscoverReply {
    /// Who gave `found`, or who failed. `None`: no Source of the type has a list, and no Catalog can give one.
    pub source: Option<&'static str>,
    /// Its Catalog, on this computer, gave it: `found` is then the whole list, and there is no other page.
    pub catalog: bool,
    pub found: Vec<Found>,
    pub more: bool,
    /// The Source whose Catalog, on this computer, knows the works of the type by votes: `best_known` reads it.
    pub titles: Option<&'static str>,
    /// What the type may be narrowed to (see `offer`): the topics, and what is rated best.
    pub topics: Vec<&'static str>,
    pub best: bool,
    /// Why there is no list, in a sentence.
    pub problem: Option<String>,
}

/// How many works the Catalog gives of a list that is narrowed.
const NARROWED: usize = 500;

/// The narrowed list from the Catalog of the type, so that nothing leaves this computer. `None`: there is no Catalog, or it has no word for the topic. Reads its file, like `best_known`.
pub fn by_catalog(settings: &Settings, catalogs: &Catalogs, t: MediaType, filter: &Filter) -> Option<DiscoverReply> {
    let def = plan_known(settings, catalogs, t).filter(|def| filter.topic.as_deref().is_none_or(|topic| find::genre(def, topic).is_some()))?;
    let reply = DiscoverReply { source: Some(def.id), catalog: true, found: vec![], more: false, titles: Some(def.id), topics: vec![], best: true, problem: None };
    Some(match find::listed(catalogs, def, t, settings.show_adult, filter, NARROWED) {
        Ok(found) => DiscoverReply { found, ..reply },
        Err(e) => DiscoverReply { problem: Some(e.to_string()), ..reply },
    })
}

/// Fills in what the type may be narrowed to: what a ready Source, or the Catalog that `reply` names, can answer.
pub fn offer(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, reply: &mut DiscoverReply) -> Result<(), SourceError> {
    let mut on = vec![];
    for def in in_order(settings, t) {
        if ready(conn, vault, settings, def)?.is_some() {
            on.push(def.id);
        }
    }
    let known = reply.titles.and_then(catalog::def);
    let gives = |w: Wanted| on.iter().any(|id| giving(id, t, &w).is_some());
    reply.best = known.is_some() || gives(Wanted::Best);
    // The IMDb Catalog answers for a genre with a decade or the best rated, which no other does: a genre it does not have would be refused there.
    reply.topics = STARTER.iter().copied().filter(|topic| match known.filter(|def| def.id == "imdb") {
        Some(def) => find::genre(def, topic).is_some(),
        None => gives(Wanted::Topic(topic.to_string())),
    }).collect();
    Ok(())
}

/// The Catalog of `plan_catalog`, when it has a list of the best known works of the type: manami and the Podcast Index count no votes, and the one of VNDB has only a small part of the games.
pub fn plan_known(settings: &Settings, catalogs: &Catalogs, t: MediaType) -> Option<&'static CatalogDef> {
    plan_catalog(settings, catalogs, t).filter(|def| ["imdb", "openlibrary"].contains(&def.id))
}

/// The works with the most votes in the Catalog of the type. Reads the Catalog's own file: never with the list locked, never on the async thread.
pub fn best_known(settings: &Settings, catalogs: &Catalogs, t: MediaType) -> Result<Vec<Found>, SourceError> {
    let def = plan_known(settings, catalogs, t).ok_or(SourceError::Said("No Catalog on this computer has a list of these works. Download one in Settings › Sources."))?;
    Ok(find::known(catalogs, def, t, settings.show_adult)?)
}

/// Who gives the list, with its call counted: for the first page (no `source`) the first ready Source that has one, in the person's order; for the next ones only the `source` of the first. `None`: the Catalog's turn.
/// `wanted`: another list than the best known works.
pub fn plan_popular(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, source: Option<&str>, wanted: Option<&Wanted>, today: NaiveDate) -> Result<Option<Asked>, SourceError> {
    match source {
        Some(source) => plan_more(conn, vault, settings, t, source, today).map(Some),
        None => first_ready(conn, vault, settings, t, today, |id| wanted.map_or_else(|| listing(id, t).is_some(), |w| giving(id, t, w).is_some())),
    }
}

/// One page of the list, from the Source of the plan, or the whole list from the Catalog. A failed call comes beside the reply, for `finish_popular`. Needs no lock, and never runs on the async thread.
pub fn run_popular(f: &dyn Fetch, catalogs: &Catalogs, settings: &Settings, asked: Option<Asked>, t: MediaType, wanted: Option<&Wanted>, page: u32) -> (DiscoverReply, Option<(Asked, NetError)>) {
    let known = plan_known(settings, catalogs, t);
    let reply = DiscoverReply { source: None, catalog: false, found: vec![], more: false, titles: known.map(|def| def.id), topics: vec![], best: false, problem: None };
    if let Some(asked) = asked {
        let reply = DiscoverReply { source: Some(asked.source()), ..reply };
        let (id, key, adult) = (asked.def.id, asked.key(), settings.show_adult);
        let answer = match wanted {
            None => listing(id, t).ok_or(NetError::Refused).and_then(|popular| popular(f, key, t, page, adult)),
            Some(w) => giving(id, t, w).ok_or(NetError::Refused).and_then(|listed| listed(f, key, t, w, page, adult)),
        };
        return match answer {
            Ok((mut found, more)) => {
                // Not every Source says the topics of a work in its lists, but it has the one it was asked for.
                if let Some(Wanted::Topic(topic)) = wanted {
                    found.iter_mut().for_each(|f| f.topics.push(topic.clone()));
                }
                (DiscoverReply { found, more, ..reply }, None)
            }
            Err(e) => (reply, Some((asked, e))),
        };
    }
    let Some(def) = known.filter(|_| wanted.is_none()) else { return (reply, None) };
    let reply = DiscoverReply { source: Some(def.id), catalog: true, ..reply };
    let reply = match find::known(catalogs, def, t, settings.show_adult) {
        Ok(found) => DiscoverReply { found, ..reply },
        Err(e) => DiscoverReply { problem: Some(e.to_string()), ..reply },
    };
    (reply, None)
}

/// The list as the screen gets it. A failed call is said in `problem`, and its refused key is marked. Japanese animation is left out while the anime type is on.
pub fn finish_popular(conn: &Connection, mut reply: DiscoverReply, failed: Option<(Asked, NetError)>, anime_on: bool, now: NaiveDateTime) -> Result<DiscoverReply, SourceError> {
    if let Some((asked, e)) = failed {
        match named_failure(conn, asked.def, e, now) {
            // The list itself could not be written.
            e @ SourceError::Sql(_) => return Err(e),
            e => reply.problem = Some(e.to_string()),
        }
    }
    reply.found.retain(|f| !(anime_on && f.anime_like));
    topics::known(conn, reply.found.iter_mut())?;
    Ok(reply)
}

/// What an add asks. A work already listed under the result's own code is answered without a call.
pub fn plan_add(conn: &Connection, vault: &dyn Vault, settings: &Settings, catalog: Option<&'static CatalogDef>, t: MediaType, source: &str, code: &str, today: NaiveDate) -> Result<AddPlan, SourceError> {
    let listed = conn.query_row("SELECT work_id FROM work_code WHERE source = ?1 AND code = ?2", [source, code], |r| r.get(0)).optional()?;
    plan_fetch(conn, vault, settings, catalog, t, source, code, listed, today, &[])
}

/// The base of the result and who fills its gaps. `catalog` is what `plan_catalog` answered for the type.
/// A live base is filled by every other ready Source of the type, in the order, and in its place by the Catalog of one that cannot be asked live. A Catalog base is filled by every ready Source that fills gaps, its own first: it knows best what its Catalog leaves out.
/// Every call is counted; one over its daily cap is left out, and so is what a Source in `busy` would fill: it asked to slow down. With `existing`, nothing is asked or counted.
pub(crate) fn plan_fetch(conn: &Connection, vault: &dyn Vault, settings: &Settings, catalog: Option<&'static CatalogDef>, t: MediaType, source: &str, code: &str, existing: Option<i64>, today: NaiveDate, busy: &[&str]) -> Result<AddPlan, SourceError> {
    let order = in_order(settings, t);
    let at = order.iter().position(|d| d.id == source).ok_or(SourceError::Said("That Source does not serve this type of work."))?;
    let def = order[at];
    let asked = still_ready(conn, vault, settings, def)?;
    let read = answering(source, t).map(|(_, read)| read);
    // The Catalog is the base when it is downloaded, or when its Source reads nothing live (IMDb, manami, Podcast Index).
    let base = match (catalog.filter(|c| c.id == source).or_else(|| catalog::def(source).filter(|_| read.is_none())), read) {
        (Some(own), _) => Base::Catalog(own),
        (None, Some(read)) => Base::Live(asked, read),
        (None, None) => return Err(SourceError::Said("That Source does not search for works.")),
    };
    let catalog = catalog.filter(|_| matches!(base, Base::Live(..)));
    let (own, others): (Vec<_>, Vec<_>) = order.iter().copied().partition(|d| d.id == source);
    let mut plan = AddPlan { t, code: code.to_owned(), base, fill: vec![], existing, known: vec![], country: settings.watch_country.clone(), capped: false };
    if existing.is_some() {
        return Ok(plan);
    }
    if let Base::Live(..) = plan.base {
        count_call(conn, def.id, today)?;
    }
    for def in own.into_iter().chain(others) {
        // A live base never shares its id with the Catalog: that case is a Catalog base.
        if def.id == source && matches!(plan.base, Base::Live(..)) {
            continue;
        }
        // A Source that is asked anyway says more than its Catalog.
        if let Some(c) = catalog.filter(|c| c.id == def.id && completing(c.id).is_none()) {
            plan.fill.push(Fill::Catalog(c));
            continue;
        }
        let Some(lookup) = completing(def.id) else { continue };
        let Some(asked) = ready(conn, vault, settings, def)? else { continue };
        if busy.contains(&def.id) {
            plan.capped = true;
            continue;
        }
        match count_call(conn, def.id, today) {
            Ok(()) => plan.fill.push(Fill::Live(asked, lookup)),
            // Over its daily cap: left out, and not "missed", since it was never asked.
            Err(SourceError::DailyCap(_)) => plan.capped = true,
            Err(e) => return Err(e),
        }
    }
    Ok(plan)
}

/// A record with only a Source and a code, for the Sources that fill gaps to complete.
pub(crate) fn empty(source: &str, code: &str, t: MediaType) -> Details {
    Details {
        source: source.to_owned(),
        code: code.to_owned(),
        media_type: t,
        title: String::new(),
        original_title: None,
        year: None,
        creator: String::new(),
        synopsis: String::new(),
        synopsis_pt: false,
        older: vec![],
        article: None,
        lead: false,
        cover: None,
        genres: vec![],
        total: None,
        volumes: None,
        release: None, latest: None, latest_from: None,
        codes: vec![],
        ratings: vec![],
        extras: vec![],
        episodes: None,
    }
}

/// The calls of an add, with no lock on the list.
pub fn run_add(f: &dyn Fetch, catalogs: &Catalogs, plan: &AddPlan) -> Fetched {
    run_fetch(f, catalogs, plan, |_| true)
}

/// Nothing that Wikipedia gives is missing: it is then not asked. Of an anime it also gives the code at TMDB, of a manga the days of its volumes, and of a book the characters and the genres, so it always is.
fn told(d: &Details) -> bool {
    let has = |kind: &str| d.extras.iter().any(|(_, e)| e.kind() == kind);
    let people = match d.media_type {
        MediaType::Movie | MediaType::Series => has("cast") && ["rotten_tomatoes", "metacritic"].iter().all(|o| d.ratings.iter().any(|r| r.origin == *o)),
        MediaType::Anime | MediaType::Manga | MediaType::Book => false,
        MediaType::Game | MediaType::Music => has("crew") && d.ratings.iter().any(|r| r.origin == "metacritic"),
        // Wikipedia may tell in Portuguese what the others tell in English.
        _ => has("crew") && d.synopsis_pt,
    };
    people && d.synopsis.chars().count() >= synopsis::THIN && d.cover.is_some()
}

/// The base, then each that fills gaps, by the codes gathered so far, then again each that did not know the work and whose code came later, then the cover when `wants` one from the Source that has it. Needs no lock.
pub(crate) fn run_fetch(f: &dyn Fetch, catalogs: &Catalogs, plan: &AddPlan, wants: impl Fn(&str) -> bool) -> Fetched {
    let nothing = |e| Fetched { details: Err(e), failed: vec![], skipped: vec![], cover: None, cover_from: plan.source().id, later: false };
    if plan.existing.is_some() {
        return nothing(NetError::NoAnswer);
    }
    // A single has the name of its album, and a Source asked for that name would answer the album.
    let named = |d: &Details| if d.extras.iter().any(|(_, e)| matches!(e, Extra::Facts(all) if d.media_type == MediaType::Music && all.iter().any(|f| f.key == "format" && f.value.starts_with("Single")))) { String::new() } else { d.title.clone() };
    let mut d = match &plan.base {
        Base::Live(asked, read) => match read(f, asked.key(), plan.t, &plan.code) {
            Ok(d) => d,
            Err(e) => return nothing(e),
        },
        // A row gone since the search, or a Catalog that cannot be read any more: the Sources that fill gaps start from the codes.
        Base::Catalog(def) => find::details(catalogs, def, plan.t, &plan.code).ok().flatten().unwrap_or_else(|| Details { codes: plan.known.clone(), ..empty(def.id, &plan.code, plan.t) }),
    };
    // A cover is only fetched from a site of the Source that gave it. A Catalog gives none.
    let mut cover_from = plan.source().id;
    let (mut failed, mut skipped, mut leads, mut strangers) = (vec![], vec![], vec![], vec![]);
    let once = plan.fill.iter().enumerate();
    for (again, (at, fill)) in once.clone().map(|f| (false, f)).chain(once.map(|f| (true, f))) {
        let id = match fill {
            Fill::Live(asked, _) => asked.def.id,
            Fill::Catalog(def) => owner(def).id,
        };
        if again && !strangers.contains(&at) {
            continue;
        }
        if !again && id == wikipedia::ID && told(&d) {
            skipped.push(wikipedia::ID);
            continue;
        }
        let codes: Vec<(String, String)> = [(d.source.clone(), d.code.clone()), (TITLE.to_owned(), named(&d)), (CREATOR.to_owned(), d.creator.clone())]
            .into_iter()
            .chain(d.year.map(|y| (YEAR.to_owned(), y.to_string())))
            // The codes saved with the work come last: a fresh one wins.
            .chain(d.codes.iter().chain(&leads).chain(&plan.known).cloned())
            .collect();
        let known = codes.iter().any(|(source, _)| source == id);
        if again && !known {
            continue;
        }
        let (by, more) = match fill {
            Fill::Live(asked, lookup) => (asked.def, lookup(f, asked.key(), plan.t, &codes)),
            // Only a Catalog that cannot be read fails here; it is named in `missed` like a Source that did not answer.
            Fill::Catalog(def) => (owner(def), find::lookup(catalogs, def, plan.t, &codes).map_err(|_| NetError::Unreadable)),
        };
        match more {
            Ok(Some(more)) => {
                if more.cover.is_some() && (d.cover.is_none() || small(cover_from) && !small(by.id)) {
                    d.cover = None; // the small one gives up its place
                    cover_from = by.id;
                }
                leads.extend(more.codes.iter().filter(|(s, _)| only_fills(s, plan.t)).cloned());
                d = merge(d, more, &plan.country);
            }
            Ok(None) if !known => strangers.push(at),
            Ok(None) => {}
            Err(e) => failed.push((by, e)),
        }
    }
    let cover = d.cover.as_deref().filter(|_| wants(cover_from)).map(|url| fetch_image(f, cover_from, url)).transpose();
    let later = plan.capped || failed.iter().map(|(_, e)| e).chain(cover.as_ref().err()).any(NetError::passes);
    Fetched { details: Ok(d), failed, skipped, cover: cover.ok().flatten(), cover_from, later }
}

/// What the calls gave, once the refused keys are marked: ready to be shown or saved. Holds no key.
pub struct Gathered {
    details: Details,
    cover: Option<(Vec<u8>, &'static str)>,
    cover_from: &'static str,
    missed: Vec<String>,
    later: bool,
}

impl Gathered {
    /// Every Source answered, and the cover came if there is one.
    pub fn whole(&self) -> bool {
        self.missed.is_empty() && (self.cover.is_some() || self.details.cover.is_none())
    }
}

/// A result as its page shows it, before the person decides.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// The work as it would be added. Its `id` is 0 and it has no `cover`, as it is not in the list.
    pub work: Option<Work>,
    /// The work of the list that the result already is; then there is no `work`.
    pub listed: Option<i64>,
    /// Its cover, a file of `<data>/search`.
    pub cover: Option<String>,
    /// The Sources that would have filled gaps but did not answer.
    pub missed: Vec<String>,
}

impl Preview {
    pub fn listed(id: i64) -> Preview {
        Preview { work: None, listed: Some(id), cover: None, missed: vec![] }
    }
}

/// Marks refused keys. When the result's Source failed, or nobody gave the work a title, there is nothing to show or save.
pub fn gather(conn: &Connection, plan: &AddPlan, fetched: Fetched, now: NaiveDateTime) -> Result<Gathered, SourceError> {
    let mut missed: Vec<String> = vec![];
    for (def, e) in fetched.failed {
        // Only a refused key is written; the add goes on without this Source.
        let _ = failure(conn, def, e, now);
        missed.push(def.id.to_owned());
    }
    let source = plan.source();
    let details = fetched.details.map_err(|e| failure(conn, source, e, now))?;
    if details.title.trim().is_empty() {
        return Err(SourceError::Refused(format!("{} no longer has this work. Search again.", source.name)));
    }
    Ok(Gathered { details, cover: fetched.cover, cover_from: fetched.cover_from, missed, later: fetched.later })
}

/// Shows what was gathered and writes nothing in the list. A cover that cannot be saved is left out.
pub fn preview(conn: &mut Connection, data_dir: &Path, g: &Gathered, now: NaiveDateTime) -> Result<Preview, SourceError> {
    let work = match works::preview_from_source(conn, &g.details, now)? {
        Ok(work) => work,
        Err(id) => return Ok(Preview::listed(id)),
    };
    let cover = g.cover.as_ref().zip(g.details.cover.as_deref()).and_then(|((bytes, ext), url)| covers::save_thumb(data_dir, url, bytes, ext).ok());
    Ok(Preview { work: Some(work), listed: None, cover, missed: g.missed.clone() })
}

/// Saves the work with all that was gathered, and its cover as `src-…`.
pub fn save(conn: &mut Connection, data_dir: &Path, g: Gathered, now: NaiveDateTime) -> Result<Added, SourceError> {
    let id = match works::create_from_source(conn, &g.details, now)? {
        Created::Existing(id) => return Ok(Added { id, existing: true, missed: vec![] }),
        Created::New(id) => id,
    };
    // A cover that cannot be saved leaves the work without one.
    if let Some((bytes, ext)) = g.cover {
        if let Ok(name) = covers::save_source_cover(data_dir, id, &bytes, ext, now) {
            if works::set_cover(conn, id, Some(&name), now).is_err() {
                covers::remove(data_dir, &name);
            }
            works::set_cover_small(conn, id, small(g.cover_from))?;
        }
    }
    if g.later {
        conn.execute("UPDATE work SET checked_at = NULL WHERE id = ?1", [id])?;
    }
    Ok(Added { id, existing: false, missed: g.missed })
}

/// The pictures of Wikipedia are small, so one from another Source takes their place.
pub(crate) fn small(cover_from: &str) -> bool {
    cover_from == wikipedia::ID
}

/// Whether the synopsis of `more` takes the place of the one of `base` (see `synopsis::better`). How a page starts never does, and gives way to any other.
fn tells_more(base: &Details, more: &Details) -> bool {
    match (base.lead, more.lead) {
        (false, true) if !base.synopsis.is_empty() => false,
        (true, false) if !more.synopsis.is_empty() => true,
        _ => synopsis::better((&base.synopsis, base.synopsis_pt), (&more.synopsis, more.synopsis_pt)),
    }
}

/// Fills only what `base` lacks, but a better synopsis replaces its own (see `tells_more`). The one that loses is kept in `older`.
/// Adds the codes of Sources `base` has no code for, the ratings of new origins and the sections of new kinds. `base` keeps its own Source and code.
/// A section that would write no row for `country` (see `Extra::row`) counts as not sent, so one of its kind is still taken.
/// Of two casts, or two crews, the one that shows more people and photos stays.
pub fn merge(mut base: Details, mut more: Details, country: &str) -> Details {
    if tells_more(&base, &more) {
        std::mem::swap(&mut base.synopsis, &mut more.synopsis);
        (base.synopsis_pt, base.article, base.lead) = (more.synopsis_pt, more.article, more.lead);
    }
    base.older.extend(more.older.into_iter().chain([more.synopsis]).filter(|old| !old.trim().is_empty()));
    if base.title.is_empty() {
        base.title = more.title;
    }
    base.original_title = base.original_title.or(more.original_title);
    base.year = base.year.or(more.year);
    if base.creator.is_empty() {
        base.creator = more.creator;
    }
    base.cover = base.cover.or(more.cover);
    // The subjects of a book are written by its readers, and may name no genre at all.
    if base.genres.is_empty() || base.media_type == MediaType::Book {
        base.genres.extend(more.genres);
    }
    base.total = base.total.or(more.total);
    base.volumes = base.volumes.or(more.volumes);
    base.release = base.release.or(more.release);
    if base.latest.is_none() {
        base.latest = more.latest;
        base.latest_from = more.latest_from;
    }
    for (source, code) in std::iter::once((more.source, more.code)).chain(more.codes) {
        // One item of Wikidata may be two works, such as a film in two volumes: its code does not tell them apart.
        if !code.trim().is_empty() && source != wikipedia::ID && !only_fills(&source, base.media_type) && source != base.source && !base.codes.iter().any(|(s, _)| *s == source) {
            base.codes.push((source, code));
        }
    }
    for r in more.ratings {
        if !base.ratings.iter().any(|b| b.origin == r.origin) {
            base.ratings.push(r);
        }
    }
    base.episodes = base.episodes.filter(|(_, e)| !e.is_empty()).or(more.episodes);
    let aloud = base.media_type == MediaType::Audiobook;
    let faces: HashMap<String, String> = base.extras.iter().chain(&more.extras)
        .filter_map(|(_, e)| if let Extra::Cast(all) | Extra::Crew(all) = e { Some(all) } else { None })
        .flatten()
        .filter_map(|p| Some((same_name(&p.name), p.photo.clone()?)))
        .collect();
    // The photo of one Source may stand next to the name that another gives: `thumb` asks whoever serves it.
    for people in base.extras.iter_mut().chain(&mut more.extras).filter_map(|(_, e)| if let Extra::Cast(all) | Extra::Crew(all) = e { Some(all) } else { None }) {
        for p in people.iter_mut().filter(|p| p.photo.is_none()) {
            p.photo = faces.get(&same_name(&p.name)).cloned();
        }
    }
    for (source, extra) in more.extras {
        // The facts of all of them stand in one list: each adds the ones the others do not have.
        if let Extra::Facts(new) = &extra {
            if let Some(Extra::Facts(have)) = base.extras.iter_mut().map(|(_, e)| e).find(|e| e.kind() == "facts") {
                // The day of an anime with its hour stands before one without, and its end goes with it: each was counted from its own start.
                let hour = |all: &[Fact]| all.iter().any(|f| f.key == "airs" && f.value.contains('T'));
                if hour(new) && !hour(have) {
                    have.retain(|h| !matches!(h.key.as_str(), "airs" | "until") || !new.iter().any(|n| n.key == h.key));
                }
                let more: Vec<_> = new.iter().filter(|n| !have.iter().any(|h| h.key == n.key)).cloned().collect();
                have.extend(more);
                continue;
            }
        }
        if let Extra::Cast(people) | Extra::Crew(people) = &extra {
            // Only its own Source tells who reads an audiobook aloud: the makers of the book never cost that name.
            let keeps = |have: &[Person]| !aloud || have.iter().all(|p| people.iter().any(|n| same_name(&n.name) == same_name(&p.name)));
            base.extras.retain(|(_, b)| b.kind() != extra.kind() || !matches!(b, Extra::Cast(have) | Extra::Crew(have) if shows(have) < shows(people) && keeps(have)));
        }
        if !base.extras.iter().any(|(_, b)| b.kind() == extra.kind() && b.row(country).is_some()) {
            base.extras.push((source, extra));
        }
    }
    base
}

/// A search thumbnail, saved in `<data>/search`: answers its file name. An address already saved is not fetched again.
/// A Source in `off` is refused before anything, so no image goes to a site the person turned off. It is the one that serves the image: `merge` may have put a photo next to a name of another.
pub fn thumb(f: &dyn Fetch, data_dir: &Path, off: &[String], source: &str, url: &str) -> Result<String, String> {
    let source = SOURCES.iter().map(|s| s.id).find(|id| serves(id, url)).unwrap_or(source);
    if off.iter().any(|o| o == source) {
        return Err("That Source is off.".to_owned());
    }
    if let Some(name) = covers::find_thumb(data_dir, url) {
        return Ok(name);
    }
    let (bytes, ext) = fetch_image(f, source, url).map_err(|e| e.to_string())?;
    covers::save_thumb(data_dir, url, &bytes, ext).map_err(|_| "The thumbnail could not be saved.".to_owned())
}

/// Who gives the picture of a Catalog result, and the one code it is asked with.
pub struct PicturePlan {
    asked: Asked,
    code: String,
    picture: Picture,
}

/// The name a picture found by code is kept under in `<data>/search`, so that the same result asks nobody again.
fn picture_name(source: &str, code: &str) -> String {
    format!("code:{source}/{code}")
}

/// The codes a picture of this Catalog result can be asked with. `Err`: the file already here. Reads the Catalog's own file: never with the list locked.
pub fn picture_codes(catalogs: &Catalogs, data_dir: &Path, t: MediaType, source: &str, code: &str) -> Result<Vec<(String, String)>, String> {
    if let Some(name) = covers::find_thumb(data_dir, &picture_name(source, code)) {
        return Err(name);
    }
    let known = catalog::def(source).and_then(|def| find::details(catalogs, def, t, code).ok().flatten()).map(|d| d.codes).unwrap_or_default();
    Ok(std::iter::once((source.to_owned(), code.to_owned())).chain(known).collect())
}

/// The first ready Source of the type, in the person's order, that knows one of the codes, with its call counted. `None`: the drawn cover stays, and nothing is sent.
pub fn plan_picture(conn: &Connection, vault: &dyn Vault, settings: &Settings, t: MediaType, codes: &[(String, String)], today: NaiveDate) -> Result<Option<PicturePlan>, SourceError> {
    for def in in_order(settings, t) {
        let Some((_, by, picture)) = PICTURE.iter().find(|p| p.0 == def.id) else { continue };
        let Some((_, code)) = codes.iter().find(|(s, _)| s == by) else { continue };
        if let Some(asked) = ready(conn, vault, settings, def)? {
            count_call(conn, def.id, today)?;
            return Ok(Some(PicturePlan { asked, code: code.clone(), picture: *picture }));
        }
    }
    Ok(None)
}

/// Asks for the picture and keeps it. Needs no lock. The image comes only from a site of the Source that gave its address.
pub fn run_picture(f: &dyn Fetch, data_dir: &Path, plan: &PicturePlan, t: MediaType, source: &str, code: &str) -> Result<Option<String>, NetError> {
    let Some(url) = (plan.picture)(f, plan.asked.key(), t, &plan.code)? else { return Ok(None) };
    let (bytes, ext) = fetch_image(f, plan.asked.def.id, &url)?;
    Ok(covers::save_thumb(data_dir, &picture_name(source, code), &bytes, ext).ok())
}

/// Who gives the pictures of many Catalog results in one call, and how each is called in the Catalog and there.
pub struct PicturesPlan {
    pictures: Pictures,
    codes: Vec<(String, String)>,
}

/// How each of these Catalog results is called at the Source that gives all their pictures at once. Empty: no Source does, or it knows none of them. Reads the Catalog's own file: never with the list locked.
pub fn pictures_codes(catalogs: &Catalogs, t: MediaType, source: &str, codes: Vec<String>) -> Vec<(String, String)> {
    let Some((_, by, _)) = PICTURES.iter().find(|p| p.0 == source) else { return vec![] };
    let there = |code: &String| {
        if *by == source {
            return Some(code.clone());
        }
        let known = find::details(catalogs, catalog::def(source)?, t, code).ok()??;
        known.codes.into_iter().find(|(s, _)| s == by).map(|(_, code)| code)
    };
    // As many as a search gives, and as VNDB answers at once.
    codes.into_iter().take(100).filter_map(|code| Some((there(&code)?, code))).map(|(there, code)| (code, there)).collect()
}

/// The Source of the pictures, when it is ready, with its call counted.
pub fn plan_pictures(conn: &Connection, vault: &dyn Vault, settings: &Settings, source: &str, codes: Vec<(String, String)>, today: NaiveDate) -> Result<Option<PicturesPlan>, SourceError> {
    let Some((_, by, pictures)) = PICTURES.iter().find(|p| p.0 == source && !codes.is_empty()) else { return Ok(None) };
    let def = SOURCES.iter().find(|s| s.id == *by).expect("a Source gives them");
    if ready(conn, vault, settings, def)?.is_none() {
        return Ok(None);
    }
    count_call(conn, def.id, today)?;
    Ok(Some(PicturesPlan { pictures: *pictures, codes }))
}

/// The address of each picture, by the code in the Catalog. Needs no lock.
pub fn run_pictures(f: &dyn Fetch, plan: &PicturesPlan, t: MediaType) -> Result<HashMap<String, String>, NetError> {
    let asked: Vec<String> = plan.codes.iter().map(|(_, there)| there.clone()).collect();
    let came: HashMap<String, String> = (plan.pictures)(f, t, &asked)?.into_iter().collect();
    Ok(plan.codes.iter().filter_map(|(code, there)| Some((code.clone(), came.get(there)?.clone()))).collect())
}

/// A failed picture says nothing on the screen, but a refused key is marked, so the next pictures do not send it again.
pub fn picture_failed(conn: &Connection, plan: &PicturePlan, e: NetError, now: NaiveDateTime) {
    let _ = failure(conn, plan.asked.def, e, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{Extra, Offer, OfferKind, Person, Popularity, Release, Trailer, Watch};
    use crate::catalog::find::catalogs_with;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::{self, MediaType::*};

    const TMDB_KEY: &str = "0123456789abcdef0123456789abcdef";
    const MDB_KEY: &str = "mdb-SEGREDO-key";

    const TVMAZE_SEARCH: &str = "https://api.tvmaze.com/search/shows?q=breaking%20bad";
    const TVMAZE_SHOW: &str = "https://api.tvmaze.com/shows/169?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_BARE: &str = "https://api.tvmaze.com/shows/170?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const TVMAZE_COVER: &str = "https://static.tvmaze.com/uploads/images/original_untouched/501/1253519.jpg";
    const TMDB_SEARCH_TV: &str = "https://api.themoviedb.org/3/search/tv?query=breaking%20bad&include_adult=false&language=en-US&page=1&api_key=";
    const TMDB_SEARCH_MOVIE: &str = "https://api.themoviedb.org/3/search/movie?query=matrix&include_adult=false&language=en-US&page=1&api_key=";
    const TMDB_SEARCH_OBSESSAO: &str = "https://api.themoviedb.org/3/search/movie?query=Obsess%C3%A3o&include_adult=false&language=en-US&page=1&api_key=";
    const TMDB_FIND: &str = "https://api.themoviedb.org/3/find/tt0903747?external_source=imdb_id&api_key=";
    const TMDB_FIND_BARE: &str = "https://api.themoviedb.org/3/find/tt0000170?external_source=imdb_id&api_key=";
    const TMDB_TV: &str = "https://api.themoviedb.org/3/tv/1396?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
    const TMDB_TV_COVER: &str = "https://image.tmdb.org/t/p/w500/ggFHVNu6YYI5L9pCfOacjizRGt.jpg";
    const TMDB_MOVIE: &str = "https://api.themoviedb.org/3/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
    const TMDB_MOVIE_COVER: &str = "https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg";
    // The MDBList answer only gives ratings, so the movie's answer stands for the show's too.
    const MDB_SHOW: &str = "https://api.mdblist.com/imdb/show/tt0903747?apikey=&append_to_response=keyword";
    const MDB_MOVIE: &str = "https://api.mdblist.com/imdb/movie/tt0133093?apikey=&append_to_response=keyword";
    const TVMAZE_BY_IMDB: &str = "https://api.tvmaze.com/lookup/shows?imdb=tt0903747";
    const TVMAZE_OTHER: &str = "https://api.tvmaze.com/shows/1690?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";
    const OL_WORK: &str = "https://openlibrary.org/works/OL893414W.json";
    const OL_EXTRA: &str = "https://openlibrary.org/search.json?q=key%3A%2Fworks%2FOL893414W&fields=author_name%2Cfirst_publish_year%2Cnumber_of_pages_median%2Cratings_average%2Cratings_count";
    const OL_COVER: &str = "https://covers.openlibrary.org/b/id/11481354-L.jpg";
    const OL_SEARCH: &str = "https://openlibrary.org/search.json?q=dune&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";
    const TMDB_POPULAR: &str = "https://api.themoviedb.org/3/movie/popular?language=en-US&page=1&api_key=";
    const TMDB_POPULAR_TV: &str = "https://api.themoviedb.org/3/tv/popular?language=en-US&page=1&api_key=";
    const KITSU_POPULAR: &str = "https://kitsu.app/api/edge/anime?sort=popularityRank&include=categories&fields%5Bcategories%5D=title&page%5Blimit%5D=20&page%5Boffset%5D=0";
    const KITSU_ONE_PIECE: &str = "https://kitsu.app/api/edge/anime/12?include=categories,mappings";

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

    /// What a search answers, as the command says it: the Source (`None`: nothing is ready), whether its Catalog answered, and what was found.
    type Reply = (Option<&'static str>, bool, Vec<Found>);

    fn parts(r: SearchReply) -> Reply {
        (r.source, r.catalog, r.found)
    }

    /// The steps of a search, as the command runs them: the Catalog's turn, then the first ready Source, each passing over those in `skip`.
    fn search_skipping(conn: &Connection, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch, t: MediaType, text: &str, skip: &[&str]) -> Result<SearchReply, SourceError> {
        let s = settings(conn);
        let skip: Vec<String> = skip.iter().map(|x| x.to_string()).collect();
        let (before, none_ready) = match search_catalog(&s, cat, t, text, &skip) {
            CatalogTurn::Found(def, hits) => return finish_catalog_search(conn, def, hits),
            CatalogTurn::Live(before, none_ready) => (before, none_ready),
        };
        let Some(asked) = plan_search(conn, vault, &s, t, today(), &skip)? else { return none_ready };
        let result = run_search(f, &asked, t, text, 1, s.show_adult);
        finish_search(conn, before, &asked, result, hides_anime(conn, vault, &s)?, now())
    }

    /// A first search: nothing skipped.
    fn search_in(conn: &Connection, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch, t: MediaType, text: &str) -> Result<Reply, SourceError> {
        search_skipping(conn, vault, cat, f, t, text, &[]).map(parts)
    }

    /// A search with no Catalog downloaded. `None`: no Source of the type is ready.
    fn search(conn: &Connection, vault: &MemoryVault, f: &dyn Fetch, t: MediaType, text: &str) -> Result<Option<Vec<Found>>, SourceError> {
        let d = tempfile::tempdir().unwrap();
        let reply = search_skipping(conn, vault, &Catalogs::new(d.path().join("catalogs")), f, t, text, &[])?;
        // The next Source is asked after one that failed, so a failure is an answer; here it is told apart.
        reply.problem.map_or(Ok(reply.source.map(|_| reply.found)), |why| Err(SourceError::Refused(why)))
    }

    /// The three steps of an add, as the command runs them.
    fn add_in(conn: &mut Connection, dir: &Path, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch, t: MediaType, source: &str, code: &str) -> Result<Added, SourceError> {
        let s = settings(conn);
        let plan = plan_add(conn, vault, &s, plan_catalog(&s, cat, t), t, source, code, today())?;
        if let Some(id) = plan.existing() {
            return Ok(Added { id, existing: true, missed: vec![] });
        }
        let fetched = run_add(f, cat, &plan);
        let gathered = gather(conn, &plan, fetched, now())?;
        save(conn, dir, gathered, now())
    }

    /// An add with no Catalog downloaded.
    fn add(conn: &mut Connection, dir: &Path, vault: &MemoryVault, f: &dyn Fetch, t: MediaType, source: &str, code: &str) -> Result<Added, SourceError> {
        add_in(conn, dir, vault, &Catalogs::new(dir.join("catalogs")), f, t, source, code)
    }

    /// A work in the list under this one code.
    fn listed(conn: &mut Connection, t: MediaType, source: &str, code: &str) -> i64 {
        let d = Details { title: "Listed".into(), ..empty(source, code, t) };
        match works::create_from_source(conn, &d, now()).unwrap() {
            Created::New(id) => id,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn merge_keeps_the_base_release_and_takes_latest_from_whoever_has_it() {
        let t = MediaType::Series;
        let with = |source: &str, release, latest: Option<&str>| Details { release, latest: latest.map(str::to_owned), latest_from: latest.map(|_| source.to_owned()), ..empty(source, "1", t) };
        let m = merge(with("tmdb", Some(Release::Running), None), with("tvmaze", Some(Release::Ended), Some("S02E03")), "BR");
        assert_eq!((m.release, m.latest.as_deref(), m.latest_from.as_deref()), (Some(Release::Running), Some("S02E03"), Some("tvmaze")));
        let m = merge(with("tvmaze", None, Some("S01E01")), with("tmdb", Some(Release::Ended), Some("S09E09")), "BR");
        assert_eq!((m.release, m.latest.as_deref(), m.latest_from.as_deref()), (Some(Release::Ended), Some("S01E01"), Some("tvmaze")));
    }

    #[test]
    fn merge_takes_the_day_of_an_anime_from_whoever_knows_its_hour() {
        let with = |source: &str, facts: &[(&str, &str)]| Details { extras: vec![(source.into(), Extra::Facts(facts.iter().map(|(k, v)| Fact { key: k.to_string(), value: v.to_string() }).collect()))], ..empty(source, "1", MediaType::Anime) };
        let told = |base, more| match &merge(base, more, "BR").extras[..] {
            [(_, Extra::Facts(all))] => all.iter().map(|f| format!("{}: {}", f.key, f.value)).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        let kitsu = || with("kitsu", &[("airs", "2026-10-04"), ("until", "2026-12-20"), ("format", "TV")]);
        let mal = || with("myanimelist", &[("format", "TV"), ("airs", "2026-10-05T00:30"), ("until", "2026-12-21")]);
        assert_eq!(told(kitsu(), mal()), ["format: TV", "airs: 2026-10-05T00:30", "until: 2026-12-21"]);
        assert_eq!(told(mal(), kitsu()), ["format: TV", "airs: 2026-10-05T00:30", "until: 2026-12-21"]);
    }

    #[test]
    fn merge_keeps_the_longer_of_two_crews() {
        let crew = |names: &[&str]| Extra::Crew(names.iter().map(|n| Person { name: n.to_string(), role: "Writer".into(), photo: None }).collect());
        let (short, long) = (crew(&["Ana"]), crew(&["Ana", "Bruno"]));
        let with = |source: &str, extra: &Extra| Details { extras: vec![(source.into(), extra.clone())], ..empty(source, "1", Series) };
        assert_eq!(merge(with("tvmaze", &short), with("tmdb", &long), "BR").extras, [("tmdb".to_string(), long.clone())]);
        assert_eq!(merge(with("tvmaze", &long), with("tmdb", &short), "BR").extras, [("tvmaze".to_string(), long)]);
        assert_eq!(merge(with("tvmaze", &short), with("tmdb", &short), "BR").extras, [("tvmaze".to_string(), short)]);
    }

    #[test]
    fn the_better_synopsis_stays_and_the_other_is_kept_to_find_works_that_have_it() {
        let text = |synopsis: &str, pt| Details { synopsis: synopsis.into(), synopsis_pt: pt, ..empty("tvmaze", "169", Series) };
        let told = |base: Details, more: Details| {
            let d = merge(base, more, "BR");
            (d.synopsis, d.older)
        };
        let (long, longer, pt) = ("x".repeat(400), "y".repeat(500), "z".repeat(300));
        let chose = |s: &str, other: &str| (s.to_string(), vec![other.to_string()]);
        assert_eq!(told(text(&long, false), text(&longer, false)), chose(&longer, &long));
        assert_eq!(told(text(&longer, false), text(&long, false)), chose(&longer, &long));
        assert_eq!(told(text(&long, false), text(&pt, true)), chose(&pt, &long));
        assert_eq!(told(text(&long, false), text("Curta.", true)), chose(&long, "Curta."));
        assert_eq!(told(text(&long, false), text("", true)), (long.clone(), vec![]));
        // How a page of Wikipedia starts is only for a work with no other text, however short.
        let lead = || Details { lead: true, article: Some("https://pt.wikipedia.org/wiki/A".into()), ..text(&longer, true) };
        assert_eq!(told(text("Short.", false), lead()), chose("Short.", &longer));
        let first = merge(text("", false), lead(), "BR");
        assert_eq!((first.synopsis.as_str(), first.lead, first.article.is_some()), (longer.as_str(), true, true));
        let then = merge(first, text("Short.", false), "BR");
        assert_eq!((then.synopsis.as_str(), then.lead, then.article), ("Short.", false, None));
    }

    #[test]
    fn a_movie_of_the_catalog_alone_gets_its_cover_text_and_cast_from_wikipedia() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        let api = "https://www.wikidata.org/w/api.php?action=";
        let page = "wikipedia.org/w/api.php?action=query&prop=extracts%7Cpageimages&explaintext=1&exsectionformat=wiki&piprop=thumbnail&pithumbsize=500&pilicense=any&redirects=1&format=json&formatversion=2&titles=";
        let rec = Recorded::new(&[
            (&format!("{api}query&list=search&srlimit=1&format=json&srsearch=haswbstatement%3AP345%3Dtt0100001"), 200, Some("wikidata-search-hand.json")),
            (&format!("{api}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9001"), 200, Some("wikidata-item-hand.json")),
            (&format!("{api}wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1%7CQ2%7CQ3%7CQ4"), 200, Some("wikidata-names-hand.json")),
            (&format!("https://pt.{page}A%20Mar%C3%A9"), 200, Some("wikipedia-pt-hand.json")),
            (&format!("https://en.{page}The%20Tide%20%28film%29"), 200, Some("wikipedia-en-hand.json")),
            ("https://upload.wikimedia.org/wikipedia/pt/1/10/A_Mare.jpg", 200, Some("image-example.png")),
        ]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Movie, "imdb", "tt0100001").unwrap();
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!(w.title, "Amelie", "the Catalog says the title");
        assert!(w.synopsis.starts_with("A Maré é um filme") && w.cover.is_some());
        assert_eq!(w.article.as_deref(), Some("https://pt.wikipedia.org/wiki/A%20Mar%C3%A9"));
        assert_eq!(w.cast.map(|c| (c.source, c.data.len())), Some(("wikipedia".to_string(), 2)));
        // The picture is small: one from another Source may take its place.
        assert!(conn.query_row("SELECT cover_small FROM work", [], |r| r.get::<_, bool>(0)).unwrap());
    }

    #[test]
    fn merge_takes_an_extra_only_when_the_base_has_none_of_its_kind() {
        let cast = |name: &str| Extra::Cast(vec![Person { name: name.into(), role: String::new(), photo: None }]);
        let trailer = Extra::Trailer(Trailer { url: "https://www.youtube.com/watch?v=abc".into(), name: "Trailer".into() });
        let base = Details { extras: vec![("tvmaze".into(), cast("From TVmaze"))], ..empty("tvmaze", "169", Series) };
        let more = Details { extras: vec![("tmdb".into(), cast("From TMDB")), ("tmdb".into(), trailer.clone())], ..empty("tmdb", "tv/1396", Series) };
        assert_eq!(merge(base, more, "BR").extras, [("tvmaze".to_string(), cast("From TVmaze")), ("tmdb".to_string(), trailer)]);
        // A section that would write no row counts as not sent: an empty list, a popularity with no number, no offers in the chosen country.
        let watch = |country: &str| Extra::Watch(vec![Watch { country: country.into(), offers: vec![Offer { kind: OfferKind::Stream, name: "Netflix".into(), logo: None }] }]);
        let ranked = Extra::Popularity(Popularity { rank: Some(3), members: None });
        let base = Details {
            extras: vec![("tvmaze".into(), Extra::Cast(vec![])), ("tvmaze".into(), watch("US")), ("tvmaze".into(), Extra::Popularity(Popularity { rank: None, members: None }))],
            ..empty("tvmaze", "169", Series)
        };
        let more = Details { extras: vec![("tmdb".into(), cast("From TMDB")), ("tmdb".into(), watch("BR")), ("tmdb".into(), ranked.clone())], ..empty("tmdb", "tv/1396", Series) };
        let kept: Vec<_> = merge(base, more, "BR").extras.into_iter().filter(|(s, _)| s == "tmdb").map(|(_, e)| e).collect();
        assert_eq!(kept, [cast("From TMDB"), watch("BR"), ranked]);
    }

    fn found_codes(found: &[Found]) -> Vec<(&str, &str)> {
        found.iter().map(|f| (f.source.as_str(), f.code.as_str())).collect()
    }

    fn asked_by(conn: &Connection, vault: &MemoryVault, t: MediaType) -> Option<&'static str> {
        plan_search(conn, vault, &settings(conn), t, today(), &[]).unwrap().map(|a| a.source())
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|x| x.to_string()).collect()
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
        change(&conn, |s| *s.source_order.get_mut(&Anime).unwrap() = ["tmdb", "manami", "myanimelist", "kitsu", "wikipedia"].map(String::from).into());
        assert_eq!(asked_by(&conn, &vault, Anime), Some("kitsu"));
        vault.set("myanimelist", "mal-id").unwrap();
        assert_eq!(asked_by(&conn, &vault, Anime), Some("myanimelist"));
        change(&conn, |s| s.sources_off = vec!["myanimelist".into()]);
        assert_eq!(asked_by(&conn, &vault, Anime), Some("kitsu"));
        // A refused key leaves only IMDb (a Catalog) and MDBList (which only fills gaps).
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        assert_eq!(asked_by(&conn, &vault, Movie), Some("tmdb"));
        assert_eq!(asked_by(&conn, &vault, Anime), Some("kitsu"), "TMDB is first there, and only fills gaps of an anime");
        conn.execute("UPDATE source_status SET auth_failed = 1 WHERE source = 'tmdb'", []).unwrap();
        // Then the last resort of movies answers.
        assert_eq!(asked_by(&conn, &vault, Movie), Some("wikipedia"));
        change(&conn, |s| s.sources_off.push("wikipedia".into()));
        assert_eq!(asked_by(&conn, &vault, Movie), None);
    }

    #[test]
    fn each_source_asks_the_page_wanted_and_says_whether_there_is_another() {
        // 120 works or 3 pages, written the way of each Source.
        const MORE: &str = "search-more-hand.json";
        let ask = |source: &str, t, page, url: &str, file| {
            let asked = Asked { def: SOURCES.iter().find(|d| d.id == source).unwrap(), key: Some("k".into()) };
            run_search(&Recorded::new(&[(url, 200, Some(file))]), &asked, t, "one piece", page, false).unwrap().1
        };
        let tmdb = |page: u32| ask("tmdb", Movie, page, &format!("https://api.themoviedb.org/3/search/movie?query=one%20piece&include_adult=false&language=en-US&page={page}"), MORE);
        let dex = |page: u32, offset: u32| {
            let url = format!("https://api.mangadex.org/manga?title=one%20piece&limit=50&offset={offset}&order%5Brelevance%5D=desc&includes%5B%5D=cover_art&includes%5B%5D=author&contentRating%5B%5D=safe&contentRating%5B%5D=suggestive");
            ask("mangadex", Manga, page, &url, MORE)
        };
        let updates = |page: u32| ask("mangaupdates", Manga, page, &format!("POST https://api.mangaupdates.com/v1/series/search {{\"search\":\"one piece\",\"page\":{page},\"perpage\":50}}"), MORE);
        let books = |page: u32| ask("openlibrary", Book, page, &format!("https://openlibrary.org/search.json?q=one%20piece&limit=50&page={page}&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i"), MORE);
        assert_eq!([tmdb(1), tmdb(2), tmdb(3)], [true, true, false]);
        assert_eq!([dex(1, 0), dex(2, 50), dex(3, 100)], [true, true, false]);
        assert_eq!([updates(1), updates(2), updates(3)], [true, true, false]);
        assert_eq!([books(1), books(2), books(3)], [true, true, false]);
        // These two give the address of the next page while there is one.
        let kitsu = |offset: u32, page, file| ask("kitsu", Anime, page, &format!("https://kitsu.app/api/edge/anime?filter%5Btext%5D=one%20piece&page%5Blimit%5D=20&page%5Boffset%5D={offset}"), file);
        assert_eq!([kitsu(0, 1, MORE), kitsu(20, 2, MORE), kitsu(40, 3, "kitsu-search-hand.json")], [true, true, false]);
        let mal = |offset: u32, page, file| ask("myanimelist", Anime, page, &format!("https://api.myanimelist.net/v2/anime?q=one%20piece&limit=50&offset={offset}&nsfw=false&fields=id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres"), file);
        assert_eq!([mal(0, 1, MORE), mal(50, 2, MORE), mal(100, 3, "myanimelist-search-anime.json")], [true, true, false]);
    }

    #[test]
    fn one_more_page_asks_only_the_source_that_answered_and_counts_its_call() {
        let (_d, conn, vault) = setup();
        let calls = |source: &str| -> i64 { conn.query_row("SELECT ifnull(sum(calls), 0) FROM source_status WHERE source = ?1", [source], |r| r.get(0)).unwrap() };
        let more = |t, source: &str| plan_more(&conn, &vault, &settings(&conn), t, source, today()).map(|a| a.source()).map_err(|e| e.to_string());
        assert_eq!(more(Manga, "mangaupdates"), Ok("mangaupdates"));
        assert_eq!((calls("mangaupdates"), calls("mangadex")), (1, 0));
        // Turned off meanwhile, without its key, or of another type: refused, and nothing is counted.
        change(&conn, |s| s.sources_off = vec!["mangadex".into()]);
        assert_eq!(more(Manga, "mangadex"), Err("MangaDex is not ready any more. Check it in Settings › Sources.".into()));
        assert_eq!(more(Movie, "tmdb"), Err("TMDB is not ready any more. Check it in Settings › Sources.".into()));
        assert_eq!(more(Movie, "mangadex"), Err("That Source does not serve this type of work.".into()));
        assert_eq!(calls("mangadex") + calls("tmdb"), 0);
    }

    /// The steps of a popular list, as the command runs them.
    fn popular(conn: &Connection, vault: &MemoryVault, cat: &Catalogs, f: &dyn Fetch, t: MediaType, source: Option<&str>, page: u32) -> Result<DiscoverReply, SourceError> {
        let s = settings(conn);
        let asked = plan_popular(conn, vault, &s, t, source, None, today())?;
        let (reply, failed) = run_popular(f, cat, &s, asked, t, None, page);
        finish_popular(conn, reply, failed, hides_anime(conn, vault, &s)?, now())
    }

    fn no_catalogs() -> Catalogs {
        Catalogs::new(tempfile::tempdir().unwrap().path().join("catalogs"))
    }

    #[test]
    fn the_first_ready_source_with_a_list_gives_it_in_the_persons_order() {
        let (_d, conn, vault) = setup();
        let mal = format!("https://api.myanimelist.net/v2/anime/ranking?ranking_type=bypopularity&limit=50&offset=0&nsfw=false&fields={}", "id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres");
        let rec = Recorded::new(&[(KITSU_POPULAR, 200, Some("kitsu-search-anime-one-piece.json")), (&mal, 200, Some("myanimelist-search-anime.json")), (TMDB_POPULAR_TV, 200, Some("tmdb-search-tv.json"))]);
        let from = |t| {
            let r = popular(&conn, &vault, &no_catalogs(), &rec, t, None, 1).unwrap();
            assert!(r.found.iter().all(|f| Some(f.source.as_str()) == r.source) && !r.catalog && r.titles.is_none() && r.problem.is_none());
            (r.source, r.found.is_empty())
        };
        // MyAnimeList comes first, but it has no key yet.
        assert_eq!((from(Anime), calls(&conn, "kitsu")), ((Some("kitsu"), false), 1));
        vault.set("myanimelist", "mal-id").unwrap();
        assert_eq!((from(Anime), calls(&conn, "kitsu"), calls(&conn, "myanimelist")), ((Some("myanimelist"), false), 1, 1));
        change(&conn, |s| *s.source_order.get_mut(&Anime).unwrap() = ["kitsu", "myanimelist", "manami", "wikipedia", "tmdb"].map(String::from).into());
        assert_eq!(from(Anime), (Some("kitsu"), false));
        change(&conn, |s| s.sources_off = vec!["kitsu".into()]);
        assert_eq!(from(Anime), (Some("myanimelist"), false));
        // TVmaze is ready and first for series, but it has no list.
        assert_eq!(from(Series), (None, true));
        vault.set("tmdb", TMDB_KEY).unwrap();
        assert_eq!((from(Series), calls(&conn, "tvmaze")), ((Some("tmdb"), false), 0));
    }

    #[test]
    fn the_next_page_of_a_list_asks_only_the_source_of_the_first() {
        let (_d, conn, vault) = setup();
        vault.set("myanimelist", "mal-id").unwrap();
        let rec = Recorded::new(&[("https://kitsu.app/api/edge/anime?sort=popularityRank&include=categories&fields%5Bcategories%5D=title&page%5Blimit%5D=20&page%5Boffset%5D=20", 200, Some("search-more-hand.json"))]);
        let r = popular(&conn, &vault, &no_catalogs(), &rec, Anime, Some("kitsu"), 2).unwrap();
        assert_eq!((r.source, r.more, calls(&conn, "kitsu"), calls(&conn, "myanimelist")), (Some("kitsu"), true, 1, 0));
        change(&conn, |s| s.sources_off = vec!["kitsu".into()]);
        let e = popular(&conn, &vault, &no_catalogs(), &rec, Anime, Some("kitsu"), 3).unwrap_err();
        assert_eq!(e.to_string(), "Kitsu is not ready any more. Check it in Settings › Sources.");
    }

    #[test]
    fn the_catalog_gives_the_list_when_no_live_source_is_ready() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb", "openlibrary", "manami"]);
        let none = Recorded::new(&[]); // panics on any call
        let r = popular(&conn, &vault, &cat, &none, Movie, None, 1).unwrap();
        assert_eq!((r.source, r.catalog, r.more, r.titles, r.problem), (Some("imdb"), true, false, Some("imdb"), None));
        assert_eq!(r.found[0].code, "tt0100001");
        assert_eq!(best_known(&settings(&conn), &cat, Movie).unwrap(), r.found);
        // A live Source gives its list, and the Catalog is still named.
        let rec = Recorded::new(&[("https://openlibrary.org/search.json?q=readinglog_count%3A%5B100%20TO%20%2A%5D&sort=readinglog&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i", 200, Some("openlibrary-search-dune.json"))]);
        let r = popular(&conn, &vault, &cat, &rec, Book, None, 1).unwrap();
        assert_eq!((r.source, r.catalog, r.found.len(), r.titles), (Some("openlibrary"), false, 3, Some("openlibrary")));
        // manami counts no votes, and a Source that is off gives neither its list nor its Catalog.
        change(&conn, |s| s.sources_off = names(&["kitsu", "openlibrary", "steam", "vndb"]));
        for t in [Anime, Book, Game] {
            let r = popular(&conn, &vault, &cat, &none, t, None, 1).unwrap();
            assert_eq!((r.source, r.catalog, r.found.len(), r.titles, r.problem), (None, false, 0, None, None), "{t:?}");
            assert_eq!(best_known(&settings(&conn), &cat, t).unwrap_err().to_string(), "No Catalog on this computer has a list of these works. Download one in Settings › Sources.");
        }
    }

    #[test]
    fn a_catalog_that_cannot_be_read_is_the_problem_of_the_list() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = broken_imdb();
        let r = popular(&conn, &vault, &cat, &Recorded::new(&[]), Movie, None, 1).unwrap();
        let said = "The IMDb Catalog could not be read. Download it again in Settings › Sources.";
        assert_eq!((r.source, r.found.len(), r.problem.as_deref()), (Some("imdb"), 0, Some(said)));
        assert_eq!(best_known(&settings(&conn), &cat, Movie).unwrap_err().to_string(), said);
    }

    #[test]
    fn a_failed_list_is_a_problem_and_a_refused_key_is_marked() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let ask = |status| popular(&conn, &vault, &cat, &Recorded::new(&[(TMDB_POPULAR, status, Some("tmdb-invalid-key-example.json"))]), Movie, None, 1).unwrap();
        let r = ask(500);
        assert_eq!((r.source, r.catalog, r.found.len(), r.more, r.titles), (Some("tmdb"), false, 0, false, Some("imdb")));
        assert_eq!(r.problem.as_deref(), Some("TMDB could not be searched online. The site answered with an error (status 500). Try again later."));
        assert!(!attention(&conn, "tmdb"));
        assert_eq!(ask(401).problem.as_deref(), Some("TMDB refused the saved key. Check it in Settings › Sources."));
        assert!(attention(&conn, "tmdb"));
        // Its key refused, TMDB is not ready any more: the Catalog's turn.
        assert_eq!(ask(401).source, Some("imdb"));
        assert_eq!(calls(&conn, "tmdb"), 2);
    }

    #[test]
    fn a_list_keeps_the_works_already_in_the_list() {
        let (_d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        listed(&mut conn, Movie, "tmdb", "movie/603");
        let r = popular(&conn, &vault, &no_catalogs(), &Recorded::new(&[(TMDB_POPULAR, 200, Some("tmdb-search-movie.json"))]), Movie, None, 1).unwrap();
        assert_eq!(r.found[0].code, "movie/603");
    }

    #[test]
    fn japanese_animation_leaves_the_popular_movies_only_while_anime_has_its_own_list() {
        let (_d, conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_POPULAR, 200, Some("tmdb-search-movie.json"))]);
        let titles = || popular(&conn, &vault, &no_catalogs(), &rec, Movie, None, 1).unwrap().found.into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles(), ["The Matrix"]);
        change(&conn, |s| s.menu_types.iter_mut().filter(|x| x.key == "anime").for_each(|x| x.shown = false));
        assert_eq!(titles(), ["The Matrix", "Spirited Away"]);
    }

    #[test]
    fn the_screen_reads_a_list_by_these_names() {
        let (_d, conn, vault) = setup();
        let reply = popular(&conn, &vault, &no_catalogs(), &Recorded::new(&[]), Movie, None, 1).unwrap();
        assert_eq!(serde_json::to_value(reply).unwrap(), serde_json::json!({ "source": null, "catalog": false, "found": [], "more": false, "titles": null, "topics": [], "best": false, "problem": null }));
    }

    #[test]
    fn no_ready_source_answers_none() {
        let (_d, conn, vault) = setup();
        let none = Recorded::new(&[]); // panics on any call
        change(&conn, |s| s.sources_off = names(&["steam", "vndb", "wikipedia"]));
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
        assert!(w.synopsis.starts_with("Breaking Bad follows"), "a line of Portuguese says less than half of it");
        assert_eq!((w.creator.as_str(), w.total), ("Vince Gilligan", Some(62)));
        let ratings: Vec<_> = w.ratings.iter().map(|r| (r.origin.as_str(), r.via.as_deref())).collect();
        assert_eq!(
            ratings,
            [("tvmaze", None), ("tmdb", None), ("imdb", Some("mdblist")), ("rotten_tomatoes", Some("mdblist")), ("rotten_tomatoes_audience", Some("mdblist")), ("metacritic", Some("mdblist")), ("letterboxd", Some("mdblist"))]
        );
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tmdb", "tv/1396"), ("tvmaze", "169")]));
        assert_eq!(calls(&conn, "mdblist"), 1);
        let shown = serde_json::to_string(&(&added, &w)).unwrap();
        assert!(!shown.contains(TMDB_KEY) && !shown.contains(MDB_KEY), "no key in what the screen gets");

        // The same rules the other way round: the base keeps its own Source and code, and its line of Portuguese gives way to a whole text.
        let tmdb_d = crate::sources::tmdb::details(&rec, Some(TMDB_KEY), Series, "tv/1396").unwrap();
        let tvmaze_d = crate::sources::tvmaze::details(&rec, None, Series, "169").unwrap();
        let m = merge(tmdb_d, tvmaze_d, "BR");
        assert_eq!((m.source.as_str(), m.code.as_str(), m.title.as_str(), m.synopsis_pt), ("tmdb", "tv/1396", "Breaking Bad (TMDB)", false));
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
        // MDBList neither reads a work live nor has a Catalog.
        for (t, source) in [(Movie, "tvmaze"), (Movie, "mdblist"), (Movie, "nope")] {
            assert!(plan_add(&conn, &vault, &settings(&conn), None, t, source, "1", today()).is_err(), "{source}");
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
    fn the_source_after_one_that_failed_is_still_asked() {
        let (d, conn, vault) = setup();
        let cat = Catalogs::new(d.path().join("catalogs"));
        let first = "https://musicbrainz.org/ws/2/release-group?fmt=json&limit=50&offset=0&query=%2B%28the%20tide%29%20releases%3A%5B5%20TO%20%2A%5D%5E6%20releases%3A%5B20%20TO%20%2A%5D%5E6%20releases%3A%5B50%20TO%20%2A%5D%5E6%20primarytype%3A%28album%20OR%20ep%29%5E3%20status%3Aofficial%5E2";
        let rec = Recorded::new(&[(first, 503, Some("not-json-example.html")), ("https://itunes.apple.com/search?media=music&entity=album&term=the%20tide&limit=50&country=BR&lang=en_us", 200, Some("itunes-search-album-hand.json"))]);
        let reply = search_skipping(&conn, &vault, &cat, &rec, MediaType::Music, "the tide", &[]).unwrap();
        assert_eq!((reply.source, reply.asked.clone(), reply.found.len()), (Some("musicbrainz"), vec!["musicbrainz".to_string()], 0));
        assert_eq!(reply.problem.as_deref(), Some("MusicBrainz could not be searched online. The site answered with an error (status 503). Try again later."));
        let next = search_skipping(&conn, &vault, &cat, &rec, MediaType::Music, "the tide", &["musicbrainz"]).unwrap();
        assert_eq!((next.source, next.found.len(), next.problem), (Some("itunes"), 2, None));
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
        assert_eq!(asked_by(&conn, &vault, Movie), Some("wikipedia"), "the one with the refused key is not asked again");
        // Saving a key that works clears the mark.
        let ok = Recorded::new(&[("https://api.themoviedb.org/3/configuration?api_key=", 200, Some("tmdb-configuration-example.json"))]);
        crate::sources::save_key(&conn, &ok, &vault, "tmdb", TMDB_KEY, now()).unwrap();
        assert!(!attention(&conn, "tmdb"));
        assert_eq!(asked_by(&conn, &vault, Movie), Some("tmdb"));
        // A Source with no key is never marked: a 403 is only a failed search, named.
        let e = search(&conn, &vault, &rec, Series, "breaking bad").unwrap_err();
        assert_eq!(e.to_string(), "TVmaze could not be searched online. The site answered with an error (status 403). Try again later.");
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
    fn where_to_watch_is_kept_for_the_country_in_the_settings() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_MOVIE, 200, Some("tmdb-movie-details.json")), (TMDB_MOVIE_COVER, 200, Some("image-example.png"))]);
        // The reply has offers in BR and in US.
        let stored = |conn: &mut Connection| -> Watch {
            let id = add(conn, d.path(), &vault, &rec, Movie, "tmdb", "movie/603").unwrap().id;
            let json: String = conn.query_row("SELECT json FROM work_extra WHERE work_id = ?1 AND kind = 'watch'", [id], |r| r.get(0)).unwrap();
            works::delete(conn, id).unwrap();
            serde_json::from_str(&json).unwrap()
        };
        let names = |w: &Watch| w.offers.iter().map(|o| o.name.clone()).collect::<Vec<_>>();
        let br = stored(&mut conn);
        assert_eq!((br.country.as_str(), names(&br)), ("BR", vec!["Stream One".to_string(), "Stream Two".into(), "Free With Ads".into(), "Rent Store".into(), "Rent Store".into()]));
        change(&conn, |s| s.watch_country = "US".into());
        let us = stored(&mut conn);
        assert_eq!((us.country.as_str(), names(&us)), ("US", vec!["US Stream".to_string(), "US Free".into()]));
    }

    fn checked(conn: &Connection, id: i64) -> bool {
        conn.query_row("SELECT checked_at IS NOT NULL FROM work WHERE id = ?1", [id], |r| r.get(0)).unwrap()
    }

    #[test]
    fn mdblist_completions_count_toward_its_daily_cap() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        let entries = [(TMDB_MOVIE, 200, Some("tmdb-movie-details.json")), (TMDB_MOVIE_COVER, 200, Some("image-example.png")), (MDB_MOVIE, 200, Some("mdblist-imdb-movie.json"))];
        let first = add(&mut conn, d.path(), &vault, &Recorded::new(&entries), Movie, "tmdb", "movie/603").unwrap();
        assert_eq!((first.missed.len(), calls(&conn, "tmdb"), calls(&conn, "mdblist")), (0, 1, 1));
        assert!(checked(&conn, first.id));
        conn.execute("UPDATE source_status SET calls = 1000 WHERE source = 'mdblist'", []).unwrap();
        works::delete(&mut conn, first.id).unwrap();
        // Over the cap MDBList is not called (it is not recorded here), and it is not named in `missed`.
        let again = add(&mut conn, d.path(), &vault, &Recorded::new(&entries[..2]), Movie, "tmdb", "movie/603").unwrap();
        assert!(again.missed.is_empty());
        assert!(works::get(&conn, again.id).unwrap().ratings.iter().all(|r| r.via.is_none()));
        assert_eq!((calls(&conn, "tmdb"), calls(&conn, "mdblist")), (2, 1000));
        assert!(!checked(&conn, again.id), "it is checked again another day, for its ratings");
    }

    #[test]
    fn a_thumb_from_a_site_no_source_uses_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let none = Recorded::new(&[]); // panics on any call
        let url = "https://static.tvmaze.com/uploads/images/medium_portrait/501/1253519.jpg";
        for (source, other) in [("tmdb", "https://example.com/a.jpg"), ("imdb", "https://static.tvmaze.com.example.com/a.jpg"), ("tvmaze", "http://static.tvmaze.com/a.jpg")] {
            assert!(thumb(&none, d.path(), &[], source, other).is_err(), "{other}");
        }
        assert!(files(d.path(), "search").is_empty());
        let name = thumb(&Recorded::new(&[(url, 200, Some("image-example.png"))]), d.path(), &[], "tvmaze", url).unwrap();
        assert!(name.ends_with(".png") && d.path().join("search").join(&name).is_file(), "{name}");
        // An address already saved is not fetched again.
        assert_eq!(thumb(&none, d.path(), &[], "tvmaze", url).unwrap(), name);
    }

    #[test]
    fn a_thumb_from_a_source_that_is_off_is_never_fetched() {
        let d = tempfile::tempdir().unwrap();
        let none = Recorded::new(&[]); // panics on any call
        let url = "https://static.tvmaze.com/uploads/images/medium_portrait/501/1253519.jpg";
        assert_eq!(thumb(&none, d.path(), &["tvmaze".into()], "tvmaze", url), Err("That Source is off.".to_owned()));
        assert!(files(d.path(), "search").is_empty());
    }

    /// The steps of a picture by code, as the command runs them.
    fn picture(conn: &Connection, vault: &MemoryVault, cat: &Catalogs, dir: &Path, f: &dyn Fetch, t: MediaType, source: &str, code: &str) -> Option<String> {
        let codes = match picture_codes(cat, dir, t, source, code) {
            Ok(codes) => codes,
            Err(name) => return Some(name),
        };
        let plan = plan_picture(conn, vault, &settings(conn), t, &codes, today()).unwrap()?;
        run_picture(f, dir, &plan, t, source, code).unwrap_or_else(|e| {
            picture_failed(conn, &plan, e, now());
            None
        })
    }

    #[test]
    fn a_catalog_result_gets_its_picture_by_its_code_from_the_first_ready_source() {
        let (d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb", "manami"]);
        let none = Recorded::new(&[]); // panics on any call
        // Movies: only TMDB gives one, and it has no key.
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &none, Movie, "imdb", "tt0133093"), None);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let find = "https://api.themoviedb.org/3/find/tt0133093?external_source=imdb_id&api_key=";
        let web = Recorded::new(&[(find, 200, Some("tmdb-find-poster-hand.json")), ("https://image.tmdb.org/t/p/w185/example.jpg", 200, Some("image-example.png"))]);
        let name = picture(&conn, &vault, &cat, d.path(), &web, Movie, "imdb", "tt0133093").unwrap();
        assert!(d.path().join("search").join(&name).is_file());
        assert_eq!(calls(&conn, "tmdb"), 1);
        // The same result asks nobody again.
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &none, Movie, "imdb", "tt0133093"), Some(name));
        // Anime: manami knows the Kitsu code, which is what leaves.
        let kitsu = Recorded::new(&[
            ("https://kitsu.app/api/edge/anime/12?fields%5Banime%5D=posterImage", 200, Some("kitsu-anime-one-piece.json")),
            ("https://media.kitsu.app/anime/poster_images/12/small.jpg", 200, Some("image-example.png")),
        ]);
        let code = &search_in(&conn, &vault, &cat, &none, Anime, "one piece").unwrap().2[0].code;
        assert!(picture(&conn, &vault, &cat, d.path(), &kitsu, Anime, "manami", code).is_some());
        change(&conn, |s| s.sources_off = vec!["tmdb".into()]);
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &none, Movie, "imdb", "tt0000001"), None, "a Source that is off gets no code");
    }

    #[test]
    fn the_pictures_of_novels_and_of_podcasts_come_in_one_call() {
        let (d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["vndb", "podcastindex"]);
        let ask = |f: &dyn Fetch, t, source: &str, codes: &[&str]| {
            let codes = pictures_codes(&cat, t, source, names(codes));
            let plan = plan_pictures(&conn, &vault, &settings(&conn), source, codes, today()).unwrap()?;
            Some(run_pictures(f, &plan, t).unwrap_or_default())
        };
        let vndb = |codes: &str| format!(r#"POST https://api.vndb.org/kana/vn {{"fields":"image{{thumbnail,sexual,violence}}","filters":["or",{codes}],"results":100}}"#);
        let novels = vndb(r#"["id","=","v17"],["id","=","v2"]"#);
        let got = ask(&Recorded::new(&[(&novels, 200, Some("vndb-search-ever17.json"))]), Game, "vndb", &["v17", "v2"]).unwrap();
        assert_eq!(got.into_iter().collect::<Vec<_>>(), [("v17".to_string(), "https://t.vndb.org/cv.t/12/79412.jpg".to_string())], "only what was asked, by its code");
        assert_eq!(calls(&conn, "vndb"), 1);
        // Apple is asked by its own numbers, and the answer goes back to the codes of the Catalog. One that Apple does not have is not asked for.
        Connection::open(cat.path("podcastindex")).unwrap().execute("UPDATE code SET code = '381816509' WHERE work = 11", []).unwrap();
        let shows = "https://itunes.apple.com/lookup?id=381816509,700222&country=BR&lang=en_us";
        let got = ask(&Recorded::new(&[(shows, 200, Some("itunes-search-podcast.json"))]), Podcast, "podcastindex", &["11", "13", "16"]).unwrap();
        assert!(got.len() == 1 && got["11"].ends_with("/300x300bb.jpg"));
        let url = &got["11"];
        let file = thumb(&Recorded::new(&[(url, 200, Some("image-example.png"))]), d.path(), &[], "podcastindex", url).unwrap();
        assert!(d.path().join("search").join(file).is_file());
        assert_eq!(thumb(&Recorded::new(&[]), d.path(), &names(&["itunes"]), "podcastindex", &format!("{url}?2")).unwrap_err(), "That Source is off.", "it is a picture of Apple");
        // Nobody is asked when there is no code for it, when the pictures come one by one, or when the Source is off.
        let none = Recorded::new(&[]); // panics on any call
        assert!(ask(&none, Podcast, "podcastindex", &["13"]).is_none() && ask(&none, Movie, "imdb", &["tt0133093"]).is_none());
        change(&conn, |s| s.sources_off = names(&["itunes"]));
        assert!(ask(&none, Podcast, "podcastindex", &["11"]).is_none());
    }

    #[test]
    fn a_podcast_of_the_catalog_is_added_with_what_apple_says() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["podcastindex"]);
        Connection::open(cat.path("podcastindex")).unwrap().execute("UPDATE code SET code = '381816509' WHERE work = 11", []).unwrap();
        let show = "https://itunes.apple.com/lookup?id=381816509&entity=podcastEpisode&limit=200&country=BR&lang=en_us";
        let rec = Recorded::new(&[(show, 200, Some("itunes-podcast.json")), ("https://feeds.megaphone.fm/JNPD6227286900", 200, Some("itunes-feed-hand.xml"))]);
        let (source, catalog, found) = search_in(&conn, &vault, &cat, &Recorded::new(&[]), Podcast, "harbor radio").unwrap();
        assert_eq!((source, catalog, found_codes(&found)), (Some("podcastindex"), true, vec![("podcastindex", "11")]));
        change(&conn, |s| s.sources_off = names(&["wikipedia", "neodb"]));
        let s = settings(&conn);
        let plan = plan_add(&conn, &vault, &s, plan_catalog(&s, &cat, Podcast), Podcast, "podcastindex", "11", today()).unwrap();
        let fetched = run_fetch(&rec, &cat, &plan, |_| false);
        let gathered = gather(&conn, &plan, fetched, now()).unwrap();
        let id = save(&mut conn, d.path(), gathered, now()).unwrap().id;
        let (title, total, year): (String, Option<i64>, Option<i64>) = conn.query_row("SELECT title, total, year FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!((title.as_str(), total, year), ("Night Harbor Radio", Some(4), Some(2006)), "Apple gives what the Catalog leaves for it");
        assert_eq!(codes_of(&conn, id), pairs(&[("itunes", "381816509"), ("podcastindex", "11")]));
        // Then it is known by either code.
        let reply = search_skipping(&conn, &vault, &cat, &Recorded::new(&[]), Podcast, "harbor radio", &[]).unwrap();
        assert_eq!((reply.found.len(), reply.in_list), (0, vec![id]));
    }

    #[test]
    fn the_catalogs_of_a_part_of_a_type_give_no_list_and_leave_the_live_source_its_turn() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["vndb", "podcastindex"]);
        let s = settings(&conn);
        for t in [Game, Podcast] {
            assert!(plan_catalog(&s, &cat, t).is_some() && plan_known(&s, &cat, t).is_none());
        }
        // A game of Steam that may be a novel is still asked about at VNDB, which says more than its Catalog.
        let plan = plan_add(&conn, &vault, &s, plan_catalog(&s, &cat, Game), Game, "steam", "900100", today()).unwrap();
        assert!(plan.fill.iter().any(|f| matches!(f, Fill::Live(asked, _) if asked.source() == "vndb")) && !plan.fill.iter().any(|f| matches!(f, Fill::Catalog(_))));
        let plan = plan_add(&conn, &vault, &s, plan_catalog(&s, &cat, Podcast), Podcast, "itunes", "7", today()).unwrap();
        assert!(plan.fill.iter().any(|f| matches!(f, Fill::Catalog(c) if c.id == "podcastindex")));
    }

    #[test]
    fn what_a_catalog_leaves_out_is_asked_first_of_its_own_source() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["vndb"]);
        let s = settings(&conn);
        // Steam comes before VNDB for games, but it only knows its own edition of a novel, which may not be out yet.
        let plan = plan_add(&conn, &vault, &s, plan_catalog(&s, &cat, Game), Game, "vndb", "v17", today()).unwrap();
        assert_eq!(plan.sources(), ["vndb", "vndb", "steam", "neodb", "wikipedia"]);
    }

    #[test]
    fn a_picture_without_an_answer_leaves_none_and_a_refused_key_is_marked() {
        let (d, conn, vault) = setup();
        let cat = Catalogs::new(d.path().join("catalogs"));
        change(&conn, |s| s.sources_off = vec!["tmdb".into()]);
        let web = Recorded::new(&[("https://api.tvmaze.com/lookup/shows?imdb=tt0000000", 404, Some("not-json-example.html"))]);
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &web, Series, "imdb", "tt0000000"), None);
        let bare = Recorded::new(&[("https://openlibrary.org/search.json?q=key%3A%2Fworks%2FOL893414W&fields=cover_i", 200, Some("openlibrary-extra-dune.json"))]);
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &bare, Book, "openlibrary", "OL893414W"), None);
        change(&conn, |s| s.sources_off = vec![]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let refused = Recorded::new(&[("https://api.themoviedb.org/3/find/tt0000001?external_source=imdb_id&api_key=", 401, Some("tmdb-invalid-key-example.json"))]);
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &refused, Movie, "imdb", "tt0000001"), None);
        assert!(attention(&conn, "tmdb"));
        assert_eq!(picture(&conn, &vault, &cat, d.path(), &Recorded::new(&[]), Movie, "imdb", "tt0000001"), None);
    }

    #[test]
    fn a_downloaded_catalog_answers_before_the_live_sources() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let none = Recorded::new(&[]); // panics on any call
        let (source, catalog, found) = search_in(&conn, &vault, &cat, &none, Series, "breaking bad").unwrap();
        assert_eq!((source, catalog, found_codes(&found)), (Some("imdb"), true, vec![("imdb", "tt0903747")]));
        assert!(found[0].thumb.is_none(), "a Catalog result asks for no thumbnail");
        let (source, _, found) = search_in(&conn, &vault, &cat, &none, Movie, "amelie").unwrap();
        assert_eq!((source, found_codes(&found)), (Some("imdb"), vec![("imdb", "tt0100001")]));
        let rows: i64 = conn.query_row("SELECT count(*) FROM source_status", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0, "no call was counted");
    }

    #[test]
    fn a_catalog_that_finds_nothing_hands_the_search_to_the_first_ready_source() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_SEARCH_MOVIE, 200, Some("tmdb-search-movie.json"))]);
        let (source, catalog, found) = search_in(&conn, &vault, &cat, &rec, Movie, "matrix").unwrap();
        assert_eq!((source, catalog), (Some("tmdb"), false));
        assert!(!found.is_empty() && found.iter().all(|f| f.source == "tmdb"));
        assert_eq!(calls(&conn, "tmdb"), 1);
        // With no live Source ready, the Catalog answers: it was searched and found nothing.
        change(&conn, |s| s.sources_off = names(&["tmdb", "wikipedia"]));
        assert_eq!(search_in(&conn, &vault, &cat, &rec, Movie, "matrix").unwrap(), (Some("imdb"), true, vec![]));
        assert_eq!(calls(&conn, "tmdb"), 1);
    }

    /// An IMDb Catalog downloaded, by its date, but with no works to read.
    fn broken_imdb() -> (tempfile::TempDir, Catalogs) {
        let c = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(c.path().join("catalogs"));
        cat.make_downloads().unwrap();
        let broken = Connection::open(cat.path("imdb")).unwrap();
        broken.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); INSERT INTO meta VALUES ('built_at', '2026-12-07 10:30:00'), ('cast', '0')").unwrap();
        broken.execute("INSERT INTO meta VALUES ('schema', ?1)", [crate::catalog::build::VERSION]).unwrap();
        (c, cat)
    }

    #[test]
    fn an_unreadable_catalog_hands_the_search_to_the_first_ready_source() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = broken_imdb();
        assert_eq!(plan_catalog(&settings(&conn), &cat, Movie).map(|c| c.id), Some("imdb"));
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_SEARCH_MOVIE, 200, Some("tmdb-search-movie.json"))]);
        let (source, catalog, found) = search_in(&conn, &vault, &cat, &rec, Movie, "matrix").unwrap();
        assert_eq!((source, catalog), (Some("tmdb"), false));
        assert!(!found.is_empty());
        // With no live Source ready, the Catalog says it could not be read, not that no Source is ready.
        change(&conn, |s| s.sources_off = names(&["tmdb", "wikipedia"]));
        let e = search_in(&conn, &vault, &cat, &rec, Movie, "matrix").unwrap_err();
        assert_eq!(e.to_string(), "The IMDb Catalog could not be read. Download it again in Settings › Sources.");
        assert_eq!(calls(&conn, "tmdb"), 1);
    }

    #[test]
    fn a_search_passes_over_the_sources_already_asked() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        change(&conn, |s| s.sources_off = vec!["tvmaze".into()]); // so that TMDB is the first ready Source of series
        let rec = Recorded::new(&[(TMDB_SEARCH_TV, 200, Some("tmdb-search-tv.json"))]);
        let first = search_skipping(&conn, &vault, &cat, &rec, Series, "breaking bad", &[]).unwrap();
        assert_eq!((first.source, first.catalog, found_codes(&first.found), first.asked.clone()), (Some("imdb"), true, vec![("imdb", "tt0903747")], names(&["catalog:imdb"])));
        assert_eq!(calls(&conn, "tmdb"), 0);
        let next = search_skipping(&conn, &vault, &cat, &rec, Series, "breaking bad", &["catalog:imdb"]).unwrap();
        assert_eq!((next.source, next.catalog, found_codes(&next.found), next.asked), (Some("tmdb"), false, vec![("tmdb", "tv/1396")], names(&["tmdb"])));
        assert_eq!(calls(&conn, "tmdb"), 1);
        // Past both, no Source of series is left: TVmaze is off.
        let rest = search_skipping(&conn, &vault, &cat, &rec, Series, "breaking bad", &["catalog:imdb", "tmdb"]).unwrap();
        assert_eq!((rest.source, rest.asked.len()), (None, 0));
        assert_eq!(calls(&conn, "tmdb"), 1);
    }

    #[test]
    fn a_catalog_that_found_nothing_is_asked_with_the_live_source() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_SEARCH_MOVIE, 200, Some("tmdb-search-movie.json"))]);
        let reply = search_skipping(&conn, &vault, &cat, &rec, Movie, "matrix", &[]).unwrap();
        assert_eq!((reply.source, reply.asked), (Some("tmdb"), names(&["catalog:imdb", "tmdb"])));
        // One that could not be read was asked too: the next search does not read it again.
        let (_b, broken) = broken_imdb();
        let reply = search_skipping(&conn, &vault, &broken, &rec, Movie, "matrix", &[]).unwrap();
        assert_eq!((reply.source, reply.asked), (Some("tmdb"), names(&["catalog:imdb", "tmdb"])));
    }

    #[test]
    fn the_live_open_library_is_asked_after_its_own_catalog() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["openlibrary"]);
        let first = search_skipping(&conn, &vault, &cat, &Recorded::new(&[]), Book, "dune", &[]).unwrap();
        assert_eq!((first.source, first.catalog, found_codes(&first.found), first.asked), (Some("openlibrary"), true, vec![("openlibrary", "OL893414W")], names(&["catalog:openlibrary"])));
        // The Catalog and the live Source share the id: skipping the one must not skip the other.
        let rec = Recorded::new(&[(OL_SEARCH, 200, Some("openlibrary-search-dune.json"))]);
        let next = search_skipping(&conn, &vault, &cat, &rec, Book, "dune", &["catalog:openlibrary"]).unwrap();
        assert_eq!((next.source, next.catalog, next.asked), (Some("openlibrary"), false, names(&["openlibrary"])));
        assert_eq!(found_codes(&next.found), [("openlibrary", "OL893414W"), ("openlibrary", "OL893461W"), ("openlibrary", "OL893516W")]);
        assert_eq!(calls(&conn, "openlibrary"), 1);
    }

    #[test]
    fn with_no_source_left_the_next_search_is_empty_not_an_error() {
        let (_d, conn, vault) = setup();
        let none = Recorded::new(&[]); // panics on any call
        // The IMDb Catalog answered the first search, and no live Source of movies is ready: TMDB has no key, and Wikipedia has no movie that the Catalog lacks.
        let (_c, cat) = catalogs_with(&["imdb"]);
        let next = search_skipping(&conn, &vault, &cat, &none, Movie, "amelie", &["catalog:imdb"]).unwrap();
        assert_eq!((next.source, next.catalog, next.found.len(), next.asked.len()), (None, false, 0, 0));
        // Even when that Catalog cannot be read, which with nothing skipped is today's error.
        let (_b, broken) = broken_imdb();
        change(&conn, |s| s.sources_off = names(&["wikipedia"]));
        assert!(search_skipping(&conn, &vault, &broken, &none, Movie, "amelie", &[]).is_err());
        let next = search_skipping(&conn, &vault, &broken, &none, Movie, "amelie", &["catalog:imdb"]).unwrap();
        assert_eq!((next.source, next.found.len(), next.asked.len()), (None, 0, 0));
        let rows: i64 = conn.query_row("SELECT count(*) FROM source_status", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0, "no call was counted");
    }

    #[test]
    fn a_catalog_that_cannot_be_read_while_filling_gaps_is_named_in_missed() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = broken_imdb();
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "tvmaze", "169").unwrap();
        assert_eq!((added.existing, added.missed.clone()), (false, vec!["imdb".to_string()]));
        assert_eq!(works::get(&conn, added.id).unwrap().title, "Breaking Bad");
        let imdb_rows: i64 = conn.query_row("SELECT count(*) FROM source_status WHERE source = 'imdb'", [], |r| r.get(0)).unwrap();
        assert_eq!(imdb_rows, 0, "a Catalog is never called, counted or marked");
    }

    #[test]
    fn a_mangadex_add_is_filled_by_kitsu_by_its_code() {
        let (d, mut conn, vault) = setup();
        let id = "00000000-0000-0000-0000-000000000002";
        let manga = [
            (format!("https://api.mangadex.org/manga/{id}?includes%5B%5D=cover_art&includes%5B%5D=author"), 200, Some("mangadex-manga-hand.json")),
            (format!("https://api.mangadex.org/statistics/manga/{id}"), 200, Some("mangadex-stats-hand.json")),
            (format!("https://api.mangadex.org/manga/{id}/aggregate"), 200, Some("mangadex-aggregate-hand.json")),
            (format!("https://uploads.mangadex.org/covers/{id}/abc.jpg.512.jpg"), 200, Some("image-example.png")),
        ];
        let kitsu = "https://kitsu.app/api/edge/manga/123?include=categories,mappings";
        let entries = |kitsu_status| {
            let mut all: Vec<(&str, u16, Option<&str>)> = manga.iter().map(|(u, s, f)| (u.as_str(), *s, *f)).collect();
            all.push((kitsu, kitsu_status, Some(if kitsu_status == 200 { "kitsu-manga-hand.json" } else { "not-json-example.html" })));
            Recorded::new(&all)
        };
        // MangaDex gives the Kitsu code `manga/123`, and Kitsu comes after it in the order.
        let added = add(&mut conn, d.path(), &vault, &entries(200), Manga, "mangadex", id).unwrap();
        assert!(added.missed.is_empty());
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.synopsis.as_str()), ("English Example", "English text."), "two that say as much do not take turns");
        assert_eq!(w.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str())).collect::<Vec<_>>(), [("kitsu", "78.5%")]);
        assert_eq!(codes_of(&conn, added.id), pairs(&[("kitsu", "manga/123"), ("mangadex", id), ("myanimelist", "manga/55")]));
        assert_eq!(calls(&conn, "kitsu"), 1);
        // Kitsu down: the work is added, and Kitsu is named.
        works::delete(&mut conn, added.id).unwrap();
        let again = add(&mut conn, d.path(), &vault, &entries(500), Manga, "mangadex", id).unwrap();
        assert_eq!(again.missed, ["kitsu"]);
        assert!(works::get(&conn, again.id).unwrap().ratings.is_empty());
    }

    /// Who an add asks, base first, with no Catalog downloaded.
    fn plan_of(conn: &Connection, vault: &MemoryVault, t: MediaType, source: &str, code: &str) -> Vec<&'static str> {
        plan_add(conn, vault, &settings(conn), None, t, source, code, today()).unwrap().sources()
    }

    #[test]
    fn an_anime_is_asked_of_tmdb_by_the_code_wikidata_gives_and_never_keeps_that_code() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let data = "https://www.wikidata.org/w/api.php?action=";
        let rec = Recorded::new(&[
            (KITSU_ONE_PIECE, 200, Some("kitsu-anime-one-piece.json")),
            (&format!("{data}query&list=search&srlimit=1&format=json&srsearch=haswbstatement%3AP4086%3D21"), 200, Some("wikidata-search-hand.json")),
            (&format!("{data}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9001"), 200, Some("wikidata-anime-hand.json")),
            (&format!("{data}wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1%7CQ2%7CQ3%7CQ4"), 200, Some("wikidata-names-hand.json")),
            (&format!("https://api.themoviedb.org/3/{}&api_key=", tmdb::details_path("tv", "37854")), 200, Some("tmdb-tv-details.json")),
            ("https://media.kitsu.app/anime/poster_images/12/large.jpg", 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Anime, "kitsu", "anime/12").unwrap();
        assert!(added.missed.is_empty(), "{:?}", added.missed);
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((calls(&conn, "tmdb"), w.cast.unwrap().source.as_str()), (1, "wikipedia"));
        assert_eq!(w.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["kitsu"]);
        assert_eq!(codes_of(&conn, added.id), pairs(&[("kitsu", "anime/12"), ("myanimelist", "anime/21")]), "each season is a work, and one series at TMDB");
    }

    #[test]
    fn a_movie_is_searched_in_wikipedia_only_when_nothing_else_answered() {
        let (_d, conn, vault) = setup();
        let next = |skip: &[&str]| plan_search(&conn, &vault, &settings(&conn), Movie, today(), &names(skip)).unwrap().map(|a| a.source());
        assert_eq!((next(&[]), next(&["wikipedia"]), next(&["catalog:imdb"])), (Some("wikipedia"), None, None));
        vault.set("tmdb", TMDB_KEY).unwrap();
        assert_eq!((next(&[]), next(&["tmdb"])), (Some("tmdb"), None));
    }

    #[test]
    fn a_small_cover_gives_its_place_to_the_one_of_a_later_source() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let data = "https://www.wikidata.org/w/api.php?action=";
        let page = "wikipedia.org/w/api.php?action=query&prop=extracts%7Cpageimages&explaintext=1&exsectionformat=wiki&piprop=thumbnail&pithumbsize=500&pilicense=any&redirects=1&format=json&formatversion=2&titles=";
        let rec = Recorded::new(&[
            (&format!("{data}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9001"), 200, Some("wikidata-item-hand.json")),
            (&format!("{data}wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1%7CQ2%7CQ3%7CQ4"), 200, Some("wikidata-names-hand.json")),
            (&format!("https://pt.{page}A%20Mar%C3%A9"), 200, Some("wikipedia-pt-hand.json")),
            (&format!("https://en.{page}The%20Tide%20%28film%29"), 200, Some("wikipedia-en-hand.json")),
            ("https://api.themoviedb.org/3/find/tt9000001?external_source=imdb_id&api_key=", 200, Some("tmdb-find-movie-hand.json")),
            (TMDB_MOVIE, 200, Some("tmdb-movie-details.json")),
            // The one of Wikipedia is not here: asking for it would panic.
            (TMDB_MOVIE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Movie, "wikipedia", "Q9001").unwrap();
        assert_eq!(works::get(&conn, added.id).unwrap().title, "The Tide");
        assert!(!conn.query_row("SELECT cover_small FROM work", [], |r| r.get::<_, bool>(0)).unwrap());
    }

    #[test]
    fn a_photo_goes_to_the_same_name_in_the_crew_of_another_source() {
        let person = |name: &str, photo: Option<&str>| Person { name: name.into(), role: "Producer".into(), photo: photo.map(str::to_owned) };
        let with = |source: &str, all: Vec<Person>| Details { extras: vec![(source.into(), Extra::Crew(all))], ..empty(source, "1", MediaType::Music) };
        let free = "https://thumb.wikimedia.org/wikipedia/commons/thumb/1/1a/A.jpg/330px-A.jpg";
        let kitsu = "https://media.kitsu.app/person/1/image/medium-a.jpeg";
        let album = with("musicbrainz", ["Avery Sample", "MOCK Kentaro", "No One", "Some One"].map(|n| person(n, None)).into());
        let d = merge(album, with("wikipedia", vec![person("avery sample", Some(free)), person("Kentarou Mock", Some(kitsu))]), "BR");
        let [(source, Extra::Crew(crew))] = &d.extras[..] else { panic!("{:?}", d.extras) };
        assert_eq!((source.as_str(), crew.len(), crew.iter().map(|p| p.photo.as_deref()).collect::<Vec<_>>()), ("musicbrainz", 4, vec![Some(free), Some(kitsu), None, None]));
        assert_eq!(same_name("Kentarō Mock"), same_name("Kentarou Mock"));
        // Whoever serves the photo is who must be on, not whoever gave the name.
        let (dir, rec) = (tempfile::tempdir().unwrap(), Recorded::new(&[(kitsu, 200, Some("image-example.png"))]));
        assert_eq!(thumb(&Recorded::new(&[]), dir.path(), &["kitsu".into()], "musicbrainz", kitsu), Err("That Source is off.".to_owned()));
        assert!(thumb(&rec, dir.path(), &["musicbrainz".into()], "musicbrainz", kitsu).is_ok());
    }

    #[test]
    fn who_reads_an_audiobook_aloud_is_not_lost_to_the_makers_of_the_book() {
        let crew = |all: &[(&str, &str)]| Extra::Crew(all.iter().map(|(name, role)| Person { name: (*name).into(), role: (*role).into(), photo: (*role == "Author").then(|| "https://upload.wikimedia.org/a.jpg".into()) }).collect());
        let with = |source: &str, extra: Extra| Details { extras: vec![(source.into(), extra)], ..empty(source, "1", MediaType::Audiobook) };
        let read = crew(&[("Avery Sample", "Writer"), ("Casey Mock", "Narrator")]);
        let book = || with("wikipedia", crew(&[("Avery Sample", "Author")]));
        let told = |base: Details| match &merge(base, book(), "BR").extras[..] {
            [(source, Extra::Crew(all))] => (source.clone(), all.iter().map(|p| (p.role.clone(), p.photo.is_some())).collect::<Vec<_>>()),
            other => panic!("{other:?}"),
        };
        // The author gets the photo that the other Source has.
        assert_eq!(told(with("librivox", read)), ("librivox".to_string(), vec![("Writer".to_string(), true), ("Narrator".into(), false)]));
        assert_eq!(told(with("itunes", crew(&[("Avery Sample", "Writer")]))), ("itunes".to_string(), vec![("Writer".to_string(), true)]));
    }

    #[test]
    fn a_source_whose_code_comes_after_its_turn_is_asked_then() {
        let (d, mut conn, vault) = setup();
        let data = "https://www.wikidata.org/w/api.php?action=";
        let album = "00000000-0000-4000-8000-000000000010";
        let rec = Recorded::new(&[
            ("https://itunes.apple.com/lookup?id=71&entity=song&limit=200&country=BR&lang=en_us", 200, Some("itunes-album-hand.json")),
            ("https://is1-ssl.mzstatic.com/image/thumb/Music1/example.png/600x600bb.jpg", 200, Some("image-example.png")),
            (&format!("{data}query&list=search&srlimit=1&format=json&srsearch=haswbstatement%3AP2281%3D71"), 200, Some("wikidata-search-hand.json")),
            (&format!("{data}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9001"), 200, Some("wikidata-album-hand.json")),
            (&format!("https://musicbrainz.org/ws/2/release-group/{album}?fmt=json&inc=artist-credits+genres+ratings+releases+media"), 503, Some("not-json-example.html")),
        ]);
        // MusicBrainz comes first in the order, and no Source had its code then.
        let added = add(&mut conn, d.path(), &vault, &rec, MediaType::Music, "itunes", "71").unwrap();
        assert_eq!(added.missed, ["musicbrainz"], "it was asked, once");
        assert_eq!(codes_of(&conn, added.id), pairs(&[("itunes", "71"), ("musicbrainz", album)]));
    }

    #[test]
    fn an_anime_added_from_kitsu_is_filled_by_myanimelist_by_kitsu_s_code() {
        let (d, mut conn, vault) = setup();
        vault.set("myanimelist", "mal-id").unwrap();
        // MyAnimeList comes before Kitsu in the order: the Kitsu row's add still asks it.
        assert_eq!(plan_of(&conn, &vault, Anime, "kitsu", "anime/12"), ["kitsu", "myanimelist", "wikipedia"]);
        let mal = format!("https://api.myanimelist.net/v2/anime/21?fields={}", myanimelist::DETAILS_FIELDS);
        let rec = Recorded::new(&[
            (KITSU_ONE_PIECE, 200, Some("kitsu-anime-one-piece.json")),
            (&mal, 200, Some("myanimelist-anime.json")),
            ("https://media.kitsu.app/anime/poster_images/12/large.jpg", 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Anime, "kitsu", "anime/12").unwrap();
        assert!(added.missed.is_empty());
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!(codes_of(&conn, added.id), pairs(&[("kitsu", "anime/12"), ("myanimelist", "anime/21")]));
        // A filler before the base still fills only what is missing: Kitsu keeps its Source, synopsis, rating first and facts.
        assert_eq!((w.source.as_deref(), w.title.as_str()), (Some("kitsu"), "One Piece"));
        assert!(w.synopsis.contains("Monkey D. Luffy"), "{}", w.synopsis);
        assert_eq!(w.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["kitsu", "myanimelist"]);
        assert_eq!(w.facts.map(|f| f.source).as_deref(), Some("kitsu"));
        assert_eq!(w.popularity.map(|p| p.source).as_deref(), Some("myanimelist"));
        assert!(w.cover.unwrap().starts_with(&format!("src-{}-", added.id)));
    }

    #[test]
    fn a_series_added_from_the_tmdb_row_also_gets_tvmaze() {
        let (d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        assert_eq!(plan_of(&conn, &vault, Series, "tmdb", "tv/1396"), ["tmdb", "tvmaze", "wikipedia"]);
        let rec = Recorded::new(&[
            (TMDB_TV, 200, Some("tmdb-tv-details-pt.json")),
            (TVMAZE_BY_IMDB, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TMDB_TV_COVER, 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Series, "tmdb", "tv/1396").unwrap();
        assert!(added.missed.is_empty());
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.source.as_deref(), w.title.as_str()), (Some("tmdb"), "Breaking Bad (TMDB)"));
        assert_eq!(w.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["tmdb", "tvmaze"]);
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tmdb", "tv/1396"), ("tvmaze", "169")]));
    }

    #[test]
    fn a_work_added_from_the_first_row_asks_the_same_sources_as_before() {
        let (_d, conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("myanimelist", "mal-id").unwrap();
        assert_eq!(plan_of(&conn, &vault, Series, "tvmaze", "169"), ["tvmaze", "tmdb", "wikipedia"]);
        assert_eq!(plan_of(&conn, &vault, Anime, "myanimelist", "anime/21"), ["myanimelist", "kitsu", "wikipedia", "tmdb"]);
    }

    #[test]
    fn a_live_record_with_no_title_is_refused_and_nothing_is_written() {
        let (d, mut conn, vault) = setup();
        let rec = Recorded::new(&[("https://api.tvmaze.com/shows/171?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast", 200, Some("tvmaze-show-no-name.json"))]);
        let e = add(&mut conn, d.path(), &vault, &rec, Series, "tvmaze", "171").unwrap_err();
        assert_eq!(e.to_string(), "TVmaze no longer has this work. Search again.");
        assert!(works::list(&conn).unwrap().is_empty() && files(d.path(), "covers").is_empty());
    }

    #[test]
    fn a_catalog_whose_source_is_off_is_not_searched() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        assert_eq!(plan_catalog(&settings(&conn), &cat, Movie).map(|c| c.id), Some("imdb"));
        change(&conn, |s| s.sources_off = names(&["imdb", "wikipedia"]));
        assert!(plan_catalog(&settings(&conn), &cat, Movie).is_none());
        // Nor is a live one ready: the answer says no Source is, not "nothing found on this computer".
        assert_eq!(search_in(&conn, &vault, &cat, &Recorded::new(&[]), Movie, "amelie").unwrap(), (None, false, vec![]));
        // A Catalog that is not downloaded is not searched either.
        assert!(plan_catalog(&settings(&conn), &cat, Anime).is_none());
    }

    #[test]
    fn finds_already_in_the_list_do_not_send_the_search_out() {
        let (_d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        listed(&mut conn, Movie, "imdb", "tt0100001");
        let none = Recorded::new(&[]); // panics on any call
        assert_eq!(search_in(&conn, &vault, &cat, &none, Movie, "amelie").unwrap(), (Some("imdb"), true, vec![]));
        assert_eq!(calls(&conn, "tmdb"), 0);
    }

    #[test]
    fn works_in_the_list_are_not_found_again_by_any_code() {
        let (_d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["manami"]);
        let none = Recorded::new(&[]); // panics on any call
        let (_, _, found) = search_in(&conn, &vault, &cat, &none, Anime, "one piece").unwrap();
        assert_eq!(found.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["One Piece"]);
        // Listed by its Kitsu code alone, never by the manami one.
        listed(&mut conn, Anime, "kitsu", "anime/12");
        assert_eq!(search_in(&conn, &vault, &cat, &none, Anime, "one piece").unwrap(), (Some("manami"), true, vec![]));
    }

    /// A search with no Catalog downloaded: what was found, by its codes, and the works of the list.
    fn found_and_listed(conn: &Connection, vault: &MemoryVault, f: &dyn Fetch, t: MediaType, text: &str) -> (Vec<String>, Vec<i64>) {
        let d = tempfile::tempdir().unwrap();
        let r = search_skipping(conn, vault, &Catalogs::new(d.path().join("catalogs")), f, t, text, &[]).unwrap();
        (r.found.into_iter().map(|f| f.code).collect(), r.in_list)
    }

    #[test]
    fn a_hit_already_in_the_list_comes_back_as_that_work() {
        let (_d, mut conn, vault) = setup();
        vault.set("tmdb", TMDB_KEY).unwrap();
        let rec = Recorded::new(&[(TMDB_SEARCH_OBSESSAO, 200, Some("tmdb-search-obsessao-hand.json"))]);
        assert_eq!(found_and_listed(&conn, &vault, &rec, Movie, "Obsessão"), (names(&["movie/1339713", "movie/900001"]), vec![]));
        let id = listed(&mut conn, Movie, "tmdb", "movie/1339713");
        assert_eq!(found_and_listed(&conn, &vault, &rec, Movie, "Obsessão"), (names(&["movie/900001"]), vec![id]));
    }

    #[test]
    fn a_listed_work_comes_back_even_when_the_anime_rule_leaves_its_hit_out() {
        let (_d, mut conn, vault) = setup();
        let rec = Recorded::new(&[("https://api.tvmaze.com/search/shows?q=cowboy", 200, Some("tvmaze-search-anime.json"))]);
        assert!(anime_on(&settings(&conn)));
        let (found, none) = found_and_listed(&conn, &vault, &rec, Series, "cowboy");
        assert_eq!((found.len(), none), (1, vec![])); // the Japanese animation stays out
        change(&conn, |s| s.menu_types.iter_mut().filter(|x| x.key == "anime").for_each(|x| x.shown = false));
        let all = found_and_listed(&conn, &vault, &rec, Series, "cowboy").0;
        let animation = all.iter().find(|code| !found.contains(code)).unwrap();
        change(&conn, |s| s.menu_types.iter_mut().filter(|x| x.key == "anime").for_each(|x| x.shown = true));
        let id = listed(&mut conn, Anime, "tvmaze", animation);
        assert_eq!(found_and_listed(&conn, &vault, &rec, Series, "cowboy"), (found, vec![id]));
    }

    #[test]
    fn a_catalog_hit_already_in_the_list_comes_back_as_that_work() {
        let (_d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb", "manami"]);
        let none = Recorded::new(&[]); // panics on any call
        let reply = |conn: &Connection, t, text| search_skipping(conn, &vault, &cat, &none, t, text, &[]).map(|r| (r.source, r.found.len(), r.in_list)).unwrap();
        // By the code of the result itself.
        let amelie = listed(&mut conn, Movie, "imdb", "tt0100001");
        assert_eq!(reply(&conn, Movie, "amelie"), (Some("imdb"), 0, vec![amelie]));
        // By another code the Catalog knows for it.
        let one_piece = listed(&mut conn, Anime, "myanimelist", "anime/21");
        assert_eq!(reply(&conn, Anime, "one piece"), (Some("manami"), 0, vec![one_piece]));
        // Two results of one work.
        let manami = catalog::def("manami").unwrap();
        let hits = || find::search(&cat, manami, Anime, "one piece", false).unwrap();
        let mut two: Vec<Hit> = hits().into_iter().chain(hits()).collect();
        two[1].found.code = "another".into();
        let both = finish_catalog_search(&conn, manami, two).unwrap();
        assert_eq!((both.found.len(), both.in_list), (0, vec![one_piece]));
        // One result that is two works of the list, each added from another Source.
        let twin = listed(&mut conn, Anime, "kitsu", "anime/12");
        assert_eq!(reply(&conn, Anime, "one piece"), (Some("manami"), 0, vec![twin, one_piece]));
    }

    #[test]
    fn adding_an_imdb_series_takes_cover_and_synopsis_from_tvmaze() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        let rec = Recorded::new(&[
            (TVMAZE_BY_IMDB, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "imdb", "tt0903747").unwrap();
        assert_eq!((added.existing, added.missed.len()), (false, 0));
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.source.as_deref(), w.year), ("Breaking Bad", Some("imdb"), Some(2008)));
        assert!(w.synopsis.starts_with("Breaking Bad follows protagonist"), "{}", w.synopsis);
        assert!(w.cover.unwrap().starts_with(&format!("src-{}-", added.id)));
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tvmaze", "169")]));
        assert_eq!(w.ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["imdb", "tvmaze"]);
        assert_eq!((calls(&conn, "tvmaze"), calls(&conn, "imdb")), (1, 0));
    }

    #[test]
    fn adding_from_a_catalog_with_every_live_source_down_still_adds_the_row() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        vault.set("tmdb", TMDB_KEY).unwrap();
        vault.set("mdblist", MDB_KEY).unwrap();
        let rec = Recorded::new(&[
            (TVMAZE_BY_IMDB, 500, Some("not-json-example.html")),
            (TMDB_FIND, 500, Some("not-json-example.html")),
            (MDB_SHOW, 503, Some("not-json-example.html")),
        ]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "imdb", "tt0903747").unwrap();
        assert_eq!((added.existing, added.missed.clone()), (false, vec!["tvmaze".to_string(), "tmdb".to_string(), "mdblist".to_string()]));
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.year, w.total, w.cover), ("Breaking Bad", Some(2008), Some(3), None));
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747")]));
        assert!(!checked(&conn, added.id), "what they did not bring is asked again another day");
    }

    #[test]
    fn a_tvmaze_answer_takes_the_imdb_rating_from_the_catalog() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        let rec = Recorded::new(&[(TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")), (TVMAZE_COVER, 200, Some("image-example.png"))]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "tvmaze", "169").unwrap();
        let w = works::get(&conn, added.id).unwrap();
        let ratings: Vec<_> = w.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.via.as_deref())).collect();
        assert_eq!(ratings, [("tvmaze", "9.2/10", None), ("imdb", "9.5/10", None)]);
        assert_eq!((w.source.as_deref(), w.total, added.missed.len()), (Some("tvmaze"), Some(62), 0));
        assert_eq!(calls(&conn, "imdb"), 0);
        // With IMDb off, its Catalog fills nothing.
        works::delete(&mut conn, added.id).unwrap();
        change(&conn, |s| s.sources_off = vec!["imdb".into()]);
        let again = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "tvmaze", "169").unwrap();
        assert_eq!(works::get(&conn, again.id).unwrap().ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["tvmaze"]);
    }

    #[test]
    fn the_catalog_code_wins_when_a_live_source_disagrees() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb"]);
        let rec = Recorded::new(&[
            (TVMAZE_BY_IMDB, 200, Some("tvmaze-show-other-imdb.json")),
            (TVMAZE_OTHER, 200, Some("tvmaze-show-other-imdb.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "imdb", "tt0903747").unwrap();
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tvmaze", "1690")]));
        let again = add_in(&mut conn, d.path(), &vault, &cat, &rec, Series, "tvmaze", "1690").unwrap();
        assert_eq!(again, Added { id: added.id, existing: true, missed: vec![] });
        assert_eq!(works::list(&conn).unwrap().len(), 1);
    }

    #[test]
    fn a_row_gone_since_the_search_is_filled_by_the_live_sources_or_refused() {
        let (d, mut conn, vault) = setup();
        // The IMDb Catalog was deleted since the search: TVmaze fills the empty row by its code.
        let rec = Recorded::new(&[
            (TVMAZE_BY_IMDB, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_SHOW, 200, Some("tvmaze-show-breaking-bad.json")),
            (TVMAZE_COVER, 200, Some("image-example.png")),
        ]);
        let added = add(&mut conn, d.path(), &vault, &rec, Series, "imdb", "tt0903747").unwrap();
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.source.as_deref(), w.year), ("Breaking Bad", Some("imdb"), Some(2008)));
        assert_eq!(codes_of(&conn, added.id), pairs(&[("imdb", "tt0903747"), ("tvmaze", "169")]));
        // A row the Catalog no longer has, and no live Source to fill it: refused, and nothing is written.
        let (_c, cat) = catalogs_with(&["imdb"]);
        let none = Recorded::new(&[]); // panics on any call
        let e = add_in(&mut conn, d.path(), &vault, &cat, &none, Movie, "imdb", "tt0999999").unwrap_err();
        assert_eq!(e.to_string(), "IMDb no longer has this work. Search again.");
        assert_eq!((works::list(&conn).unwrap().len(), files(d.path(), "covers").len()), (1, 1));
    }

    #[test]
    fn a_book_from_the_catalog_is_completed_by_the_live_open_library() {
        let (d, mut conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["openlibrary"]);
        let rec = Recorded::new(&[(OL_WORK, 200, Some("openlibrary-work-dune.json")), (OL_EXTRA, 200, Some("openlibrary-extra-dune.json")), (OL_COVER, 200, Some("image-example.png"))]);
        let added = add_in(&mut conn, d.path(), &vault, &cat, &rec, Book, "openlibrary", "OL893414W").unwrap();
        assert_eq!((added.existing, added.missed.len()), (false, 0));
        let w = works::get(&conn, added.id).unwrap();
        assert_eq!((w.title.as_str(), w.creator.as_str(), w.year), ("Dune", "Frank Herbert", Some(1965)));
        assert!(w.synopsis.starts_with("Set on the desert planet Arrakis"), "{}", w.synopsis);
        assert!(w.cover.unwrap().starts_with(&format!("src-{}-", added.id)));
        // One rating per origin: the Catalog's stays.
        let own = find::details(&cat, crate::catalog::def("openlibrary").unwrap(), Book, "OL893414W").unwrap().unwrap().ratings.remove(0).shown;
        assert_ne!(own, "4.3/5", "the live rating is another one");
        assert_eq!(w.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str())).collect::<Vec<_>>(), [("openlibrary", own.as_str())]);
        assert_eq!(codes_of(&conn, added.id), pairs(&[("openlibrary", "OL893414W")]));
        assert_eq!(calls(&conn, "openlibrary"), 1);
    }

    #[test]
    fn kitsu_and_openlibrary_look_up_their_own_code() {
        assert!(completing("kitsu").is_some() && completing("openlibrary").is_some());
        let rec = Recorded::new(&[(KITSU_ONE_PIECE, 200, Some("kitsu-anime-one-piece.json")), (OL_WORK, 200, Some("openlibrary-work-dune.json")), (OL_EXTRA, 200, Some("openlibrary-extra-dune.json"))]);
        let anime = pairs(&[("myanimelist", "anime/21"), ("kitsu", "anime/12")]);
        assert_eq!(kitsu::lookup(&rec, None, Anime, &anime).unwrap().unwrap().code, "anime/12");
        assert_eq!(openlibrary::lookup(&rec, None, Book, &pairs(&[("imdb", "tt1"), ("openlibrary", "OL893414W")])).unwrap().unwrap().title, "Dune");
        // Without their own code they call nothing.
        let none = Recorded::new(&[]); // panics on any call
        assert_eq!(kitsu::lookup(&none, None, Anime, &pairs(&[("myanimelist", "anime/21")])).unwrap(), None);
        assert_eq!(kitsu::lookup(&none, None, Manga, &anime).unwrap(), None, "an anime code is not a manga one");
        assert_eq!(openlibrary::lookup(&none, None, Book, &anime).unwrap(), None);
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
        let mut seen = HashSet::new();
        for k in &list {
            assert!(seen.insert(format!("{:?} {}", k.r#type, k.title.to_lowercase())), "{} is listed twice", k.title);
        }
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
            // A miss says what came back, so the cause shows without another run.
            let (found, got) = match source(&web, key, k.r#type, &k.title, 1, false) {
                Ok((list, _)) => (
                    list.iter().take(5).any(|f| crate::sources::text::fold(&f.title) == crate::sources::text::fold(&k.title) && f.year.is_some_and(|y| (y - k.year).abs() <= 1)),
                    list.iter().take(5).map(|f| format!("{} ({})", f.title, f.year.map_or("no year".into(), |y| y.to_string()))).collect::<Vec<_>>().join("; "),
                ),
                Err(e) => (false, e.to_string()),
            };
            if !found {
                missed.push(format!("{:?}: {} ({}) -> {}", k.r#type, k.title, k.year, if got.is_empty() { "nothing" } else { &got }));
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

    #[test]
    fn a_type_says_what_its_list_may_be_narrowed_to() {
        let (_d, conn, vault) = setup();
        let offered = |t, titles| {
            let mut reply = DiscoverReply { source: None, catalog: false, found: vec![], more: false, titles, topics: vec![], best: false, problem: None };
            offer(&conn, &vault, &settings(&conn), t, &mut reply).unwrap();
            (reply.best, reply.topics)
        };
        // Kitsu has categories and a ranking; for movies nobody is ready until TMDB has its key or the Catalog is on the computer.
        let (best, topics) = offered(Anime, None);
        assert!(best && topics.contains(&"Horror") && topics.contains(&"Samurai") && !topics.contains(&"Western"));
        assert_eq!(offered(Movie, None), (false, vec![]));
        let (best, topics) = offered(Movie, Some("imdb"));
        assert!(best && topics.contains(&"Western") && !topics.contains(&"Samurai"));
        // TMDB has politics among the series, and the Catalog does not.
        vault.set("tmdb", TMDB_KEY).unwrap();
        assert!(offered(Series, None).1.contains(&"Politics") && !offered(Series, Some("imdb")).1.contains(&"Politics"));
        // The Catalog of the books has no genres, but Open Library is asked by subject.
        assert!(offered(Book, Some("openlibrary")).1.contains(&"Horror"));
        change(&conn, |s| s.sources_off = names(&["openlibrary", "neodb"]));
        assert_eq!(offered(Book, None), (false, vec![]));
    }

    #[test]
    fn a_narrowed_list_comes_from_the_catalog_first_and_then_from_who_gives_it() {
        let (_d, conn, vault) = setup();
        let (_c, cat) = catalogs_with(&["imdb", "openlibrary"]);
        let s = settings(&conn);
        let horror = Filter { topic: Some("Horror".into()), ..Default::default() };
        let r = by_catalog(&s, &cat, Movie, &horror).unwrap();
        assert_eq!((r.source, r.catalog, r.more), (Some("imdb"), true, false));
        // The books on this computer have no genres: the live Source is asked, with its own word.
        assert!(by_catalog(&s, &cat, Book, &horror).is_none() && by_catalog(&s, &cat, Book, &Filter { best: true, ..Default::default() }).is_some());
        let wanted = horror.wanted().unwrap();
        let asked = plan_popular(&conn, &vault, &s, Book, None, wanted.as_ref(), today()).unwrap();
        let rec = Recorded::new(&[("https://openlibrary.org/search.json?q=subject_key%3Ahorror&sort=readinglog&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i%2Csubject", 200, Some("openlibrary-search-dune.json"))]);
        let (reply, failed) = run_popular(&rec, &cat, &s, asked, Book, wanted.as_ref(), 1);
        let reply = finish_popular(&conn, reply, failed, false, now()).unwrap();
        assert_eq!((reply.source, reply.found.len(), &reply.found[0].topics), (Some("openlibrary"), 3, &vec!["Horror".to_string()]));
        // A list only a Catalog has says so, and never comes as the best known works.
        for only in [Filter { decade: Some(1990), ..Default::default() }, Filter { best: true, ..horror.clone() }] {
            assert_eq!(only.wanted().unwrap_err().to_string(), "This list needs a Catalog on this computer. Download one in Settings › Sources.");
        }
    }
}
