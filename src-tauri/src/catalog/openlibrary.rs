//! The Open Library Catalog: books from the monthly dumps, with their authors and the average of the readers' ratings.

use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::{params, Connection};
use serde_json::Value;

use super::build::{batch, Build, Ctx, Lines};
use super::CatalogError;

const AUTHORS: &str = "ol_dump_authors_latest.txt.gz";
const WORKS: &str = "ol_dump_works_latest.txt.gz";
const RATINGS: &str = "ol_dump_ratings_latest.txt.gz";

const AUTHOR_NAMES: usize = 3;

fn number(key: &str, prefix: &str, suffix: char) -> Option<i64> {
    let digits = key.strip_prefix(prefix)?.strip_suffix(suffix)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// `OL893414W` for 893414.
pub fn code_of(id: i64) -> String {
    format!("OL{id}W")
}

pub fn id_of(code: &str) -> Option<i64> {
    number(code, "OL", 'W')
}

/// The first four digits in a row: "1965", "June 1969" and "1969-06-01" all say a year.
fn year_of(date: &str) -> Option<i64> {
    date.as_bytes().windows(4).position(|w| w.iter().all(u8::is_ascii_digit)).and_then(|i| date[i..i + 4].parse().ok())
}

/// The type, the key and the JSON of a line of the main dumps (the revision and the date are not needed).
fn columns(line: &str) -> Option<(&str, &str, &str)> {
    let mut parts = line.splitn(5, '\t');
    let (kind, key, _, _, json) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    Some((kind, key, json))
}

fn open(files: &HashMap<&'static str, PathBuf>, name: &'static str) -> Result<Lines<'static>, CatalogError> {
    Lines::open(files.get(name).ok_or(CatalogError::BadFile(name))?, name, None)
}

pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    run(&build.conn, files, ctx).map_err(|e| ctx.fail(e))
}

fn run(conn: &Connection, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    // The author lookups for every Work are what the cache is for; the pragma on the main file does not reach the scratch one.
    conn.execute_batch("PRAGMA scratch.cache_size = -262144")?;
    conn.execute_batch("CREATE TABLE scratch.author (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")?;
    batch(conn, &mut open(files, AUTHORS)?, AUTHORS, ctx, |c, line| {
        let Some((kind, key, json)) = columns(line) else { return Ok(false) };
        if kind != "/type/author" {
            return Ok(true);
        }
        let Ok(json) = serde_json::from_str::<Value>(json) else { return Ok(false) };
        let (Some(id), Some(name)) = (number(key, "/authors/OL", 'A'), json["name"].as_str().filter(|n| !n.is_empty())) else { return Ok(true) };
        c.prepare_cached("INSERT OR REPLACE INTO scratch.author VALUES (?1, ?2)")?.execute(params![id, name])?;
        Ok(true)
    })?;

    import_works(conn, &mut open(files, WORKS)?, ctx)?;

    conn.execute_batch("CREATE TABLE scratch.rating (work INTEGER PRIMARY KEY, sum REAL NOT NULL, n INTEGER NOT NULL)")?;
    batch(conn, &mut open(files, RATINGS)?, RATINGS, ctx, |c, line| {
        // The edition column is optional, and not trusted to be there.
        let parts: Vec<&str> = line.split('\t').collect();
        let (work, rating) = match parts.as_slice() {
            [work, rating, _] | [work, _, rating, _] => (*work, *rating),
            _ => return Ok(false),
        };
        let (Some(work), Some(rating)) = (number(work, "/works/OL", 'W'), rating.trim().parse::<f64>().ok().filter(|r| (1.0..=5.0).contains(r))) else { return Ok(false) };
        c.prepare_cached("INSERT INTO scratch.rating VALUES (?1, ?2, 1) ON CONFLICT (work) DO UPDATE SET sum = sum + ?2, n = n + 1")?.execute(params![work, rating])?;
        Ok(true)
    })?;
    ctx.check_stop()?;
    conn.execute_batch("UPDATE work SET rating = (SELECT sum / n FROM scratch.rating WHERE work = work.id), votes = (SELECT n FROM scratch.rating WHERE work = work.id) WHERE id IN (SELECT work FROM scratch.rating)")?;
    Ok(())
}

fn import_works(conn: &Connection, lines: &mut Lines, ctx: &Ctx) -> Result<(), CatalogError> {
    batch(conn, lines, WORKS, ctx, |c, line| {
        let Some((kind, key, json)) = columns(line) else { return Ok(false) };
        if kind != "/type/work" {
            return Ok(true);
        }
        let Ok(json) = serde_json::from_str::<Value>(json) else { return Ok(false) };
        let (Some(id), Some(title)) = (number(key, "/works/OL", 'W'), json["title"].as_str().filter(|t| !t.is_empty())) else { return Ok(false) };
        let mut names = Vec::new();
        for a in json["authors"].as_array().into_iter().flatten() {
            if names.len() == AUTHOR_NAMES {
                break;
            }
            // Written as {"author": {"key": …}} or as {"key": …}.
            let Some(author) = a["author"]["key"].as_str().or_else(|| a["key"].as_str()).and_then(|k| number(k, "/authors/OL", 'A')) else { continue };
            let name = c.prepare_cached("SELECT name FROM scratch.author WHERE id = ?1")?.query_row([author], |r| r.get::<_, String>(0));
            match name {
                Ok(name) => names.push(name),
                Err(rusqlite::Error::QueryReturnedNoRows) => {}
                Err(e) => return Err(e.into()),
            }
        }
        let year = json["first_publish_date"].as_str().and_then(year_of);
        c.prepare_cached("INSERT OR REPLACE INTO work (id, media_type, title, year, creator) VALUES (?1, 'book', ?2, ?3, ?4)")?.execute(params![id, title, year, names.join(", ")])?;
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::super::build::{finish, gz_file};
    use super::super::{Catalogs, Step};
    use super::*;
    use chrono::NaiveDate;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    fn setup() -> (tempfile::TempDir, Catalogs, HashMap<&'static str, PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(d.path().join("catalogs"));
        cat.make_downloads().unwrap();
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogs/openlibrary");
        let files = [(AUTHORS, "ol_dump_authors.txt"), (WORKS, "ol_dump_works.txt"), (RATINGS, "ol_dump_ratings.txt")]
            .into_iter()
            .map(|(name, fixture)| {
                let to = cat.make_downloads().unwrap().join(name);
                gz_file(&to, &std::fs::read(src.join(fixture)).unwrap());
                (name, to)
            })
            .collect();
        (d, cat, files)
    }

    fn built() -> (tempfile::TempDir, Connection) {
        let (d, cat, files) = setup();
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "openlibrary").unwrap();
        import(&build, &files, &ctx).unwrap();
        finish(build, &cat, &[("cast", "0")], NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(10, 30, 0).unwrap()).unwrap();
        let c = Connection::open_with_flags(cat.path("openlibrary"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        (d, c)
    }

    type Row = (String, Option<i64>, String, Option<f64>, Option<i64>);

    fn work(c: &Connection, id: i64) -> Option<Row> {
        c.query_row("SELECT title, year, creator, rating, votes FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).ok()
    }

    #[test]
    fn codes_round_trip() {
        assert_eq!(code_of(893414), "OL893414W");
        assert_eq!(id_of("OL893414W"), Some(893414));
        assert_eq!([id_of("OL1A"), id_of("OLW"), id_of("893414"), id_of("OL1xW")], [None; 4]);
        assert_eq!([year_of("1965"), year_of("June 1969"), year_of("1969-06-01"), year_of("n.d.")], [Some(1965), Some(1969), Some(1969), None]);
    }

    #[test]
    fn open_library_keeps_works_with_authors_year_and_ratings() {
        let (_d, c) = built();
        let n: i64 = c.query_row("SELECT count(*) FROM work", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 3);
        let (title, year, creator, rating, votes) = work(&c, 893414).unwrap();
        assert_eq!((title.as_str(), year, creator.as_str(), votes), ("Dune", Some(1965), "Frank Herbert", Some(3)));
        assert!((rating.unwrap() - 14.0 / 3.0).abs() < 1e-9);
        assert_eq!(work(&c, 1).unwrap().1, Some(1969), "a month and a year say the year");
        assert_eq!(work(&c, 1).unwrap().3, Some(3.5));
        let none = work(&c, 2).unwrap();
        assert_eq!((none.0.as_str(), none.1, none.2.as_str()), ("Bisa Bia, Bisa Bel", None, "Ana Maria Machado"), "no date is no year, and an unknown author is left out");
        let kind: String = c.query_row("SELECT media_type FROM work WHERE id = 893414", [], |r| r.get(0)).unwrap();
        assert_eq!(kind, "book");
        let found: i64 = c.query_row("SELECT count(*) FROM work_text WHERE work_text MATCH 'herbert'", [], |r| r.get(0)).unwrap();
        assert_eq!(found, 1, "the author is indexed");
    }

    #[test]
    fn an_author_written_either_way_is_found() {
        let (_d, c) = built();
        assert_eq!(work(&c, 893414).unwrap().2, "Frank Herbert", "{{\"author\":{{\"key\":…}}}}");
        assert_eq!(work(&c, 1).unwrap().2, "Ursula K. Le Guin", "{{\"key\":…}}");
    }

    #[test]
    fn lines_of_other_types_are_skipped_but_not_counted_as_bad() {
        let (_d, cat, files) = setup();
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "openlibrary").unwrap();
        import(&build, &files, &ctx).unwrap();
        assert!(work(&build.conn, 5).is_none(), "the redirect is not a Work");
        // Six lines: the redirect is skipped; the cut JSON and the Work without a title are bad.
        let mut lines = open(&files, WORKS).unwrap();
        import_works(&build.conn, &mut lines, &ctx).unwrap();
        assert_eq!((lines.tally().lines, lines.tally().bad), (6, 2));
    }
}
