//! Searching a Catalog on this computer. Nothing here leaves it.

use std::cmp::Reverse;

use rusqlite::{params, Connection, OpenFlags, Row};

use super::{imdb, openlibrary, site_name, vndb, CatalogDef, CatalogError, Catalogs};
use crate::found::{Details, Found};
use crate::sources::lists::{word, Filter};
use crate::sources::text::{fold, rating};
use crate::works::MediaType;

/// How many Works the list shows, and how many are read to order them.
const SHOWN: usize = 100;
const CANDIDATES: usize = 200;
/// How many Works the list of the best known has.
const KNOWN: usize = 5000;
/// Words past these are not searched for.
const WORDS: usize = 10;
const WORD_LEN: usize = 64;

#[derive(Debug)]
pub struct Hit {
    pub found: Found,
    /// The codes of the Work at other Sources that the Catalog knows: MyAnimeList and Kitsu in the one of manami, Steam in the one of VNDB, Apple in the one of the Podcast Index.
    pub codes: Vec<(String, String)>,
}

/// Opens the Catalog read-only and runs `f`. The read lock is held until the connection is closed, because a swap renames over the file under the write lock.
fn read<T>(catalogs: &Catalogs, def: &CatalogDef, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, CatalogError> {
    let _read = catalogs.files.read().unwrap_or_else(|e| e.into_inner());
    let unreadable = |_| CatalogError::Unreadable(site_name(def));
    let conn = Connection::open_with_flags(catalogs.path(def.id), OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(unreadable)?;
    let out = f(&conn).map_err(unreadable);
    drop(conn);
    out
}

fn type_name(t: MediaType) -> String {
    serde_json::to_value(t).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// Only words reach the expression, each in quotes; the last one also matches as a start when it has three letters.
fn expression(text: &str) -> Option<String> {
    let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(WORDS).map(|w| w.chars().take(WORD_LEN).collect()).collect();
    let last = words.len().checked_sub(1)?;
    // "&" is not a word in the index, so "Marley e Eu" must still find "Marley & Eu": a middle "e" or "and" is left out.
    let words: Vec<String> = words.into_iter().enumerate().filter(|(i, w)| *i == 0 || *i == last || !["e", "and"].contains(&w.to_lowercase().as_str())).map(|(_, w)| w).collect();
    let last = words.len() - 1;
    let parts: Vec<String> = words.iter().enumerate().map(|(i, w)| format!("\"{w}\"{}", if i == last && w.chars().count() >= 3 { "*" } else { "" })).collect();
    Some(parts.join(" "))
}

/// The year is not indexed, so one typed after the title ("Obsession 2026", "Obsession (2025)") only orders the Works, and the rest of the text is what is searched.
fn year_hint(text: &str) -> (&str, Option<i32>) {
    let text = text.trim();
    let Some((rest, last)) = text.rsplit_once(char::is_whitespace) else { return (text, None) };
    let digits = last.strip_prefix('(').and_then(|l| l.strip_suffix(')')).unwrap_or(last);
    match digits.parse() {
        Ok(year @ 1870..=2100) if digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) && rest.chars().any(char::is_alphanumeric) => (rest.trim_end(), Some(year)),
        _ => (text, None),
    }
}

fn codes_of(conn: &Connection, id: i64) -> rusqlite::Result<Vec<(String, String)>> {
    conn.prepare_cached("SELECT source, code FROM code WHERE work = ?1 AND source <> 'manami' ORDER BY source")?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

fn code_for(def: &CatalogDef, id: i64) -> String {
    match def.id {
        "imdb" => imdb::code_of(id),
        "openlibrary" => openlibrary::code_of(id),
        "vndb" => vndb::code_of(id),
        _ => id.to_string(),
    }
}

fn id_for(def: &CatalogDef, code: &str) -> Option<i64> {
    match def.id {
        "imdb" => imdb::id_of(code),
        "openlibrary" => openlibrary::id_of(code),
        "vndb" => vndb::id_of(code),
        _ => code.parse().ok(),
    }
}

/// A Work of a row that starts with `id, title, year, creator, adult`.
fn found_in(r: &Row, def: &CatalogDef, t: MediaType) -> rusqlite::Result<Found> {
    Ok(Found { source: def.id.to_string(), code: code_for(def, r.get(0)?), media_type: t, title: r.get(1)?, year: r.get(2)?, creator: r.get(3)?, thumb: None, adult: r.get(4)?, anime_like: false, topics: vec![], on: None })
}

/// The Works of the type with the most votes, most first. A Work nobody voted for is left out.
pub fn known(catalogs: &Catalogs, def: &CatalogDef, t: MediaType, adult: bool) -> Result<Vec<Found>, CatalogError> {
    read(catalogs, def, |conn| {
        conn.prepare("SELECT id, title, year, creator, adult FROM work WHERE media_type = ?1 AND votes > 0 AND (?2 OR adult = 0) ORDER BY votes DESC, id LIMIT ?3")?
            .query_map(params![type_name(t), adult, KNOWN as i64], |r| found_in(r, def, t))?
            .collect()
    })
}

/// The genres of IMDb, by the topic each one is. Open Library has none in its dumps.
const GENRES: [(&str, &str); 21] = [
    ("Action", "Action"), ("Adventure", "Adventure"), ("Biography", "Biography"), ("Comedy", "Comedy"), ("Crime", "Crime"), ("Documentary", "Documentary"), ("Drama", "Drama"), ("Family", "Family"),
    ("Fantasy", "Fantasy"), ("History", "History"), ("Horror", "Horror"), ("Music", "Music"), ("Musical", "Musical"), ("Mystery", "Mystery"), ("Romance", "Romance"), ("Sci-fi", "Sci-Fi"), ("Sports", "Sport"),
    ("Thriller", "Thriller"), ("War", "War"), ("Western", "Western"), ("Animation", "Animation"),
];

/// The word of the Catalog for a topic.
pub fn genre(def: &CatalogDef, topic: &str) -> Option<&'static str> {
    word(&GENRES, topic).filter(|_| def.id == "imdb")
}

/// The Works of the type in this list, at most `most`: the most voted first, or the best rated. Each with its genres.
pub fn listed(catalogs: &Catalogs, def: &CatalogDef, t: MediaType, adult: bool, filter: &Filter, most: usize) -> Result<Vec<Found>, CatalogError> {
    // Best rated is by the average pulled to the one of all Works, the more so the fewer the votes, as IMDb does in its Top 250. Few votes at all are no rating.
    let (weight, mean, few) = if def.id == "imdb" { (25_000, 6.9, 1000) } else { (50, 3.9, 20) };
    let (least, order) = if filter.best { (few, format!("(votes * rating + {weight} * {mean:.1}) / (votes + {weight}) DESC, votes DESC")) } else { (0, "votes DESC".into()) };
    let genre = match &filter.topic {
        Some(topic) => match genre(def, topic) {
            Some(genre) => Some(genre),
            None => return Ok(vec![]),
        },
        None => None,
    };
    read(catalogs, def, |conn| {
        conn.prepare(&format!(
            "SELECT id, title, year, creator, adult, genres FROM work
             WHERE media_type = ?1 AND votes > 0 AND votes >= {least} AND (?2 OR adult = 0)
               AND (?3 IS NULL OR instr(char(10) || genres || char(10), char(10) || ?3 || char(10)) > 0) AND (?4 IS NULL OR year BETWEEN ?4 AND ?4 + 9)
             ORDER BY {order}, id LIMIT ?5"
        ))?
        .query_map(params![type_name(t), adult, genre, filter.decade, most as i64], |r| Ok(Found { topics: r.get::<_, String>(5)?.lines().map(str::to_string).collect(), ..found_in(r, def, t)? }))?
        .collect()
    })
}

/// The Work has a title equal to parameter `p`: its title, its original title or a line of `also`.
// shortcut: with the cast option IMDb's `also` holds actors too, so a whole actor name counts as a title; split the column if that ever misranks.
fn named(p: &str) -> String {
    format!("(w.title = {p} COLLATE NOCASE OR ifnull(w.original_title = {p} COLLATE NOCASE, 0) OR instr(char(10) || lower(w.also) || char(10), char(10) || lower({p}) || char(10)) > 0)")
}

pub fn search(catalogs: &Catalogs, def: &CatalogDef, t: MediaType, text: &str, adult: bool) -> Result<Vec<Hit>, CatalogError> {
    let (words, year) = year_hint(text);
    let Some(expr) = expression(words) else { return Ok(vec![]) };
    let (whole, wanted) = (fold(text), fold(words));
    // ±1, because IMDb's year is often the festival year.
    let near = |y: Option<i32>| year.zip(y).is_some_and(|(a, b)| (a - b).abs() <= 1);
    read(catalogs, def, |conn| {
        // The whole text as a title still comes first: "Blade Runner 2049" is a title, not a year. The year acts here, before LIMIT, or a Work with few votes is lost.
        let mut q = conn.prepare(&format!(
            "SELECT w.id, w.title, w.year, w.creator, w.adult, w.original_title, w.also, w.votes FROM work_text JOIN work w ON w.id = work_text.rowid
             WHERE work_text MATCH ?1 AND w.media_type = ?2 AND (?3 OR w.adult = 0)
             ORDER BY {} DESC, ifnull(abs(w.year - ?6) <= 1, 0) DESC, {} DESC, w.votes IS NULL, w.votes DESC, w.id LIMIT ?5",
            named("?4"),
            named("?7"),
        ))?;
        let rows = q.query_map(params![expr, type_name(t), adult, text.trim(), CANDIDATES as i64, year, words], |r| {
            Ok((r.get::<_, i64>(0)?, found_in(r, def, t)?, r.get::<_, Option<String>>(5)?, r.get::<_, String>(6)?, r.get::<_, Option<i64>>(7)?))
        })?;
        let mut found = Vec::new();
        for row in rows {
            let (id, work, original, also, votes) = row?;
            let names: Vec<String> = [Some(work.title.as_str()), original.as_deref()].into_iter().flatten().chain(also.lines()).map(fold).collect();
            found.push((id, work, names, votes));
        }
        // Accents and punctuation do not count here. The first three keys are those of the ORDER BY: change both together. The SQL cannot see a title typed without its accents, so votes (None last, like `votes IS NULL`) and then the Work's own title over a synonym put the order right inside each group.
        found.sort_by_key(|(_, f, names, votes)| (!names.contains(&whole), !near(f.year), !names.contains(&wanted), Reverse(*votes), names[0] != wanted));
        found.truncate(SHOWN);
        found.into_iter().map(|(id, found, _, _)| Ok(Hit { codes: codes_of(conn, id)?, found })).collect()
    })
}

fn read_details(conn: &Connection, def: &CatalogDef, t: MediaType, id: i64) -> rusqlite::Result<Option<Details>> {
    let row = conn.query_row(
        "SELECT title, original_title, year, creator, genres, total, rating, votes FROM work WHERE id = ?1 AND media_type = ?2",
        params![id, type_name(t)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?, r.get(5)?, r.get::<_, Option<f64>>(6)?, r.get::<_, Option<u32>>(7)?)),
    );
    let (title, original_title, year, creator, genres, total, score, votes) = match row {
        Ok(row) => row,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let out_of = if def.id == "openlibrary" { 5 } else { 10 };
    // manami's own score is not a rating from the Source, and its rows have none.
    let ratings = score.map(|s| rating(def.id, s, out_of, votes, None)).into_iter().collect();
    Ok(Some(Details {
        source: def.id.to_string(),
        code: code_for(def, id),
        media_type: t,
        title,
        original_title,
        year,
        creator,
        synopsis: String::new(),
        synopsis_pt: false,
        older: vec![],
        article: None,
        lead: false,
        cover: None,
        genres: genres.lines().map(str::to_string).collect(),
        total,
        volumes: None,
        release: None, latest: None, latest_from: None,
        codes: codes_of(conn, id)?,
        ratings,
        extras: vec![],
        episodes: None,
    }))
}

pub fn details(catalogs: &Catalogs, def: &CatalogDef, t: MediaType, code: &str) -> Result<Option<Details>, CatalogError> {
    let Some(id) = id_for(def, code) else { return Ok(None) };
    read(catalogs, def, |conn| read_details(conn, def, t, id))
}

pub fn lookup(catalogs: &Catalogs, def: &CatalogDef, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, CatalogError> {
    let wanted: &[&str] = match def.id {
        "imdb" => &["imdb"],
        "openlibrary" => &["openlibrary"],
        "vndb" => &["vndb", "steam"],
        "podcastindex" => &["podcastindex", "itunes"],
        _ => &["myanimelist", "kitsu"],
    };
    read(catalogs, def, |conn| {
        for (source, code) in codes.iter().filter(|(s, _)| wanted.contains(&s.as_str())) {
            let id = if source == def.id { id_for(def, code) } else { conn.query_row("SELECT work FROM code WHERE source = ?1 AND code = ?2", [source, code], |r| r.get(0)).ok() };
            if let Some(found) = id.map(|id| read_details(conn, def, t, id)).transpose()?.flatten() {
                return Ok(Some(found));
            }
        }
        Ok(None)
    })
}

/// Catalogs of `ids` built by the importers from the fixtures, in a folder that goes away with the first value.
#[cfg(test)]
pub fn catalogs_with(ids: &[&str]) -> (tempfile::TempDir, Catalogs) {
    use super::build::{finish, gz_file, Build, Ctx};
    use super::{manami, podcastindex, Step};
    use std::collections::HashMap;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}
    let d = tempfile::tempdir().unwrap();
    let cat = Catalogs::new(d.path().join("catalogs"));
    cat.make_downloads().unwrap();
    let stop = AtomicBool::new(false);
    let ctx = Ctx { stop: &stop, progress: &no_progress };
    let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(10, 30, 0).unwrap();
    for id in ids {
        let def = super::def(id).unwrap();
        let src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogs").join(id);
        let files: HashMap<&'static str, std::path::PathBuf> = def
            .files
            .iter()
            .map(|f| {
                let to = cat.make_downloads().unwrap().join(f.name);
                let bytes = match *id {
                    "vndb" => vndb::sample(),
                    "podcastindex" => podcastindex::sample(),
                    _ => std::fs::read(src.join(f.name.replace("_latest.txt.gz", ".txt").trim_end_matches(".gz"))).unwrap(),
                };
                if f.name.ends_with(".gz") {
                    gz_file(&to, &bytes);
                } else {
                    std::fs::write(&to, bytes).unwrap();
                }
                (f.name, to)
            })
            .collect();
        let build = Build::begin(&cat.dir, def.id).unwrap();
        match def.id {
            "imdb" => imdb::import(&build, &files, true, &ctx).unwrap(),
            "openlibrary" => openlibrary::import(&build, &files, &ctx).unwrap(),
            "vndb" => vndb::import(&build, &files, &ctx).unwrap(),
            "podcastindex" => podcastindex::import(&build, &files, &ctx).unwrap(),
            _ => manami::import(&build, &files, &ctx).unwrap(),
        }
        finish(build, &cat, &[("cast", if def.id == "imdb" { "1" } else { "0" })], now).unwrap();
    }
    (d, cat)
}

#[cfg(test)]
mod tests {
    use super::super::{build::SCHEMA, def};
    use super::*;
    use MediaType::*;

    fn titles(hits: &[Hit]) -> Vec<&str> {
        hits.iter().map(|h| h.found.title.as_str()).collect()
    }

    fn find(c: &Catalogs, id: &str, t: MediaType, text: &str, adult: bool) -> Vec<Hit> {
        search(c, def(id).unwrap(), t, text, adult).unwrap()
    }

    /// An IMDb Catalog with only these (title, votes) movies.
    fn small(rows: &[(&str, Option<i64>)]) -> (tempfile::TempDir, Catalogs) {
        let d = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(d.path().join("catalogs"));
        cat.make_downloads().unwrap();
        let conn = Connection::open(cat.path("imdb")).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        for (i, (title, votes)) in rows.iter().enumerate() {
            conn.execute("INSERT INTO work (id, media_type, title, votes) VALUES (?1, 'movie', ?2, ?3)", params![i as i64 + 1, title, votes]).unwrap();
        }
        conn.execute_batch("INSERT INTO work_text(work_text) VALUES('rebuild')").unwrap();
        (d, cat)
    }

    /// An IMDb Catalog with only these (title, original title, also, votes) movies.
    fn titled(rows: &[(&str, Option<&str>, &str, Option<i64>)]) -> (tempfile::TempDir, Catalogs) {
        let (d, c) = small(&rows.iter().map(|&(title, _, _, votes)| (title, votes)).collect::<Vec<_>>());
        let conn = Connection::open(c.path("imdb")).unwrap();
        for (i, (_, original, also, _)) in rows.iter().enumerate() {
            conn.execute("UPDATE work SET original_title = ?1, also = ?2 WHERE id = ?3", params![original, also, i as i64 + 1]).unwrap();
        }
        conn.execute_batch("INSERT INTO work_text(work_text) VALUES('rebuild')").unwrap();
        (d, c)
    }

    #[test]
    fn an_original_title_that_is_the_text_comes_first_by_votes() {
        let (_d, c) = titled(&[("City of God", Some("Cidade de Deus"), "", Some(800_000)), ("Cidade de Deus", None, "", Some(50))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "Cidade de Deus", false)), ["City of God", "Cidade de Deus"]);
    }

    #[test]
    fn an_other_title_that_is_the_text_comes_first_by_votes() {
        let (_d, c) = titled(&[("Obsession", None, "Obsessão", Some(40_000)), ("Obsessão", None, "", Some(12)), ("Obsessão Maldita", None, "", Some(90_000))]);
        for text in ["Obsessão", "obsessao", "OBSESSÃO"] {
            assert_eq!(titles(&find(&c, "imdb", Movie, text, false)), ["Obsession", "Obsessão", "Obsessão Maldita"], "{text}");
        }
    }

    #[test]
    fn an_other_title_reaches_past_the_candidate_limit() {
        let mut rows: Vec<(&str, Option<&str>, &str, Option<i64>)> = (0..CANDIDATES as i64 + 50).map(|i| ("Obsessão Fatal", None, "", Some(10_001 + i))).collect();
        rows.push(("Obsession", None, "Amor\nObsessão", Some(1)));
        let (_d, c) = titled(&rows);
        assert_eq!(find(&c, "imdb", Movie, "Obsessão", false)[0].found.title, "Obsession");
    }

    #[test]
    fn part_of_an_other_title_is_not_an_exact_title() {
        let (_d, c) = titled(&[("Alpha", None, "Obsessão Fatal", Some(10)), ("Obsessão", None, "", Some(1))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "Obsessão", false)), ["Obsessão", "Alpha"]);
    }

    #[test]
    fn a_title_typed_without_its_accents_or_hyphen_still_goes_by_votes() {
        let (_d, c) = titled(&[("Obsessao", None, "", Some(3)), ("Obsession", None, "Obsessão", Some(40_000))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "obsessao", false)), ["Obsession", "Obsessao"]);
        let (_d, c) = titled(&[("Homem Aranha", None, "", Some(5)), ("Spider-Man", None, "Homem-Aranha", Some(800_000))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "homem aranha", false)), ["Spider-Man", "Homem Aranha"]);
    }

    #[test]
    fn with_no_votes_the_works_own_title_comes_before_a_synonym() {
        let (_d, c) = titled(&[("Alpha Special", None, "Naruuto", None), ("Beta Movie", None, "NARUUTO", None), ("Naruuto", None, "", None)]);
        assert_eq!(find(&c, "imdb", Movie, "Naruuto", false)[0].found.title, "Naruuto");
    }

    #[test]
    fn a_portuguese_title_followed_by_a_year_is_still_exact() {
        let (_d, c) = titled(&[("Obsession", None, "Obsessão", Some(40)), ("Alpha", None, "Obsessão Fatal", Some(90))]);
        Connection::open(c.path("imdb")).unwrap().execute("UPDATE work SET year = 2025", []).unwrap();
        assert_eq!(titles(&find(&c, "imdb", Movie, "Obsessão 2026", false)), ["Obsession", "Alpha"]);
    }

    #[test]
    fn and_is_optional_in_the_middle_of_a_title() {
        let (_d, c) = titled(&[("Marley & Eu", None, "", Some(5)), ("Velozes & Furiosos 7", None, "", Some(5)), ("Fast & Furious", None, "", Some(5)), ("Marley e Eu", None, "", Some(1)), ("E.T.", None, "", Some(1)), ("And Then", None, "", Some(1)), ("Only Then", None, "", Some(9))]);
        let has = |text: &str, title: &str| assert!(titles(&find(&c, "imdb", Movie, text, false)).contains(&title), "{text}");
        has("marley e eu", "Marley & Eu");
        has("velozes e furiosos 7", "Velozes & Furiosos 7");
        has("fast and furious", "Fast & Furious");
        has("FAST AND FURIOUS", "Fast & Furious");
        has("marley & eu", "Marley e Eu");
        has("e.t.", "E.T.");
        has("e", "E.T.");
        assert_eq!(titles(&find(&c, "imdb", Movie, "and then", false)), ["And Then"], "a first word stays");
        assert_eq!(titles(&find(&c, "imdb", Movie, "marley e", false)), ["Marley e Eu"], "a last word stays");
    }

    #[test]
    fn search_ignores_case_and_accents() {
        let (_d, c) = catalogs_with(&["imdb", "openlibrary"]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "amelie", false)), ["Amelie"]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "AMÉLIE", false)), ["Amelie"], "the original title is indexed too");
        assert_eq!(titles(&find(&c, "openlibrary", Book, "FRANK herbert", false)), ["Dune"], "the creator is indexed");
    }

    #[test]
    fn a_portuguese_title_finds_the_imdb_work() {
        let (_d, c) = catalogs_with(&["imdb"]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "o fabuloso destino", false)), ["Amelie"]);
        assert_eq!(titles(&find(&c, "imdb", Series, "A Química do Mal", false)), ["Breaking Bad"]);
        assert!(find(&c, "imdb", Movie, "die fabelhafte", false).is_empty(), "a German title is not kept");
    }

    #[test]
    fn the_last_word_is_also_a_prefix_when_it_has_three_letters() {
        let (_d, c) = small(&[("Star Wars", Some(5))]);
        assert_eq!(find(&c, "imdb", Movie, "star war", false).len(), 1);
        assert_eq!(find(&c, "imdb", Movie, "sta", false).len(), 1);
        assert!(find(&c, "imdb", Movie, "st", false).is_empty(), "two letters are a whole word");
        assert!(find(&c, "imdb", Movie, "wars star", false).len() == 1, "any order");
        assert!(find(&c, "imdb", Movie, "war star", false).is_empty(), "only the last word is a start");
    }

    #[test]
    fn the_exact_title_comes_first_then_the_most_voted() {
        let (_d, c) = small(&[("Star Trek", Some(50)), ("The Star", Some(9999)), ("Star Wars", Some(100)), ("Star!", Some(1)), ("Star Unrated", None)]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "star", false)), ["Star!", "The Star", "Star Wars", "Star Trek", "Star Unrated"]);
    }

    /// `small`, with each movie's year.
    fn dated(rows: &[(&str, i32, Option<i64>)]) -> (tempfile::TempDir, Catalogs) {
        let (d, c) = small(&rows.iter().map(|&(title, _, votes)| (title, votes)).collect::<Vec<_>>());
        let conn = Connection::open(c.path("imdb")).unwrap();
        for (i, (_, year, _)) in rows.iter().enumerate() {
            conn.execute("UPDATE work SET year = ?1 WHERE id = ?2", params![year, i as i64 + 1]).unwrap();
        }
        (d, c)
    }

    fn years(hits: &[Hit]) -> Vec<Option<i32>> {
        hits.iter().map(|h| h.found.year).collect()
    }

    #[test]
    fn a_year_after_the_title_puts_works_from_that_year_first() {
        let (_d, c) = dated(&[("Obsession", 1976, Some(9000)), ("Obsession", 2025, Some(40))]);
        for text in ["Obsession 2026", "Obsession (2025)"] {
            assert_eq!(years(&find(&c, "imdb", Movie, text, false)), [Some(2025), Some(1976)], "{text}");
        }
    }

    #[test]
    fn a_year_hint_reaches_past_the_candidate_limit() {
        let mut rows: Vec<(&str, i32, Option<i64>)> = (0..CANDIDATES as i64 + 50).map(|i| ("Obsession", 1976, Some(10_000 + i))).collect();
        rows.push(("Obsession", 2025, Some(1)));
        let (_d, c) = dated(&rows);
        assert_eq!(find(&c, "imdb", Movie, "Obsession 2026", false)[0].found.year, Some(2025));
    }

    #[test]
    fn a_word_in_many_titles_shows_a_hundred_of_them() {
        let rows: Vec<(&str, i32, Option<i64>)> = (0..150).map(|i| ("Obsession", 1976, Some(i))).collect();
        let (_d, c) = dated(&rows);
        assert_eq!(find(&c, "imdb", Movie, "obsession", false).len(), 100);
    }

    #[test]
    fn a_year_with_no_work_near_it_still_finds_the_title() {
        let (_d, c) = dated(&[("Obsession", 1976, Some(9000)), ("Obsession", 2025, Some(40))]);
        assert_eq!(years(&find(&c, "imdb", Movie, "Obsession 1990", false)), [Some(1976), Some(2025)]);
    }

    #[test]
    fn a_title_that_ends_in_a_number_is_still_found_first() {
        let (_d, c) = dated(&[("Blade Runner", 1982, Some(9000)), ("Blade Runner 2049", 2017, Some(40))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "Blade Runner 2049", false)), ["Blade Runner 2049", "Blade Runner"]);
    }

    #[test]
    fn a_year_alone_or_out_of_range_searches_as_before() {
        let (_d, c) = dated(&[("1917", 2019, Some(40)), ("Blade Runner", 1982, Some(9000))]);
        assert_eq!(titles(&find(&c, "imdb", Movie, "1917", false)), ["1917"]);
        for text in ["Blade Runner 1869", "Blade Runner 2101", "Blade Runner 01982"] {
            assert!(find(&c, "imdb", Movie, text, false).is_empty(), "{text}: the number is a word to match");
        }
    }

    #[test]
    fn adult_works_stay_hidden_unless_asked() {
        let (_d, c) = catalogs_with(&["imdb", "manami"]);
        assert!(find(&c, "imdb", Movie, "adults only", false).is_empty());
        let shown = find(&c, "imdb", Movie, "adults only", true);
        assert_eq!(titles(&shown), ["Adults Only Example"]);
        assert!(shown[0].found.adult);
        assert!(find(&c, "manami", Anime, "adults only", false).is_empty());
        assert_eq!(find(&c, "manami", Anime, "adults only", true).len(), 1);
    }

    #[test]
    fn the_best_known_works_come_by_votes() {
        let (_d, c) = small(&[("Few", Some(5)), ("Tie A", Some(50)), ("Many", Some(900)), ("Tie B", Some(50)), ("No Votes", None), ("Zero", Some(0)), ("Adult", Some(9999)), ("Series", Some(7))]);
        let conn = Connection::open(c.path("imdb")).unwrap();
        conn.execute_batch("UPDATE work SET adult = 1 WHERE title = 'Adult'; UPDATE work SET media_type = 'series' WHERE title = 'Series'").unwrap();
        let known = |t, adult| known(&c, def("imdb").unwrap(), t, adult).unwrap();
        let titles = |t, adult| known(t, adult).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles(Movie, false), ["Many", "Tie A", "Tie B", "Few"]);
        assert_eq!(titles(Movie, true)[0], "Adult");
        assert_eq!(titles(Series, false), ["Series"]);
        let first = &known(Movie, false)[0];
        assert_eq!((first.source.as_str(), first.code.as_str(), first.media_type, first.adult), ("imdb", "tt0000003", Movie, false));
        conn.execute_batch("INSERT INTO work (media_type, title, votes) WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i <= 5000) SELECT 'movie', 'More', 1000 FROM n").unwrap();
        let all = titles(Movie, false);
        assert_eq!((all.len(), all.contains(&"Many".to_string())), (KNOWN, false), "the least known are cut");
    }

    #[test]
    fn only_the_asked_type_is_found() {
        let (_d, c) = catalogs_with(&["imdb"]);
        assert_eq!(titles(&find(&c, "imdb", Series, "winter", false)), ["The Long Winter"]);
        assert!(find(&c, "imdb", Movie, "winter", false).is_empty());
    }

    #[test]
    fn odd_text_never_breaks_the_query() {
        let (_d, c) = catalogs_with(&["imdb"]);
        let d = def("imdb").unwrap();
        for text in ["\"", "\"\"", "*", "NEAR", "NEAR(a b)", "-", "-amelie", "^", ":", "title:amelie", "(", ")", "(amelie", "a OR b", "AND", "🙂", "   ", "", "He Said \"Stop\"", &"palavra ".repeat(5000), &"x".repeat(200_000)] {
            let r = search(&c, d, Movie, text, true);
            assert!(r.is_ok(), "{:?}: {r:?}", text.chars().take(20).collect::<String>());
        }
        for empty in ["", "   ", "\"", "*", "-", "^", ":", "()", "🙂"] {
            assert!(find(&c, "imdb", Movie, empty, true).is_empty(), "{empty:?}");
        }
        assert_eq!(titles(&find(&c, "imdb", Movie, "He Said \"Stop\"", false)), ["He Said \"Stop\""]);
    }

    #[test]
    fn details_read_a_row_with_its_rating_and_codes() {
        let (_d, c) = catalogs_with(&["imdb", "openlibrary", "manami"]);
        let get = |id: &str, t, code: &str| details(&c, def(id).unwrap(), t, code).unwrap();
        let bb = get("imdb", Series, "tt0903747").unwrap();
        assert_eq!((bb.title.as_str(), bb.year, bb.total, bb.source.as_str(), bb.code.as_str()), ("Breaking Bad", Some(2008), Some(3), "imdb", "tt0903747"));
        assert_eq!(bb.genres, ["Crime", "Drama", "Thriller"]);
        assert_eq!((bb.ratings[0].origin.as_str(), bb.ratings[0].value, bb.ratings[0].out_of, bb.ratings[0].votes), ("imdb", 9.5, 10, Some(2_300_000)));
        assert_eq!((bb.synopsis.as_str(), bb.cover), ("", None));
        assert!(get("imdb", Movie, "tt0903747").is_none(), "the type has to match");
        assert!(get("imdb", Series, "nope").is_none() && get("imdb", Series, "tt9999999").is_none());
        assert_eq!(get("imdb", Movie, "tt0100001").unwrap().original_title.as_deref(), Some("Le Fabuleux Destin d’Amélie Poulain"));
        let dune = get("openlibrary", Book, "OL893414W").unwrap();
        assert_eq!((dune.creator.as_str(), dune.ratings[0].origin.as_str(), dune.ratings[0].out_of, dune.ratings[0].votes), ("Frank Herbert", "openlibrary", 5, Some(3)));
        let hit = &find(&c, "manami", Anime, "one piece", false)[0];
        let op = get("manami", Anime, &hit.found.code).unwrap();
        assert_eq!((op.title.as_str(), op.total, op.year, op.ratings.len()), ("One Piece", Some(1100), Some(1999), 0));
        assert_eq!(op.codes, [("kitsu".to_string(), "anime/12".to_string()), ("myanimelist".to_string(), "anime/21".to_string())]);
        assert_eq!(hit.codes, op.codes);
    }

    #[test]
    fn a_novel_and_a_podcast_are_found_and_read_with_their_codes_elsewhere() {
        let (_d, c) = catalogs_with(&["vndb", "podcastindex"]);
        let codes = |s: &str, code: &str| vec![(s.to_string(), code.to_string())];
        let hits = find(&c, "vndb", Game, "雪の港", false);
        assert_eq!((titles(&hits), hits[0].found.code.as_str(), hits[0].found.year, &hits[0].codes), (vec!["Snow Harbor"], "v1", Some(2020), &codes("steam", "900100")));
        assert!(find(&c, "vndb", Game, "red cellar", false).is_empty() && find(&c, "vndb", Game, "red cellar", true)[0].found.adult);
        let novel = details(&c, def("vndb").unwrap(), Game, "v1").unwrap().unwrap();
        assert_eq!((novel.original_title.as_deref(), novel.creator.as_str(), novel.codes), (Some("雪の港"), "Another Lantern, Toudai", codes("steam", "900100")));
        assert_eq!((novel.ratings[0].origin.as_str(), novel.ratings[0].value, novel.ratings[0].out_of, novel.ratings[0].votes), ("vndb", 8.12, 10, Some(1200)));
        // The best known first, and what it is known by is no rating.
        let hits = find(&c, "podcastindex", Podcast, "night harbor", false);
        assert_eq!((titles(&hits), hits[1].found.code.as_str(), &hits[1].codes), (vec!["Night Harbor Stories", "Night Harbor Radio"], "11", &codes("itunes", "700111")));
        let show = details(&c, def("podcastindex").unwrap(), Podcast, "13").unwrap().unwrap();
        assert_eq!((show.title.as_str(), show.total, show.genres.len(), show.ratings.len(), show.codes.len()), ("Field Notes", Some(40), 2, 0, 0));
        assert_eq!(lookup(&c, def("podcastindex").unwrap(), Podcast, &codes("itunes", "700222")).unwrap().unwrap().code, "16");
    }

    #[test]
    fn lookup_finds_imdb_by_its_code_and_manami_by_mal_or_kitsu() {
        let (_d, c) = catalogs_with(&["imdb", "manami"]);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let look = |id: &str, t, codes: &[(String, String)]| lookup(&c, def(id).unwrap(), t, codes).unwrap();
        assert_eq!(look("imdb", Series, &[pair("tmdb", "1"), pair("imdb", "tt0903747")]).unwrap().title, "Breaking Bad");
        assert!(look("imdb", Movie, &[pair("imdb", "tt0903747")]).is_none());
        assert!(look("imdb", Series, &[pair("myanimelist", "anime/21")]).is_none());
        assert_eq!(look("manami", Anime, &[pair("myanimelist", "anime/21")]).unwrap().title, "One Piece");
        assert_eq!(look("manami", Anime, &[pair("kitsu", "anime/12")]).unwrap().title, "One Piece");
        assert_eq!(look("manami", Anime, &[pair("imdb", "x"), pair("kitsu", "anime/777")]).unwrap().title, "Unknown Length");
        assert!(look("manami", Anime, &[pair("kitsu", "anime/cowboy-bebop"), pair("myanimelist", "anime/424242")]).is_none());
        assert!(look("manami", Anime, &[]).is_none());
    }

    #[test]
    fn results_carry_no_thumbnail() {
        let (_d, c) = catalogs_with(&["manami", "imdb"]);
        let hits: Vec<Hit> = find(&c, "manami", Anime, "one", false).into_iter().chain(find(&c, "imdb", Movie, "amelie", false)).collect();
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.found.thumb.is_none() && !h.found.anime_like));
        assert_eq!((hits[0].found.source.as_str(), hits[1].found.source.as_str(), hits[1].found.code.as_str()), ("manami", "imdb", "tt0100001"));
    }

    #[test]
    fn a_catalog_that_is_not_there_is_an_error_not_a_panic() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        let imdb = def("imdb").unwrap();
        let bad = |r: Result<Vec<Hit>, CatalogError>| matches!(r, Err(CatalogError::Unreadable("IMDb")));
        assert!(bad(search(&c, imdb, Movie, "amelie", false)));
        assert!(matches!(details(&c, imdb, Movie, "tt0100001"), Err(CatalogError::Unreadable("IMDb"))));
        assert!(matches!(lookup(&c, imdb, Movie, &[("imdb".into(), "tt0100001".into())]), Err(CatalogError::Unreadable("IMDb"))));
        std::fs::write(c.path("imdb"), b"not sqlite at all").unwrap();
        assert!(bad(search(&c, imdb, Movie, "amelie", false)));
    }

    #[test]
    fn a_search_waits_for_a_swap_and_then_answers() {
        let (_d, c) = catalogs_with(&["imdb"]);
        let held = std::time::Duration::from_millis(250);
        let waited = std::thread::scope(|s| {
            let write = c.files.write().unwrap();
            let t = s.spawn(|| {
                let start = std::time::Instant::now();
                let r = search(&c, def("imdb").unwrap(), Movie, "amelie", false).unwrap();
                (start.elapsed(), r.len())
            });
            std::thread::sleep(held);
            drop(write);
            t.join().unwrap()
        });
        assert!(waited.0 >= held / 2, "the search did not wait: {:?}", waited.0);
        assert_eq!(waited.1, 1);
    }

    #[test]
    fn a_catalog_is_narrowed_by_rating_genre_and_decade() {
        let (_d, c) = small(&[("Loved By Few", Some(1200)), ("Loved By Many", Some(900_000)), ("Seen By All", Some(2_000_000)), ("Hardly Rated", Some(40))]);
        let conn = Connection::open(c.path("imdb")).unwrap();
        conn.execute_batch(
            "UPDATE work SET rating = 9.8, genres = 'Drama', year = 1994 WHERE title = 'Loved By Few'; UPDATE work SET rating = 9.2, genres = 'Crime' || char(10) || 'Drama', year = 1999 WHERE title = 'Loved By Many';
             UPDATE work SET rating = 6.1, genres = 'Sci-Fi' || char(10) || 'Action', year = 2005 WHERE title = 'Seen By All'; UPDATE work SET rating = 10, year = 1999 WHERE title = 'Hardly Rated'",
        )
        .unwrap();
        let titles = |filter: Filter, most| listed(&c, def("imdb").unwrap(), Movie, false, &filter, most).unwrap().into_iter().map(|f| f.title).collect::<Vec<_>>();
        // A few high votes count less than many: the 9.8 of 1,200 people stands below the 9.2 of 900,000, and forty people are no rating.
        assert_eq!(titles(Filter { best: true, ..Default::default() }, 9), ["Loved By Many", "Loved By Few", "Seen By All"]);
        assert_eq!(titles(Filter::default(), 2), ["Seen By All", "Loved By Many"]);
        assert_eq!(titles(Filter { topic: Some("Sci-fi".into()), ..Default::default() }, 9), ["Seen By All"]);
        assert_eq!(titles(Filter { topic: Some("Drama".into()), best: true, decade: Some(1990) }, 9), ["Loved By Many", "Loved By Few"]);
        // A topic it has no word for finds nothing, and not everything.
        assert!(titles(Filter { topic: Some("Samurai".into()), ..Default::default() }, 9).is_empty());
        let found = &listed(&c, def("imdb").unwrap(), Movie, false, &Filter { decade: Some(2000), ..Default::default() }, 9).unwrap()[0];
        assert_eq!(found.topics, ["Sci-Fi", "Action"]);
    }
}
