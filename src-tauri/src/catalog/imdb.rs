//! The IMDb Catalog: movies and series from the non-commercial data files, with ratings, episode counts and, if asked, the cast.

use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::{params, Connection};

use super::build::{batch, Build, Ctx, Lines};
use super::CatalogError;

const BASICS: &str = "title.basics.tsv.gz";
const RATINGS: &str = "title.ratings.tsv.gz";
const EPISODE: &str = "title.episode.tsv.gz";
const NAMES: &str = "name.basics.tsv.gz";
const PRINCIPALS: &str = "title.principals.tsv.gz";

const BASICS_HEADER: &str = "tconst\ttitleType\tprimaryTitle\toriginalTitle\tisAdult\tstartYear\tendYear\truntimeMinutes\tgenres";
const RATINGS_HEADER: &str = "tconst\taverageRating\tnumVotes";
const EPISODE_HEADER: &str = "tconst\tparentTconst\tseasonNumber\tepisodeNumber";
const NAMES_HEADER: &str = "nconst\tprimaryName\tbirthYear\tdeathYear\tprimaryProfession\tknownForTitles";
const PRINCIPALS_HEADER: &str = "tconst\tordering\tnconst\tcategory\tjob\tcharacters";

const DIRECTORS: u32 = 3;
const ACTORS: u32 = 5;

fn number(code: &str, prefix: &str) -> Option<i64> {
    let digits = code.strip_prefix(prefix)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// `tt0903747` for 903747.
pub fn code_of(id: i64) -> String {
    format!("tt{id:07}")
}

pub fn id_of(code: &str) -> Option<i64> {
    number(code, "tt")
}

/// The columns of a line, if there are exactly `N`.
fn fields<const N: usize>(line: &str) -> Option<[&str; N]> {
    let mut parts = line.split('\t');
    let mut out = [""; N];
    for slot in out.iter_mut() {
        *slot = parts.next()?;
    }
    parts.next().is_none().then_some(out)
}

/// `\N` is how the files say "empty".
fn present(s: &str) -> Option<&str> {
    (s != "\\N" && !s.is_empty()).then_some(s)
}

fn open(files: &HashMap<&'static str, PathBuf>, name: &'static str, header: &str) -> Result<Lines, CatalogError> {
    Lines::open(files.get(name).ok_or(CatalogError::BadFile(name))?, name, Some(header))
}

pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, cast: bool, ctx: &Ctx) -> Result<(), CatalogError> {
    run(&build.conn, files, cast, ctx).map_err(|e| ctx.fail(e))
}

fn run(conn: &Connection, files: &HashMap<&'static str, PathBuf>, cast: bool, ctx: &Ctx) -> Result<(), CatalogError> {
    batch(conn, &mut open(files, BASICS, BASICS_HEADER)?, BASICS, ctx, |c, line| {
        let Some([tconst, kind, title, original, adult, year, _, _, genres]) = fields(line) else { return Ok(false) };
        let (Some(id), Some(title)) = (id_of(tconst), present(title)) else { return Ok(false) };
        // The case of the type names is not verified, so it is not relied on.
        let media_type = match kind.to_ascii_lowercase().as_str() {
            "movie" | "tvmovie" => "movie",
            "tvseries" | "tvminiseries" => "series",
            _ => return Ok(true),
        };
        let original = present(original).filter(|o| *o != title);
        let genres = present(genres).unwrap_or("").replace(',', "\n");
        c.prepare_cached("INSERT OR REPLACE INTO work (id, media_type, title, original_title, year, genres, adult) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?
            .execute(params![id, media_type, title, original, present(year).and_then(|y| y.parse::<i64>().ok()), genres, adult == "1"])?;
        Ok(true)
    })?;

    batch(conn, &mut open(files, RATINGS, RATINGS_HEADER)?, RATINGS, ctx, |c, line| {
        let Some([tconst, rating, votes]) = fields(line) else { return Ok(false) };
        let (Some(id), Ok(rating), Ok(votes)) = (id_of(tconst), rating.parse::<f64>(), votes.parse::<i64>()) else { return Ok(false) };
        c.prepare_cached("UPDATE work SET rating = ?2, votes = ?3 WHERE id = ?1")?.execute(params![id, rating, votes])?;
        Ok(true)
    })?;

    conn.execute_batch("CREATE TABLE scratch.episodes (series INTEGER PRIMARY KEY, n INTEGER NOT NULL)")?;
    batch(conn, &mut open(files, EPISODE, EPISODE_HEADER)?, EPISODE, ctx, |c, line| {
        let Some([_, parent, _, _]) = fields(line) else { return Ok(false) };
        let Some(series) = id_of(parent) else { return Ok(false) };
        c.prepare_cached("INSERT INTO scratch.episodes VALUES (?1, 1) ON CONFLICT (series) DO UPDATE SET n = n + 1")?.execute([series])?;
        Ok(true)
    })?;
    ctx.check_stop()?;
    conn.execute_batch("UPDATE work SET total = (SELECT n FROM scratch.episodes WHERE series = work.id) WHERE media_type = 'series' AND id IN (SELECT series FROM scratch.episodes)")?;

    if cast {
        import_cast(conn, files, ctx)?;
    }
    Ok(())
}

fn import_cast(conn: &Connection, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    ctx.check_stop()?;
    conn.execute_batch(
        "CREATE TABLE scratch.person (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE scratch.cast (work INTEGER NOT NULL, role INTEGER NOT NULL, ord INTEGER NOT NULL, person INTEGER NOT NULL, PRIMARY KEY (work, role, ord)) WITHOUT ROWID;",
    )?;
    batch(conn, &mut open(files, NAMES, NAMES_HEADER)?, NAMES, ctx, |c, line| {
        let Some([nconst, name, _, _, _, _]) = fields(line) else { return Ok(false) };
        let (Some(id), Some(name)) = (number(nconst, "nm"), present(name)) else { return Ok(false) };
        c.prepare_cached("INSERT OR REPLACE INTO scratch.person VALUES (?1, ?2)")?.execute(params![id, name])?;
        Ok(true)
    })?;
    batch(conn, &mut open(files, PRINCIPALS, PRINCIPALS_HEADER)?, PRINCIPALS, ctx, |c, line| {
        let Some([tconst, ordering, nconst, category, _, _]) = fields(line) else { return Ok(false) };
        let (Some(work), Ok(ord), Some(person)) = (id_of(tconst), ordering.parse::<i64>(), number(nconst, "nm")) else { return Ok(false) };
        // Only the Works that were kept, and directors only for movies.
        let role = match category {
            "director" => 0,
            "actor" | "actress" => 1,
            _ => return Ok(true),
        };
        c.prepare_cached("INSERT OR IGNORE INTO scratch.cast SELECT id, ?2, ?3, ?4 FROM work WHERE id = ?1 AND (?2 = 1 OR media_type = 'movie')")?
            .execute(params![work, role, ord, person])?;
        Ok(true)
    })?;
    ctx.check_stop()?;
    conn.execute_batch(&format!(
        "UPDATE work SET creator = coalesce((SELECT group_concat(name, ', ') FROM (SELECT p.name FROM scratch.cast c JOIN scratch.person p ON p.id = c.person WHERE c.work = work.id AND c.role = 0 ORDER BY c.ord LIMIT {DIRECTORS})), '')
           WHERE id IN (SELECT work FROM scratch.cast WHERE role = 0);
         UPDATE work SET also = coalesce((SELECT group_concat(name, char(10)) FROM (SELECT p.name FROM scratch.cast c JOIN scratch.person p ON p.id = c.person WHERE c.work = work.id AND c.role = 1 ORDER BY c.ord LIMIT {ACTORS})), '')
           WHERE id IN (SELECT work FROM scratch.cast WHERE role = 1);"
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::build::{finish, gz_file};
    use super::super::{Catalogs, Step};
    use super::*;
    use chrono::NaiveDate;
    use std::sync::atomic::{AtomicBool, Ordering};

    const FILES: [&str; 5] = [BASICS, RATINGS, EPISODE, NAMES, PRINCIPALS];

    fn now() -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 7).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    /// The hand-written samples, gzipped into `dir`.
    fn packed(dir: &std::path::Path) -> HashMap<&'static str, PathBuf> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogs/imdb");
        FILES
            .iter()
            .map(|name| {
                let to = dir.join(name);
                gz_file(&to, &std::fs::read(src.join(name.trim_end_matches(".gz"))).unwrap());
                (*name, to)
            })
            .collect()
    }

    fn setup() -> (tempfile::TempDir, Catalogs, HashMap<&'static str, PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        let cat = Catalogs::new(d.path().join("catalogs"));
        cat.make_downloads().unwrap();
        let files = packed(&d.path().join("catalogs/downloads"));
        (d, cat, files)
    }

    fn build_with(cat: &Catalogs, files: &HashMap<&'static str, PathBuf>, cast: bool) -> Result<(), CatalogError> {
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "imdb")?;
        import(&build, files, cast, &ctx)?;
        finish(build, cat, &[("cast", if cast { "1" } else { "0" })], now())
    }

    fn open_db(cat: &Catalogs) -> Connection {
        Connection::open_with_flags(cat.path("imdb"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
    }

    type Row = (String, Option<String>, Option<i64>, String, Option<i64>, Option<f64>, Option<i64>, bool);

    fn work(c: &Connection, id: i64) -> Row {
        c.query_row("SELECT title, original_title, year, genres, total, rating, votes, adult FROM work WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })
        .unwrap()
    }

    fn count(c: &Connection) -> i64 {
        c.query_row("SELECT count(*) FROM work", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn codes_round_trip() {
        assert_eq!(code_of(903747), "tt0903747");
        assert_eq!(id_of("tt0903747"), Some(903747));
        assert_eq!(id_of("tt12345678"), Some(12345678));
        assert_eq!([id_of("nm0000001"), id_of("tt"), id_of("tt12a"), id_of("tt-5")], [None; 4]);
    }

    #[test]
    fn imdb_keeps_movies_and_series_with_ratings_and_episode_counts() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, false).unwrap();
        let c = open_db(&cat);
        // Breaking Bad, Amelie, the tvMovie, the tvMiniSeries, the adult one, the quoted one and the undated one.
        assert_eq!(count(&c), 7);
        let (title, original, year, genres, total, rating, votes, adult) = work(&c, 903747);
        assert_eq!((title.as_str(), original, year, genres.as_str()), ("Breaking Bad", None, Some(2008), "Crime\nDrama\nThriller"));
        assert_eq!((total, rating, votes, adult), (Some(3), Some(9.5), Some(2_300_000), false));
        assert_eq!(work(&c, 100003).4, Some(1));
        assert_eq!(work(&c, 100002).4, None, "a tvMovie has no episodes");
        assert_eq!(work(&c, 100002).5, None);
        assert!(work(&c, 100006).7, "the adult flag is kept");
        assert_eq!(work(&c, 100009).2, None, "a year of \\N is empty");
        let kinds: Vec<(i64, String)> = c.prepare("SELECT id, media_type FROM work ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(kinds.iter().map(|(_, k)| k.as_str()).collect::<Vec<_>>(), ["movie", "movie", "series", "movie", "movie", "movie", "series"]);
        for gone in [100004, 100005, 100008] {
            assert_eq!(c.query_row("SELECT count(*) FROM work WHERE id = ?1", [gone], |r| r.get::<_, i64>(0)).unwrap(), 0, "{gone}");
        }
        let meta = |k: &str| c.query_row("SELECT value FROM meta WHERE key = ?1", [k], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!((meta("built_at").as_str(), meta("cast").as_str()), ("2026-12-07 10:30:00", "0"));
        let found: i64 = c.query_row("SELECT count(*) FROM work_text WHERE work_text MATCH 'breaking'", [], |r| r.get(0)).unwrap();
        assert_eq!(found, 1);
        let i = cat.installed("imdb").unwrap();
        assert!(!i.cast && i.bytes > 0);
        assert!(!cat.dir.join("imdb.next.db").exists() && !cat.dir.join("imdb.scratch.db").exists());
    }

    #[test]
    fn titles_with_quotes_and_accents_are_kept_as_they_are() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, false).unwrap();
        let c = open_db(&cat);
        assert_eq!(work(&c, 100007).0, "He Said \"Stop\"");
        assert_eq!(work(&c, 100001).1.as_deref(), Some("Le Fabuleux Destin d’Amélie Poulain"));
        let found: i64 = c.query_row("SELECT count(*) FROM work_text WHERE work_text MATCH 'original_title: amelie'", [], |r| r.get(0)).unwrap();
        assert_eq!(found, 1, "the index folds accents");
    }

    #[test]
    fn a_malformed_line_is_skipped_and_counted() {
        let (_d, cat, files) = setup();
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "imdb").unwrap();
        let mut lines = open(&files, BASICS, BASICS_HEADER).unwrap();
        batch(&build.conn, &mut lines, BASICS, &ctx, |_, line| Ok(fields::<9>(line).is_some())).unwrap();
        assert_eq!((lines.tally().lines, lines.tally().bad), (10, 1));
        import(&build, &files, false, &ctx).unwrap();
        assert_eq!(count(&build.conn), 7);
    }

    #[test]
    fn too_many_bad_lines_fail_and_change_nothing() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, false).unwrap();
        let before = cat.installed("imdb").unwrap().built_at;
        let junk: String = std::iter::once(BASICS_HEADER.to_string()).chain((0..150).map(|i| format!("tt{i:07}\tmovie\tcut short"))).collect::<Vec<_>>().join("\n");
        gz_file(&files[BASICS], junk.as_bytes());
        assert!(matches!(build_with(&cat, &files, false), Err(CatalogError::BadFile(BASICS))));
        assert!(!cat.dir.join("imdb.next.db").exists() && !cat.dir.join("imdb.scratch.db").exists());
        assert_eq!(cat.installed("imdb").unwrap().built_at, before);
        assert_eq!(count(&open_db(&cat)), 7);
    }

    #[test]
    fn a_changed_header_fails_and_changes_nothing() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, false).unwrap();
        let missing: HashMap<_, _> = files.iter().filter(|(k, _)| **k != EPISODE).map(|(k, v)| (*k, v.clone())).collect();
        assert!(matches!(build_with(&cat, &missing, false), Err(CatalogError::BadFile(EPISODE))));
        gz_file(&files[RATINGS], b"tconst\trating\tvotes\ntt0903747\t9.5\t1\n");
        assert!(matches!(build_with(&cat, &files, false), Err(CatalogError::BadFile(RATINGS))));
        assert!(!cat.dir.join("imdb.next.db").exists());
        assert_eq!(count(&open_db(&cat)), 7);
    }

    #[test]
    fn the_cast_option_fills_directors_and_actors() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, true).unwrap();
        let c = open_db(&cat);
        let text = |id: i64| c.query_row("SELECT creator, also FROM work WHERE id = ?1", [id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap();
        // Four directors listed, three kept; six actors listed, five kept, in the order of the file.
        assert_eq!(text(100001), ("Ada Voss, Ben Okoro, Caro Lind".to_string(), "Eli Marsh\nFay Ito\nGus Pena\nHana Roth\nIvo Kane".to_string()));
        assert_eq!(text(903747), (String::new(), "Kit Brandt".to_string()), "a series has no directors, and a writer is not an actor");
        assert_eq!(text(100002), (String::new(), String::new()));
        assert!(cat.installed("imdb").unwrap().cast);
        let found: i64 = c.query_row("SELECT count(*) FROM work_text WHERE work_text MATCH 'voss'", [], |r| r.get(0)).unwrap();
        assert_eq!(found, 1, "the cast is indexed");
        // Without the option, the cast files are not even looked at.
        let (_d2, cat2, mut files2) = setup();
        files2.remove(NAMES);
        files2.remove(PRINCIPALS);
        build_with(&cat2, &files2, false).unwrap();
        assert_eq!(text_of(&open_db(&cat2), 100001), (String::new(), String::new()));
    }

    #[test]
    fn a_missing_name_never_breaks_the_cast() {
        let (_d, cat, files) = setup();
        let mut principals = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalogs/imdb/title.principals.tsv")).unwrap();
        // Credited, but not in name.basics: the only director and the only actor of a movie.
        for (ord, role) in [(1, "director"), (2, "actor")] {
            principals.push_str(&format!("tt0100002\t{ord}\tnm0000999\t{role}\t\\N\t\\N\n"));
        }
        gz_file(&files[PRINCIPALS], principals.as_bytes());
        build_with(&cat, &files, true).unwrap();
        let c = open_db(&cat);
        assert_eq!(text_of(&c, 100002), (String::new(), String::new()));
        assert_eq!(text_of(&c, 100001).0, "Ada Voss, Ben Okoro, Caro Lind");
    }

    fn text_of(c: &Connection, id: i64) -> (String, String) {
        c.query_row("SELECT creator, also FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
    }

    #[test]
    fn stop_during_import_drops_the_next_file() {
        let (_d, cat, files) = setup();
        // A stop that was already asked for.
        let stop = AtomicBool::new(true);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "imdb").unwrap();
        assert!(matches!(import(&build, &files, true, &ctx), Err(CatalogError::Stopped)));
        drop(build);
        assert!(!cat.dir.join("imdb.next.db").exists() && !cat.dir.join("imdb.scratch.db").exists());
        assert!(cat.installed("imdb").is_none());

        // A stop that comes after the first file, together with an interrupt of the connection.
        let stop = AtomicBool::new(false);
        let build = Build::begin(&cat.dir, "imdb").unwrap();
        let handle = build.interrupt_handle();
        let progress = |_: Step, _: u64, _: Option<u64>| {
            stop.store(true, Ordering::SeqCst);
            handle.interrupt();
        };
        let ctx = Ctx { stop: &stop, progress: &progress };
        assert!(matches!(import(&build, &files, true, &ctx), Err(CatalogError::Stopped)));
        drop(build);
        assert!(!cat.dir.join("imdb.next.db").exists() && !cat.dir.join("imdb.scratch.db").exists());
    }

    #[test]
    fn the_old_catalog_answers_until_the_new_one_is_swapped_in() {
        let (_d, cat, files) = setup();
        build_with(&cat, &files, false).unwrap();
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let build = Build::begin(&cat.dir, "imdb").unwrap();
        import(&build, &files, true, &ctx).unwrap();
        assert!(!cat.installed("imdb").unwrap().cast, "the old one still answers");
        assert_eq!(text_of(&open_db(&cat), 100001), (String::new(), String::new()));
        finish(build, &cat, &[("cast", "1")], now()).unwrap();
        assert!(cat.installed("imdb").unwrap().cast);
        assert_eq!(text_of(&open_db(&cat), 100001).0, "Ada Voss, Ben Okoro, Caro Lind");
    }
}
