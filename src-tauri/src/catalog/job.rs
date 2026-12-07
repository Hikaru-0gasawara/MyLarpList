//! Catalog jobs: download, read, index. One at a time, in a line, on a thread of their own.

use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

use chrono::{Duration, NaiveDateTime};
use rusqlite::InterruptHandle;

use super::build::{finish, Build, Ctx};
use super::fetch::{check_room, fetch_file, free_bytes, room_needed};
use super::{def, imdb, manami, openlibrary, CatalogDef, CatalogError, Catalogs, JobView, Step, CATALOGS};
use crate::net::Fetch;
use crate::settings::Settings;

fn local_now() -> NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// Downloads what is missing, builds the Catalog and swaps it in. A bad file is dropped so it is downloaded again; any other failure, or a stop, keeps the downloads.
/// `built` gets the handle that interrupts the build. `now` only stamps `built_at`.
pub fn run_job(
    catalogs: &Catalogs,
    f: &dyn Fetch,
    def: &'static CatalogDef,
    cast: bool,
    ctx: &Ctx,
    now: impl Fn() -> NaiveDateTime,
    built: &dyn Fn(InterruptHandle),
) -> Result<(), CatalogError> {
    let downloads = catalogs.downloads();
    check_room(room_needed(def, cast, &downloads), free_bytes(&downloads))?;
    let mut files = HashMap::new();
    for file in def.files.iter().filter(|x| cast || !x.cast) {
        let path = fetch_file(f, def, file, &downloads, ctx.stop, &|done, total| (ctx.progress)(Step::Download, done, total), SystemTime::now())?;
        files.insert(file.name, path);
    }

    let result = (|| {
        let build = Build::begin(&catalogs.dir, def.id)?;
        built(build.interrupt_handle());
        (ctx.progress)(Step::Read, 0, None);
        match def.id {
            "imdb" => imdb::import(&build, &files, cast, ctx)?,
            "openlibrary" => openlibrary::import(&build, &files, ctx)?,
            _ => manami::import(&build, &files, ctx)?,
        }
        (ctx.progress)(Step::Index, 0, None);
        // An interrupt during the index rebuild is a stop, not a write error.
        finish(build, catalogs, &[("cast", if cast { "1" } else { "0" })], now()).map_err(|e| ctx.fail(e))
    })();
    match &result {
        Ok(()) => def.files.iter().for_each(|f| drop(std::fs::remove_file(downloads.join(f.name)))),
        Err(CatalogError::BadFile(name)) => drop(std::fs::remove_file(downloads.join(name))),
        Err(_) => {}
    }
    result
}

/// Downloaded `built_at` ago: due when the Catalog's period is over. A Catalog with no period is never due.
pub fn is_due(def: &CatalogDef, built_at: NaiveDateTime, now: NaiveDateTime) -> bool {
    def.refresh_days.is_some_and(|d| now - built_at >= Duration::days(d))
}

struct Queued {
    def: &'static CatalogDef,
    cast: bool,
    f: Arc<dyn Fetch>,
}

struct Running {
    id: &'static str,
    step: Step,
    done: u64,
    total: Option<u64>,
    stop: Arc<AtomicBool>,
    interrupt: Option<InterruptHandle>,
    stopping: bool,
}

#[derive(Default)]
pub(super) struct Jobs {
    queue: VecDeque<Queued>,
    running: Option<Running>,
    /// How each Catalog's last job ended, until its next one starts. A stop is not a problem.
    pub(super) problems: HashMap<&'static str, String>,
    thread: bool,
}

impl Jobs {
    pub(super) fn busy(&self, id: &str) -> bool {
        self.running.as_ref().is_some_and(|r| r.id == id) || self.queue.iter().any(|q| q.def.id == id)
    }

    pub(super) fn view(&self, id: &str) -> Option<JobView> {
        match &self.running {
            Some(r) if r.id == id => Some(JobView { step: if r.stopping { Step::Stopping } else { r.step }, done: r.done, total: r.total }),
            _ if self.queue.iter().any(|q| q.def.id == id) => Some(JobView { step: Step::Waiting, done: 0, total: None }),
            _ => None,
        }
    }
}

impl Catalogs {
    /// Queues the Catalog of Source `id`. The room is checked now, so the answer comes at once.
    pub fn start(self: &Arc<Self>, f: Arc<dyn Fetch>, id: &str, cast: bool) -> Result<(), CatalogError> {
        match def(id) {
            Some(def) => self.start_def(f, def, cast),
            None => Ok(()),
        }
    }

    fn start_def(self: &Arc<Self>, f: Arc<dyn Fetch>, def: &'static CatalogDef, cast: bool) -> Result<(), CatalogError> {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if jobs.busy(def.id) {
            return Err(CatalogError::Busy);
        }
        check_room(room_needed(def, cast, &self.downloads()), free_bytes(&self.downloads()))?;
        jobs.problems.remove(def.id);
        jobs.queue.push_back(Queued { def, cast, f });
        if !jobs.thread {
            let me = self.clone();
            if let Err(e) = std::thread::Builder::new().name("catalog-jobs".into()).spawn(move || me.work()) {
                jobs.queue.pop_back();
                return Err(CatalogError::Write(e.to_string()));
            }
            jobs.thread = true;
        }
        Ok(())
    }

    /// Leaves the line, or stops the running job: the screen shows `Stopping` until the thread is out.
    pub fn cancel(&self, id: &str) {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        jobs.queue.retain(|q| q.def.id != id);
        if let Some(r) = jobs.running.as_mut().filter(|r| r.id == id) {
            r.stopping = true;
            r.stop.store(true, Ordering::SeqCst);
            if let Some(h) = &r.interrupt {
                h.interrupt();
            }
        }
    }

    /// The downloaded Catalogs whose period is over, whose Source is on, while the refresh is on.
    pub fn due(&self, s: &Settings, now: NaiveDateTime) -> Vec<&'static CatalogDef> {
        if !s.catalog_refresh {
            return vec![];
        }
        CATALOGS.iter().filter(|d| !s.sources_off.iter().any(|o| o == d.id) && self.installed(d.id).is_some_and(|i| is_due(d, i.built_at, now))).collect()
    }

    /// The refresh at open. The 1.1 GB cast is only renewed when it is there and still wanted: it is never downloaded unasked.
    pub fn refresh(self: &Arc<Self>, f: &Arc<dyn Fetch>, s: &Settings, now: NaiveDateTime) {
        for d in self.due(s, now) {
            let cast = s.imdb_cast && self.installed(d.id).is_some_and(|i| i.cast);
            let _ = self.start_def(f.clone(), d, cast);
        }
    }

    /// The thread of the jobs: runs the line, then goes away until the next start.
    fn work(self: Arc<Self>) {
        loop {
            let (q, stop) = {
                let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
                let Some(q) = jobs.queue.pop_front() else {
                    jobs.thread = false;
                    return;
                };
                let stop = Arc::new(AtomicBool::new(false));
                jobs.running = Some(Running { id: q.def.id, step: Step::Download, done: 0, total: None, stop: stop.clone(), interrupt: None, stopping: false });
                (q, stop)
            };
            let progress = |step, done, total| {
                if let Some(r) = self.jobs.lock().unwrap_or_else(|e| e.into_inner()).running.as_mut() {
                    (r.step, r.done, r.total) = (step, done, total);
                }
            };
            let built = |h| {
                if let Some(r) = self.jobs.lock().unwrap_or_else(|e| e.into_inner()).running.as_mut() {
                    r.interrupt = Some(h);
                }
            };
            let ctx = Ctx { stop: &stop, progress: &progress };
            let result = catch_unwind(AssertUnwindSafe(|| run_job(&self, q.f.as_ref(), q.def, q.cast, &ctx, local_now, &built)));
            let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            jobs.running = None;
            match result {
                Ok(Ok(()) | Err(CatalogError::Stopped)) => {}
                Ok(Err(e)) => drop(jobs.problems.insert(q.def.id, e.to_string())),
                Err(_) => drop(jobs.problems.insert(q.def.id, "The Catalog could not be built.".into())),
            }
        }
    }
}

/// A fetch that holds every `stream` call until released, for the tests of the line.
#[cfg(test)]
pub struct Gated {
    inner: crate::net::Recorded,
    open: AtomicBool,
    entered: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl Gated {
    pub fn new(inner: crate::net::Recorded) -> Arc<Gated> {
        Arc::new(Gated { inner, open: AtomicBool::new(false), entered: Default::default() })
    }

    pub fn release(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    pub fn entered(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }

    pub fn streamed(&self) -> Vec<(String, u64, Option<String>)> {
        self.inner.streamed()
    }
}

#[cfg(test)]
impl Fetch for Gated {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<crate::net::Reply, crate::net::NetError> {
        self.inner.get(url, headers)
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<crate::net::Reply, crate::net::NetError> {
        self.inner.post_json(url, headers, body)
    }

    fn stream(&self, url: &str, hosts: &[&str], from: u64, tag: Option<&str>) -> Result<crate::net::Opened, crate::net::NetError> {
        self.entered.fetch_add(1, Ordering::SeqCst);
        wait_for(|| self.open.load(Ordering::SeqCst));
        self.inner.stream(url, hosts, from, tag)
    }
}

/// Polls for up to ten seconds.
#[cfg(test)]
pub fn wait_for(cond: impl Fn() -> bool) {
    for _ in 0..2000 {
        if cond() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("waited too long");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{FileDef, Installed};
    use crate::net::{Recorded, Served};
    use crate::works::MediaType::{Movie, Series};
    use chrono::NaiveDate;
    use rusqlite::Connection;

    const BASICS: &str = "title.basics.tsv.gz";
    const RATINGS: &str = "title.ratings.tsv.gz";
    const EPISODE: &str = "title.episode.tsv.gz";
    const SMALL: u64 = 1000;

    /// The IMDb files with sizes small enough that the disk of the test machine always has room.
    static TINY: CatalogDef = CatalogDef {
        id: "imdb",
        types: &[Movie, Series],
        files: &[
            FileDef { name: BASICS, url: "https://datasets.imdbws.com/title.basics.tsv.gz", approx: SMALL, cap: 1 << 20, cast: false },
            FileDef { name: RATINGS, url: "https://datasets.imdbws.com/title.ratings.tsv.gz", approx: SMALL, cap: 1 << 20, cast: false },
            FileDef { name: EPISODE, url: "https://datasets.imdbws.com/title.episode.tsv.gz", approx: SMALL, cap: 1 << 20, cast: false },
        ],
        hosts: &["datasets.imdbws.com"],
        refresh_days: Some(7),
        built_approx: SMALL,
        cast_built_approx: 0,
        scratch_approx: 0,
    };

    fn at(day: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn setup() -> (tempfile::TempDir, Arc<Catalogs>) {
        let d = tempfile::tempdir().unwrap();
        let c = Arc::new(Catalogs::new(d.path().join("catalogs")));
        (d, c)
    }

    fn fixture(def: &CatalogDef, name: &str) -> &'static str {
        Box::leak(format!("catalogs/{}/{}", def.id, name.trim_end_matches(".gz")).into_boxed_str())
    }

    /// Serves every file of `def` from its hand-written sample, gzipped on the spot when the name says so.
    fn serving_with(rec: Recorded, def: &CatalogDef) -> Recorded {
        def.files.iter().fold(rec, |r, f| r.serving(f.url, Served { file: fixture(def, f.name), gzip: f.name.ends_with(".gz"), ranges: true, tag: Some("t"), cuts: &[] }))
    }

    fn serving(def: &CatalogDef) -> Recorded {
        serving_with(Recorded::new(&[]), def)
    }

    fn run(c: &Catalogs, f: &dyn Fetch, def: &'static CatalogDef, cast: bool) -> Result<(), CatalogError> {
        run_watching(c, f, def, cast, &|_, _, _| {})
    }

    fn run_watching(c: &Catalogs, f: &dyn Fetch, def: &'static CatalogDef, cast: bool, progress: &dyn Fn(Step, u64, Option<u64>)) -> Result<(), CatalogError> {
        let stop = AtomicBool::new(false);
        run_job(c, f, def, cast, &Ctx { stop: &stop, progress }, || at(7), &|_| {})
    }

    fn count(c: &Catalogs, table: &str) -> i64 {
        Connection::open(c.path("imdb")).unwrap().query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    fn leftovers(c: &Catalogs) -> Vec<String> {
        std::fs::read_dir(c.downloads()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()
    }

    /// An installed Catalog, as far as `installed` can tell.
    fn install(c: &Catalogs, id: &str, built_at: NaiveDateTime, cast: bool) -> Installed {
        let _ = std::fs::remove_file(c.path(id));
        let conn = Connection::open(c.path(id)).unwrap();
        conn.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID").unwrap();
        conn.execute("INSERT INTO meta VALUES ('built_at', ?1), ('cast', ?2)", (built_at.format("%Y-%m-%d %H:%M:%S").to_string(), if cast { "1" } else { "0" })).unwrap();
        drop(conn);
        c.installed(id).unwrap()
    }

    #[test]
    fn a_job_downloads_builds_swaps_and_clears_its_downloads() {
        let (_d, c) = setup();
        run(&c, &serving(&TINY), &TINY, false).unwrap();
        let i = c.installed("imdb").unwrap();
        assert!(!i.cast && i.built_at == at(7));
        assert!(count(&c, "work") > 0 && count(&c, "work_text") > 0);
        assert!(leftovers(&c).is_empty(), "{:?}", leftovers(&c));
        assert!(!c.dir.join("imdb.next.db").exists() && !c.dir.join("imdb.scratch.db").exists());
    }

    #[test]
    fn a_bad_file_keeps_the_old_catalog_and_is_downloaded_again() {
        let (_d, c) = setup();
        run(&c, &serving(&TINY), &TINY, false).unwrap();
        let before = c.installed("imdb").unwrap().built_at;
        // The ratings URL serves a file that is not a ratings file.
        let bad = serving_with(Recorded::new(&[]), &TINY).serving(TINY.files[1].url, Served { file: fixture(&TINY, BASICS), gzip: true, ranges: true, tag: Some("t"), cuts: &[] });
        let e = run_job(&c, &bad, &TINY, false, &Ctx { stop: &AtomicBool::new(false), progress: &|_, _, _| {} }, || at(8), &|_| {}).unwrap_err();
        assert!(matches!(e, CatalogError::BadFile(RATINGS)), "{e}");
        assert_eq!(c.installed("imdb").unwrap().built_at, before);
        assert!(!c.dir.join("imdb.next.db").exists() && !c.dir.join("imdb.scratch.db").exists());
        let mut kept = leftovers(&c);
        kept.sort();
        assert_eq!(kept, [BASICS, EPISODE]);
        // The next run asks the site for the dropped file only.
        let good = serving(&TINY);
        run(&c, &good, &TINY, false).unwrap();
        assert_eq!(good.streamed().iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), [TINY.files[1].url]);
    }

    #[test]
    fn leftovers_of_a_closed_app_are_tidied_and_the_old_catalog_answers() {
        let (d, c) = setup();
        run(&c, &serving(&TINY), &TINY, false).unwrap();
        for n in ["imdb.next.db", "imdb.scratch.db", "imdb.next.db-journal"] {
            std::fs::write(c.dir.join(n), b"half").unwrap();
        }
        let reopened = Catalogs::new(d.path().join("catalogs"));
        reopened.tidy();
        assert!(!c.dir.join("imdb.next.db").exists() && !c.dir.join("imdb.scratch.db").exists() && !c.dir.join("imdb.next.db-journal").exists());
        assert_eq!(reopened.installed("imdb").unwrap().built_at, at(7));
    }

    #[test]
    fn a_second_start_of_the_same_catalog_is_busy() {
        let (_d, c) = setup();
        let g = Gated::new(serving(def("manami").unwrap()));
        c.start(g.clone(), "manami", false).unwrap();
        assert!(matches!(c.start(g.clone(), "manami", false), Err(CatalogError::Busy)));
        // Waiting or running, a Catalog with a job cannot be deleted.
        assert!(matches!(c.delete("manami"), Err(CatalogError::Busy)));
        g.release();
        wait_for(|| c.state(false)[2].job.is_none());
        assert!(c.installed("manami").is_some());
        c.delete("manami").unwrap();
    }

    #[test]
    fn jobs_run_one_at_a_time_and_wait_in_line() {
        let (_d, c) = setup();
        let g = Gated::new(serving_with(serving(&TINY), def("manami").unwrap()));
        c.start_def(g.clone(), &TINY, false).unwrap();
        c.start(g.clone(), "manami", false).unwrap();
        wait_for(|| g.entered() == 1);
        let s = c.state(false);
        assert_eq!(s[0].job.as_ref().unwrap().step, Step::Download);
        assert_eq!(s[2].job.as_ref().unwrap().step, Step::Waiting);
        assert_eq!(g.entered(), 1);
        g.release();
        wait_for(|| c.state(false).iter().all(|s| s.job.is_none()));
        assert!(c.installed("imdb").is_some() && c.installed("manami").is_some());
        assert!(c.state(false).iter().all(|s| s.problem.is_none()));
    }

    #[cfg(windows)]
    #[test]
    fn no_room_refuses_before_anything_is_downloaded() {
        let (_d, c) = setup();
        static HUGE: CatalogDef = CatalogDef { built_approx: u64::MAX / 4, ..TINY };
        let rec = Recorded::new(&[]);
        let e = run(&c, &rec, &HUGE, false).unwrap_err();
        assert!(matches!(e, CatalogError::NoRoom { .. }), "{e}");
        assert!(rec.streamed().is_empty() && leftovers(&c).is_empty());
    }

    #[test]
    fn only_downloaded_catalogs_past_their_period_are_due() {
        let (_d, c) = setup();
        let s = Settings::default();
        let ids = |c: &Catalogs| c.due(&s, at(30)).iter().map(|d| d.id).collect::<Vec<_>>();
        assert!(ids(&c).is_empty());
        install(&c, "imdb", at(30) - Duration::days(6), false);
        install(&c, "openlibrary", at(30) - Duration::days(29), false);
        install(&c, "manami", at(30) - Duration::days(900), false);
        assert!(ids(&c).is_empty());
        install(&c, "imdb", at(30) - Duration::days(7), false);
        install(&c, "openlibrary", at(30) - Duration::days(30), false);
        assert_eq!(ids(&c), ["imdb", "openlibrary"]);
    }

    #[test]
    fn refresh_off_or_source_off_starts_nothing() {
        let (_d, c) = setup();
        install(&c, "imdb", at(1), false);
        let rec: Arc<dyn Fetch> = Arc::new(Recorded::new(&[]));
        let mut off = Settings { catalog_refresh: false, ..Settings::default() };
        assert!(c.due(&off, at(30)).is_empty());
        off.catalog_refresh = true;
        off.sources_off = vec!["imdb".into()];
        assert!(c.due(&off, at(30)).is_empty());
        c.refresh(&rec, &off, at(30));
        assert!(c.state(false).iter().all(|s| s.job.is_none()));
    }

    #[test]
    fn the_refresh_keeps_the_cast_only_when_it_is_there_and_wanted() {
        let (_d, c) = setup();
        install(&c, "imdb", at(1), true);
        let g = Gated::new(serving(def("imdb").unwrap()));
        c.refresh(&(g.clone() as Arc<dyn Fetch>), &Settings { imdb_cast: false, ..Settings::default() }, at(30));
        wait_for(|| g.entered() == 1);
        g.release();
        wait_for(|| c.state(false).iter().all(|s| s.job.is_none()));
        assert_eq!(g.streamed().len(), 3, "no cast file was asked for");
        assert!(!c.installed("imdb").unwrap().cast);
    }

    #[test]
    fn cancel_stops_a_download_and_keeps_the_part() {
        let (_d, c) = setup();
        let rec = Recorded::new(&[]).serving(TINY.files[0].url, Served { file: fixture(&TINY, BASICS), gzip: true, ranges: true, tag: Some("t"), cuts: &[40] });
        let stop = AtomicBool::new(false);
        let progress = |_: Step, done: u64, _: Option<u64>| {
            if done >= 40 {
                stop.store(true, Ordering::SeqCst);
            }
        };
        let e = run_job(&c, &rec, &TINY, false, &Ctx { stop: &stop, progress: &progress }, || at(7), &|_| {}).unwrap_err();
        assert!(matches!(e, CatalogError::Stopped), "{e}");
        assert_eq!(std::fs::metadata(c.downloads().join(format!("{BASICS}.part"))).unwrap().len(), 40);
        assert!(c.installed("imdb").is_none());
    }

    #[test]
    fn cancel_during_import_drops_the_next_file() {
        let (_d, c) = setup();
        let stop = AtomicBool::new(false);
        // The read step starts: the person presses Stop.
        let progress = |step: Step, _: u64, _: Option<u64>| {
            if step == Step::Read {
                stop.store(true, Ordering::SeqCst);
            }
        };
        let e = run_job(&c, &serving(&TINY), &TINY, false, &Ctx { stop: &stop, progress: &progress }, || at(7), &|_| {}).unwrap_err();
        assert!(matches!(e, CatalogError::Stopped), "{e}");
        assert!(!c.dir.join("imdb.next.db").exists() && !c.dir.join("imdb.scratch.db").exists() && c.installed("imdb").is_none());
        assert_eq!(leftovers(&c).len(), 3, "the downloads stay for next time");
    }

    #[test]
    fn a_cancel_shows_stopping_then_ends_without_a_problem() {
        let (_d, c) = setup();
        let g = Gated::new(serving(def("manami").unwrap()));
        c.start(g.clone(), "manami", false).unwrap();
        wait_for(|| g.entered() == 1);
        c.cancel("manami");
        assert_eq!(c.state(false)[2].job.as_ref().unwrap().step, Step::Stopping);
        g.release();
        wait_for(|| c.state(false)[2].job.is_none());
        assert!(c.state(false)[2].problem.is_none() && c.installed("manami").is_none());
        // A cancel of a Catalog that waits only takes it out of the line.
        let g = Gated::new(serving_with(serving(&TINY), def("manami").unwrap()));
        c.start_def(g.clone(), &TINY, false).unwrap();
        c.start(g.clone(), "manami", false).unwrap();
        c.cancel("manami");
        assert!(c.state(false)[2].job.is_none());
        g.release();
        wait_for(|| c.state(false).iter().all(|s| s.job.is_none()));
    }
}
