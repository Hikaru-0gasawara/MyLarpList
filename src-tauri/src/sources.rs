//! The Sources the app uses, which Media Types each serves, and the daily call counter.
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};

use crate::works::MediaType::{self, *};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    None,
    Key,
}

pub struct SourceDef {
    pub id: &'static str,
    pub types: &'static [MediaType],
    pub key: KeyKind,
}

pub const SOURCES: &[SourceDef] = &[
    SourceDef { id: "tmdb", types: &[Movie, Series], key: KeyKind::Key },
    SourceDef { id: "tvmaze", types: &[Series], key: KeyKind::None },
    SourceDef { id: "imdb", types: &[Movie, Series], key: KeyKind::None },
    SourceDef { id: "mdblist", types: &[Movie, Series], key: KeyKind::Key },
    SourceDef { id: "myanimelist", types: &[Anime, Manga], key: KeyKind::Key },
    SourceDef { id: "kitsu", types: &[Anime, Manga], key: KeyKind::None },
    SourceDef { id: "manami", types: &[Anime], key: KeyKind::None },
    SourceDef { id: "mangadex", types: &[Manga], key: KeyKind::None },
    SourceDef { id: "mangaupdates", types: &[Manga], key: KeyKind::None },
    SourceDef { id: "openlibrary", types: &[Book], key: KeyKind::None },
];

pub fn is_source(id: &str) -> bool {
    SOURCES.iter().any(|s| s.id == id)
}

pub fn default_order(t: MediaType) -> Vec<&'static str> {
    let ids: &[&str] = match t {
        Movie => &["tmdb", "imdb", "mdblist"],
        Series => &["tvmaze", "tmdb", "imdb", "mdblist"],
        Anime => &["myanimelist", "kitsu", "manami"],
        Manga => &["myanimelist", "mangadex", "mangaupdates", "kitsu"],
        Book => &["openlibrary"],
        _ => &[],
    };
    ids.to_vec()
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("{0}")]
    DailyCap(&'static str),
    #[error("The call count could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
