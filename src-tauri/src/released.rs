//! What comes out from one day to another, or in a season, also of works that are not in the list: asked once a day, kept in files beside those of Discover, one for each Source and stretch (see `sources::dated`).
//! The days of the works in the list are another matter, of `calendar`.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration as Time;

use chrono::{Days, Duration, NaiveDate, NaiveDateTime};
use rusqlite::Connection;
use serde::Serialize;

use crate::discover::{artists, each_artist, keep, kept, kept_for, shown, Kept, KEPT_DAYS};
use crate::net::{Fetch, NetError};
use crate::settings::Settings;
use crate::sources::dated::{giving, Asking, Dated, Out, Span};
use crate::sources::order::{self, Asked};
use crate::sources::text::same_name;
use crate::sources::SourceError;
use crate::topics;
use crate::vault::Vault;
use crate::works::{self, MediaType};

/// The most of one type in a month, besides what the person has: the best known.
const A_MONTH: usize = 60;
/// What was ahead is kept this long after its day, in days, as its Source does not look back.
const PAST: i64 = 62;

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Released {
    /// When the Sources were asked, the oldest of them. `None`: never, or nobody could be.
    pub asked_at: Option<NaiveDateTime>,
    pub out: Vec<Out>,
    pub problem: Option<String>,
}

/// The file of what a Source said of a span. In another country, or with adult works, it says something else.
fn name(source: &str, span: Span, settings: &Settings) -> String {
    let country = if matches!(span, Span::Month(_)) { format!("-{}", settings.watch_country) } else { String::new() };
    format!("{}-{source}{country}{}", span.key(), if settings.show_adult { "-adult" } else { "" })
}

/// Whether it does not have to be asked again: it is from today, or from after its days went by.
fn fresh(kept: &Kept<Vec<Out>>, span: Span, now: NaiveDateTime) -> bool {
    kept.fresh(now) || span.days(now.date()).1.checked_add_days(Days::new(7)).is_some_and(|d| d < kept.asked_at.date())
}

/// What two Sources write alike. A title made only of signs has no letters to compare.
fn alike(title: &str) -> String {
    let name = same_name(title);
    if name.is_empty() { title.trim().to_lowercase() } else { name }
}

/// Where the list has a work of the type by this title, or, of music, by this artist: many albums have the same title.
fn mine(conn: &Connection, t: MediaType) -> rusqlite::Result<impl Fn(&Out) -> bool> {
    let titles: Vec<(String, Option<String>)> = conn
        .prepare("SELECT title, original_title FROM work WHERE (media_type = ?1 OR anime_film AND ?1 IN ('movie', 'anime')) AND status <> 'dropped'")?
        .query_map([works::to_text(&t)], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let titles: HashSet<String> = titles.into_iter().flat_map(|(a, b)| [Some(a), b]).flatten().map(|name| alike(&name)).collect();
    let artists = if t == MediaType::Music { artists(conn)? } else { HashSet::new() };
    Ok(move |o: &Out| if t == MediaType::Music { each_artist(&o.found.creator).any(|a| artists.contains(&a)) } else { titles.contains(&alike(&o.found.title)) })
}

/// Says of each thing whether it comes for the first time in a stretch: the same one may be in two spans, or be told by two Sources. Two of one Source by the same name are two things.
fn once() -> impl FnMut(&Out, &str) -> bool {
    let (mut codes, mut names) = (HashSet::new(), HashMap::<_, String>::new());
    move |o, stretch| {
        let name = (alike(&o.found.title), o.part.clone(), stretch.to_string());
        if names.get(&name).is_some_and(|by| *by != o.found.source) || !codes.insert((o.found.source.clone(), o.found.code.clone(), o.part.clone(), stretch.to_string())) {
            return false;
        }
        names.entry(name).or_insert_with(|| o.found.source.clone());
        true
    }
}

/// What is kept of these spans, the best known first, each thing once.
/// `within`: only what comes out in these days, and the best known of each month. Without it, all: the list of a season.
pub fn read(conn: &Connection, data_dir: &Path, settings: &Settings, anime_on: bool, t: MediaType, spans: &[Span], within: Option<(NaiveDate, NaiveDate)>, now: NaiveDateTime) -> rusqlite::Result<Released> {
    let of = |source: &str| -> Vec<Kept<Vec<Out>>> { spans.iter().filter(|span| giving(source, t, **span).is_some()).filter_map(|span| kept(data_dir, &name(source, *span, settings), t, now)).collect() };
    let mut by_source: Vec<Vec<Kept<Vec<Out>>>> = order::in_order(settings, t).into_iter().filter(|d| !settings.sources_off.iter().any(|off| off == d.id)).map(|d| of(d.id)).collect();
    if t == MediaType::Anime {
        // Two Sources write most titles in two ways, so only one speaks: the one that said the most of these spans, or the last that answered, as the key of the other may be gone.
        by_source = by_source.into_iter().rev().max_by_key(|files| (files.len(), files.iter().map(|k| k.asked_at).max())).into_iter().collect();
    }
    let files: Vec<Kept<Vec<Out>>> = by_source.into_iter().flatten().collect();
    let asked_at = files.iter().map(|k| k.asked_at).min();
    // One after the other from each list, so that no Source buries another.
    let mut all: Vec<(usize, Out)> = files.into_iter().flat_map(|k| k.lists.into_iter().enumerate()).filter(|(_, o)| shown(&o.found, settings, anime_on)).collect();
    all.sort_by_key(|(place, _)| *place);
    // Of a movie with a day here, the first one abroad says nothing.
    let here: HashSet<String> = all.iter().filter(|(_, o)| o.kind == "work").map(|(_, o)| o.found.code.clone()).collect();
    let (mine, mut months) = (mine(conn, t)?, HashMap::<String, usize>::new());
    let (mut of_month, mut on_screen) = (once(), once());
    let mut out = vec![];
    for (_, o) in all {
        if o.kind == "abroad" && here.contains(&o.found.code) {
            continue;
        }
        if let Some((from, to)) = within {
            // The best known of the whole month, whatever days of it are on the screen: a day has the same things in every view.
            let month = o.found.on.as_deref().and_then(|d| d.get(..7)).unwrap_or_default().to_string();
            let mine = mine(&o);
            if (o.little_known && !mine) || !of_month(&o, &month) {
                continue;
            }
            let count = months.entry(month).or_default();
            *count += usize::from(!mine);
            let day = o.found.on.as_deref().and_then(|d| d.parse::<NaiveDate>().ok());
            if (!mine && *count > A_MONTH) || (o.airs.is_none() && !day.is_some_and(|d| from <= d && d <= to)) {
                continue;
            }
        }
        if on_screen(&o, "") {
            out.push(o);
        }
    }
    Ok(Released { asked_at, out, problem: None })
}

/// One Source to ask for one span. Holds its key: never serialized.
pub struct Job {
    span: Span,
    asked: Asked,
    dated: Dated,
}

/// Who to ask of each span: every ready Source whose answer is not fresh, or all of them with `again`. Of anime only the first one that is ready speaks (see `read`). Every call is counted.
pub fn plan(conn: &Connection, vault: &dyn Vault, data_dir: &Path, settings: &Settings, t: MediaType, spans: &[Span], again: bool, now: NaiveDateTime) -> Result<Vec<Job>, SourceError> {
    let mut jobs = vec![];
    for &span in spans {
        let told = |id: &str| !again && kept(data_dir, &name(id, span, settings), t, now).is_some_and(|k| fresh(&k, span, now));
        for asked in order::every_ready(conn, vault, settings, t, now.date(), |id| giving(id, t, span).is_some(), told, if t == MediaType::Anime { 1 } else { usize::MAX })? {
            jobs.extend(giving(asked.source(), t, span).map(|dated| Job { span, asked, dated }));
        }
    }
    Ok(jobs)
}

type Answer = (Job, Result<Vec<Out>, NetError>);

/// All the calls, at the same time: those to one site still wait their turn there. Needs no lock, and never runs on the async thread.
pub fn run(f: &dyn Fetch, settings: &Settings, t: MediaType, today: NaiveDate, jobs: Vec<Job>) -> Vec<Answer> {
    let one = |job: Job| {
        let answer = (job.dated)(f, job.asked.key(), t, &Asking { span: job.span, today, country: &settings.watch_country, adult: settings.show_adult });
        (job, answer)
    };
    std::thread::scope(|scope| {
        let calls: Vec<_> = jobs.into_iter().map(|job| scope.spawn(|| one(job))).collect();
        calls.into_iter().filter_map(|call| call.join().ok()).collect()
    })
}

/// Keeps what came, and says the first thing that went wrong. Of a Source that did not answer, what it had said before stays, and the next opening asks again.
pub fn finish(conn: &Connection, data_dir: &Path, settings: &Settings, t: MediaType, answers: Vec<Answer>, now: NaiveDateTime) -> Result<Option<String>, SourceError> {
    let mut problem = None;
    let (today, since) = (now.date().to_string(), (now.date() - Duration::days(PAST)).to_string());
    for (job, answer) in answers {
        let mut out = match answer {
            Ok(out) => out,
            Err(e) => {
                match order::asked_failure(conn, &job.asked, e, now) {
                    e @ SourceError::Sql(_) => return Err(e),
                    e => problem.get_or_insert(e.to_string()),
                };
                continue;
            }
        };
        let name = name(job.asked.source(), job.span, settings);
        if job.span == Span::Ahead {
            // Its day went by, or is this one, which may be over where the Source is. Unless it was put off: then the Source says it again, with another day.
            let went_by = |o: &Out| o.found.on.as_ref().is_some_and(|on| *on <= today && *on >= since);
            let old: Kept<Vec<Out>> = kept_for(data_dir, &name, t, now, PAST).unwrap_or(Kept { asked_at: now, partial: false, lists: vec![] });
            for (place, o) in old.lists.into_iter().enumerate().filter(|(_, o)| went_by(o)) {
                if !out.iter().any(|n| (&n.found.code, &n.part) == (&o.found.code, &o.part)) {
                    out.insert(place.min(out.len()), o);
                }
            }
        }
        topics::known(conn, out.iter_mut().map(|o| &mut o.found))?;
        keep(data_dir, &name, t, Kept { asked_at: now, partial: false, lists: &out });
    }
    clean(data_dir);
    Ok(problem)
}

/// Removes the files that are too old to be shown: each month and season has its own of each Source, so they would pile up.
fn clean(data_dir: &Path) {
    let old = |e: &std::fs::DirEntry, days: i64| e.metadata().and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > Time::from_secs(Duration::days(days).num_seconds() as u64));
    for file in std::fs::read_dir(data_dir.join("discover")).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if [("month-", KEPT_DAYS), ("season-", KEPT_DAYS), ("ahead-", PAST)].iter().any(|(span, days)| name.starts_with(span) && old(&file, *days)) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::Found;
    use crate::sources::count_call;
    use crate::vault::MemoryVault;
    use crate::works::MediaType::{Anime, Game, Manga, Movie, Music};

    fn at(when: &str) -> NaiveDateTime {
        when.parse().unwrap()
    }

    fn day(d: &str) -> NaiveDate {
        d.parse().unwrap()
    }

    fn out(source: &str, t: MediaType, title: &str, on: &str) -> Out {
        let found = Found { source: source.into(), code: title.into(), media_type: t, title: title.into(), year: None, creator: String::new(), thumb: None, adult: false, anime_like: false, topics: vec![], on: Some(on.into()).filter(|d: &String| !d.is_empty()) };
        Out::new(found, "work")
    }

    struct App {
        dir: tempfile::TempDir,
        conn: Connection,
        settings: Settings,
    }

    impl App {
        fn new() -> App {
            let dir = tempfile::tempdir().unwrap();
            App { conn: crate::db::open(dir.path()).unwrap(), settings: Settings::default(), dir }
        }

        /// The Sources that would be asked, with their spans.
        fn asks(&self, t: MediaType, spans: &[Span], now: &str) -> Vec<Job> {
            plan(&self.conn, &MemoryVault::default(), self.dir.path(), &self.settings, t, spans, false, at(now)).unwrap()
        }

        fn names(&self, t: MediaType, spans: &[Span], now: &str) -> Vec<String> {
            self.asks(t, spans, now).iter().map(|j| format!("{} {}", j.asked.source(), j.span.key())).collect()
        }

        /// Asks, and each Source answers with these.
        fn told(&self, t: MediaType, span: Span, now: &str, says: &[(&str, Result<Vec<Out>, NetError>)]) -> Option<String> {
            let answers = self.asks(t, &[span], now).into_iter().map(|job| {
                let answer = says.iter().find(|s| s.0 == job.asked.source()).map_or(Ok(vec![]), |s| match &s.1 {
                    Ok(all) => Ok(all.clone()),
                    Err(_) => Err(NetError::Status(500)),
                });
                (job, answer)
            });
            finish(&self.conn, self.dir.path(), &self.settings, t, answers.collect(), at(now)).unwrap()
        }

        fn shows(&self, t: MediaType, spans: &[Span], within: Option<(&str, &str)>, now: &str) -> Vec<String> {
            let all = read(&self.conn, self.dir.path(), &self.settings, true, t, spans, within.map(|(a, b)| (day(a), day(b))), at(now)).unwrap();
            all.out.into_iter().map(|o| format!("{} {}", o.found.source, o.found.title)).collect()
        }

        fn has(&self, t: MediaType, title: &str, creator: &str) {
            self.conn.execute("INSERT INTO work (media_type, title, creator, status, added_on, changed_at) VALUES (?1, ?2, ?3, 'planned', '2026-06-01', '2026-06-01 09:00:00')", rusqlite::params![works::to_text(&t), title, creator]).unwrap();
        }
    }

    const JANUARY: Option<(&str, &str)> = Some(("2027-01-01", "2027-01-31"));

    #[test]
    fn two_sources_say_a_game_once_and_one_that_fails_keeps_what_it_had_said() {
        let a = App::new();
        let january = Span::month(day("2027-01-10"));
        assert_eq!(a.names(Game, &[january], "2026-12-23T10:00:00"), ["steam month-2027-01", "vndb month-2027-01"]);
        let steam = |title: &str| out("steam", Game, title, "2027-01-20");
        let vndb = |title: &str| out("vndb", Game, title, "2027-01-21");
        assert_eq!(a.told(Game, january, "2026-12-23T10:00:00", &[("steam", Ok(vec![steam("One"), steam("Two")])), ("vndb", Ok(vec![vndb("Novel"), vndb("ONE")]))]), None);
        assert_eq!(a.shows(Game, &[january], JANUARY, "2026-12-23T10:00:00"), ["steam One", "vndb Novel", "steam Two"]);
        // Asked once a day.
        assert!(a.names(Game, &[january], "2026-12-24T09:59:00").is_empty());
        let problem = a.told(Game, january, "2026-12-24T10:00:00", &[("steam", Err(NetError::NoAnswer)), ("vndb", Ok(vec![]))]);
        assert!(problem.unwrap().contains("Steam"));
        assert_eq!(a.shows(Game, &[january], JANUARY, "2026-12-24T10:00:00"), ["steam One", "steam Two"]);
        assert_eq!(a.names(Game, &[january], "2026-12-24T10:01:00"), ["steam month-2027-01"], "only the one that did not answer is asked again");
        // Nobody answers: all stays.
        a.told(Game, january, "2026-12-24T10:02:00", &[("steam", Err(NetError::NoAnswer)), ("vndb", Err(NetError::NoAnswer))]);
        assert_eq!(a.shows(Game, &[january], JANUARY, "2026-12-24T10:02:00").len(), 2);
    }

    #[test]
    fn a_month_that_went_by_is_not_asked_every_day() {
        let a = App::new();
        let october = Span::month(day("2026-10-01"));
        a.told(Game, october, "2026-12-23T10:00:00", &[]);
        assert!(a.names(Game, &[october], "2027-01-10T10:00:00").is_empty());
        assert_eq!(a.names(Game, &[october], "2027-02-10T10:00:00").len(), 2, "after a month nothing is kept");
        let december = Span::month(day("2026-12-01"));
        a.told(Game, december, "2026-12-23T10:00:00", &[]);
        assert_eq!(a.names(Game, &[december], "2027-01-02T10:00:00").len(), 2, "it had not gone by yet");
    }

    #[test]
    fn only_the_best_known_of_a_month_come_besides_what_the_person_has() {
        let a = App::new();
        let january = Span::month(day("2027-01-01"));
        let many: Vec<Out> = (0..80).map(|n| out("steam", Game, &format!("Game {n}"), "2027-01-20")).collect();
        a.told(Game, january, "2026-12-23T10:00:00", &[("steam", Ok(many))]);
        a.has(Game, "Game 75", "");
        let shown = a.shows(Game, &[january], JANUARY, "2026-12-23T10:00:00");
        assert_eq!((shown.len(), shown.last().unwrap().as_str()), (A_MONTH + 1, "steam Game 75"));
        // A day has the same in every view, and the best known are those of the whole month.
        let one = |n: usize, d: usize| out("steam", Game, &format!("Game {n}"), &format!("2027-02-{d:02}"));
        let february = Span::month(day("2027-02-01"));
        a.told(Game, february, "2026-12-23T10:00:00", &[("steam", Ok((0..100).map(|n| one(n, 1 + n % 25)).collect()))]);
        let of = |from, to| read(&a.conn, a.dir.path(), &a.settings, true, Game, &[february], Some((day(from), day(to))), at("2026-12-23T10:00:00")).unwrap().out.into_iter().filter(|o| o.found.on.as_deref() == Some("2027-02-03")).collect::<Vec<_>>();
        assert_eq!((of("2027-02-01", "2027-02-28"), of("2027-02-03", "2027-02-04").len()), (of("2027-02-03", "2027-02-03"), 3));
        // Outside of the days asked for there is nothing.
        assert!(a.shows(Game, &[january], Some(("2027-01-10", "2027-01-19")), "2026-12-23T10:00:00").is_empty());
        assert_eq!(a.shows(Game, &[january], Some(("2027-01-10", "2027-01-20")), "2026-12-23T10:00:00").len(), A_MONTH + 1);
    }

    #[test]
    fn a_day_that_is_not_shown_does_not_hide_another_one() {
        let mut a = App::new();
        let (january, february) = (Span::month(day("2027-01-01")), Span::month(day("2027-02-01")));
        let now = "2026-12-23T10:00:00";
        a.told(Game, january, now, &[("vndb", Ok(vec![out("vndb", Game, "Saga", "2027-01-05"), out("vndb", Game, "Saga II", "2027-01-05")]))]);
        a.told(Game, february, now, &[("steam", Ok(vec![out("steam", Game, "Other", "2027-02-02"), out("steam", Game, "Saga", "2027-02-10")]))]);
        assert_eq!(a.shows(Game, &[january, february], Some(("2027-01-31", "2027-03-06")), now), ["steam Other", "steam Saga"]);
        // With both days on the screen it is said once.
        assert_eq!(a.shows(Game, &[january, february], Some(("2027-01-01", "2027-02-28")), now), ["steam Other", "vndb Saga", "vndb Saga II"]);
        // The first day abroad says nothing of a movie that has one here.
        let folder = a.dir.path();
        let abroad = Out { kind: "abroad".into(), ..out("tmdb", Movie, "Late", "2027-01-22") };
        keep(folder, "month-2027-01-tmdb-BR", Movie, Kept { asked_at: at(now), partial: false, lists: vec![abroad] });
        assert_eq!(a.shows(Movie, &[january], JANUARY, now), ["tmdb Late"]);
        keep(folder, "month-2027-02-tmdb-BR", Movie, Kept { asked_at: at(now), partial: false, lists: vec![out("tmdb", Movie, "Late", "2027-02-10")] });
        assert!(a.shows(Movie, &[january, february], JANUARY, now).is_empty());
        // In another country it is another answer, and it is not here yet.
        a.settings.watch_country = "US".into();
        assert!(a.shows(Movie, &[january], JANUARY, now).is_empty());
    }

    #[test]
    fn a_source_turned_off_no_longer_shows_and_one_turned_on_is_asked() {
        let mut a = App::new();
        let january = Span::month(day("2027-01-01"));
        let now = "2026-12-23T10:00:00";
        a.settings.sources_off = vec!["vndb".into()];
        a.told(Game, january, now, &[("steam", Ok(vec![out("steam", Game, "One", "2027-01-20")]))]);
        a.settings.sources_off = vec!["steam".into()];
        assert!(a.shows(Game, &[january], JANUARY, now).is_empty());
        assert_eq!(a.names(Game, &[january], now), ["vndb month-2027-01"]);
        // With adult works it is another answer.
        a.settings.sources_off = vec!["vndb".into()];
        assert!(a.names(Game, &[january], now).is_empty());
        a.settings.show_adult = true;
        assert_eq!(a.names(Game, &[january], now), ["steam month-2027-01"]);
    }

    #[test]
    fn an_album_few_people_know_is_only_for_who_has_the_artist() {
        let a = App::new();
        let january = Span::month(day("2027-01-01"));
        let by = |title: &str, creator: &str, little_known| Out { little_known, found: Found { creator: creator.into(), ..out("musicbrainz", Music, title, "2027-01-15").found }, ..out("", Music, "", "") };
        a.told(Music, january, "2026-12-23T10:00:00", &[("musicbrainz", Ok(vec![by("Known", "Somebody", false), by("Mine", "Lô Borges & Nobody", true), by("Other", "Nobody", true)]))]);
        a.has(Music, "An old one", "Lô Borges");
        assert_eq!(a.shows(Music, &[january], JANUARY, "2026-12-23T10:00:00"), ["musicbrainz Known", "musicbrainz Mine"]);
        // Two albums by one name are two, and one that nobody sees hides none.
        let home = |code: &str, creator: &str, little_known| { let o = by("Home", creator, little_known); Out { found: Found { code: code.into(), ..o.found }, ..o } };
        a.told(Music, january, "2026-12-25T10:00:00", &[("musicbrainz", Ok(vec![home("a", "Somebody", false), home("b", "Nobody", true), home("c", "Lô Borges", true)]))]);
        assert_eq!(a.shows(Music, &[january], JANUARY, "2026-12-25T10:00:00").len(), 2);
        // The title alone makes no album one of the list.
        a.has(Music, "Home", "Another");
        assert_eq!(a.shows(Music, &[january], JANUARY, "2026-12-25T10:00:00").len(), 2);
    }

    #[test]
    fn what_was_ahead_stays_after_its_day() {
        let a = App::new();
        let volume = |n: &str, on: &str| Out { part: Some(n.into()), ..out("mangabaka", Manga, "Blue Lock", on) };
        a.told(Manga, Span::Ahead, "2026-12-23T10:00:00", &[("mangabaka", Ok(vec![volume("38", "2026-12-24"), volume("39", "2027-01-12")]))]);
        // The one of the 24th went by, and the one of January got another day.
        a.told(Manga, Span::Ahead, "2026-12-26T10:00:00", &[("mangabaka", Ok(vec![volume("39", "2027-01-19")]))]);
        let all = read(&a.conn, a.dir.path(), &a.settings, true, Manga, &[Span::Ahead], Some((day("2026-12-01"), day("2027-01-31"))), at("2026-12-26T10:00:00")).unwrap();
        assert_eq!(all.out.iter().map(|o| (o.part.as_deref().unwrap(), o.found.on.as_deref().unwrap())).collect::<Vec<_>>(), [("38", "2026-12-24"), ("39", "2027-01-19")]);
        // It had been put off, and the app learns it only now.
        a.told(Manga, Span::Ahead, "2026-12-28T10:00:00", &[("mangabaka", Ok(vec![volume("39", "2027-01-19"), volume("38", "2027-01-14")]))]);
        let all = read(&a.conn, a.dir.path(), &a.settings, true, Manga, &[Span::Ahead], Some((day("2026-12-01"), day("2027-01-31"))), at("2026-12-28T10:00:00")).unwrap();
        assert_eq!(all.out.iter().map(|o| o.found.on.as_deref().unwrap()).collect::<Vec<_>>(), ["2027-01-19", "2027-01-14"]);
        // In the evening of the 14th it is the 15th where the Source is. And the next opening comes 40 days later.
        a.told(Manga, Span::Ahead, "2027-01-14T21:30:00", &[("mangabaka", Ok(vec![volume("39", "2027-01-19")]))]);
        a.told(Manga, Span::Ahead, "2027-02-23T10:00:00", &[]);
        let all = read(&a.conn, a.dir.path(), &a.settings, true, Manga, &[Span::Ahead], Some((day("2027-01-01"), day("2027-01-31"))), at("2027-02-23T10:00:00")).unwrap();
        assert_eq!(all.out.iter().map(|o| o.part.as_deref().unwrap()).collect::<Vec<_>>(), ["39", "38"]);
    }

    #[test]
    fn an_anime_of_the_week_comes_whatever_day_it_began_and_the_season_comes_whole() {
        let a = App::new();
        let fall = Span::season(day("2026-12-23"));
        assert_eq!(a.names(Anime, &[fall], "2026-12-23T10:00:00"), ["kitsu season-2026-fall"], "only the first Source that is ready");
        let weekly = Out { airs: Some("2026-10-04T00:30".into()), ..out("kitsu", Anime, "Weekly", "2026-10-04") };
        a.told(Anime, fall, "2026-12-23T10:00:00", &[("kitsu", Ok(vec![weekly, out("kitsu", Anime, "Movie", "2026-11-20"), out("kitsu", Anime, "No day", "")]))]);
        assert_eq!(a.shows(Anime, &[fall], JANUARY, "2026-12-23T10:00:00"), ["kitsu Weekly"]);
        assert_eq!(a.shows(Anime, &[fall], None, "2026-12-23T10:00:00").len(), 3);
        assert!(a.names(Anime, &[fall], "2026-12-23T11:00:00").is_empty(), "the next Source is not asked because the first one answered");
        // MyAnimeList comes first, but it answered yesterday and its key is gone since.
        keep(a.dir.path(), &name("myanimelist", fall, &a.settings), Anime, Kept { asked_at: at("2026-12-22T10:00:00"), partial: false, lists: vec![out("myanimelist", Anime, "Weekly", "2026-10-04")] });
        assert_eq!(a.shows(Anime, &[fall], None, "2026-12-23T10:00:00")[0], "kitsu Weekly");
    }

    #[test]
    fn nobody_is_asked_without_a_key_or_with_the_calls_of_the_day_spent() {
        let a = App::new();
        let january = Span::month(day("2027-01-01"));
        assert!(a.names(Movie, &[january], "2026-12-23T10:00:00").is_empty(), "TMDB needs a key");
        let all = read(&a.conn, a.dir.path(), &a.settings, true, Movie, &[january], None, at("2026-12-23T10:00:00")).unwrap();
        assert_eq!(all, Released::default());
        a.names(Game, &[january], "2026-12-23T10:00:00");
        let calls: i64 = a.conn.query_row("SELECT calls FROM source_status WHERE source = 'steam'", [], |r| r.get(0)).unwrap();
        assert_eq!(calls, 1);
        count_call(&a.conn, "steam", day("2026-12-23")).unwrap();
    }

    #[test]
    fn a_file_too_old_to_be_shown_is_removed_and_the_others_stay() {
        let a = App::new();
        let folder = a.dir.path().join("discover");
        a.told(Game, Span::month(day("2027-01-01")), "2026-12-23T10:00:00", &[]);
        for name in ["month-2020-01-steam-BR-game.json", "season-2020-fall-kitsu-anime.json", "queue.json"] {
            std::fs::write(folder.join(name), "{}").unwrap();
            let file = std::fs::File::options().write(true).open(folder.join(name)).unwrap();
            file.set_modified(std::time::SystemTime::now() - Time::from_secs(40 * 24 * 60 * 60)).unwrap();
        }
        clean(a.dir.path());
        let mut left: Vec<String> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["month-2027-01-steam-BR-game.json", "month-2027-01-vndb-BR-game.json", "queue.json"]);
    }
}
