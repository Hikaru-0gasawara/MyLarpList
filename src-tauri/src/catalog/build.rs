//! Building a Catalog file: the schema, reading the downloaded lines, batches, the index, and the swap that puts the new file in place.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use chrono::NaiveDateTime;
use flate2::read::MultiGzDecoder;
use rusqlite::{Connection, InterruptHandle};

use super::fetch::{sql_full, write_error};
use super::{remove_all, CatalogError, Catalogs, Step, HALF, STAMP};

pub const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE work (id INTEGER PRIMARY KEY, media_type TEXT NOT NULL, title TEXT NOT NULL,
  original_title TEXT, year INTEGER, creator TEXT NOT NULL DEFAULT '', also TEXT NOT NULL DEFAULT '',
  genres TEXT NOT NULL DEFAULT '', total INTEGER, rating REAL, votes INTEGER, adult INTEGER NOT NULL DEFAULT 0);
CREATE TABLE code (source TEXT NOT NULL, code TEXT NOT NULL, work INTEGER NOT NULL, PRIMARY KEY (source, code)) WITHOUT ROWID;
CREATE INDEX code_work ON code (work);
CREATE INDEX work_votes ON work (media_type, votes DESC, id) WHERE votes > 0;
CREATE VIRTUAL TABLE work_text USING fts5(title, original_title, creator, also,
  content='work', content_rowid='id', tokenize='unicode61 remove_diacritics 2');
";

/// Written in `meta` as `schema`. A Catalog of any other version reads as not downloaded: raise it when `SCHEMA` changes, but not for an index, without which the older ones still read, only slower.
pub const VERSION: &str = "1";

pub(super) const BUF: usize = 1 << 20;
const MAX_LINE: usize = 4 << 20;
const BATCH: u64 = 50_000;

impl From<rusqlite::Error> for CatalogError {
    fn from(e: rusqlite::Error) -> Self {
        if sql_full(&e) {
            return CatalogError::DiskFull;
        }
        match e {
            // The message of a failed open or ATTACH holds the file's path: only the code's own text is said.
            rusqlite::Error::SqliteFailure(f, _) => CatalogError::Write(rusqlite::ffi::code_to_str(f.extended_code).to_string()),
            e => CatalogError::Write(e.to_string()),
        }
    }
}

/// A Catalog being built in `<id>.next.db`, with its scratch tables in `<id>.scratch.db`. All that `HALF` names goes away unless `finish` worked.
pub struct Build {
    pub conn: Connection,
    id: &'static str,
    dir: PathBuf,
    done: bool,
}

impl Build {
    fn named(dir: &Path, id: &str, ext: &str) -> PathBuf {
        dir.join(format!("{id}.{ext}"))
    }

    fn remove_files(dir: &Path, id: &str) -> Result<(), CatalogError> {
        remove_all(HALF.iter().flat_map(|ext| [Self::named(dir, id, ext), Self::named(dir, id, &format!("{ext}-journal"))]))
    }

    /// Where an importer may unpack a download that can only be read from the disk. It removes the file when it is done with it.
    pub fn unpacked(&self) -> PathBuf {
        Self::named(&self.dir, self.id, "unpacked.db")
    }

    pub fn begin(dir: &Path, id: &'static str) -> Result<Build, CatalogError> {
        Self::remove_files(dir, id)?;
        let conn = Connection::open(Self::named(dir, id, "next.db"))?;
        // Until it is a `Build`, a failure has to clean up after itself, with the connection closed first.
        if let Err(e) = Self::set_up(&conn, dir, id) {
            drop(conn);
            let _ = Self::remove_files(dir, id);
            return Err(e);
        }
        Ok(Build { conn, id, dir: dir.to_path_buf(), done: false })
    }

    fn set_up(conn: &Connection, dir: &Path, id: &str) -> Result<(), CatalogError> {
        // No journal and no syncing: nothing rolls back, a build that fails is deleted whole.
        conn.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA cache_size = -65536;")?;
        conn.execute_batch(SCHEMA)?;
        conn.execute("ATTACH DATABASE ?1 AS scratch", [Self::named(dir, id, "scratch.db").to_string_lossy()])?;
        conn.execute_batch("PRAGMA scratch.journal_mode = OFF; PRAGMA scratch.synchronous = OFF;")?;
        Ok(())
    }

    pub fn interrupt_handle(&self) -> InterruptHandle {
        self.conn.get_interrupt_handle()
    }

    /// Closes the connection, which Windows needs before it lets a file go.
    fn close(&mut self) -> Result<(), CatalogError> {
        let conn = mem::replace(&mut self.conn, Connection::open_in_memory()?);
        conn.close().map_err(|(_, e)| e.into())
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        if !self.done {
            let _ = self.close();
            let _ = Self::remove_files(&self.dir, self.id);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub lines: u64,
    pub bad: u64,
}

impl Tally {
    /// More than 1% of the lines (and over 100) bad means the file is not what was expected.
    pub fn check(&self, file: &'static str) -> Result<(), CatalogError> {
        if self.bad > (self.lines / 100).max(100) {
            return Err(CatalogError::BadFile(file));
        }
        Ok(())
    }
}

/// A downloaded file that counts what was read of it.
pub struct Counted {
    file: File,
    pub read: Arc<AtomicU64>,
    pub total: u64,
}

impl Counted {
    pub fn open(path: &Path) -> io::Result<Counted> {
        let file = File::open(path)?;
        let total = file.metadata()?.len();
        Ok(Counted { file, read: Arc::default(), total })
    }
}

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.read.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// The lines of a gzipped or plain text file.
pub struct Lines<'a> {
    reader: Box<dyn BufRead + 'a>,
    file: &'static str,
    read: Arc<AtomicU64>,
    total: u64,
    buf: Vec<u8>,
    line: String,
    tally: Tally,
}

impl<'a> Lines<'a> {
    /// With a `header`, the first line has to be that exact line.
    pub fn open(path: &Path, file: &'static str, header: Option<&str>) -> Result<Lines<'static>, CatalogError> {
        let bad = |_| CatalogError::BadFile(file);
        let mut src = Counted::open(path).map_err(bad)?;
        let mut magic = [0u8; 2];
        // A server may send the file already unpacked, so look at the bytes, not the name.
        let gzip = src.file.read_exact(&mut magic).is_ok() && magic == [0x1f, 0x8b];
        src.file.seek(SeekFrom::Start(0)).map_err(bad)?;
        let (read, total) = (src.read.clone(), src.total);
        let mut lines = if gzip { Lines::over(MultiGzDecoder::new(BufReader::with_capacity(BUF, src)), file, read, total) } else { Lines::over(src, file, read, total) };
        if let Some(header) = header {
            if lines.next_line()? != Some(header) {
                return Err(CatalogError::BadFile(file));
            }
            lines.tally = Tally::default();
        }
        Ok(lines)
    }

    /// The lines of what `reader` gives, a part of the download `file`, which has `total` bytes and counts the ones read in `read`.
    pub fn over(reader: impl Read + 'a, file: &'static str, read: Arc<AtomicU64>, total: u64) -> Lines<'a> {
        Lines { reader: Box::new(BufReader::with_capacity(BUF, reader)), file, read, total, buf: Vec::new(), line: String::new(), tally: Tally::default() }
    }

    /// Reads one line into `buf`: `None` at the end, `Some(false)` for a line over 4 MiB that was dropped.
    fn fill(&mut self) -> Result<Option<bool>, CatalogError> {
        let file = self.file;
        self.buf.clear();
        let (mut seen, mut long) = (false, false);
        loop {
            let chunk = self.reader.fill_buf().map_err(|_| CatalogError::BadFile(file))?;
            if chunk.is_empty() {
                break;
            }
            seen = true;
            let (n, end) = match chunk.iter().position(|&b| b == b'\n') {
                Some(i) => (i + 1, true),
                None => (chunk.len(), false),
            };
            if !long {
                if self.buf.len() + n > MAX_LINE {
                    long = true;
                } else {
                    self.buf.extend_from_slice(&chunk[..n]);
                }
            }
            self.reader.consume(n);
            if end {
                break;
            }
        }
        if !seen {
            return Ok(None);
        }
        while matches!(self.buf.last(), Some(b'\n' | b'\r')) {
            self.buf.pop();
        }
        Ok(Some(!long))
    }

    /// The next non-empty line without its line end. A line over 4 MiB, or not UTF-8, is skipped and counted. A cut gzip is a `BadFile`.
    pub fn next_line(&mut self) -> Result<Option<&str>, CatalogError> {
        loop {
            match self.fill()? {
                None => return Ok(None),
                Some(false) => {
                    self.tally.lines += 1;
                    self.tally.bad += 1;
                }
                Some(true) if self.buf.is_empty() => {}
                Some(true) => {
                    self.tally.lines += 1;
                    // One pass: the bytes become the `String`, and its buffer comes back for the next line.
                    match String::from_utf8(mem::take(&mut self.buf)) {
                        Ok(line) => {
                            self.line = line;
                            break;
                        }
                        Err(e) => {
                            self.buf = e.into_bytes();
                            self.tally.bad += 1;
                        }
                    }
                }
            }
        }
        Ok(Some(&self.line))
    }

    /// Bytes of the file itself already read, packed or not.
    pub fn read_bytes(&self) -> u64 {
        self.read.load(Ordering::Relaxed)
    }

    pub fn tally(&self) -> Tally {
        self.tally
    }

    /// For a line that read fine but does not say what the file should.
    pub fn mark_bad(&mut self) {
        self.tally.bad += 1;
    }
}

pub struct Ctx<'a> {
    pub stop: &'a AtomicBool,
    pub progress: &'a dyn Fn(Step, u64, Option<u64>),
}

impl Ctx<'_> {
    pub fn check_stop(&self) -> Result<(), CatalogError> {
        if self.stop.load(Ordering::SeqCst) {
            Err(CatalogError::Stopped)
        } else {
            Ok(())
        }
    }

    /// An `interrupt()` makes SQLite fail, and that is a stop, not a write error.
    pub fn fail(&self, e: CatalogError) -> CatalogError {
        self.check_stop().err().unwrap_or(e)
    }
}

/// Feeds every line to `row` in transactions of 50 000, looking at `stop` between them. `row` says `false` for a line that is bad.
pub fn batch(conn: &Connection, lines: &mut Lines, file: &'static str, ctx: &Ctx, mut row: impl FnMut(&Connection, &str) -> Result<bool, CatalogError>) -> Result<(), CatalogError> {
    let mut run = || -> Result<(), CatalogError> {
        loop {
            ctx.check_stop()?;
            conn.execute_batch("BEGIN")?;
            let mut n = 0;
            let mut eof = false;
            while n < BATCH {
                let Some(line) = lines.next_line()? else {
                    eof = true;
                    break;
                };
                if !row(conn, line)? {
                    lines.mark_bad();
                }
                n += 1;
            }
            conn.execute_batch("COMMIT")?;
            (ctx.progress)(Step::Read, lines.read_bytes(), Some(lines.total));
            if eof {
                return lines.tally().check(file);
            }
        }
    };
    run().map_err(|e| ctx.fail(e))
}

/// Builds the index, stamps the Catalog, drops the scratch file and swaps the new file in. Whatever fails leaves the old Catalog and no half-built file.
pub fn finish(mut build: Build, catalogs: &Catalogs, meta: &[(&str, &str)], now: NaiveDateTime) -> Result<(), CatalogError> {
    build.conn.execute_batch("INSERT INTO work_text(work_text) VALUES('rebuild')")?;
    {
        let mut put = build.conn.prepare("INSERT OR REPLACE INTO meta VALUES (?1, ?2)")?;
        put.execute(("built_at", now.format(STAMP).to_string()))?;
        put.execute(("schema", VERSION))?;
        for (key, value) in meta {
            put.execute((key, value))?;
        }
    }
    build.conn.execute_batch("DETACH DATABASE scratch")?;
    let scratch = Build::named(&build.dir, build.id, "scratch.db");
    // Best effort: a scanner may hold the file just closed, and `tidy` and the next `begin` remove it anyway.
    let _ = fs::remove_file(&scratch);
    let _ = fs::remove_file(format!("{}-journal", scratch.display()));
    build.close()?;
    let next = Build::named(&build.dir, build.id, "next.db");
    // It was written without syncing, so it goes to the disk before it takes the place of a good Catalog. Windows flushes only a handle open for writing.
    fs::OpenOptions::new().write(true).open(&next).and_then(|f| f.sync_all()).map_err(write_error)?;
    let _write = catalogs.files.write().unwrap_or_else(|e| e.into_inner());
    fs::rename(&next, catalogs.path(build.id)).map_err(write_error)?;
    build.done = true;
    Ok(())
}

/// For the tests of every importer: writes `bytes` gzipped.
#[cfg(test)]
pub fn gz_file(dst: &Path, bytes: &[u8]) {
    use std::io::Write;
    let mut enc = flate2::write::GzEncoder::new(File::create(dst).unwrap(), flate2::Compression::fast());
    enc.write_all(bytes).unwrap();
    enc.finish().unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn no_progress(_: Step, _: u64, _: Option<u64>) {}

    fn read_all(path: &Path, header: Option<&str>) -> Result<(Vec<String>, Tally), CatalogError> {
        let mut l = Lines::open(path, "file.tsv", header)?;
        let mut out = vec![];
        while let Some(s) = l.next_line()? {
            out.push(s.to_string());
        }
        Ok((out, l.tally()))
    }

    #[test]
    fn a_plain_file_reads_like_a_gzipped_one() {
        let d = tempfile::tempdir().unwrap();
        let text = "h1\th2\na\tb\r\n\nc\td";
        std::fs::write(d.path().join("plain"), text).unwrap();
        gz_file(&d.path().join("packed"), text.as_bytes());
        let plain = read_all(&d.path().join("plain"), Some("h1\th2")).unwrap();
        let packed = read_all(&d.path().join("packed"), Some("h1\th2")).unwrap();
        assert_eq!(plain.0, ["a\tb", "c\td"]);
        assert_eq!(plain, packed);
        let mut l = Lines::open(&d.path().join("plain"), "file.tsv", None).unwrap();
        while l.next_line().unwrap().is_some() {}
        assert_eq!(l.read_bytes(), text.len() as u64);
    }

    #[test]
    fn a_cut_gzip_is_a_bad_file() {
        let d = tempfile::tempdir().unwrap();
        let text: String = (0..20_000).map(|i| format!("row {i}\n")).collect();
        gz_file(&d.path().join("whole"), text.as_bytes());
        let bytes = std::fs::read(d.path().join("whole")).unwrap();
        std::fs::write(d.path().join("cut"), &bytes[..bytes.len() / 2]).unwrap();
        assert!(matches!(read_all(&d.path().join("cut"), None), Err(CatalogError::BadFile("file.tsv"))));
        assert_eq!(read_all(&d.path().join("whole"), None).unwrap().0.len(), 20_000);
    }

    #[test]
    fn a_line_over_4_mib_counts_as_bad() {
        let d = tempfile::tempdir().unwrap();
        let text = format!("a\n{}\nb\n\u{0}\n", "x".repeat(MAX_LINE + 10));
        std::fs::write(d.path().join("f"), text).unwrap();
        let (lines, tally) = read_all(&d.path().join("f"), None).unwrap();
        assert_eq!(lines, ["a", "b", "\u{0}"]);
        assert_eq!(tally, Tally { lines: 4, bad: 1 });
        std::fs::write(d.path().join("g"), b"ok\n\xff\xfe\nfine\n").unwrap();
        let (lines, tally) = read_all(&d.path().join("g"), None).unwrap();
        assert_eq!(lines, ["ok", "fine"]);
        assert_eq!(tally, Tally { lines: 3, bad: 1 });
    }

    #[test]
    fn a_wrong_first_line_is_a_bad_file() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("f"), "other\nrow\n").unwrap();
        assert!(matches!(read_all(&d.path().join("f"), Some("h1")), Err(CatalogError::BadFile("file.tsv"))));
        assert!(matches!(read_all(&d.path().join("missing"), None), Err(CatalogError::BadFile("file.tsv"))));
    }

    #[test]
    fn the_bad_line_rule_is_the_larger_of_100_and_one_percent() {
        assert!(Tally { lines: 500, bad: 100 }.check("f").is_ok());
        assert!(Tally { lines: 500, bad: 101 }.check("f").is_err());
        assert!(Tally { lines: 20_000, bad: 200 }.check("f").is_ok());
        assert!(Tally { lines: 20_000, bad: 201 }.check("f").is_err());
    }

    #[test]
    fn a_full_disk_while_building_drops_the_next_file() {
        let d = tempfile::tempdir().unwrap();
        let build = Build::begin(d.path(), "imdb").unwrap();
        let pages: i64 = build.conn.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
        build.conn.execute_batch(&format!("PRAGMA max_page_count = {}", pages + 2)).unwrap();
        std::fs::write(d.path().join("rows"), "1\n2\n3\n").unwrap();
        let mut lines = Lines::open(&d.path().join("rows"), "rows", None).unwrap();
        let stop = AtomicBool::new(false);
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        let r = batch(&build.conn, &mut lines, "rows", &ctx, |c, line| {
            c.execute("INSERT INTO meta VALUES (?1, zeroblob(200000))", [line])?;
            Ok(true)
        });
        assert!(matches!(r, Err(CatalogError::DiskFull)), "{r:?}");
        drop(build);
        assert!(!d.path().join("imdb.next.db").exists() && !d.path().join("imdb.scratch.db").exists());
    }

    #[test]
    fn a_file_that_will_not_go_does_not_keep_the_others() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("imdb.next.db")).unwrap(); // no file, so it is not removed as one
        std::fs::write(d.path().join("imdb.unpacked.db"), "large").unwrap();
        assert!(Build::remove_files(d.path(), "imdb").is_err());
        assert!(!d.path().join("imdb.unpacked.db").exists());
    }

    #[test]
    fn a_failed_open_or_attach_never_says_the_path() {
        let d = tempfile::tempdir().unwrap();
        let missing = d.path().join("missing");
        let open = Build::begin(&missing, "imdb").err().unwrap().to_string();
        let memory = Connection::open_in_memory().unwrap();
        let attach = memory.execute("ATTACH DATABASE ?1 AS scratch", [missing.join("x.db").to_string_lossy()]).unwrap_err();
        for said in [open, CatalogError::from(attach).to_string()] {
            assert!(said.starts_with("The Catalog could not be written: ") && !said.contains(['\\', '/']), "{said}");
        }
    }

    #[test]
    fn an_interrupt_reads_as_a_stop() {
        let d = tempfile::tempdir().unwrap();
        let build = Build::begin(d.path(), "imdb").unwrap();
        let stop = AtomicBool::new(false);
        let handle = build.interrupt_handle();
        let over = AtomicBool::new(false);
        let r = std::thread::scope(|s| {
            s.spawn(|| {
                // An interrupt before the query starts is a no-op, so keep going until it has ended.
                while !over.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    stop.store(true, Ordering::SeqCst);
                    handle.interrupt();
                }
            });
            // Never ends by itself.
            let r = build.conn.query_row("WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) FROM c", [], |r| r.get::<_, i64>(0));
            over.store(true, Ordering::SeqCst);
            r
        });
        let ctx = Ctx { stop: &stop, progress: &no_progress };
        assert!(r.is_err());
        assert!(matches!(ctx.fail(r.unwrap_err().into()), CatalogError::Stopped));
    }
}
