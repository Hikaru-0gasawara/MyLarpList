//! The Podcast Index Catalog: podcasts from the weekly copy of its database. That can only be read from the disk, so it is unpacked beside the Catalog, and goes away once it is read.
//! The addresses of the feeds, the names of their owners and what they say of themselves are never read.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use flate2::read::MultiGzDecoder;
use rusqlite::types::ValueRef;
use rusqlite::{params, Connection, ErrorCode, OpenFlags, OptionalExtension, Row};

use super::build::{Build, Counted, Ctx, BUF};
use super::fetch::write_error;
use super::tar::Tar;
use super::{CatalogError, Step, GB};
use crate::sources::text::pretty;

const FILE: &str = "podcastindex_feeds.db.tgz";
const INSIDE: &str = "podcastindex_feeds.db";
/// Three times what it has unpacked.
const MOST: u64 = 16 * GB;
const BATCH: usize = 50_000;
/// It counts no more episodes than these.
const COUNTED: i64 = 1000;

const ROWS: &str = "SELECT id, title, itunesAuthor, itunesId, episodeCount, popularityScore, duplicateOf,
  category1, category2, category3, category4, category5, category6, category7, category8, category9, category10 FROM podcasts";

pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    let to = build.unpacked();
    unpack(files.get(FILE).ok_or(CatalogError::BadFile(FILE))?, &to, ctx)?;
    read(&build.conn, &to, ctx).map_err(|e| ctx.fail(e))?;
    // Best effort: `tidy` and the next build remove it anyway.
    let _ = fs::remove_file(&to);
    Ok(())
}

fn unpack(from: &Path, to: &Path, ctx: &Ctx) -> Result<(), CatalogError> {
    let bad = |_| CatalogError::BadFile(FILE);
    let packed = Counted::open(from).map_err(bad)?;
    let (read, total) = (packed.read.clone(), packed.total);
    let mut tar = Tar::new(MultiGzDecoder::new(BufReader::with_capacity(BUF, packed)));
    while tar.next_file().map_err(bad)?.ok_or(CatalogError::BadFile(FILE))? != INSIDE {}
    let mut out = File::create(to).map_err(write_error)?;
    let (mut block, mut size) = (vec![0; BUF], 0);
    loop {
        ctx.check_stop()?;
        let n = tar.read(&mut block).map_err(bad)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > MOST {
            return Err(CatalogError::TooBig(FILE));
        }
        out.write_all(&block[..n]).map_err(write_error)?;
        (ctx.progress)(Step::Read, read.load(Ordering::Relaxed), Some(total));
    }
    tar.finish().map_err(bad)?;
    // These two bytes of a SQLite file say how it is written. With any other value SQLite would make more files beside one that it only reads.
    out.seek(SeekFrom::Start(18)).and_then(|_| out.write_all(&[1, 1])).map_err(write_error)
}

/// Only a whole number counts: where one is missing, the file has an empty text.
fn whole(r: &Row, i: usize) -> rusqlite::Result<Option<i64>> {
    Ok(if let ValueRef::Integer(n) = r.get_ref(i)? { Some(n) } else { None })
}

fn text<'a>(r: &'a Row, i: usize) -> rusqlite::Result<&'a str> {
    Ok(if let ValueRef::Text(t) = r.get_ref(i)? { std::str::from_utf8(t).unwrap_or_default().trim() } else { "" })
}

/// Why the unpacked file could not be read. A disk or another program that gets in the way says nothing of the download, which then stays.
fn why(e: rusqlite::Error) -> CatalogError {
    use ErrorCode::*;
    match e.sqlite_error_code() {
        Some(CannotOpen | SystemIoFailure | PermissionDenied | DatabaseBusy | DatabaseLocked | OutOfMemory) => e.into(),
        _ => CatalogError::BadFile(FILE),
    }
}

fn read(conn: &Connection, from: &Path, ctx: &Ctx) -> Result<(), CatalogError> {
    let theirs = Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(why)?;
    // It comes from outside: nothing written in it may run, and a view in place of the table would.
    theirs.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA cell_size_check = ON").map_err(why)?;
    let table: i64 = theirs.query_row("SELECT count(*) FROM sqlite_schema WHERE name = 'podcasts' AND type = 'table' AND sql LIKE 'CREATE TABLE%'", [], |r| r.get(0)).map_err(why)?;
    if table != 1 {
        return Err(CatalogError::BadFile(FILE));
    }
    let mut stmt = theirs.prepare(ROWS).map_err(why)?;
    let mut rows = stmt.query([]).map_err(why)?;
    // How many there are is not known, and it takes minutes.
    (ctx.progress)(Step::Index, 0, None);
    let (mut at, mut kept) = (0, 0);
    conn.execute_batch("BEGIN")?;
    while let Some(r) = rows.next().map_err(why)? {
        at += 1;
        if at % BATCH == 0 {
            conn.execute_batch("COMMIT; BEGIN")?;
            ctx.check_stop()?;
        }
        let title = text(r, 1).map_err(why)?;
        let number = |i| whole(r, i).map_err(why);
        if title.is_empty() || number(6)?.is_some_and(|other| other > 0) {
            continue;
        }
        let Some(id) = number(0)? else { continue };
        let apple = number(3)?.filter(|n| *n > 0);
        // Apple counts the episodes of its own better, and names their genres whole: what is here would stay in the place of what it says.
        let mut genres = vec![];
        for i in (7..17).filter(|_| apple.is_none()) {
            let genre = text(r, i).map_err(why)?;
            if !genre.is_empty() {
                genres.push(pretty(genre));
            }
        }
        // No year: many feeds have only their newest episodes, so the oldest one here may not be the first.
        let total = number(4)?.filter(|n| apple.is_none() && (1..COUNTED).contains(n));
        // How often other apps ask for it, from 0 to 9. It is no one's vote: it only puts the best known first in a search.
        let asked = number(5)?.filter(|n| (0..=9).contains(n)).unwrap_or(0);
        if let Some(apple) = apple {
            // Two rows with one number at Apple are one podcast there: only the best known stays.
            let other: Option<(i64, i64)> = conn
                .prepare_cached("SELECT id, votes FROM work WHERE id = (SELECT work FROM code WHERE source = 'itunes' AND code = ?1)")?
                .query_row([apple.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            match other {
                Some((_, votes)) if votes >= asked => continue,
                Some((other, _)) => conn.execute("DELETE FROM work WHERE id = ?1", [other])?,
                None => 0,
            };
            conn.prepare_cached("INSERT OR REPLACE INTO code VALUES ('itunes', ?1, ?2)")?.execute(params![apple.to_string(), id])?;
        }
        conn.prepare_cached("INSERT OR IGNORE INTO work (id, media_type, title, creator, genres, total, votes) VALUES (?1, 'podcast', ?2, ?3, ?4, ?5, ?6)")?
            .execute(params![id, title, text(r, 2).map_err(why)?, genres.join("\n"), total, asked])?;
        kept += 1;
    }
    conn.execute_batch("COMMIT")?;
    if kept == 0 { Err(CatalogError::BadFile(FILE)) } else { Ok(()) }
}

/// A database with these rows, packed as the real one is. For the tests here and in `find`.
#[cfg(test)]
fn packed(rows: &str) -> Vec<u8> {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("made.db");
    let c = Connection::open(&path).unwrap();
    let genres: String = (1..=10).map(|n| format!(", category{n} TEXT")).collect();
    // Written the way that needs other files beside it, which the real one may be too.
    c.execute_batch(&format!(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE podcasts (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE, title TEXT, itunesId INTEGER, itunesAuthor TEXT, itunesOwnerName TEXT, explicit INTEGER,
           oldestItemPubdate INTEGER, episodeCount INTEGER, popularityScore INTEGER{genres}, duplicateOf INTEGER);
         {rows}"
    ))
    .unwrap();
    c.close().unwrap();
    let mut to = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    to.write_all(&super::tar::tar_of(&[("./notes.txt", b"hello"), (INSIDE, &fs::read(&path).unwrap())])).unwrap();
    to.finish().unwrap()
}

/// Invented podcasts. As in the real file, a number that is missing is an empty text.
#[cfg(test)]
const SAMPLE: &str = "
INSERT INTO podcasts (id, url, title, itunesId, itunesAuthor, itunesOwnerName, explicit, oldestItemPubdate, episodeCount, popularityScore, category1, category2, category3, duplicateOf) VALUES
  (11, 'https://feeds.example/1', ' Night Harbor Radio ', 700111, 'Lena Brook', 'SEGREDO', 1, 1550000000, 120, 7, 'society', 'culture', '', ''),
  (12, 'https://feeds.example/2', 'Night Harbor Radio', 700112, 'Lena Brook', 'SEGREDO', 0, 1550000000, 120, 0, '', '', '', 11),
  (13, 'https://feeds.example/3', 'Field Notes', '', 'Two Friends', 'SEGREDO', 0, 1600000000, 40, 1, 'true crime', 'tv', '', ''),
  (14, 'https://feeds.example/4', 'Long Talk', 700222, 'Ana Reis', 'SEGREDO', 0, 1300000000, 1000, 29, 'news', '', '', ''),
  (15, 'https://feeds.example/5', '  ', 700333, 'Nobody', 'SEGREDO', 0, 1300000000, 3, 0, '', '', '', ''),
  (16, 'https://feeds.example/6', 'Long Talk (copy)', 700222, 'Ana Reis', 'SEGREDO', 0, 0, 10, 3, '', '', '', ''),
  (17, 'https://feeds.example/7', 'Night Harbor Stories', '', '', 'SEGREDO', 0, 1300000000, 1000, 9, '', '', '', '');
";

#[cfg(test)]
pub fn sample() -> Vec<u8> {
    packed(SAMPLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    /// What the import made of this download, before the index is built.
    fn made(bytes: &[u8], stop: bool) -> (tempfile::TempDir, Result<Build, CatalogError>) {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join(FILE);
        fs::write(&from, bytes).unwrap();
        let build = Build::begin(d.path(), "podcastindex").unwrap();
        let stop = AtomicBool::new(stop);
        let done = import(&build, &HashMap::from([(FILE, from)]), &Ctx { stop: &stop, progress: &no_progress });
        (d, done.map(|_| build))
    }

    fn files(d: &tempfile::TempDir) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }

    type Podcast = (i64, String, String, Option<i64>, String, i64);

    #[test]
    fn a_podcast_has_its_title_its_maker_and_what_only_this_file_knows() {
        let (d, b) = made(&sample(), false);
        let b = b.unwrap();
        let all: Vec<Podcast> = b
            .conn
            .prepare("SELECT id, title, creator, total, genres, votes FROM work WHERE media_type = 'podcast' AND adult = 0 AND year IS NULL ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let row = |id, title: &str, by: &str, total, genres: &str, asked| (id, title.to_string(), by.to_string(), total, genres.to_string(), asked);
        assert_eq!(
            all,
            [
                // Apple has it, so how many episodes and which genres are for Apple to say.
                row(11, "Night Harbor Radio", "Lena Brook", None, "", 7),
                row(13, "Field Notes", "Two Friends", Some(40), "True crime\nTV", 1),
                row(16, "Long Talk (copy)", "Ana Reis", None, "", 3), // the other one has the same number at Apple, and its 29 is no score
                row(17, "Night Harbor Stories", "", None, "", 9),     // it has a thousand episodes or more
            ],
            "a copy of another and one with no title are left out"
        );
        assert_eq!(files(&d), ["podcastindex.next.db", "podcastindex.scratch.db", FILE], "what was unpacked is gone");
    }

    #[test]
    fn a_number_of_apple_goes_to_the_best_known_podcast_that_has_it() {
        let (_d, b) = made(&sample(), false);
        let codes: Vec<(String, String, i64)> = b.unwrap().conn.prepare("SELECT source, code, work FROM code ORDER BY code").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(codes, [("itunes".into(), "700111".into(), 11), ("itunes".into(), "700222".into(), 16)]);
    }

    #[test]
    fn no_address_of_a_feed_and_no_owner_is_kept() {
        let (d, b) = made(&sample(), false);
        let b = b.unwrap();
        assert_eq!(files(&d).len(), 3, "the Catalog, its scratch tables and the download");
        let next = fs::read(d.path().join("podcastindex.next.db")).unwrap();
        assert!(next.windows(5).any(|w| w == b"Radio"));
        for secret in ["SEGREDO", "feeds.example"] {
            assert!(!next.windows(secret.len()).any(|w| w == secret.as_bytes()), "{secret}");
        }
        drop(b);
    }

    #[test]
    fn a_file_that_is_not_what_was_expected_makes_no_catalog() {
        let whole = sample();
        let mut wrong_sum = whole.clone();
        let at = wrong_sum.len() - 8;
        wrong_sum[at] ^= 1;
        let not_a_database = {
            let mut to = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
            to.write_all(&super::super::tar::tar_of(&[(INSIDE, b"hello")])).unwrap();
            to.finish().unwrap()
        };
        let a_view = packed("ALTER TABLE podcasts RENAME TO other; CREATE VIEW podcasts AS SELECT * FROM other;");
        let no_column = packed("ALTER TABLE podcasts DROP COLUMN itunesAuthor;");
        for (what, bytes) in [("cut", &whole[..whole.len() / 2]), ("sum", &wrong_sum), ("plain", b"hello"), ("no database", &not_a_database), ("a view", &a_view), ("no column", &no_column), ("no rows", &packed(""))] {
            let (d, r) = made(bytes, false);
            assert!(matches!(r.map(drop), Err(CatalogError::BadFile(FILE))), "{what}");
            assert_eq!(files(&d), [FILE], "{what}: nothing half made stays");
        }
    }

    #[test]
    fn a_disk_that_gets_in_the_way_does_not_blame_the_download() {
        let (d, b) = made(&sample(), false);
        let stop = AtomicBool::new(false);
        let e = read(&b.unwrap().conn, &d.path().join("gone.db"), &Ctx { stop: &stop, progress: &no_progress }).unwrap_err();
        assert!(matches!(e, CatalogError::Write(_)), "{e}");
    }

    #[test]
    fn a_stop_leaves_only_the_download() {
        let (d, r) = made(&sample(), true);
        assert!(matches!(r.map(drop), Err(CatalogError::Stopped)));
        assert_eq!(files(&d), [FILE]);
    }
}
