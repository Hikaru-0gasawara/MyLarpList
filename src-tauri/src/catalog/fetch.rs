//! Downloading the files of a Catalog: resumable, capped, stoppable, and only after the disk has room for it.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use super::{site_name, CatalogDef, CatalogError, FileDef, SLACK};
use crate::net::{Fetch, NetError};

const BLOCK: usize = 64 * 1024;
/// Calls in a row that bring no new byte before the download gives up.
const STALLS: u32 = 3;

pub fn is_disk_full(e: &io::Error) -> bool {
    // 112 is ERROR_DISK_FULL and 39 is ERROR_HANDLE_DISK_FULL.
    e.kind() == io::ErrorKind::StorageFull || matches!(e.raw_os_error(), Some(112 | 39))
}

pub fn sql_full(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::DiskFull)
}

pub(super) fn write_error(e: io::Error) -> CatalogError {
    if is_disk_full(&e) {
        CatalogError::DiskFull
    } else {
        CatalogError::Write(e.to_string())
    }
}

/// A finished download that `fetch_file` uses again instead of downloading it: younger than the Catalog's period, or any age when it has none.
fn reusable(def: &CatalogDef, done: &fs::Metadata, now: SystemTime) -> bool {
    let age = done.modified().ok().and_then(|m| now.duration_since(m).ok()).unwrap_or_default();
    def.refresh_days.is_none_or(|d| age < Duration::from_secs(d.max(0) as u64 * 86_400))
}

/// What is on disk for this choice, file by file: the bytes of a finished file `fetch_file` would use again (`true`), or else of its part.
pub fn kept<'a>(def: &'a CatalogDef, cast: bool, downloads: &'a Path) -> impl Iterator<Item = (&'static FileDef, u64, bool)> + 'a {
    let files: &'static [FileDef] = def.files;
    files.iter().filter(move |f| cast || !f.cast).map(move |f| match fs::metadata(downloads.join(f.name)) {
        Ok(m) if reusable(def, &m, SystemTime::now()) => (f, m.len(), true),
        _ => (f, fs::metadata(downloads.join(format!("{}.part", f.name))).map_or(0, |m| m.len()), false),
    })
}

/// Bytes still to download and build: what is not on disk yet, the Catalog itself and its scratch file. Never counts the slack.
pub fn room_needed(def: &CatalogDef, cast: bool, downloads: &Path) -> u64 {
    let left: u64 = kept(def, cast, downloads).map(|(f, have, done)| if done { 0 } else { f.approx.saturating_sub(have) }).sum();
    left + def.built_approx + if cast { def.cast_built_approx } else { 0 } + def.scratch_approx
}

/// `need` is `room_needed`. Free space that cannot be read does not stop anything.
pub fn check_room(need: u64, free: Option<u64>) -> Result<(), CatalogError> {
    match free {
        Some(free) if free < need + SLACK => Err(CatalogError::NoRoom { need: need + SLACK, free }),
        _ => Ok(()),
    }
}

#[cfg(windows)]
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    // Declared by hand so a crate is not needed for one call.
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, free_to_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
    }
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` ends in a zero and outlives the call; the null pointers are allowed by the API.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
pub fn free_bytes(_dir: &Path) -> Option<u64> {
    None
}

fn drop_part(part: &Path, tag: &Path) {
    let _ = fs::remove_file(part);
    let _ = fs::remove_file(tag);
}

/// Downloads one file into `downloads` and gives its path. A finished file younger than the Catalog's period is reused.
/// A cut download is resumed by asking again, from the bytes that are kept.
pub fn fetch_file(
    f: &dyn Fetch,
    def: &CatalogDef,
    file: &FileDef,
    downloads: &Path,
    stop: &AtomicBool,
    progress: &dyn Fn(u64, Option<u64>),
    now: SystemTime,
) -> Result<PathBuf, CatalogError> {
    let site = site_name(def);
    let done = downloads.join(file.name);
    let part = downloads.join(format!("{}.part", file.name));
    let tag_file = downloads.join(format!("{}.part.tag", file.name));

    if let Ok(meta) = fs::metadata(&done) {
        if reusable(def, &meta, now) {
            progress(meta.len(), Some(meta.len()));
            return Ok(done);
        }
        fs::remove_file(&done).map_err(write_error)?;
    }

    let (mut stalled, mut restarted) = (0, false);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(CatalogError::Stopped);
        }
        let tag = fs::read_to_string(&tag_file).ok().filter(|t| !t.is_empty());
        let have = fs::metadata(&part).map_or(0, |m| m.len());
        // Without a validator the part cannot be trusted to continue.
        let from = if tag.is_some() { have } else { 0 };
        let opened = match f.stream(file.url, def.hosts, from, tag.as_deref()) {
            Ok(o) => o,
            // The part is as long as the whole file or longer, or the answer to the resume cannot be trusted: start over, once.
            Err(NetError::Status(416) | NetError::Unreadable) if from > 0 && !restarted => {
                restarted = true;
                drop_part(&part, &tag_file);
                continue;
            }
            Err(NetError::Refused) => return Err(CatalogError::Refused(site)),
            Err(e) => return Err(CatalogError::Net(site, e)),
        };
        let total = opened.total;
        if total.is_some_and(|t| t > file.cap) {
            drop_part(&part, &tag_file);
            return Err(CatalogError::TooBig(file.name));
        }
        let mut out = if opened.restart { fs::File::create(&part) } else { OpenOptions::new().append(true).open(&part) }.map_err(write_error)?;
        let before = if opened.restart { 0 } else { have };
        let mut size = before;
        match &opened.tag {
            Some(t) => fs::write(&tag_file, t).map_err(write_error)?,
            None => {
                let _ = fs::remove_file(&tag_file);
            }
        }
        progress(size, total);

        let mut body = opened.body;
        let mut buf = vec![0u8; BLOCK];
        let cut = loop {
            // Every byte is in: a stop now would only make the next call download it all again.
            if stop.load(Ordering::Relaxed) && total != Some(size) {
                let _ = out.flush();
                return Err(CatalogError::Stopped);
            }
            match body.read(&mut buf) {
                Ok(0) => break false,
                Ok(n) => {
                    out.write_all(&buf[..n]).map_err(write_error)?;
                    size += n as u64;
                    if size > file.cap {
                        drop(out);
                        drop_part(&part, &tag_file);
                        return Err(CatalogError::TooBig(file.name));
                    }
                    progress(size, total);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break true,
            }
        };
        drop(out);

        if total == Some(size) || (!cut && total.is_none()) {
            fs::rename(&part, &done).map_err(write_error)?;
            let _ = fs::remove_file(&tag_file);
            return Ok(done);
        }
        if opened.tag.is_none() {
            // The next try truncates it anyway, so it must not show as kept.
            drop_part(&part, &tag_file);
            return Err(CatalogError::NoResume(site));
        }
        // A resume that came back from byte 0 brought nothing new: a site that ignores If-Range would loop for ever.
        let progressed = size > before && !(opened.restart && from > 0);
        stalled = if progressed { 0 } else { stalled + 1 };
        if stalled >= STALLS {
            return Err(CatalogError::Net(site, NetError::NoAnswer));
        }
    }
}

/// For the tests: a file written `days` ago.
#[cfg(test)]
pub(crate) fn age_file(path: &Path, days: u64) {
    fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(days * 86_400)).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{Opened, Recorded, Reply, Served};
    use std::sync::atomic::AtomicUsize;
    use crate::works::MediaType::Movie;

    const URL: &str = "https://datasets.imdbws.com/test.tsv.gz";
    const FIXTURE: &str = "net/stream-example.txt";
    const ALL: &[u8] = include_bytes!("../../tests/fixtures/net/stream-example.txt");

    static TEST: CatalogDef = CatalogDef {
        id: "imdb",
        types: &[Movie],
        files: &[
            FileDef { name: "test.tsv.gz", url: URL, approx: 100, cap: 1000, cast: false },
            FileDef { name: "cast.tsv.gz", url: URL, approx: 400, cap: 1000, cast: true },
        ],
        hosts: &["datasets.imdbws.com"],
        refresh_days: Some(7),
        built_approx: 300,
        cast_built_approx: 50,
        scratch_approx: 1000,
    };
    static STILL: CatalogDef = CatalogDef { refresh_days: None, ..clone(&TEST) };
    const fn clone(d: &CatalogDef) -> CatalogDef {
        CatalogDef { id: d.id, types: d.types, files: d.files, hosts: d.hosts, refresh_days: d.refresh_days, built_approx: d.built_approx, cast_built_approx: d.cast_built_approx, scratch_approx: d.scratch_approx }
    }
    static SMALL: FileDef = FileDef { name: "test.tsv.gz", url: URL, approx: 100, cap: 50, cast: false };

    /// A body that gives its bytes and then breaks.
    struct Cut(io::Cursor<Vec<u8>>);
    impl Read for Cut {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.read(buf)? {
                0 => Err(io::Error::other("cut")),
                n => Ok(n),
            }
        }
    }

    /// Answers every `stream` call from a script of its own; ten calls is a loop.
    struct Scripted(Box<dyn Fn(usize, u64) -> Opened + Send + Sync>, AtomicUsize);
    impl Fetch for Scripted {
        fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<Reply, NetError> {
            Err(NetError::Refused)
        }
        fn post_json(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            Err(NetError::Refused)
        }
        fn stream(&self, _: &str, _: &[&str], from: u64, _: Option<&str>) -> Result<Opened, NetError> {
            let call = self.1.fetch_add(1, Ordering::Relaxed);
            assert!(call < 10, "the download loops");
            Ok(self.0(call, from))
        }
    }

    fn serving(ranges: bool, tag: Option<&'static str>, cuts: &'static [u64]) -> Recorded {
        Recorded::new(&[]).serving(URL, Served { file: FIXTURE, gzip: false, ranges, tag, cuts })
    }

    fn run(f: &dyn Fetch, dir: &Path, file: &FileDef, now: SystemTime) -> Result<PathBuf, CatalogError> {
        fetch_file(f, &TEST, file, dir, &AtomicBool::new(false), &|_, _| {}, now)
    }

    #[test]
    fn a_cut_download_resumes_from_where_it_stopped() {
        let d = tempfile::tempdir().unwrap();
        let rec = serving(true, Some("\"v1\""), &[40]);
        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
        let calls = rec.streamed();
        assert_eq!(calls.len(), 2);
        assert_eq!((calls[1].1, calls[1].2.as_deref()), (40, Some("\"v1\"")));
        assert!(!d.path().join("test.tsv.gz.part").exists() && !d.path().join("test.tsv.gz.part.tag").exists());
    }

    #[test]
    fn a_changed_file_starts_over() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz.part"), b"old bytes").unwrap();
        fs::write(d.path().join("test.tsv.gz.part.tag"), "old").unwrap();
        let rec = serving(true, Some("new"), &[]);
        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(rec.streamed()[0].1, 9);
        assert_eq!(fs::read(path).unwrap(), ALL);
    }

    #[test]
    fn a_site_without_ranges_starts_over_and_a_cut_without_a_tag_fails() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz.part"), b"old bytes").unwrap();
        fs::write(d.path().join("test.tsv.gz.part.tag"), "old").unwrap();
        let path = run(&serving(false, None, &[]), d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);

        let d = tempfile::tempdir().unwrap();
        let rec = serving(false, None, &[10]);
        let e = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::NoResume("IMDb")), "{e}");
        assert_eq!(rec.streamed().len(), 1);
        assert!(!d.path().join("test.tsv.gz.part").exists());
    }

    #[test]
    fn a_file_over_its_cap_is_dropped() {
        let d = tempfile::tempdir().unwrap();
        let e = run(&serving(true, Some("t"), &[]), d.path(), &SMALL, SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::TooBig("test.tsv.gz")), "{e}");
        assert!(!d.path().join("test.tsv.gz.part").exists() && !d.path().join("test.tsv.gz").exists());
    }

    #[test]
    fn three_calls_in_a_row_with_no_new_byte_give_up_and_keep_the_part() {
        let d = tempfile::tempdir().unwrap();
        let rec = serving(true, Some("t"), &[40, 40, 40, 40]);
        let e = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::Net("IMDb", NetError::NoAnswer)), "{e}");
        // one call with bytes, then three without: the counter starts over after progress
        assert_eq!(rec.streamed().len(), 4);
        assert_eq!(fs::read(d.path().join("test.tsv.gz.part")).unwrap(), ALL[..40].to_vec());
    }

    #[test]
    fn stop_keeps_the_part() {
        let d = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let e = fetch_file(&serving(true, Some("t"), &[40]), &TEST, &TEST.files[0], d.path(), &stop, &|n, _| if n >= 40 { stop.store(true, Ordering::Relaxed) }, SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::Stopped), "{e}");
        assert_eq!(fs::read(d.path().join("test.tsv.gz.part")).unwrap(), ALL[..40].to_vec());
        assert!(d.path().join("test.tsv.gz.part.tag").exists());
    }

    #[test]
    fn a_stop_after_the_last_byte_still_finishes() {
        let d = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let path = fetch_file(&serving(true, Some("t"), &[]), &TEST, &TEST.files[0], d.path(), &stop, &|n, _| if n == 100 { stop.store(true, Ordering::Relaxed) }, SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
    }

    #[test]
    fn a_body_that_broke_after_the_last_byte_is_accepted() {
        let d = tempfile::tempdir().unwrap();
        let f = Scripted(Box::new(|_, _| Opened { restart: true, tag: Some("t".into()), total: Some(100), body: Box::new(Cut(io::Cursor::new(ALL.to_vec()))) }), AtomicUsize::new(0));
        let path = run(&f, d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
        assert_eq!(f.1.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_site_that_restarts_every_resume_is_given_up_on() {
        let d = tempfile::tempdir().unwrap();
        let f = Scripted(Box::new(|_, _| Opened { restart: true, tag: Some("t".into()), total: Some(100), body: Box::new(Cut(io::Cursor::new(ALL[..10].to_vec()))) }), AtomicUsize::new(0));
        let e = run(&f, d.path(), &TEST.files[0], SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::Net("IMDb", NetError::NoAnswer)), "{e}");
        assert_eq!(f.1.load(Ordering::Relaxed), 4);
        assert!(d.path().join("test.tsv.gz.part").exists());
    }

    #[test]
    fn a_part_as_long_as_the_file_starts_over_once() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz.part"), ALL).unwrap();
        fs::write(d.path().join("test.tsv.gz.part.tag"), "t").unwrap();
        let rec = serving(true, Some("t"), &[]);
        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
        assert_eq!(rec.streamed().iter().map(|c| c.1).collect::<Vec<_>>(), [100, 0]);
    }

    #[test]
    fn a_resume_answered_wrongly_starts_over_once() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz.part"), &ALL[..40]).unwrap();
        fs::write(d.path().join("test.tsv.gz.part.tag"), "t").unwrap();
        let rec = serving(true, Some("t"), &[]).resume_unreadable(URL);
        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now()).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
        assert_eq!(rec.streamed().iter().map(|c| c.1).collect::<Vec<_>>(), [40, 0]);
    }

    #[test]
    fn the_cap_holds_while_streaming_with_no_total() {
        let d = tempfile::tempdir().unwrap();
        let rec = serving(true, Some("t"), &[]).without_total(URL);
        let e = run(&rec, d.path(), &SMALL, SystemTime::now()).unwrap_err();
        assert!(matches!(e, CatalogError::TooBig("test.tsv.gz")), "{e}");
        assert!(!d.path().join("test.tsv.gz.part").exists());
    }

    #[test]
    fn a_catalog_with_no_period_always_reuses_its_file() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz"), b"kept").unwrap();
        let rec = serving(true, Some("t"), &[]);
        let path = fetch_file(&rec, &STILL, &STILL.files[0], d.path(), &AtomicBool::new(false), &|_, _| {}, SystemTime::now() + Duration::from_secs(3650 * 86_400)).unwrap();
        assert_eq!(fs::read(path).unwrap(), b"kept");
        assert!(rec.streamed().is_empty());
    }

    #[test]
    fn a_complete_download_younger_than_the_period_is_reused() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("test.tsv.gz"), b"kept").unwrap();
        let rec = serving(true, Some("t"), &[]);
        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now() + Duration::from_secs(6 * 86_400)).unwrap();
        assert_eq!(fs::read(path).unwrap(), b"kept");
        assert!(rec.streamed().is_empty());

        let path = run(&rec, d.path(), &TEST.files[0], SystemTime::now() + Duration::from_secs(8 * 86_400)).unwrap();
        assert_eq!(fs::read(path).unwrap(), ALL);
        assert_eq!(rec.streamed().len(), 1);
    }

    #[test]
    fn room_needed_counts_what_is_left_to_download_and_build() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(room_needed(&TEST, false, d.path()), 100 + 300 + 1000);
        assert_eq!(room_needed(&TEST, true, d.path()), 100 + 400 + 300 + 50 + 1000);
        fs::write(d.path().join("test.tsv.gz.part"), [0u8; 30]).unwrap();
        fs::write(d.path().join("cast.tsv.gz"), b"done").unwrap();
        assert_eq!(room_needed(&TEST, true, d.path()), 70 + 300 + 50 + 1000);
        // Past the period it is downloaded again, so it counts as left.
        age_file(&d.path().join("cast.tsv.gz"), 8);
        assert_eq!(room_needed(&TEST, true, d.path()), 70 + 400 + 300 + 50 + 1000);
    }

    #[test]
    fn no_room_says_how_much_is_needed() {
        assert!(check_room(1_000_000_000, None).is_ok());
        assert!(check_room(1_000_000_000, Some(1_500_000_000)).is_ok());
        let e = check_room(1_000_000_000, Some(1_499_999_999)).unwrap_err();
        assert!(matches!(e, CatalogError::NoRoom { need: 1_500_000_000, .. }));
        assert_eq!(e.to_string(), "This needs about 1.5 GB free on the disk, and there is 1.4 GB.");
        assert_eq!(check_room(0, Some(100_000_000)).unwrap_err().to_string(), "This needs about 500 MB free on the disk, and there is 100 MB.");
    }

    #[test]
    fn disk_full_errors_are_recognized() {
        assert!(is_disk_full(&io::Error::from(io::ErrorKind::StorageFull)));
        assert!(is_disk_full(&io::Error::from_raw_os_error(112)));
        assert!(is_disk_full(&io::Error::from_raw_os_error(39)));
        assert!(!is_disk_full(&io::Error::from(io::ErrorKind::NotFound)));
        assert!(sql_full(&rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(13), None)));
        assert!(!sql_full(&rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(5), None)));
        assert!(!sql_full(&rusqlite::Error::QueryReturnedNoRows));
    }

    #[test]
    fn free_bytes_reads_the_disk() {
        if cfg!(windows) {
            assert!(free_bytes(&std::env::temp_dir()).is_some_and(|b| b > 0));
        }
    }
}
