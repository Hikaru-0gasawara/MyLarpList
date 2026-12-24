//! Import: the history of the person in another service, out of the files it exports. Read on this computer, matched to works, reviewed on the screen and only then written.
pub mod audiobookshelf;
pub mod books;
pub mod csv;
pub mod games;
pub mod job;
pub mod mal;
pub mod place;
pub mod podcasts;
pub mod read;
pub mod screen;
pub mod write;

use chrono::NaiveDate;
use serde::Serialize;

use crate::sources::text::{fold, same_name};
use crate::works::{MediaType, Status};

/// The services that are read, and their names on the screen.
pub const SERVICES: [(&str, &str); 12] = [
    ("letterboxd", "Letterboxd"),
    ("myanimelist", "MyAnimeList"),
    ("goodreads", "Goodreads"),
    ("storygraph", "StoryGraph"),
    ("hardcover", "Hardcover"),
    ("imdb", "IMDb"),
    ("trakt", "Trakt"),
    ("simkl", "Simkl"),
    ("howlongtobeat", "HowLongToBeat"),
    ("boardgamegeek", "BoardGameGeek"),
    ("opml", "Podcasts"),
    ("audiobookshelf", "Audiobookshelf"),
];

/// What the app has no Status for: the work comes in progress, with this Tag.
const ON_HOLD: &str = "On hold";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("{0} could not be read. Details: {1}.")]
    Io(String, std::io::Error),
    #[error("{0} is not a file this app can import. See the list of services for the file each one gives.")]
    Unknown(String),
    #[error("{0} is too large to be an export of a list.")]
    TooBig(String),
    #[error("{0} is damaged or was cut. Export it again and try with the new file.")]
    Damaged(String),
    #[error("{0} has no works in it.")]
    Empty(String),
}

/// One finished time through a work. A day the file does not say, or says only in part, is none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Pass {
    pub finished: Option<NaiveDate>,
    pub started: Option<NaiveDate>,
}

/// The score of one episode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Scored {
    pub season: u32,
    pub number: u32,
    pub score: u8,
}

/// What a file says of one work.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub media_type: MediaType,
    pub title: String,
    /// The other names it goes by.
    pub also: Vec<String>,
    pub year: Option<i32>,
    pub creator: String,
    /// As in the list: `("imdb", "tt0903747")`.
    pub codes: Vec<(String, String)>,
    pub isbn: Vec<String>,
    /// The address of a podcast. It may carry a secret: it is only compared here, never sent and never shown.
    #[serde(skip)]
    pub feed: Option<String>,
    /// None: the file does not say, as of a work that is only in a list.
    pub status: Option<Status>,
    /// The finished times, the oldest first; those with no day come before.
    pub passes: Vec<Pass>,
    /// The start of the time that goes on, or that was dropped.
    pub begun: Option<NaiveDate>,
    pub dropped_on: Option<NaiveDate>,
    pub done: u32,
    pub total: Option<u32>,
    pub score: Option<u8>,
    pub scored_on: Option<NaiveDate>,
    pub review: String,
    pub reviewed_on: Option<NaiveDate>,
    pub added_on: Option<NaiveDate>,
    pub tags: Vec<String>,
    /// The lists it is in, and its place in each.
    pub lists: Vec<(String, u32)>,
    pub episodes: Vec<Scored>,
}

impl Entry {
    pub fn new(media_type: MediaType, title: &str) -> Entry {
        Entry {
            media_type,
            title: title.trim().to_owned(),
            also: vec![],
            year: None,
            creator: String::new(),
            codes: vec![],
            isbn: vec![],
            feed: None,
            status: None,
            passes: vec![],
            begun: None,
            dropped_on: None,
            done: 0,
            total: None,
            score: None,
            scored_on: None,
            review: String::new(),
            reviewed_on: None,
            added_on: None,
            tags: vec![],
            lists: vec![],
            episodes: vec![],
        }
    }

    pub fn code(&mut self, source: &str, code: impl Into<String>) {
        let code = code.into();
        if !code.trim().is_empty() && !self.codes.iter().any(|(s, _)| s == source) {
            self.codes.push((source.to_owned(), code));
        }
    }

    pub fn tag(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && !self.tags.iter().any(|t| t.to_lowercase() == name.to_lowercase()) {
            self.tags.push(name.to_owned());
        }
    }

    /// Its title for the screen, or its code when the file gives no title.
    pub fn shown(&self) -> String {
        if self.title.is_empty() { self.codes.first().map_or_else(String::new, |(_, c)| c.clone()) } else { self.title.clone() }
    }

    /// Every title it has, folded.
    pub fn names(&self) -> Vec<String> {
        std::iter::once(&self.title).chain(&self.also).map(|t| name(t)).filter(|t| !t.is_empty()).collect()
    }

    /// The last day the file tells of.
    pub fn last_day(&self) -> Option<NaiveDate> {
        self.passes.iter().flat_map(|p| [p.finished, p.started]).chain([self.begun, self.dropped_on, self.scored_on, self.reviewed_on, self.added_on]).flatten().max()
    }

    /// Days in order, a finished work with at least one time, and no day before 1900 or after `today`.
    fn settle(&mut self, today: NaiveDate) {
        let good = |d: &mut Option<NaiveDate>| *d = d.filter(|d| *d <= today && chrono::Datelike::year(d) >= 1900);
        for p in &mut self.passes {
            good(&mut p.started);
            good(&mut p.finished);
            // Which of the two is wrong is not known; the end is what counts.
            p.started = p.started.filter(|s| p.finished.is_none_or(|f| *s <= f));
        }
        for d in [&mut self.begun, &mut self.dropped_on, &mut self.scored_on, &mut self.reviewed_on, &mut self.added_on] {
            good(d);
        }
        self.begun = self.begun.filter(|b| self.dropped_on.is_none_or(|d| *b <= d));
        if self.status == Some(Status::Finished) && self.passes.is_empty() {
            self.passes.push(Pass::default());
        }
        self.passes = joined(&self.passes, &[]);
        self.year = self.year.filter(|y| (1..=9999).contains(y));
        self.total = self.total.filter(|n| self.media_type.has_progress() && (1..=1_000_000).contains(n));
        self.done = if self.media_type.has_progress() { self.done.min(self.total.unwrap_or(1_000_000)) } else { 0 };
        self.creator = self.creator.split_whitespace().collect::<Vec<_>>().join(" ");
    }

    /// Takes in what another row, or another file, says of the same work.
    fn join(&mut self, other: Entry) {
        let rank = |s: Option<Status>| match s {
            None => 0,
            Some(Status::Planned) => 1,
            Some(Status::InProgress) => 2,
            Some(Status::Dropped) => 3,
            Some(Status::Finished) => 4,
        };
        if rank(other.status) > rank(self.status) {
            self.status = other.status;
        }
        // A score with a day is the current one of the service; one without is of that time only.
        let newer = other.score.is_some() && (self.score.is_none() || other.scored_on > self.scored_on);
        if newer {
            (self.score, self.scored_on) = (other.score, other.scored_on);
        }
        if self.title.is_empty() {
            self.title = other.title;
        } else if name(&other.title) != name(&self.title) {
            self.also.push(other.title);
        }
        self.also.extend(other.also);
        self.also.dedup();
        self.year = self.year.or(other.year);
        if self.creator.is_empty() {
            self.creator = other.creator;
        }
        for (source, code) in other.codes {
            self.code(&source, code);
        }
        self.isbn.extend(other.isbn);
        self.isbn.sort_unstable();
        self.isbn.dedup();
        self.feed = self.feed.take().or(other.feed);
        self.passes = joined(&self.passes, &other.passes);
        self.begun = self.begun.max(other.begun);
        self.dropped_on = self.dropped_on.max(other.dropped_on);
        self.done = self.done.max(other.done);
        self.total = self.total.max(other.total);
        if self.review.is_empty() {
            self.review = other.review;
        } else if !other.review.is_empty() && !self.review.contains(&other.review) {
            self.review = format!("{}\n\n{}", self.review, other.review);
        }
        self.reviewed_on = self.reviewed_on.max(other.reviewed_on);
        self.added_on = [self.added_on, other.added_on].into_iter().flatten().min();
        for tag in &other.tags {
            self.tag(tag);
        }
        for list in other.lists {
            if !self.lists.iter().any(|(n, _)| *n == list.0) {
                self.lists.push(list);
            }
        }
        for e in other.episodes {
            if !self.episodes.iter().any(|x| (x.season, x.number) == (e.season, e.number)) {
                self.episodes.push(e);
            }
        }
    }
}

/// The times of two tellings of one work: a day counts once, and a time with no day may be any of those with one, so only what is over stays with none.
/// A day of the second beside one of the first is the same time, seen near midnight or written down the day after, unless the second tells of both.
pub(crate) fn joined(a: &[Pass], b: &[Pass]) -> Vec<Pass> {
    let beside = |p: &&Pass| a.iter().filter_map(|x| x.finished).any(|x| p.finished.is_some_and(|d| (x - d).num_days().abs() == 1) && !b.iter().any(|y| y.finished == Some(x)));
    let mut dated: Vec<Pass> = vec![];
    for p in a.iter().chain(b.iter().filter(|p| !beside(p))).filter(|p| p.finished.is_some()) {
        match dated.iter_mut().find(|d| d.finished == p.finished) {
            Some(d) => d.started = d.started.or(p.started),
            None => dated.push(*p),
        }
    }
    let most = a.len().max(b.len()).max(dated.len());
    let mut open: Vec<Pass> = a.iter().chain(b).filter(|p| p.finished.is_none()).copied().collect();
    open.sort_unstable_by_key(|p| std::cmp::Reverse(p.started)); // one that says when it began tells more
    open.truncate(most - dated.len());
    open.sort_unstable();
    dated.sort_unstable();
    open.into_iter().chain(dated).collect()
}

/// A title to compare. One with no letter at all, such as "?", is itself.
pub(crate) fn name(title: &str) -> String {
    let folded = fold(title);
    if folded.is_empty() { title.trim().to_lowercase() } else { folded }
}

/// Of these types the year is the one of the edition, and who made it tells two works apart.
pub(crate) fn by_maker(t: MediaType) -> bool {
    matches!(t, MediaType::Book | MediaType::Audiobook | MediaType::Podcast | MediaType::Music)
}

/// Each of the makers of "Ana Prado, Rui Leme", to compare. One site writes "J.R.R." and another "J. R. R.".
fn makers(all: &str) -> Vec<String> {
    all.split([',', '&', ';']).map(|m| same_name(&m.replace('.', " "))).filter(|m| !m.is_empty()).collect()
}

/// Whether two works have a maker in common: each site names them in its own order, and one may leave some out.
pub(crate) fn same_maker(a: &str, b: &str) -> bool {
    let a = makers(a);
    makers(b).iter().any(|m| a.contains(m))
}

/// Whether two sets of codes are of two works: the same Source gives each another code.
pub(crate) fn at_odds(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a.iter().any(|(s, c)| b.iter().any(|(t, d)| s == t && c != d))
}

/// A row that did not become a work, and why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Left {
    pub title: String,
    pub why: String,
}

/// What came out of the files.
#[derive(Debug, Default)]
pub struct Told {
    /// The ids of the services, each once.
    pub services: Vec<&'static str>,
    pub entries: Vec<Entry>,
    pub left: Vec<Left>,
    /// What each list says of itself.
    pub about: Vec<(String, String)>,
    /// How many days the files only say in part, such as "2012". They are left out: the app keeps whole days.
    pub vague: usize,
}

impl Told {
    fn from(service: &'static str) -> Told {
        Told { services: vec![service], ..Told::default() }
    }

    fn leave(&mut self, title: &str, why: impl Into<String>) {
        self.left.push(Left { title: title.trim().to_owned(), why: why.into() });
    }

    /// A whole day, or none. One that says only the year, or the year and the month, is counted.
    fn day(&mut self, text: &str) -> Option<NaiveDate> {
        let text = text.trim().split(['T', ' ']).next().unwrap_or_default();
        let parts: Vec<u32> = text.split(['-', '/']).map(|p| p.parse().unwrap_or(0)).collect();
        let (year, month, day) = match parts[..] {
            // Saved again by a spreadsheet, which writes the day of its own country: only a number over 12 tells the day from the month.
            [a, b, year] if a <= 31 && year >= 1000 => match (a > 12, b > 12 || a == b) {
                (true, _) => (year, b, a),
                (_, true) => (year, a, b),
                _ => (year, 0, 0),
            },
            [year, month, day] => (year, month, day),
            _ => (parts[0], 0, 0),
        };
        if !(1000..=9999).contains(&year) {
            return None;
        }
        let day = NaiveDate::from_ymd_opt(year as i32, month, day);
        self.vague += usize::from(day.is_none());
        day
    }

    pub(crate) fn add(&mut self, other: Told) {
        for s in other.services {
            if !self.services.contains(&s) {
                self.services.push(s);
            }
        }
        self.entries.extend(other.entries);
        self.left.extend(other.left);
        self.about.extend(other.about);
        self.vague += other.vague;
    }

    /// Settled, or none when there is nothing in it.
    pub fn settled(mut self, today: NaiveDate) -> Option<Told> {
        self.settle(today);
        (!self.entries.is_empty() || !self.left.is_empty()).then_some(self)
    }

    /// One entry for each work, whatever the number of rows and files that tell of it.
    pub(crate) fn settle(&mut self, today: NaiveDate) {
        let mut at: std::collections::HashMap<String, Vec<usize>> = Default::default();
        let mut out: Vec<Entry> = vec![];
        for mut e in std::mem::take(&mut self.entries) {
            e.settle(today);
            let keys = keys(&e);
            let same = keys.iter().flat_map(|k| at.get(k).into_iter().flatten()).copied().find(|i| out[*i].media_type == e.media_type && !at_odds(&out[*i].codes, &e.codes));
            let i = match same {
                Some(i) => {
                    out[i].join(e);
                    i
                }
                None => {
                    out.push(e);
                    out.len() - 1
                }
            };
            for k in keys {
                let of = at.entry(k).or_default();
                if !of.contains(&i) {
                    of.push(i);
                }
            }
        }
        self.entries = out;
    }
}

/// What makes two rows one work: a code, an ISBN, or one of its titles with the year or a maker.
fn keys(e: &Entry) -> Vec<String> {
    let codes = e.codes.iter().map(|(s, c)| format!("{s}:{c}"));
    let isbn = e.isbn.iter().map(|i| format!("isbn:{i}"));
    let feed = e.feed.iter().map(|f| format!("feed:{f}"));
    let which = if by_maker(e.media_type) { makers(&e.creator) } else { vec![e.year.map(|y| y.to_string()).unwrap_or_default()] };
    let titles = e.names().into_iter().flat_map(|n| which.iter().map(move |w| format!("{:?}|{n}|{w}", e.media_type)).collect::<Vec<_>>());
    codes.chain(isbn).chain(feed).chain(titles).collect()
}

/// Sets where the person stands from the name of a list or a shelf of theirs. False: the name says nothing of it.
fn stand(e: &mut Entry, shelf: &str) -> bool {
    let word: String = shelf.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    e.status = Some(match word.as_str() {
        "read" | "completed" | "finished" => Status::Finished,
        "currentlyreading" | "reading" | "watching" | "playing" | "rereading" | "rewatching" => Status::InProgress,
        "toread" | "wanttoread" | "plantoread" | "plantowatch" | "backlog" => Status::Planned,
        "didnotfinish" | "didntfinish" | "dnf" | "abandoned" | "unfinished" | "dropped" | "stopped" | "retired" => Status::Dropped,
        "onhold" | "hold" | "paused" => {
            e.tag(ON_HOLD);
            Status::InProgress
        }
        _ => return false,
    });
    true
}

/// Rows that each tell of another time through a work, as one entry for each work: its times add up. In the join of two files the same time told twice counts once.
fn add_up(rows: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    let mut at: std::collections::HashMap<String, usize> = Default::default();
    for e in rows {
        let key = e.codes.first().map_or_else(|| format!("{:?} {} {:?}", e.media_type, name(&e.title), e.year), |(s, c)| format!("{s}:{c}"));
        match at.get(&key) {
            Some(&i) => {
                let all = [&out[i].passes[..], &e.passes].concat();
                out[i].join(e);
                out[i].passes = all;
            }
            None => {
                at.insert(key, out.len());
                out.push(e);
            }
        }
    }
    out
}

/// "4.5" out of 5 is 90. Nothing and zero are no score.
fn score(text: &str, out_of: f64) -> Option<u8> {
    let n: f64 = text.trim().replace(',', ".").parse().ok()?;
    (n > 0.0 && n <= out_of).then(|| (n * 100.0 / out_of).round() as u8)
}

/// The words of a cell, "favorites, sea": each once, with no space around.
fn words(cell: &str) -> impl Iterator<Item = &str> {
    cell.split(',').map(str::trim).filter(|w| !w.is_empty())
}

/// The day here of a moment in UTC. Before 1971 it stands for a day nobody knows.
fn local_day(stamp: &str) -> Option<NaiveDate> {
    let at = chrono::DateTime::parse_from_rfc3339(stamp.trim()).ok()?;
    (at.timestamp() > 31_536_000).then(|| at.with_timezone(&chrono::Local).date_naive())
}

/// A code of ten or thirteen digits whose last one is right, always as thirteen. Hyphens and the `="…"` of a spreadsheet do not count.
fn isbn(text: &str) -> Option<String> {
    let clean: String = text.chars().filter(|c| !matches!(c, '=' | '"' | '-' | ' ' | '\'')).collect::<String>().to_uppercase();
    let digit = |c: char| c.to_digit(10);
    // The digits count one and three times, by turns.
    let sum = |digits: &str| digits.chars().enumerate().try_fold(0, |sum, (i, c)| Some(sum + digit(c)? * if i % 2 == 0 { 1 } else { 3 }));
    match clean.len() {
        13 => (clean.starts_with("97") && sum(&clean)? % 10 == 0).then_some(clean),
        10 => {
            let old = clean.chars().enumerate().try_fold(0, |sum, (i, c)| Some(sum + if i == 9 && c == 'X' { 10 } else { digit(c)? } * (10 - i as u32)))?;
            let new = format!("978{}", &clean[..9]);
            (old > 0 && old % 11 == 0).then(|| sum(&new).map(|s| format!("{new}{}", (10 - s % 10) % 10))).flatten()
        }
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::works::MediaType::{Book, Movie};

    pub fn day(d: &str) -> NaiveDate {
        d.parse().unwrap()
    }

    pub fn on(d: &str) -> Pass {
        Pass { finished: Some(day(d)), started: None }
    }

    fn told(entries: Vec<Entry>) -> Vec<Entry> {
        let mut t = Told { entries, ..Told::default() };
        t.settle(day("2026-12-23"));
        t.entries
    }

    #[test]
    fn a_time_counts_once_whoever_tells_of_it() {
        let (none, a, b) = (Pass::default(), on("2024-02-09"), on("2024-06-01"));
        assert_eq!(joined(&[none], &[b, a]), [a, b], "the one with no day is one of the two");
        assert_eq!(joined(&[none, none, none], &[b, a]), [none, a, b]);
        assert_eq!(joined(&[a], &[a, a]), [a]);
        let began = Pass { started: Some(day("2024-02-01")), ..a };
        assert_eq!(joined(&[a], &[began]), [began]);
        let after = on("2024-02-10");
        assert_eq!(joined(&[a], &[after]), [a], "the same evening, by two clocks");
        assert_eq!(joined(&[a], &[a, after]), [a, after], "two days in a row, told as two");
    }

    #[test]
    fn rows_of_one_work_become_one_entry() {
        let mut seen = Entry { year: Some(1995), status: Some(Status::Finished), score: Some(80), ..Entry::new(Movie, "Heat") };
        seen.tag("noir");
        let mut rated = Entry { year: Some(1995), status: Some(Status::Planned), score: Some(100), scored_on: Some(day("2024-01-01")), ..Entry::new(Movie, "HEAT") };
        rated.tag("Noir");
        rated.code("imdb", "tt0113277");
        let other = Entry { year: Some(1986), ..Entry::new(Movie, "Heat") };
        let out = told(vec![seen, other, rated]);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].status, out[0].score, out[0].passes.len(), out[0].tags.len()), (Some(Status::Finished), Some(100), 1, 1));
        assert_eq!(out[0].codes, [("imdb".to_owned(), "tt0113277".to_owned())]);
    }

    #[test]
    fn two_codes_of_one_source_are_two_works() {
        let one = |code: &str| {
            let mut e = Entry { year: Some(2001), ..Entry::new(Movie, "Same") };
            e.code("imdb", code);
            e
        };
        assert_eq!(told(vec![one("tt1"), one("tt2"), one("tt1")]).len(), 2);
    }

    #[test]
    fn a_book_is_one_by_its_maker_and_not_by_its_year() {
        let book = |year, by: &str| Entry { year: Some(year), creator: by.into(), ..Entry::new(Book, "The Glass Harbor") };
        assert_eq!(told(vec![book(2018, "Ana  Prado"), book(2020, "Rui Leme & Ana Prado"), book(2018, "Tom Beck")]).len(), 2);
        assert!(same_maker("J.R.R. Tolkien", "J. R. R. Tolkien") && same_maker("Rui Leme, Ana Prado", "Ana Prado") && !same_maker("", ""));
    }

    #[test]
    fn a_row_is_known_by_the_other_title_of_another() {
        let film = |title: &str, also: &[&str]| Entry { year: Some(1995), also: also.iter().map(|t| t.to_string()).collect(), ..Entry::new(Movie, title) };
        assert_eq!(told(vec![film("La Haine", &[]), film("O Ódio", &["La haine"])]).len(), 1);
    }

    #[test]
    fn a_day_in_part_or_out_of_place_is_none() {
        let mut t = Told::default();
        assert_eq!([t.day("2024-02-09"), t.day("2024/02/09"), t.day(""), t.day("0000-00-00")], [Some(day("2024-02-09")), Some(day("2024-02-09")), None, None]);
        assert_eq!(t.vague, 0);
        assert_eq!([t.day("2012"), t.day("2014-11-00"), t.day("2014-13-40"), t.day("2023/05")], [None; 4]);
        assert_eq!(t.vague, 4);
        assert_eq!([t.day("2024-02-09 15:54:48"), t.day("2024-02-09T10:00:00Z")], [Some(day("2024-02-09")); 2]);
        assert_eq!([t.day("2/14/2024"), t.day("14/02/2024"), t.day("2/2/2024")], [Some(day("2024-02-14")), Some(day("2024-02-14")), Some(day("2024-02-02"))]);
        assert_eq!((t.day("2/9/2024"), t.vague), (None, 5), "February or September: no one knows");
        let ahead = Entry { status: Some(Status::Finished), passes: vec![Pass { started: Some(day("2024-05-01")), finished: Some(day("2024-04-01")) }, on("2031-01-01")], added_on: Some(day("1200-01-01")), ..Entry::new(Movie, "X") };
        let out = &told(vec![ahead])[0];
        assert_eq!((out.passes.as_slice(), out.added_on), (&[Pass::default(), on("2024-04-01")][..], None));
    }

    #[test]
    fn scores_go_to_100_and_a_zero_is_none() {
        assert_eq!([score("4.5", 5.0), score("3,75", 5.0), score("7", 10.0), score("0", 5.0), score("", 5.0), score("11", 10.0)], [Some(90), Some(75), Some(70), None, None, None]);
    }

    #[test]
    fn an_isbn_has_its_last_digit_right() {
        assert_eq!(isbn("=\"9780261103573\"").as_deref(), Some("9780261103573"));
        assert_eq!(isbn("0-451-52493-4").as_deref(), Some("9780451524935"));
        assert_eq!(isbn("043942089X").as_deref(), Some("9780439420891"));
        assert_eq!([isbn("9780261103574"), isbn("B000000001"), isbn("=\"\""), isbn("0000000000")], [None, None, None, None]);
    }

    #[test]
    fn a_moment_is_the_day_it_was_here() {
        assert_eq!(local_day("2024-06-15T12:00:00.000Z"), Some(day("2024-06-15")));
        assert_eq!([local_day("1970-01-01T00:00:01Z"), local_day("soon")], [None, None]);
    }
}
