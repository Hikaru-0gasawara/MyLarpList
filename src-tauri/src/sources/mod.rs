//! The Sources the app uses, which Media Types each serves, and the daily call counter.
pub mod boardgamegeek;
pub mod brasilapi;
pub mod comicvine;
pub mod dated;
pub mod gcd;
pub mod igdb;
pub mod itunes;
pub mod kitsu;
pub mod librivox;
pub mod lists;
pub mod mangabaka;
pub mod mangadex;
pub mod mangaupdates;
pub mod mdblist;
pub mod musicbrainz;
pub mod myanimelist;
pub mod neodb;
pub mod openlibrary;
pub mod order;
pub mod steam;
pub mod synopsis;
pub mod text;
pub mod tmdb;
pub mod tvmaze;
pub mod vndb;
pub mod volumes;
pub mod wikipedia;
pub mod wikitext;
pub mod xml;
pub mod youtube;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::net::{Fetch, NetError};
use crate::vault::{Vault, VaultError};
use crate::works::MediaType::{self, *};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    None,
    Key,
}

pub struct SourceDef {
    pub id: &'static str,
    /// The display name, for sentences that name the Source.
    pub name: &'static str,
    pub types: &'static [MediaType],
    pub key: KeyKind,
}

pub const SOURCES: &[SourceDef] = &[
    SourceDef { id: "tmdb", name: "TMDB", types: &[Movie, Series, Anime], key: KeyKind::Key },
    SourceDef { id: "tvmaze", name: "TVmaze", types: &[Series], key: KeyKind::None },
    SourceDef { id: "imdb", name: "IMDb", types: &[Movie, Series], key: KeyKind::None },
    SourceDef { id: "mdblist", name: "MDBList", types: &[Movie, Series], key: KeyKind::Key },
    SourceDef { id: "myanimelist", name: "MyAnimeList", types: &[Anime, Manga], key: KeyKind::Key },
    SourceDef { id: "kitsu", name: "Kitsu", types: &[Anime, Manga], key: KeyKind::None },
    SourceDef { id: "manami", name: "manami", types: &[Anime], key: KeyKind::None },
    SourceDef { id: "mangadex", name: "MangaDex", types: &[Manga], key: KeyKind::None },
    SourceDef { id: "mangaupdates", name: "MangaUpdates", types: &[Manga], key: KeyKind::None },
    SourceDef { id: "openlibrary", name: "Open Library", types: &[Book], key: KeyKind::None },
    SourceDef { id: "mangabaka", name: "MangaBaka", types: &[Manga], key: KeyKind::None },
    SourceDef { id: "igdb", name: "IGDB", types: &[Game], key: KeyKind::Key },
    SourceDef { id: "steam", name: "Steam", types: &[Game], key: KeyKind::None },
    SourceDef { id: "vndb", name: "VNDB", types: &[Game], key: KeyKind::None },
    SourceDef { id: "comicvine", name: "Comic Vine", types: &[Comic], key: KeyKind::Key },
    SourceDef { id: "gcd", name: "Grand Comics Database", types: &[Comic], key: KeyKind::None },
    SourceDef { id: "musicbrainz", name: "MusicBrainz", types: &[Music], key: KeyKind::None },
    SourceDef { id: "itunes", name: "Apple", types: &[Music, Podcast, Audiobook], key: KeyKind::None },
    SourceDef { id: "podcastindex", name: "Podcast Index", types: &[Podcast], key: KeyKind::None },
    SourceDef { id: "librivox", name: "LibriVox", types: &[Audiobook], key: KeyKind::None },
    SourceDef { id: "boardgamegeek", name: "BoardGameGeek", types: &[BoardGame], key: KeyKind::Key },
    SourceDef { id: "youtube", name: "YouTube", types: &[Video], key: KeyKind::None },
    SourceDef { id: "neodb", name: "NeoDB", types: &[Book, Music, Game, Podcast], key: KeyKind::None },
    SourceDef { id: wikipedia::ID, name: "Wikipedia", types: &[Movie, Series, Anime, Manga, Book, Comic, Music, Game, Podcast, Audiobook, BoardGame], key: KeyKind::None },
];

pub fn is_source(id: &str) -> bool {
    SOURCES.iter().any(|s| s.id == id)
}

pub fn default_order(t: MediaType) -> Vec<&'static str> {
    let ids: &[&str] = match t {
        Movie => &["tmdb", "imdb", "mdblist", "wikipedia"],
        Series => &["tvmaze", "tmdb", "imdb", "mdblist", "wikipedia"],
        // Wikipedia before TMDB: it gives the code there.
        Anime => &["myanimelist", "kitsu", "manami", "wikipedia", "tmdb"],
        Manga => &["myanimelist", "mangadex", "mangaupdates", "mangabaka", "kitsu", "wikipedia"],
        Book => &["openlibrary", "neodb", "wikipedia"],
        Comic => &["comicvine", "gcd", "wikipedia"],
        Music => &["musicbrainz", "itunes", "neodb", "wikipedia"],
        Game => &["igdb", "steam", "vndb", "neodb", "wikipedia"],
        Podcast => &["itunes", "podcastindex", "neodb", "wikipedia"],
        Audiobook => &["itunes", "librivox", "wikipedia"],
        BoardGame => &["boardgamegeek", "wikipedia"],
        Video => &["youtube"],
    };
    ids.to_vec()
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("{0}")]
    DailyCap(&'static str),
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
    /// Only our own sentences, never the text of a raw error.
    #[error("{0}")]
    Said(&'static str),
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Vault(#[from] VaultError),
    #[error("{0}")]
    Net(#[from] NetError),
    /// A failed search, named, so the screen can say which Source failed.
    #[error("{0} could not be searched online. {1}")]
    Search(&'static str, NetError),
    #[error("{0}")]
    Work(#[from] crate::works::Error),
    #[error("{0}")]
    Catalog(#[from] crate::catalog::CatalogError),
}

// (source, sentence for the call after the last one allowed, calls a day)
const DAILY_CAPS: &[(&str, &str, i64)] = &[("mdblist", "MDBList allows 1,000 calls a day. Try again tomorrow.", 1000)];

/// Counts one call of the day; refuses it, without counting, when the Source's daily cap is spent.
pub fn count_call(conn: &Connection, source: &str, today: NaiveDate) -> Result<(), SourceError> {
    let day = today.to_string();
    let row: Option<(Option<String>, i64)> = conn
        .query_row("SELECT calls_on, calls FROM source_status WHERE source = ?1", [source], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let calls = match row {
        Some((Some(on), n)) if on == day => n,
        _ => 0,
    };
    if let Some(&(_, sentence, cap)) = DAILY_CAPS.iter().find(|c| c.0 == source) {
        if calls >= cap {
            return Err(SourceError::DailyCap(sentence));
        }
    }
    conn.execute(
        "INSERT INTO source_status (source, calls_on, calls) VALUES (?1, ?2, ?3) ON CONFLICT(source) DO UPDATE SET calls_on = excluded.calls_on, calls = excluded.calls",
        params![source, day, calls + 1],
    )?;
    Ok(())
}

/// The cheapest call that needs the key: its address and headers.
/// None for a Source with no probe of its own: a key never goes to a host that is not its Source's.
pub fn probe(source: &str, key: &str) -> Option<(String, Vec<(String, String)>)> {
    Some(match source {
        "tmdb" => {
            let (param, headers) = tmdb::tmdb_auth(key);
            let url = param.map_or_else(|| tmdb::API.to_string() + "/configuration", |(n, v)| format!("{}/configuration?{n}={v}", tmdb::API));
            (url, headers)
        }
        "myanimelist" => ("https://api.myanimelist.net/v2/anime?q=one&limit=1".into(), vec![("X-MAL-CLIENT-ID".into(), key.into())]),
        // "Get user info": no title data, only the account and its limits.
        "mdblist" => (format!("https://api.mdblist.com/user?apikey={}", percent_encode(key)), vec![]),
        _ => return None,
    })
}

type Check = fn(&dyn Fetch, &str) -> Result<(), NetError>;
/// The Sources that test a key in a way of their own.
const CHECKS: [(&str, Check); 3] = [("igdb", igdb::check), ("comicvine", comicvine::check), ("boardgamegeek", boardgamegeek::check)];

fn percent_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub enum Saved {
    Ok,
    NoAnswer,
    Odd(u16),
}

const STAMP: &str = "%Y-%m-%d %H:%M:%S";

fn key_source(source: &str) -> Result<&'static SourceDef, SourceError> {
    let def = SOURCES.iter().find(|s| s.id == source).ok_or(SourceError::Said("That is not a Source of MyLarpList."))?;
    if def.key == KeyKind::None {
        return Err(SourceError::Said("This Source needs no key."));
    }
    Ok(def)
}

fn record(conn: &Connection, source: &str, now: NaiveDateTime, problem: Option<&str>, auth_failed: bool) -> Result<(), SourceError> {
    conn.execute(
        "INSERT INTO source_status (source, checked_at, problem, auth_failed) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(source) DO UPDATE SET checked_at = excluded.checked_at, problem = excluded.problem, auth_failed = excluded.auth_failed",
        params![source, now.format(STAMP).to_string(), problem, auth_failed],
    )?;
    Ok(())
}

/// A key that was refused on another day is tried once more: some sites answer a busy hour the way they answer a wrong key, and a Source that is marked is not asked for anything.
pub fn try_refused_again(conn: &Connection, today: NaiveDate) -> rusqlite::Result<()> {
    conn.execute("UPDATE source_status SET problem = NULL, auth_failed = 0 WHERE auth_failed = 1 AND substr(checked_at, 1, 10) < ?1", [today.to_string()]).map(drop)
}

/// Step 1 (needs the list): checks the key and counts the call. Answers the Source's id and the trimmed key.
pub fn begin_key_test(conn: &Connection, source: &str, key: &str, now: NaiveDateTime) -> Result<(&'static str, String), SourceError> {
    let def = key_source(source)?;
    let key = key.trim();
    if key.is_empty() {
        return Err(SourceError::Said("Paste the key first."));
    }
    if key.len() > 512 {
        return Err(SourceError::Said("That is too long to be a key."));
    }
    if !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(SourceError::Said("A key has no spaces or special characters. Paste it again."));
    }
    // Off means nothing is sent to it, the test call included.
    if crate::settings::load(conn).map_err(|_| SourceError::Said("The settings could not be read."))?.sources_off.iter().any(|o| o == def.id) {
        return Err(SourceError::Said("Turn this Source on to save its key."));
    }
    if probe(def.id, key).is_none() && !CHECKS.iter().any(|c| c.0 == def.id) {
        return Err(SourceError::Said("This Source has no way to test a key."));
    }
    count_call(conn, def.id, now.date())?;
    Ok((def.id, key.to_owned()))
}

/// Step 2 (needs no lock): the one test call.
pub fn run_key_test(fetch: &dyn Fetch, source: &str, key: &str) -> Result<(), NetError> {
    if let Some((_, check)) = CHECKS.iter().find(|c| c.0 == source) {
        return check(fetch, key);
    }
    let (url, headers) = probe(source, key).ok_or(NetError::Refused)?;
    let headers: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    fetch.get(&url, &headers).map(|_| ())
}

/// The works of the types this Source serves count as never checked: it can now bring a cover, the people and the ratings they did not get.
/// A mark that is no date and never the same, and not NULL: a check whose call is out then sees that the key came after it began.
fn look_again(conn: &Connection, source: &str) -> Result<(), SourceError> {
    for t in key_source(source)?.types {
        conn.execute("UPDATE work SET checked_at = hex(randomblob(8)) WHERE source IS NOT NULL AND media_type = ?1", [crate::works::to_text(t)])?;
    }
    Ok(())
}

/// Step 3 (needs the list): a refused key (400, 401, 403) changes nothing at all; any other result saves it.
pub fn finish_key_test(conn: &Connection, vault: &dyn Vault, source: &str, key: &str, now: NaiveDateTime, result: Result<(), NetError>) -> Result<Saved, SourceError> {
    match result {
        Ok(()) => {
            vault.set(source, key)?;
            record(conn, source, now, None, false)?;
            look_again(conn, source)?;
            Ok(Saved::Ok)
        }
        Err(NetError::Status(code @ (400 | 401 | 403))) => {
            Err(SourceError::Refused(format!("The site refused the key (status {code}). Check it and paste it again.")))
        }
        Err(e) => {
            vault.set(source, key)?;
            record(conn, source, now, Some(&e.to_string()), false)?;
            look_again(conn, source)?;
            Ok(match e {
                NetError::Status(code) => Saved::Odd(code),
                _ => Saved::NoAnswer,
            })
        }
    }
}

/// The word that says whose key a line of a file has, as in `TMDB_KEY=…` or `MAL_CLIENT_ID=…`.
const KEY_WORDS: [(&str, &str); 11] = [
    ("TMDB", "tmdb"), ("THEMOVIEDB", "tmdb"), ("MDBLIST", "mdblist"), ("MAL", "myanimelist"), ("MYANIMELIST", "myanimelist"), ("IGDB", "igdb"), ("TWITCH", "igdb"), ("COMICVINE", "comicvine"), ("VINE", "comicvine"),
    ("BGG", "boardgamegeek"), ("BOARDGAMEGEEK", "boardgamegeek"),
];

/// The keys in a text of `NAME=value` lines, as a `.env` file has them: the first of each Source, in the order of `SOURCES`. Other lines are ignored.
pub fn read_keys(text: &str) -> Vec<(&'static str, String)> {
    let mut found: Vec<(&'static str, String)> = vec![];
    let mut igdb_secret = None;
    for (name, value) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
        let name = name.trim().trim_start_matches("export ").to_ascii_uppercase();
        let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).collect();
        let Some((_, source)) = KEY_WORDS.iter().find(|(word, _)| words.contains(word)).filter(|_| !name.starts_with('#')) else { continue };
        // "IGDB_ACCESS_TOKEN" and "TWITCH_USERNAME" are none of its halves.
        if *source == "igdb" && words.len() > 1 && !["ID", "KEY", "SECRET"].iter().any(|w| words.contains(w)) {
            continue;
        }
        // A comment may follow the value.
        let value = value.trim();
        let value = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or_default(),
            _ => value.split(" #").next().unwrap_or_default().trim(),
        };
        // Only IGDB is asked with a secret, so that of another Source is not a key.
        if words.contains(&"SECRET") {
            if *source == "igdb" && !value.is_empty() {
                igdb_secret.get_or_insert(value.to_owned());
            }
        } else if !value.is_empty() && !found.iter().any(|(s, _)| s == source) {
            found.push((source, value.to_owned()));
        }
    }
    // Its two halves go together, and neither is a key alone.
    if let Some(at) = found.iter().position(|(s, v)| *s == "igdb" && !v.contains(':')) {
        match igdb_secret {
            Some(secret) => found[at].1 = format!("{}:{secret}", found[at].1),
            None => drop(found.remove(at)),
        }
    }
    found.sort_by_key(|(source, _)| SOURCES.iter().position(|s| s.id == *source));
    found
}

/// All three steps in a row, for callers that hold the list the whole time.
pub fn save_key(conn: &Connection, fetch: &dyn Fetch, vault: &dyn Vault, source: &str, key: &str, now: NaiveDateTime) -> Result<Saved, SourceError> {
    let (id, key) = begin_key_test(conn, source, key, now)?;
    finish_key_test(conn, vault, id, &key, now, run_key_test(fetch, id, &key))
}

pub fn remove_key(conn: &Connection, vault: &dyn Vault, source: &str) -> Result<(), SourceError> {
    let def = key_source(source)?;
    vault.remove(def.id)?;
    conn.execute("UPDATE source_status SET checked_at = NULL, problem = NULL, auth_failed = 0 WHERE source = ?1", [def.id])?;
    Ok(())
}

/// What the screen reads for each Source. Never the key.
#[derive(Debug, Serialize)]
pub struct SourceState {
    pub id: &'static str,
    pub types: &'static [MediaType],
    pub needs_key: bool,
    pub key_saved: bool,
    pub on: bool,
    pub checked_at: Option<String>,
    pub problem: Option<String>,
    pub auth_failed: bool,
}

pub fn sources_state(conn: &Connection, vault: &dyn Vault, sources_off: &[String]) -> Result<Vec<SourceState>, SourceError> {
    SOURCES
        .iter()
        .map(|def| {
            let (checked_at, problem, auth_failed) = conn
                .query_row("SELECT checked_at, problem, auth_failed FROM source_status WHERE source = ?1", [def.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?
                .unwrap_or((None, None, false));
            Ok(SourceState {
                id: def.id,
                types: def.types,
                needs_key: def.key == KeyKind::Key,
                // An unreadable vault shows as no key, so one broken vault does not hide every card.
                key_saved: def.key == KeyKind::Key && vault.get(def.id).ok().flatten().is_some(),
                on: !sources_off.iter().any(|o| o == def.id),
                checked_at,
                problem,
                auth_failed,
            })
        })
        .collect()
}

/// Only secure addresses are opened.
pub fn secure_link(url: &str) -> Result<&str, &'static str> {
    if url.starts_with("https://") && url.len() > "https://".len() && !url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        Ok(url)
    } else {
        Err("Only secure (https) links can be opened.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_a_file_go_to_their_sources_and_the_rest_is_ignored() {
        let text = "\u{feff}# my keys\r\nMYLARPLIST_MAL_CLIENT_ID=mal-id # the id\r\nMAL_CLIENT_SECRET=never\r\nexport TMDB_KEY=\"tmdb#1\"\r\nTMDB_READ_TOKEN=second\r\nMDBLIST_KEY=\r\n#MDBLIST_KEY=old\r\nOTHER_KEY=x\r\nNORMAL=1\r\nnot a line";
        assert_eq!(read_keys(text), [("tmdb", "tmdb#1".to_string()), ("myanimelist", "mal-id".to_string())]);
        assert!(read_keys("").is_empty());
        let twitch = read_keys("TWITCH_CLIENT_SECRET=half\nCOMIC_VINE_KEY=cv\nTWITCH_CLIENT_ID=id\nBGG_TOKEN=bgg");
        assert_eq!(twitch, [("igdb", "id:half".to_string()), ("comicvine", "cv".to_string()), ("boardgamegeek", "bgg".to_string())]);
        // Half of a key is none.
        assert!(read_keys("TWITCH_CLIENT_ID=id").is_empty() && read_keys("IGDB_CLIENT_SECRET=half").is_empty());
        assert_eq!(read_keys("IGDB_KEY=id:half"), [("igdb", "id:half".to_string())]);
        assert_eq!(read_keys("IGDB_ACCESS_TOKEN=token\nTWITCH_USERNAME=me\nIGDB_CLIENT_ID=id\nIGDB_CLIENT_SECRET=half"), [("igdb", "id:half".to_string())]);
        for (_, source) in KEY_WORDS {
            assert!(key_source(source).is_ok(), "{source}");
        }
    }

    #[test]
    fn mdblist_refuses_call_1001_of_the_day_and_resets_the_next_day() {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        for _ in 0..1000 {
            count_call(&conn, "mdblist", day).unwrap();
        }
        let e = count_call(&conn, "mdblist", day).unwrap_err();
        assert_eq!(e.to_string(), "MDBList allows 1,000 calls a day. Try again tomorrow.");
        count_call(&conn, "mdblist", day.succ_opt().unwrap()).unwrap();
        let n: i64 = conn.query_row("SELECT calls FROM source_status WHERE source = 'mdblist'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn every_default_order_names_only_sources_that_serve_the_type() {
        for t in MediaType::ALL {
            for id in default_order(t) {
                assert!(SOURCES.iter().any(|s| s.id == id && s.types.contains(&t)), "{id} for {t:?}");
            }
        }
    }

    use crate::net::Recorded;
    use crate::vault::MemoryVault;

    const TMDB_V3: &str = "https://api.themoviedb.org/3/configuration?api_key=";
    const TMDB_V4: &str = "https://api.themoviedb.org/3/configuration";

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn at() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 6).unwrap().and_hms_opt(10, 0, 0).unwrap()
    }

    fn state_of(conn: &Connection, vault: &MemoryVault, id: &str) -> SourceState {
        sources_state(conn, vault, &[]).unwrap().into_iter().find(|s| s.id == id).unwrap()
    }

    const V3_KEY: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn a_good_key_is_saved_and_the_card_reads_ready() {
        let (_d, conn) = setup();
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[(TMDB_V3, 200, Some("tmdb-configuration-example.json"))]));
        assert_eq!(save_key(&conn, &fetch, &vault, "tmdb", &format!("  {V3_KEY} "), at()).unwrap(), Saved::Ok);
        assert_eq!(vault.get("tmdb").unwrap().as_deref(), Some(V3_KEY));
        let card = state_of(&conn, &vault, "tmdb");
        assert!(card.key_saved && card.on && !card.auth_failed && card.problem.is_none());
        assert_eq!(card.checked_at.as_deref(), Some("2026-12-06 10:00:00"));
        remove_key(&conn, &vault, "tmdb").unwrap();
        assert!(!state_of(&conn, &vault, "tmdb").key_saved);
    }

    #[test]
    fn a_saved_key_makes_the_works_it_can_complete_due_again() {
        let (_d, conn) = setup();
        conn.execute_batch(
            "INSERT INTO work (media_type, title, status, added_on, changed_at, source, checked_at) VALUES
               ('movie', 'A', 'planned', '2026-12-01', '2026-12-01 00:00:00', 'imdb', '2026-12-05 00:00:00'),
               ('series', 'B', 'planned', '2026-12-01', '2026-12-01 00:00:00', 'tvmaze', '2026-12-05 00:00:00'),
               ('manga', 'C', 'planned', '2026-12-01', '2026-12-01 00:00:00', 'mangadex', '2026-12-05 00:00:00'),
               ('movie', 'D', 'planned', '2026-12-01', '2026-12-01 00:00:00', NULL, '2026-12-05 00:00:00')",
        )
        .unwrap();
        let checked = || -> String { conn.query_row("SELECT group_concat(title, '') FROM (SELECT title FROM work WHERE checked_at = '2026-12-05 00:00:00' ORDER BY title)", [], |r| r.get(0)).unwrap() };
        let vault = MemoryVault::default();
        save_key(&conn, &Recorded::new(&[(TMDB_V3, 401, Some("tmdb-invalid-key-example.json"))]), &vault, "tmdb", V3_KEY, at()).unwrap_err();
        assert_eq!(checked(), "ABCD", "a refused key changes nothing");
        save_key(&conn, &Recorded::new(&[(TMDB_V3, 200, Some("tmdb-configuration-example.json"))]), &vault, "tmdb", V3_KEY, at()).unwrap();
        assert_eq!(checked(), "CD", "manga is not of TMDB, and a work made by hand has no Source to ask");
    }

    #[test]
    fn a_401_refuses_the_key_and_keeps_the_old_one() {
        let (_d, conn) = setup();
        let vault = MemoryVault::default();
        vault.set("tmdb", "OLD").unwrap();
        let fetch = Recorded::new(&[(TMDB_V3, 401, Some("tmdb-invalid-key-example.json"))]);
        let err = save_key(&conn, &fetch, &vault, "tmdb", V3_KEY, at()).unwrap_err();
        assert!(matches!(err, SourceError::Refused(_)) && err.to_string().contains("401") && !err.to_string().contains(V3_KEY));
        assert_eq!(vault.get("tmdb").unwrap().as_deref(), Some("OLD"));
        // The card stays as it was: no row at all, so no problem and no attention.
        let card = state_of(&conn, &vault, "tmdb");
        assert!(card.key_saved && !card.auth_failed && card.problem.is_none() && card.checked_at.is_none());
        let rows: i64 = conn.query_row("SELECT count(*) FROM source_status WHERE checked_at IS NOT NULL OR problem IS NOT NULL OR auth_failed != 0", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn a_key_refused_on_another_day_is_tried_again_and_one_refused_today_is_not() {
        let (_d, conn) = setup();
        for (source, days) in [("tmdb", 1), ("mdblist", 0)] {
            record(&conn, source, at() - chrono::Duration::days(days), Some("The site refused the key."), true).unwrap();
        }
        try_refused_again(&conn, at().date()).unwrap();
        let marked = |source: &str| conn.query_row("SELECT auth_failed, problem IS NOT NULL FROM source_status WHERE source = ?1", [source], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let of: [(bool, bool); 2] = [marked("tmdb"), marked("mdblist")];
        assert_eq!(of, [(false, false), (true, true)]);
    }

    #[test]
    fn no_answer_saves_the_key_with_a_warning_and_no_attention() {
        let (_d, conn) = setup();
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[(TMDB_V3, 200, None)]));
        assert_eq!(save_key(&conn, &fetch, &vault, "tmdb", V3_KEY, at()).unwrap(), Saved::NoAnswer);
        assert!(vault.get("tmdb").unwrap().is_some());
        let card = state_of(&conn, &vault, "tmdb");
        assert!(!card.auth_failed && card.problem.unwrap().contains("did not answer"));
    }

    #[test]
    fn a_500_saves_the_key_and_names_the_code() {
        let (_d, conn) = setup();
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[(TMDB_V3, 500, Some("tmdb-invalid-key-example.json"))]));
        assert_eq!(save_key(&conn, &fetch, &vault, "tmdb", V3_KEY, at()).unwrap(), Saved::Odd(500));
        assert!(vault.get("tmdb").unwrap().is_some());
        let card = state_of(&conn, &vault, "tmdb");
        assert!(!card.auth_failed && card.problem.unwrap().contains("500"));
    }

    #[test]
    fn tmdb_token_goes_in_the_bearer_header_and_v3_key_in_api_key() {
        let (url, headers) = probe("tmdb", V3_KEY).unwrap();
        assert_eq!(url, format!("{TMDB_V3}{V3_KEY}"));
        assert!(headers.is_empty());
        let token = "eyJhbGciOi.payload.signature";
        let (url, headers) = probe("tmdb", token).unwrap();
        assert_eq!(url, TMDB_V4);
        assert_eq!(headers, [("Authorization".to_string(), format!("Bearer {token}"))]);
        // The recorded replies answer the address without a key, as the real call is made.
        let (_d, conn) = setup();
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[(TMDB_V4, 200, Some("tmdb-configuration-example.json"))]));
        assert_eq!(save_key(&conn, &fetch, &vault, "tmdb", token, at()).unwrap(), Saved::Ok);
        let (url, headers) = probe("myanimelist", "ID").unwrap();
        assert_eq!((url.as_str(), headers), ("https://api.myanimelist.net/v2/anime?q=one&limit=1", vec![("X-MAL-CLIENT-ID".to_string(), "ID".to_string())]));
        assert_eq!(probe("mdblist", "a b").unwrap().0, "https://api.mdblist.com/user?apikey=a%20b");
    }

    #[test]
    fn the_key_never_leaves() {
        const KEY: &str = "SEGREDO-123";
        let mdb = "https://api.mdblist.com/user?apikey=";
        for (status, file) in [(200, Some("mdblist-user-example.json")), (401, Some("tmdb-invalid-key-example.json")), (200, None)] {
            let (dir, conn) = setup();
            let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[(mdb, status, file)]));
            let result = save_key(&conn, &fetch, &vault, "mdblist", KEY, at());
            let mut seen = vec![format!("{result:?}"), result.map(|_| String::new()).unwrap_or_else(|e| e.to_string())];
            seen.push(serde_json::to_string(&sources_state(&conn, &vault, &[]).unwrap()).unwrap());
            seen.push(serde_json::to_string(&crate::settings::load(&conn).unwrap()).unwrap());
            let rows: Vec<String> = conn
                .prepare("SELECT source || coalesce(checked_at, '') || coalesce(problem, '') || coalesce(calls_on, '') FROM source_status")
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            seen.extend(rows);
            // A backup and an export are the same zip: read every file inside, uncompressed.
            let zip_path = dir.path().join("copy.zip");
            crate::backup::write_zip(&conn, dir.path(), &zip_path).unwrap();
            let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
            for i in 0..archive.len() {
                let mut text = Vec::new();
                std::io::Read::read_to_end(&mut archive.by_index(i).unwrap(), &mut text).unwrap();
                seen.push(String::from_utf8_lossy(&text).into_owned());
            }
            assert!(seen.iter().all(|t| !t.contains(KEY)), "status {status}");
            assert!(seen.iter().any(|t| t.contains("source_status")), "the backup was read");
        }
    }

    #[test]
    fn a_source_without_a_key_or_unknown_or_an_empty_key_is_refused_with_a_sentence() {
        let (_d, conn) = setup();
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[]));
        for (id, key, said) in [("kitsu", "K", "needs no key"), ("nope", "K", "not a Source"), ("tmdb", "  ", "Paste the key first."), ("tmdb", &"k".repeat(513), "too long")] {
            let err = save_key(&conn, &fetch, &vault, id, key, at()).unwrap_err();
            assert!(err.to_string().contains(said), "{err}");
        }
        assert!(remove_key(&conn, &vault, "kitsu").is_err());
    }

    #[test]
    fn a_source_that_is_off_gets_no_test_call_and_keeps_no_trace() {
        let (_d, conn) = setup();
        let mut s = crate::settings::load(&conn).unwrap();
        s.sources_off = vec!["tmdb".into()];
        crate::settings::save(&conn, &s).unwrap();
        // Recorded panics on any call it has no reply for, so a call here fails the test.
        let (vault, fetch) = (MemoryVault::default(), Recorded::new(&[]));
        let err = save_key(&conn, &fetch, &vault, "tmdb", V3_KEY, at()).unwrap_err();
        assert!(err.to_string().contains("Turn this Source on"), "{err}");
        assert!(vault.get("tmdb").unwrap().is_none());
        let rows: i64 = conn.query_row("SELECT count(*) FROM source_status", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 0, "not even the call counter");
    }

    #[test]
    fn every_key_source_has_its_own_probe_and_no_other_gets_one() {
        for def in SOURCES {
            assert_eq!(probe(def.id, "K").is_some() || CHECKS.iter().any(|c| c.0 == def.id), def.key == KeyKind::Key, "{}", def.id);
        }
        assert!(probe("nope", "K").is_none());
        // A key is only ever in the address or headers of its own Source's host.
        for (id, host) in [("tmdb", "https://api.themoviedb.org/"), ("myanimelist", "https://api.myanimelist.net/"), ("mdblist", "https://api.mdblist.com/")] {
            assert!(probe(id, "K").unwrap().0.starts_with(host), "{id}");
        }
    }

    const SECRET: &str = "5ec0e7a1b2c3d4e5f60718293a4b5c6d";
    const IMDB: [(&str, &str); 1] = [("imdb", "tt0133093")];

    #[test]
    fn a_keyed_source_without_a_key_calls_nothing() {
        let none = Recorded::new(&[]); // panics on any call
        let codes = vec![("imdb".to_string(), "tt0133093".to_string()), ("myanimelist".to_string(), "anime/21".to_string())];
        assert_eq!(tmdb::search(&none, None, Movie, "matrix", 1, false).unwrap_err(), NetError::Refused);
        assert_eq!(tmdb::popular(&none, None, Movie, 1, false).unwrap_err(), NetError::Refused);
        assert_eq!(tmdb::details(&none, None, Movie, "movie/603").unwrap_err(), NetError::Refused);
        assert_eq!(tmdb::lookup(&none, None, Movie, &codes).unwrap_err(), NetError::Refused);
        assert_eq!(myanimelist::search(&none, None, Anime, "one piece", 1, false).unwrap_err(), NetError::Refused);
        assert_eq!(myanimelist::popular(&none, None, Anime, 1, false).unwrap_err(), NetError::Refused);
        assert_eq!(myanimelist::details(&none, None, Anime, "anime/21").unwrap_err(), NetError::Refused);
        assert_eq!(myanimelist::lookup(&none, None, Anime, &codes).unwrap_err(), NetError::Refused);
        assert_eq!(mdblist::lookup(&none, None, Movie, &codes).unwrap_err(), NetError::Refused);
    }

    #[test]
    fn no_key_ever_appears_in_found_or_details() {
        let tmdb_rec = Recorded::new(&[
            ("https://api.themoviedb.org/3/search/movie?query=matrix&include_adult=false&language=en-US&page=1&api_key=", 200, Some("tmdb-search-movie.json")),
            ("https://api.themoviedb.org/3/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=", 200, Some("tmdb-movie-details.json")),
        ]);
        let mal = Recorded::new(&[
            ("https://api.myanimelist.net/v2/anime?q=one%20piece&limit=50&offset=0&nsfw=true&fields=id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres", 200, Some("myanimelist-search-anime.json")),
            (&format!("https://api.myanimelist.net/v2/anime/21?fields={}", myanimelist::DETAILS_FIELDS), 200, Some("myanimelist-anime.json")),
        ]);
        let mdb = Recorded::new(&[("https://api.mdblist.com/imdb/movie/tt0133093?apikey=&append_to_response=keyword", 200, Some("mdblist-imdb-movie.json"))]);
        let codes: Vec<(String, String)> = IMDB.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let k = Some(SECRET);
        let all = serde_json::to_string(&(
            tmdb::search(&tmdb_rec, k, Movie, "matrix", 1, false).unwrap(),
            tmdb::details(&tmdb_rec, k, Movie, "movie/603").unwrap(),
            myanimelist::search(&mal, k, Anime, "one piece", 1, true).unwrap(),
            myanimelist::details(&mal, k, Anime, "anime/21").unwrap(),
            mdblist::lookup(&mdb, k, Movie, &codes).unwrap().unwrap(),
        ))
        .unwrap();
        assert!(!all.contains(SECRET) && !all.contains("api_key") && !all.contains("apikey"));
        // Nor does a failure say it.
        let down = Recorded::new(&[("https://api.mdblist.com/imdb/movie/tt0133093?apikey=&append_to_response=keyword", 500, None)]);
        let e = mdblist::lookup(&down, k, Movie, &codes).unwrap_err();
        assert!(!e.to_string().contains(SECRET) && !format!("{e:?}").contains(SECRET));
    }

    #[test]
    fn mangadex_mangaupdates_and_openlibrary_read_their_facts() {
        let op = "a1c7c817-4e59-43b7-9365-09675a149a6f";
        let rec = Recorded::new(&[
            (&format!("https://api.mangadex.org/manga/{op}?includes%5B%5D=cover_art&includes%5B%5D=author"), 200, Some("mangadex-manga-one-piece.json")),
            (&format!("https://api.mangadex.org/statistics/manga/{op}"), 200, Some("mangadex-stats-one-piece.json")),
            (&format!("https://api.mangadex.org/manga/{op}/aggregate"), 500, None),
            ("https://api.mangaupdates.com/v1/series/55099564912", 200, Some("mangaupdates-series-one-piece.json")),
            ("https://openlibrary.org/works/OL893414W.json", 200, Some("openlibrary-work-dune.json")),
            ("https://openlibrary.org/search.json?q=key%3A%2Fworks%2FOL893414W&fields=author_name%2Cfirst_publish_year%2Cnumber_of_pages_median%2Cratings_average%2Cratings_count", 200, Some("openlibrary-extra-dune.json")),
        ]);
        let facts = |d: crate::found::Details| {
            assert!(d.extras.iter().all(|(s, _)| *s == d.source), "{}", d.source);
            crate::found::facts_of(&d.extras)
        };
        // Only the first three other titles; the fourth is left out.
        assert_eq!(facts(mangadex::details(&rec, None, Manga, op).unwrap()), ["language: ja", "also_known_as: ワンピース; Ван Піс; One Piece. Большой куш"]);
        assert_eq!(facts(mangaupdates::details(&rec, None, Manga, "55099564912").unwrap()), ["format: Manga"]);
        assert_eq!(facts(openlibrary::details(&rec, None, Book, "OL893414W").unwrap()), ["start: 1965"]);
    }

    #[test]
    fn open_link_refuses_anything_but_https() {
        assert_eq!(secure_link("https://www.themoviedb.org/settings/api"), Ok("https://www.themoviedb.org/settings/api"));
        for bad in ["http://x.test", "file:///C:/Windows/notepad.exe", "javascript:alert(1)", "HTTPS://x.test", "https://", "https://x.test/a b", "", "calc.exe"] {
            assert!(secure_link(bad).is_err(), "{bad}");
        }
    }
}
