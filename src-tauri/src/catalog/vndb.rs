//! The VNDB Catalog: visual novels from the daily copy of its database, read as it unpacks. What it says of people (votes, lists, tags) is never read.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params_from_iter, Connection};
use zstd::stream::read::Decoder;

use super::build::{batch, Build, Counted, Ctx, Lines};
use super::imdb::number;
use super::tar::Tar;
use super::CatalogError;

const FILE: &str = "vndb-db-latest.tar.zst";

/// The tables of the database that are read, and the columns of each.
const TABLES: [(&str, &[&str]); 8] = [
    ("extlinks", &["id", "site", "value"]),
    ("producers", &["id", "name", "latin"]),
    ("releases", &["id", "released", "has_ero", "patch", "official"]),
    ("releases_extlinks", &["id", "link"]),
    ("releases_producers", &["id", "pid", "developer"]),
    ("releases_vn", &["id", "vid", "rtype"]),
    ("vn", &["id", "olang", "c_votecount", "c_rating", "alias"]),
    ("vn_titles", &["id", "lang", "official", "title", "latin"]),
];

/// `v17` for 17.
pub fn code_of(id: i64) -> String {
    format!("v{id}")
}

pub fn id_of(code: &str) -> Option<i64> {
    number(code, "v")
}

pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError> {
    run(&build.conn, files.get(FILE).ok_or(CatalogError::BadFile(FILE))?, ctx).map_err(|e| ctx.fail(e))
}

/// Gives each file of the download to `see`, up to the end of it all, where its check sum is.
fn each_file(path: &Path, ctx: &Ctx, mut see: impl FnMut(&str, Lines) -> Result<(), CatalogError>) -> Result<(), CatalogError> {
    let bad = |_| CatalogError::BadFile(FILE);
    let packed = Counted::open(path).map_err(bad)?;
    let (read, total) = (packed.read.clone(), packed.total);
    let mut tar = Tar::new(Decoder::new(packed).map_err(bad)?);
    while let Some(name) = tar.next_file().map_err(bad)? {
        ctx.check_stop()?;
        if let Some(name) = name.strip_prefix("db/") {
            see(name, Lines::over(&mut tar, FILE, read.clone(), total))?;
        }
    }
    tar.finish().map_err(bad)
}

/// A field as PostgreSQL copies it out. `None`: a null.
fn field(raw: &str) -> Option<Cow<'_, str>> {
    if raw == "\\N" {
        return None;
    }
    if !raw.contains('\\') {
        return Some(raw.into());
    }
    let (mut out, mut rest) = (String::with_capacity(raw.len()), raw.chars());
    while let Some(c) = rest.next() {
        out.push(match c {
            '\\' => match rest.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some('b') => '\u{8}',
                Some('f') => '\u{c}',
                Some('v') => '\u{b}',
                Some(c) => c,
                None => break,
            },
            c => c,
        });
    }
    Some(out.into())
}

/// The same rules as the live Source in `sources/vndb.rs`, with the ones the site itself goes by: a novel is out on the day of its first official release that is not a trial, and its developers are the ones of its official releases.
/// `CROSS JOIN` keeps the order it is written in: the links of Steam are few, and starting from the releases takes minutes.
const WORKS: &str = "
CREATE INDEX scratch.by_producer ON producers (id);
CREATE INDEX scratch.by_release ON releases (id);
CREATE INDEX scratch.by_link ON releases_extlinks (link);
CREATE INDEX scratch.by_made ON releases_producers (id);
CREATE INDEX scratch.by_part ON releases_vn (id);
CREATE INDEX scratch.by_novel ON releases_vn (vid);
CREATE INDEX scratch.by_title ON vn_titles (id);

INSERT OR IGNORE INTO work (id, media_type, title, original_title, year, creator, also, rating, votes, adult)
SELECT CAST(substr(v.id, 2) AS INTEGER), 'game', trim(coalesce(en.title, main.latin, main.title)), main.title,
  (SELECT nullif(min(CAST(r.released AS INTEGER)) / 10000, 9999) FROM scratch.releases_vn p JOIN scratch.releases r ON r.id = p.id
    WHERE p.vid = v.id AND p.rtype <> 'trial' AND r.official = 't' AND CAST(r.released AS INTEGER) > 0),
  ifnull((SELECT group_concat(name, ', ') FROM (SELECT DISTINCT d.id, ifnull(d.latin, d.name) AS name FROM scratch.releases_vn p
    JOIN scratch.releases r ON r.id = p.id JOIN scratch.releases_producers m ON m.id = r.id JOIN scratch.producers d ON d.id = m.pid
    WHERE p.vid = v.id AND r.official = 't' AND m.developer = 't' ORDER BY name)), ''),
  trim(ifnull((SELECT group_concat(n.title || ifnull(char(10) || n.latin, ''), char(10)) FROM scratch.vn_titles n WHERE n.id = v.id), '') || char(10) || ifnull(v.alias, ''), char(10)),
  CAST(v.c_rating AS REAL) / 100, CAST(v.c_votecount AS INTEGER),
  EXISTS (SELECT 1 FROM scratch.releases_vn p JOIN scratch.releases r ON r.id = p.id WHERE p.vid = v.id AND r.has_ero = 't')
    AND NOT EXISTS (SELECT 1 FROM scratch.releases_vn p JOIN scratch.releases r ON r.id = p.id WHERE p.vid = v.id AND p.rtype = 'complete' AND r.has_ero = 'f' AND r.patch = 'f')
FROM scratch.vn v
LEFT JOIN scratch.vn_titles en ON en.id = v.id AND en.lang = 'en' AND en.official = 't'
LEFT JOIN scratch.vn_titles main ON main.id = v.id AND main.lang = v.olang
WHERE v.id GLOB 'v[1-9]*' AND trim(coalesce(en.title, main.latin, main.title)) <> '';

INSERT OR IGNORE INTO code SELECT 'steam', value, work FROM (
  SELECT l.value, CAST(substr(p.vid, 2) AS INTEGER) AS work, row_number() OVER (PARTITION BY p.vid ORDER BY r.released IN ('0', '99999999'), r.released, r.id, l.value) AS n
  FROM scratch.extlinks l CROSS JOIN scratch.releases_extlinks x ON x.link = l.id CROSS JOIN scratch.releases r ON r.id = x.id CROSS JOIN scratch.releases_vn p ON p.id = r.id
  WHERE l.site = 'steam' AND l.value <> '' AND l.value NOT GLOB '*[^0-9]*' AND r.official = 't' AND r.patch = 'f' AND p.rtype = 'complete'
    AND NOT EXISTS (SELECT 1 FROM scratch.releases_vn o WHERE o.id = r.id AND o.vid <> p.vid)
) WHERE n = 1 AND work IN (SELECT id FROM work);
";

fn run(conn: &Connection, path: &Path, ctx: &Ctx) -> Result<(), CatalogError> {
    // The names of the columns come after the rows of their table, and may change places: so they are read first, in a pass of their own.
    let mut columns: HashMap<&str, (usize, Vec<usize>)> = HashMap::new();
    each_file(path, ctx, |name, mut lines| {
        let Some((table, wanted)) = name.strip_suffix(".header").and_then(|name| TABLES.iter().find(|t| t.0 == name)) else { return Ok(()) };
        let all: Vec<&str> = lines.next_line()?.unwrap_or_default().split('\t').collect();
        let at = wanted.iter().map(|w| all.iter().position(|c| c == w)).collect::<Option<Vec<_>>>().ok_or(CatalogError::BadFile(FILE))?;
        columns.insert(table, (all.len(), at));
        Ok(())
    })?;
    if columns.len() < TABLES.len() {
        return Err(CatalogError::BadFile(FILE));
    }
    for (table, wanted) in TABLES {
        conn.execute_batch(&format!("CREATE TABLE scratch.{table} ({})", wanted.join(", ")))?;
    }
    each_file(path, ctx, |name, mut lines| {
        let Some((table, (count, at))) = columns.get_key_value(name) else { return Ok(()) };
        let put = format!("INSERT INTO scratch.{table} VALUES ({})", vec!["?"; at.len()].join(", "));
        batch(conn, &mut lines, FILE, ctx, |c, line| {
            let all: Vec<&str> = line.split('\t').collect();
            if all.len() != *count {
                return Ok(false);
            }
            c.prepare_cached(&put)?.execute(params_from_iter(at.iter().map(|i| field(all[*i]))))?;
            Ok(true)
        })
    })?;
    ctx.check_stop()?;
    conn.execute_batch(WORKS)?;
    // Words that changed in the file would leave out every novel, every year or every mark of an adult one, and such a Catalog must not take the place of a good one.
    if !conn.query_row("SELECT count(year) > 0 AND max(adult) = 1 FROM work", [], |r| r.get::<_, Option<bool>>(0))?.unwrap_or(false) {
        return Err(CatalogError::BadFile(FILE));
    }
    Ok(())
}

/// A download with these files, for the tests here and in `find`.
#[cfg(test)]
fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let files: Vec<(&str, &[u8])> = files.iter().map(|(name, text)| (*name, text.as_bytes())).collect();
    let mut to = zstd::Encoder::new(vec![], 0).unwrap();
    to.include_checksum(true).unwrap();
    to.write_all(&super::tar::tar_of(&files)).unwrap();
    to.finish().unwrap()
}

/// Invented novels, in the format of the real file. As there, the names of the columns come after the rows, and there are tables and columns that are not read.
#[cfg(test)]
const SAMPLE: [(&str, &str); 20] = [
    ("TIMESTAMP", "2026-12-19\n"),
    ("db/chars", "c1\tNobody\n"),
    ("db/chars.header", "id\tname\n"),
    ("db/extlinks", "1\tsteam\t900100\n2\tsteam\t900200\n3\tgog\tsnow_harbor\n4\tsteam\tnot-a-number\n5\tsteam\t900500\n"),
    ("db/extlinks.header", "id\tsite\tvalue\n"),
    ("db/producers", "p1\tco\tja\t灯台\tToudai\t\t\\N\np2\tin\ten\tAnother Lantern\t\\N\t\t\\N\np3\tco\ten\tPort Localizers\t\\N\t\t\\N\n"),
    ("db/producers.header", "id\ttype\tlang\tname\tlatin\talias\tdescription\n"),
    // r1 and r2: Snow Harbor, first a trial. r3: a version by fans. r4: a set with Red Cellar, on Steam too. r5: Red Cellar, erotic, and r6 the patch that cleans it.
    // r7 and r8: Two Editions, with a clean one. r9: not out yet. r10: only the month is known.
    ("db/releases", "r1\t20200315\tf\tf\tt\tnotes\nr2\t20191201\tf\tf\tt\t\nr3\t20180101\tf\tf\tf\t\nr4\t20210101\tt\tf\tt\t\nr5\t20190505\tt\tf\tt\t\nr6\t20190506\tf\tt\tt\t\nr7\t20150101\tt\tf\tt\t\nr8\t20160101\tf\tf\tt\t\nr9\t99999999\tf\tf\tt\t\nr10\t20270499\tf\tf\tt\t\n"),
    ("db/releases.header", "id\treleased\thas_ero\tpatch\tofficial\tnotes\n"),
    ("db/releases_extlinks", "r1\t1\nr1\t3\nr4\t2\nr8\t4\nr10\t5\n"),
    ("db/releases_extlinks.header", "id\tlink\n"),
    ("db/releases_producers", "r1\tp1\tt\tt\nr1\tp3\tf\tt\nr1\tp2\tt\tf\nr4\tp1\tt\tt\nr3\tp3\tt\tf\n"),
    ("db/releases_producers.header", "id\tpid\tdeveloper\tpublisher\n"),
    ("db/releases_vn", "r1\tv1\tcomplete\nr2\tv1\ttrial\nr3\tv1\tcomplete\nr4\tv1\tcomplete\nr4\tv2\tcomplete\nr5\tv2\tcomplete\nr6\tv2\tcomplete\nr7\tv3\tcomplete\nr8\tv3\tcomplete\nr9\tv4\tcomplete\nr10\tv5\tpartial\n"),
    ("db/releases_vn.header", "id\tvid\trtype\n"),
    // The order of these is not the one of `TABLES`.
    ("db/vn", "v1\tja\t1200\tYnM\\nSnowport\t812\tLine one\\nand\\ttwo\nv2\ten\t40\t\t655\t\nv3\tja\t9\t\t700\t\nv4\ten\t0\t\t\\N\t\nv5\ten\t3\tBack\\\\slash\t\\N\t\nv6\ten\t0\t\t\\N\t\n"),
    ("db/vn.header", "id\tolang\tc_votecount\talias\tc_rating\tdescription\n"),
    ("db/vn_titles", "v1\tja\tt\t雪の港\tYuki no Minato\nv1\ten\tt\tSnow Harbor\t\\N\nv2\ten\tt\tRed Cellar\t\\N\nv3\tja\tt\t二つの版\tFutatsu no Han\nv3\ten\tf\tTwo Editions\t\\N\nv4\ten\tt\tNot Yet\t\\N\nv5\ten\tt\tSome Day\t\\N\n"),
    ("db/vn_titles.header", "id\tlang\tofficial\ttitle\tlatin\n"),
    ("db/wikidata", "1\t\\N\n"),
];

#[cfg(test)]
pub fn sample() -> Vec<u8> {
    packed(&SAMPLE)
}

#[cfg(test)]
mod tests {
    use super::super::Step;
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    /// What `run` made of this download, before the index is built.
    fn read(bytes: &[u8]) -> Result<(tempfile::TempDir, Build), CatalogError> {
        let d = tempfile::tempdir().unwrap();
        let from = d.path().join(FILE);
        std::fs::write(&from, bytes).unwrap();
        let build = Build::begin(d.path(), "vndb").unwrap();
        let stop = AtomicBool::new(false);
        import(&build, &HashMap::from([(FILE, from)]), &Ctx { stop: &stop, progress: &no_progress })?;
        Ok((d, build))
    }

    /// The sample with the text of one file changed.
    fn with(name: &str, text: &str) -> Vec<u8> {
        packed(&SAMPLE.map(|(n, t)| (n, if n == name { text } else { t })))
    }

    fn one<T: rusqlite::types::FromSql>(build: &Build, id: i64, column: &str) -> T {
        build.conn.query_row(&format!("SELECT {column} FROM work WHERE id = ?1"), [id], |r| r.get(0)).unwrap()
    }

    #[test]
    fn a_novel_has_what_the_site_says_of_it() {
        let (_d, b) = read(&sample()).unwrap();
        let text = |column| one::<String>(&b, 1, column);
        assert_eq!((text("media_type"), text("title"), text("original_title")), ("game".into(), "Snow Harbor".into(), "雪の港".into()));
        assert_eq!(one::<Option<i32>>(&b, 1, "year"), Some(2020), "not the year of the trial, nor of the version by fans");
        assert_eq!(text("creator"), "Another Lantern, Toudai", "each developer once, none that only publishes, nor the one of the version by fans");
        assert_eq!(text("also"), "雪の港\nYuki no Minato\nSnow Harbor\nYnM\nSnowport");
        assert_eq!((one::<Option<f64>>(&b, 1, "rating"), one::<Option<i64>>(&b, 1, "votes")), (Some(8.12), Some(1200)));
        let works: i64 = b.conn.query_row("SELECT count(*) FROM work", [], |r| r.get(0)).unwrap();
        assert_eq!(works, 5, "one with no title is not a Work");
    }

    #[test]
    fn a_novel_with_no_official_english_title_goes_by_its_latin_one() {
        let (_d, b) = read(&sample()).unwrap();
        assert_eq!(one::<String>(&b, 3, "title"), "Futatsu no Han");
        assert!(one::<String>(&b, 3, "also").contains("Two Editions"), "the title by fans still finds it");
    }

    #[test]
    fn adult_follows_the_rule_of_the_live_source() {
        let (_d, b) = read(&sample()).unwrap();
        let adult = |id| one::<bool>(&b, id, "adult");
        assert!(!adult(1), "a clean one, though it is also in an erotic set");
        assert!(adult(2), "a patch does not make it clean");
        assert!(!adult(3), "one of its editions is clean");
        assert!(!adult(4) && !adult(5));
    }

    #[test]
    fn a_date_not_known_has_no_year_and_half_of_one_has() {
        let (_d, b) = read(&sample()).unwrap();
        assert_eq!((one::<Option<i32>>(&b, 4, "year"), one::<Option<i32>>(&b, 5, "year")), (None, Some(2027)));
        assert_eq!(one::<Option<f64>>(&b, 5, "rating"), None);
        assert!(one::<String>(&b, 5, "also").ends_with("Back\\slash"));
    }

    #[test]
    fn only_a_whole_release_of_one_novel_gives_its_steam_code() {
        let (_d, b) = read(&sample()).unwrap();
        let codes: Vec<(String, String, i64)> = b.conn.prepare("SELECT source, code, work FROM code").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(Result::unwrap).collect();
        assert_eq!(codes, [("steam".into(), "900100".into(), 1)], "not of the set, of a part, nor one that is no number");
    }

    #[test]
    fn each_step_of_the_import_finds_its_rows_by_an_index_made_for_it() {
        let (_d, b) = read(&sample()).unwrap();
        // One that does not takes minutes with the rows of the real file.
        for step in WORKS.split(';').filter(|s| s.contains("INSERT")) {
            let plan: Vec<String> = b.conn.prepare(&format!("EXPLAIN QUERY PLAN {step}")).unwrap().query_map([], |r| r.get(3)).unwrap().map(Result::unwrap).collect();
            assert!(!plan.is_empty() && !plan.iter().any(|p| p.contains("AUTOMATIC")), "{plan:#?}");
        }
    }

    #[test]
    fn a_file_that_is_not_what_was_expected_makes_no_catalog() {
        let bad = |bytes: &[u8]| assert!(matches!(read(bytes).map(drop), Err(CatalogError::BadFile(FILE))));
        let whole = sample();
        bad(&whole[..whole.len() - 6]);
        bad(b"not packed at all");
        let mut broken = whole.clone();
        *broken.last_mut().unwrap() ^= 1; // the check sum
        bad(&broken);
        // A table and a column that are gone, and words that are not the ones known.
        bad(&packed(&SAMPLE[..18]));
        bad(&with("db/releases", "r1\t20200315\tfalse\tfalse\ttrue\tnotes\nr5\t20190505\ttrue\tfalse\ttrue\t\n"));
        bad(&with("db/vn.header", "id\tlanguage\tc_votecount\talias\tc_rating\tdescription\n"));
        bad(&with("db/vn", "17\ten\t0\t\t\\N\t\n"));
    }

    #[test]
    fn a_field_is_read_as_postgresql_writes_it() {
        assert_eq!(field("\\N"), None);
        assert_eq!(field("\\\\N").as_deref(), Some("\\N"), "the letters, not a null");
        assert_eq!(field("a\\tb\\nc\\\\d\\r").as_deref(), Some("a\tb\nc\\d\r"));
        assert_eq!(field("").as_deref(), Some(""));
    }

    #[test]
    fn a_code_is_read_back() {
        assert_eq!((code_of(17).as_str(), id_of("v17"), id_of("17"), id_of("r17")), ("v17", Some(17), None, None));
    }
}
