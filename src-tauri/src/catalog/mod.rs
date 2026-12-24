//! Catalogs: downloaded copies of a Source's list of Works, kept in `<data>/catalogs/`. Never in a backup, an export or the list file.

pub mod build;
pub mod fetch;
pub mod imdb;
pub mod find;
pub mod job;
pub mod manami;
pub mod openlibrary;
pub mod podcastindex;
pub mod tar;
pub mod vndb;

use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use chrono::NaiveDateTime;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::net::NetError;
use crate::sources::SOURCES;
use crate::works::MediaType::{self, *};

/// Same format as the other stamps of the app.
const STAMP: &str = "%Y-%m-%d %H:%M:%S";
const MB: u64 = 1_000_000;
const GB: u64 = 1_000 * MB;
/// The files of a build that did not finish, after the id: the new Catalog, its scratch tables, and what a download was unpacked to.
const HALF: [&str; 3] = ["next.db", "scratch.db", "unpacked.db"];
/// Kept free on top of what a Catalog needs.
pub const SLACK: u64 = 500 * MB;

pub struct FileDef {
    pub name: &'static str,
    pub url: &'static str,
    pub approx: u64,
    pub cap: u64,
    /// Only downloaded with the cast option.
    pub cast: bool,
}

pub struct CatalogDef {
    /// The id of its Source.
    pub id: &'static str,
    pub types: &'static [MediaType],
    /// In download order.
    pub files: &'static [FileDef],
    pub hosts: &'static [&'static str],
    pub refresh_days: Option<i64>,
    pub built_approx: u64,
    pub cast_built_approx: u64,
    pub scratch_approx: u64,
}

pub static CATALOGS: [CatalogDef; 5] = [
    CatalogDef {
        id: "imdb",
        types: &[Movie, Series],
        files: &[
            FileDef { name: "title.basics.tsv.gz", url: "https://datasets.imdbws.com/title.basics.tsv.gz", approx: 232 * MB, cap: GB, cast: false },
            FileDef { name: "title.ratings.tsv.gz", url: "https://datasets.imdbws.com/title.ratings.tsv.gz", approx: 9 * MB, cap: 100 * MB, cast: false },
            FileDef { name: "title.episode.tsv.gz", url: "https://datasets.imdbws.com/title.episode.tsv.gz", approx: 56 * MB, cap: 500 * MB, cast: false },
            FileDef { name: "title.akas.tsv.gz", url: "https://datasets.imdbws.com/title.akas.tsv.gz", approx: 528 * MB, cap: 2 * GB, cast: false },
            FileDef { name: "name.basics.tsv.gz", url: "https://datasets.imdbws.com/name.basics.tsv.gz", approx: 314 * MB, cap: 1_500 * MB, cast: true },
            FileDef { name: "title.principals.tsv.gz", url: "https://datasets.imdbws.com/title.principals.tsv.gz", approx: 794 * MB, cap: 3 * GB, cast: true },
        ],
        hosts: &["datasets.imdbws.com"],
        refresh_days: Some(7),
        built_approx: 330 * MB,
        cast_built_approx: 300 * MB,
        scratch_approx: GB,
    },
    CatalogDef {
        id: "openlibrary",
        types: &[Book],
        files: &[
            FileDef { name: "ol_dump_ratings_latest.txt.gz", url: "https://openlibrary.org/data/ol_dump_ratings_latest.txt.gz", approx: 5 * MB, cap: 100 * MB, cast: false },
            FileDef { name: "ol_dump_authors_latest.txt.gz", url: "https://openlibrary.org/data/ol_dump_authors_latest.txt.gz", approx: 500 * MB, cap: 2 * GB, cast: false },
            FileDef { name: "ol_dump_works_latest.txt.gz", url: "https://openlibrary.org/data/ol_dump_works_latest.txt.gz", approx: 2_900 * MB, cap: 8 * GB, cast: false },
        ],
        hosts: &["openlibrary.org", "archive.org", ".archive.org"],
        refresh_days: Some(30),
        built_approx: 4 * GB,
        cast_built_approx: 0,
        scratch_approx: GB,
    },
    CatalogDef {
        id: "manami",
        types: &[Anime],
        files: &[FileDef {
            name: "anime-offline-database.jsonl",
            url: "https://github.com/manami-project/anime-offline-database/releases/download/2026-27/anime-offline-database.jsonl",
            approx: 59_400_000,
            cap: 300 * MB,
            cast: false,
        }],
        hosts: &["github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"],
        refresh_days: None,
        built_approx: 40 * MB,
        cast_built_approx: 0,
        scratch_approx: 0,
    },
    // Only the visual novels among the games: see `order::plan_known`.
    CatalogDef {
        id: "vndb",
        types: &[Game],
        files: &[FileDef { name: "vndb-db-latest.tar.zst", url: "https://dl.vndb.org/dump/vndb-db-latest.tar.zst", approx: 196 * MB, cap: GB, cast: false }],
        hosts: &["dl.vndb.org"],
        refresh_days: Some(7),
        built_approx: 50 * MB,
        cast_built_approx: 0,
        scratch_approx: 250 * MB,
    },
    CatalogDef {
        id: "podcastindex",
        types: &[Podcast],
        files: &[FileDef { name: "podcastindex_feeds.db.tgz", url: "https://public.podcastindex.org/podcastindex_feeds.db.tgz", approx: 1_863 * MB, cap: 6 * GB, cast: false }],
        hosts: &["public.podcastindex.org"],
        refresh_days: Some(7),
        built_approx: GB,
        cast_built_approx: 0,
        // Its database, unpacked.
        scratch_approx: 5_300 * MB,
    },
];

pub fn def(id: &str) -> Option<&'static CatalogDef> {
    CATALOGS.iter().find(|c| c.id == id)
}

pub fn for_type(t: MediaType) -> Option<&'static CatalogDef> {
    CATALOGS.iter().find(|c| c.types.contains(&t))
}

fn size_with(bytes: u64, round: fn(u64, u64) -> u64) -> String {
    let mb = round(bytes, MB);
    if mb < 1000 {
        format!("{mb} MB")
    } else {
        format!("{:.1} GB", round(bytes, GB / 10) as f64 / 10.0)
    }
}

/// "59 MB" under a gigabyte, "1.3 GB" from 999.5 MB up.
pub fn size_text(bytes: u64) -> String {
    size_with(bytes, |b, d| (b + d / 2) / d)
}

/// For what is needed: never less than the truth.
fn size_up(bytes: u64) -> String {
    size_with(bytes, |b, d| b.div_ceil(d))
}

/// For what is there: never more than the truth.
fn size_down(bytes: u64) -> String {
    size_with(bytes, |b, d| b / d)
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("This needs about {} free on the disk, and there is {}.", size_up(*.need), size_down(*.free))]
    NoRoom { need: u64, free: u64 },
    #[error("The disk filled up, so the Catalog was not changed. What was downloaded is kept; free some space and try again.")]
    DiskFull,
    #[error("{0} did not answer. What arrived is kept, and the next try picks up from there.")]
    Net(&'static str, NetError),
    #[error("{0} does not let a download resume, and the file did not arrive in one go.")]
    NoResume(&'static str),
    #[error("{0} sent the download somewhere the app does not trust, so it stopped.")]
    Refused(&'static str),
    #[error("{0} is far bigger than expected, so it was not kept.")]
    TooBig(&'static str),
    #[error("{0} did not read as expected, so the Catalog was not changed. It will be downloaded again next time.")]
    BadFile(&'static str),
    #[error("Stopped. What arrived is kept for next time.")]
    Stopped,
    #[error("That Catalog is already being downloaded.")]
    Busy,
    #[error("Turn {0} on first.")]
    Off(&'static str),
    #[error("The {0} Catalog could not be read. Download it again in Settings › Sources.")]
    Unreadable(&'static str),
    #[error("The Catalog could not be written: {0}")]
    Write(String),
}

#[derive(Serialize, Debug)]
pub struct Installed {
    pub bytes: u64,
    pub built_at: NaiveDateTime,
    pub cast: bool,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Waiting,
    Download,
    Read,
    Index,
    Stopping,
}

#[derive(Serialize, Debug)]
pub struct JobView {
    pub step: Step,
    /// Of the current file of the current step.
    pub done: u64,
    pub total: Option<u64>,
}

#[derive(Serialize, Debug)]
pub struct CatalogState {
    pub id: &'static str,
    pub installed: Option<Installed>,
    /// What a Download would use of what is on disk, for the cast option as it is now.
    pub partial_bytes: u64,
    /// Any file of this Catalog is on disk, of any age or cast choice, so the card can offer Delete.
    pub on_disk: bool,
    pub download_bytes: u64,
    pub need_bytes: u64,
    pub job: Option<JobView>,
    pub problem: Option<String>,
    pub refresh_days: Option<i64>,
}

/// Where each Catalog's files are, and in what state.
pub struct Catalogs {
    dir: PathBuf,
    /// Readers hold it while a Catalog file is open; swapping or deleting one takes it for writing.
    files: RwLock<()>,
    jobs: Mutex<job::Jobs>,
}

fn ignore_missing(r: std::io::Result<()>) -> Result<(), CatalogError> {
    match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(CatalogError::Write(e.to_string())),
        _ => Ok(()),
    }
}

/// Tries every one of these files, and says the first that would not go.
fn remove_all(files: impl Iterator<Item = PathBuf>) -> Result<(), CatalogError> {
    files.map(|f| ignore_missing(std::fs::remove_file(f))).fold(Ok(()), Result::and)
}

impl Catalogs {
    /// Makes no folder: a list that could not be opened must leave the data folder as it was.
    /// The downloads folder is made when a Catalog is first downloaded (`make_downloads`).
    pub fn new(dir: PathBuf) -> Catalogs {
        Catalogs { dir, files: RwLock::new(()), jobs: Mutex::new(job::Jobs::default()) }
    }

    pub fn downloads(&self) -> PathBuf {
        self.dir.join("downloads")
    }

    /// The downloads folder, made if it is not there yet.
    pub(crate) fn make_downloads(&self) -> Result<PathBuf, CatalogError> {
        let dir = self.downloads();
        std::fs::create_dir_all(&dir).map_err(|e| CatalogError::Write(e.to_string()))?;
        Ok(dir)
    }

    /// Removes the files of builds that did not finish. Downloads stay.
    pub fn tidy(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let half = HALF.iter().any(|s| name.ends_with(&format!(".{s}")) || name.ends_with(&format!(".{s}-journal")));
            if half {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    pub fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.db"))
    }

    pub fn installed(&self, id: &str) -> Option<Installed> {
        let _read = self.files.read().unwrap_or_else(|e| e.into_inner());
        let path = self.path(id);
        let bytes = std::fs::metadata(&path).ok()?.len();
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        let meta = |key: &str| conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get::<_, String>(0)).ok();
        // A Catalog built for another schema cannot be searched: it reads as not downloaded, so the card offers it again.
        if meta("schema").as_deref() != Some(build::VERSION) {
            return None;
        }
        let built_at = NaiveDateTime::parse_from_str(&meta("built_at")?, STAMP).ok()?;
        Some(Installed { bytes, built_at, cast: meta("cast")? == "1" })
    }

    /// Removes the Catalog, its downloads and its half-built pieces. A Catalog with a job waiting or running is `Busy`.
    pub fn delete(&self, id: &str) -> Result<(), CatalogError> {
        let Some(def) = def(id) else { return Ok(()) };
        // The write lock first: waiting for a long search must not hold the jobs mutex. Then the jobs mutex to the end, so a job cannot be queued halfway through.
        let _write = self.files.write().unwrap_or_else(|e| e.into_inner());
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if jobs.busy(id) {
            return Err(CatalogError::Busy);
        }
        jobs.problems.remove(id);
        let built = remove_all(std::iter::once("db").chain(HALF).flat_map(|s| [format!("{id}.{s}"), format!("{id}.{s}-journal")]).map(|name| self.dir.join(name)));
        def.files.iter().map(|f| self.clear_download(f, true)).fold(built, Result::and)
    }

    /// Removes the part of a download and its validator, and the finished file when `whole`.
    pub(super) fn clear_download(&self, f: &FileDef, whole: bool) -> Result<(), CatalogError> {
        let names = [format!("{}.part", f.name), format!("{}.part.tag", f.name)].into_iter().chain(whole.then(|| f.name.to_string()));
        remove_all(names.map(|name| self.downloads().join(name)))
    }

    fn on_disk(&self, def: &CatalogDef) -> bool {
        let _read = self.files.read().unwrap_or_else(|e| e.into_inner());
        self.path(def.id).exists()
            || def.files.iter().any(|f| [f.name.to_string(), format!("{}.part", f.name), format!("{}.part.tag", f.name)].iter().any(|n| self.downloads().join(n).exists()))
    }

    pub fn state(&self, cast: bool) -> Vec<CatalogState> {
        let jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        let (views, problems): (Vec<_>, Vec<_>) = CATALOGS.iter().map(|d| (jobs.view(d.id), jobs.problems.get(d.id).cloned())).unzip();
        drop(jobs);
        CATALOGS
            .iter()
            .zip(views.into_iter().zip(problems))
            .map(|(def, (job, problem))| CatalogState {
                id: def.id,
                installed: self.installed(def.id),
                on_disk: self.on_disk(def),
                partial_bytes: fetch::kept(def, cast, &self.downloads()).map(|(_, bytes, _)| bytes).sum(),
                download_bytes: def.files.iter().filter(|f| cast || !f.cast).map(|f| f.approx).sum(),
                need_bytes: fetch::room_needed(def, cast, &self.downloads()) + SLACK,
                job,
                problem,
                refresh_days: def.refresh_days,
            })
            .collect()
    }
}

pub fn site_name(def: &CatalogDef) -> &'static str {
    SOURCES.iter().find(|s| s.id == def.id).map_or("The site", |s| s.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_belongs_to_a_source_of_its_types() {
        for c in &CATALOGS {
            let s = SOURCES.iter().find(|s| s.id == c.id).unwrap_or_else(|| panic!("{} is not a Source", c.id));
            assert_eq!(s.types, c.types, "{}", c.id);
            assert_eq!(for_type(c.types[0]).map(|d| d.id), Some(c.id));
        }
    }

    #[test]
    fn sizes_read_in_decimal_units() {
        assert_eq!(size_text(59_400_000), "59 MB");
        assert_eq!(size_text(1_340_000_000), "1.3 GB");
        assert_eq!(size_text(999_600_000), "1.0 GB");
        assert_eq!((size_up(999_100_000), size_down(999_900_000)), ("1.0 GB".to_string(), "999 MB".to_string()));
    }

    #[test]
    fn new_makes_no_folder() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("catalogs");
        let c = Catalogs::new(root.clone());
        c.tidy();
        assert!(c.state(false).iter().all(|s| !s.on_disk && s.installed.is_none() && s.partial_bytes == 0));
        c.delete("imdb").unwrap();
        assert!(!root.exists());
        assert!(c.make_downloads().unwrap().is_dir());
    }

    #[test]
    fn tidy_removes_half_built_files_and_keeps_downloads() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        let root = d.path().join("catalogs");
        for n in ["imdb.next.db", "imdb.next.db-journal", "imdb.scratch.db", "imdb.scratch.db-journal", "podcastindex.unpacked.db", "imdb.db", "downloads/title.basics.tsv.gz.part"] {
            std::fs::write(root.join(n), b"x").unwrap();
        }
        c.tidy();
        assert!(!root.join("imdb.next.db").exists() && !root.join("imdb.next.db-journal").exists());
        assert!(!root.join("imdb.scratch.db").exists() && !root.join("imdb.scratch.db-journal").exists());
        assert!(!root.join("podcastindex.unpacked.db").exists());
        assert!(root.join("imdb.db").exists() && root.join("downloads/title.basics.tsv.gz.part").exists());
    }

    #[test]
    fn delete_frees_the_catalog_and_its_downloads() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        let root = d.path().join("catalogs");
        for n in ["imdb.db", "imdb.next.db", "manami.db", "downloads/title.basics.tsv.gz", "downloads/title.ratings.tsv.gz.part", "downloads/title.ratings.tsv.gz.part.tag", "downloads/anime-offline-database.jsonl"] {
            std::fs::write(root.join(n), b"x").unwrap();
        }
        c.delete("imdb").unwrap();
        for n in ["imdb.db", "imdb.next.db", "downloads/title.basics.tsv.gz", "downloads/title.ratings.tsv.gz.part", "downloads/title.ratings.tsv.gz.part.tag"] {
            assert!(!root.join(n).exists(), "{n}");
        }
        assert!(root.join("manami.db").exists() && root.join("downloads/anime-offline-database.jsonl").exists());
        c.delete("imdb").unwrap();
    }

    #[test]
    fn installed_reads_meta_and_state_lists_every_catalog() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        assert!(c.installed("imdb").is_none());
        let conn = Connection::open(c.path("imdb")).unwrap();
        conn.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID; INSERT INTO meta VALUES ('built_at', '2026-12-07 10:30:00'), ('cast', '1')").unwrap();
        assert!(c.installed("imdb").is_none(), "a Catalog with no schema is not used");
        conn.execute("INSERT INTO meta VALUES ('schema', ?1)", [build::VERSION]).unwrap();
        let i = c.installed("imdb").unwrap();
        assert!(i.cast && i.bytes > 0 && i.built_at.to_string() == "2026-12-07 10:30:00");
        conn.execute("UPDATE meta SET value = 'other' WHERE key = 'schema'", []).unwrap();
        drop(conn);
        assert!(c.installed("imdb").is_none(), "a Catalog of another schema is not used");
        std::fs::write(c.path("manami"), b"not sqlite").unwrap();
        assert!(c.installed("manami").is_none());
        let s = c.state(false);
        assert_eq!(s.iter().map(|s| s.id).collect::<Vec<_>>(), ["imdb", "openlibrary", "manami", "vndb", "podcastindex"]);
        assert_eq!(s[0].download_bytes, (232 + 9 + 56 + 528) * MB);
        assert_eq!(c.state(true)[0].download_bytes, (232 + 9 + 56 + 528 + 314 + 794) * MB);
    }

    #[test]
    fn on_disk_sees_an_old_schema_db_an_expired_download_and_cast_leftovers() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        assert!(c.state(false).iter().all(|s| !s.on_disk));
        // An old-schema file.
        std::fs::write(c.path("manami"), b"not sqlite").unwrap();
        // A finished download past its period.
        std::fs::write(c.make_downloads().unwrap().join("title.basics.tsv.gz"), b"x").unwrap();
        fetch::age_file(&c.downloads().join("title.basics.tsv.gz"), 40);
        // Cast leftovers with cast unticked.
        std::fs::write(c.make_downloads().unwrap().join("title.principals.tsv.gz.part"), b"x").unwrap();
        std::fs::write(c.make_downloads().unwrap().join("title.principals.tsv.gz.part.tag"), b"x").unwrap();
        let s = c.state(false);
        assert!(s[2].on_disk && s[2].installed.is_none(), "old db");
        assert!(s[0].on_disk && s[0].installed.is_none() && s[0].partial_bytes == 0, "expired download and cast part");
        std::fs::remove_file(c.downloads().join("title.basics.tsv.gz")).unwrap();
        assert!(c.state(false)[0].on_disk, "cast leftovers alone");
        c.delete("imdb").unwrap();
        assert!(!c.state(false)[0].on_disk);
    }

    #[test]
    fn partial_bytes_counts_only_what_a_download_of_this_choice_would_use() {
        let d = tempfile::tempdir().unwrap();
        let c = Catalogs::new(d.path().join("catalogs"));
        c.make_downloads().unwrap();
        for (n, len) in [("title.basics.tsv.gz", 5), ("title.ratings.tsv.gz.part", 3), ("name.basics.tsv.gz", 7), ("title.principals.tsv.gz.part", 11)] {
            std::fs::write(c.make_downloads().unwrap().join(n), vec![0u8; len]).unwrap();
        }
        assert_eq!(c.state(false)[0].partial_bytes, 5 + 3, "the cast files are not this choice");
        assert_eq!(c.state(true)[0].partial_bytes, 5 + 3 + 7 + 11);
        fetch::age_file(&c.downloads().join("title.basics.tsv.gz"), 8);
        assert_eq!(c.state(false)[0].partial_bytes, 3, "a finished file past the period is downloaded again");
    }
}
