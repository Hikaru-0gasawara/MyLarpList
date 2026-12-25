//! The manami Catalog: anime from the offline database, with the codes of MyAnimeList and Kitsu so a Work can be matched by them.

use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::params;
use serde_json::Value;

use super::build::{batch, Build, Ctx, Lines};
use super::CatalogError;

const FILE: &str = "anime-offline-database.jsonl";

/// The number at the end of `https://<host>/anime/<number>`. A Kitsu nickname in place of the number is not a code.
fn code_in(url: &str, prefix: &str) -> Option<String> {
    let tail = url.strip_prefix(prefix)?;
    (!tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())).then(|| tail.to_string())
}

pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    let mut lines = Lines::open(files.get(FILE).ok_or(CatalogError::BadFile(FILE))?, FILE, None).map_err(|e| ctx.fail(e))?;
    read(&build.conn, &mut lines, ctx)
}

fn read(conn: &rusqlite::Connection, lines: &mut Lines, ctx: &Ctx) -> Result<(), CatalogError> {
    let mut first = true;
    batch(conn, lines, FILE, ctx, |c, line| {
        let was_first = std::mem::replace(&mut first, false);
        let Ok(json) = serde_json::from_str::<Value>(line) else { return Ok(false) };
        let Some(sources) = json["sources"].as_array() else {
            // The first line is the database's own description.
            return Ok(was_first);
        };
        let Some(title) = json["title"].as_str().filter(|t| !t.is_empty()) else { return Ok(false) };
        let strings = |key: &str| -> Vec<&str> { json[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect() };
        let tags = strings("tags");
        let adult = tags.iter().any(|t| t.eq_ignore_ascii_case("hentai"));
        // 0 episodes is how the file says "not known".
        let total = json["episodes"].as_i64().filter(|n| *n > 0);
        let year = json["animeSeason"]["year"].as_i64();
        // The score is manami's own mean, not a rating from the Source, so rating and votes stay empty.
        c.prepare_cached("INSERT INTO work (media_type, title, year, also, genres, total, adult) VALUES ('anime', ?1, ?2, ?3, ?4, ?5, ?6)")?
            .execute(params![title, year, strings("synonyms").join("\n"), tags.join("\n"), total, adult])?;
        let id = c.last_insert_rowid();
        let mut put = c.prepare_cached("INSERT OR IGNORE INTO code VALUES (?1, ?2, ?3)")?;
        put.execute(params!["manami", id.to_string(), id])?;
        for url in sources.iter().filter_map(Value::as_str) {
            if let Some(code) = code_in(url, "https://myanimelist.net/anime/") {
                put.execute(params!["myanimelist", format!("anime/{code}"), id])?;
            } else if let Some(code) = code_in(url, "https://kitsu.app/anime/").or_else(|| code_in(url, "https://kitsu.io/anime/")) {
                put.execute(params!["kitsu", format!("anime/{code}"), id])?;
            }
        }
        Ok(true)
    })
    .map_err(|e| ctx.fail(e))
}

#[cfg(test)]
mod tests {
    use super::super::build::finish;
    use super::super::{Catalogs, Step};
    use super::*;
    use chrono::NaiveDate;
    use rusqlite::Connection;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    /// The fixture is plain text, as the real file is.
    fn built() -> (tempfile::TempDir, Connection, (u64, u64)) {
        let d = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(d.path().join("catalogs"));
        let to = cat.make_downloads().unwrap().join(FILE);
        std::fs::copy(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogs/manami").join(FILE), &to).unwrap();
        let files = HashMap::from([(FILE, to)]);
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "manami").unwrap();
        import(&build, &files, &ctx).unwrap();
        // The same file read again into a throwaway connection, to count its lines.
        let scratch = Connection::open_in_memory().unwrap();
        scratch.execute_batch(super::super::build::SCHEMA).unwrap();
        let mut lines = Lines::open(&files[FILE], FILE, None).unwrap();
        read(&scratch, &mut lines, &ctx).unwrap();
        finish(build, &cat, &[("cast", "0")], NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(10, 30, 0).unwrap()).unwrap();
        let c = Connection::open_with_flags(cat.path("manami"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        (d, c, (lines.tally().lines, lines.tally().bad))
    }

    fn id_by_code(c: &Connection, source: &str, code: &str) -> Option<i64> {
        c.query_row("SELECT work FROM code WHERE source = ?1 AND code = ?2", [source, code], |r| r.get(0)).ok()
    }

    #[test]
    fn manami_skips_the_first_line_and_keeps_codes_synonyms_and_episodes() {
        let (_d, c, _) = built();
        let n: i64 = c.query_row("SELECT count(*) FROM work", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 6, "the metadata line, the Work without a title and the one without sources are not Works");
        let id = id_by_code(&c, "myanimelist", "anime/21").unwrap();
        assert_eq!(id_by_code(&c, "kitsu", "anime/12"), Some(id));
        assert_eq!(id_by_code(&c, "manami", &id.to_string()), Some(id));
        let (title, year, total, genres, media): (String, Option<i64>, Option<i64>, String, String) =
            c.query_row("SELECT title, year, total, genres, media_type FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap();
        assert_eq!((title.as_str(), year, total, genres.as_str(), media.as_str()), ("One Piece", Some(1999), Some(1100), "action\nadventure", "anime"));
        let fm = id_by_code(&c, "myanimelist", "anime/2").unwrap();
        let found = |q: &str| c.query_row("SELECT count(*) FROM work_text WHERE work_text MATCH ?1", [q], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((found("brüderschaft"), found("bruderschaft"), found("eclair")), (1, 1, 1), "synonyms are indexed, without accents");
        let also: String = c.query_row("SELECT also FROM work WHERE id = ?1", [fm], |r| r.get(0)).unwrap();
        assert_eq!(also.lines().count(), 3);
        let unknown = id_by_code(&c, "kitsu", "anime/777").unwrap();
        let (total, year): (Option<i64>, Option<i64>) = c.query_row("SELECT total, year FROM work WHERE id = ?1", [unknown], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((total, year), (None, None), "0 episodes and a null year are empty");
    }

    #[test]
    fn a_kitsu_slug_is_not_a_code() {
        let (_d, c, _) = built();
        assert_eq!(id_by_code(&c, "kitsu", "anime/cowboy-bebop"), None);
        let kitsu: i64 = c.query_row("SELECT count(*) FROM code WHERE source = 'kitsu'", [], |r| r.get(0)).unwrap();
        assert_eq!(kitsu, 2, "only One Piece and the unknown length one have a number");
        assert!(id_by_code(&c, "myanimelist", "anime/1").is_some(), "the same Work is still found by MyAnimeList");
    }

    #[test]
    fn hentai_marks_adult() {
        let (_d, c, _) = built();
        let adult = |code: &str| {
            let id = id_by_code(&c, "myanimelist", &format!("anime/{code}")).unwrap();
            c.query_row("SELECT adult FROM work WHERE id = ?1", [id], |r| r.get::<_, bool>(0)).unwrap()
        };
        assert_eq!((adult("99999"), adult("21")), (true, false));
    }

    #[test]
    fn a_manami_score_is_not_an_external_rating() {
        let (_d, c, tally) = built();
        let rated: i64 = c.query_row("SELECT count(*) FROM work WHERE rating IS NOT NULL OR votes IS NOT NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(rated, 0, "One Piece has a score in the file");
        assert_eq!(tally, (9, 2), "nine lines were read; the metadata line is not bad, the Work without a title and the one without sources are");
    }
}
