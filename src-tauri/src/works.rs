use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::found::{shows, Details, Extra, Fact, Person, Popularity, Release, Trailer, Volume, Watch};
use crate::import::at_odds;
use crate::parts::{self, Part};
use crate::settings::{self, Settings};
use crate::sources::synopsis::THIN;
use crate::sources::text::same_name;
use crate::sources::volumes::out;
use crate::spent::{Clocked, Lengths, Spent, MOST};
use crate::{tags, topics};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaType {
    Movie,
    Series,
    Anime,
    Manga,
    Book,
    Comic,
    Music,
    Game,
    Podcast,
    Audiobook,
    BoardGame,
    Video,
}

impl MediaType {
    pub const ALL: [MediaType; 12] = [
        MediaType::Movie,
        MediaType::Series,
        MediaType::Anime,
        MediaType::Manga,
        MediaType::Book,
        MediaType::Comic,
        MediaType::Music,
        MediaType::Game,
        MediaType::Podcast,
        MediaType::Audiobook,
        MediaType::BoardGame,
        MediaType::Video,
    ];

    /// Whether the type counts its progress in a unit: a board game does not. A movie, an album and a video count the minute where one stopped.
    pub fn has_progress(self) -> bool {
        self != MediaType::BoardGame
    }

    /// Whether it is done at some number. A game is not, however many hours one plays it.
    pub fn has_total(self) -> bool {
        self.has_progress() && self != MediaType::Game
    }

    /// Whether the total counts parts that come out one by one. In a book it is the pages, in a movie its minutes: a new number is only a better one, not news.
    pub fn comes_out(self) -> bool {
        matches!(self, MediaType::Series | MediaType::Anime | MediaType::Manga | MediaType::Comic | MediaType::Podcast)
    }

    /// Whether a work of this type is shown among those of `t`: an anime film is among the anime and among the movies.
    pub fn is_in(self, anime_film: bool, t: MediaType) -> bool {
        self == t || anime_film && matches!(t, MediaType::Movie | MediaType::Anime)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Planned,
    InProgress,
    Finished,
    Dropped,
}

// The column values are the serde names, so the database and the screen share one spelling.
pub(crate) fn to_text<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).unwrap().as_str().unwrap().to_owned()
}

pub(crate) fn from_text<T: for<'de> Deserialize<'de>>(s: String) -> rusqlite::Result<T> {
    serde_json::from_value(s.into()).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

pub(crate) fn date(s: Option<String>) -> rusqlite::Result<Option<NaiveDate>> {
    s.map(|s| s.parse().map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))))
        .transpose()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewWork {
    pub media_type: MediaType,
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    pub synopsis: String,
    pub topics: Vec<String>,
    pub status: Status,
    pub finished_on: Option<NaiveDate>,
    /// "Today" in the form: the date and the time are taken from `now`, and `finished_on` is not read.
    pub finished_now: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkEdit {
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    pub synopsis: String,
    pub topics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    pub id: i64,
    pub started_on: Option<NaiveDate>,
    pub finished_on: Option<NaiveDate>,
    pub done: u32,
    /// How long it took, when the person says so.
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Work {
    pub id: i64,
    pub media_type: MediaType,
    /// It is also among the works of the other type, movie or anime.
    pub anime_film: bool,
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    pub synopsis: String,
    pub cover: Option<String>,
    /// The wide picture at the top of its page, chosen by the person.
    pub banner: Option<String>,
    pub status: Status,
    pub score: Option<u8>,
    pub review: String,
    pub topics: Vec<String>,
    pub tags: Vec<String>,
    pub passes: Vec<Pass>,
    /// The time of all of them.
    pub spent: Spent,
    pub added_on: NaiveDate,
    pub total: Option<u32>,
    /// How many volumes a manga has, or has so far.
    pub volumes: Option<u32>,
    /// The page of Wikipedia the synopsis is from; `None` once the person writes another.
    pub article: Option<String>,
    /// How many Notes the person wrote on it.
    pub notes: u32,
    /// The Source it came from; `None` when made by hand.
    pub source: Option<String>,
    /// Its code at each Source that knows it: `("imdb", "tt0903747")`.
    pub codes: Vec<(String, String)>,
    pub original_title: Option<String>,
    pub release: Option<Release>,
    pub latest: Option<String>,
    /// In the order they were saved.
    pub ratings: Vec<ExternalRating>,
    /// The day of the last fetch from its Sources.
    pub fetched_on: Option<NaiveDate>,
    pub cast: Option<Shown<Vec<Person>>>,
    pub crew: Option<Shown<Vec<Person>>>,
    pub watch: Option<Shown<Watch>>,
    pub trailer: Option<Shown<Trailer>>,
    pub facts: Option<Shown<Vec<Fact>>>,
    pub popularity: Option<Shown<Popularity>>,
    /// The volumes of a manga that a Source lists, with the days they came out.
    pub listed: Option<Shown<Vec<Volume>>>,
    /// The edition of a manga that the person follows: original, br, pt or en. `None`: they chose none.
    pub edition: Option<String>,
    /// How many volumes of an edition are out, as the person says.
    pub volumes_out: Vec<(String, u32)>,
    pub parts: Vec<Part>,
    /// The works that the person linked with this one, as the movie of a book.
    pub links: Vec<i64>,
    /// The last day of a movie in theaters, as the person writes it.
    pub theaters_until: Option<NaiveDate>,
}

/// A section from a Source, with the Source that gave it and the day.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shown<T> {
    pub source: String,
    pub fetched_on: NaiveDate,
    pub data: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalRating {
    pub origin: String,
    pub value: f64,
    /// 5, 10 or 100.
    pub out_of: u16,
    pub shown: String,
    pub votes: Option<u32>,
    pub via: Option<String>,
    pub fetched_on: NaiveDate,
    pub certified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkCard {
    pub id: i64,
    pub media_type: MediaType,
    pub anime_film: bool,
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    /// Only searched, never drawn on the card.
    pub original_title: Option<String>,
    pub cover: Option<String>,
    pub status: Status,
    pub score: Option<u8>,
    pub topics: Vec<String>,
    pub tags: Vec<String>,
    pub changed_at: String,
    /// The latest day any pass of the work was finished.
    pub finished_on: Option<NaiveDate>,
    /// Progress of the newest pass.
    pub done: u32,
    pub total: Option<u32>,
    pub release: Option<Release>,
    pub latest: Option<String>,
    /// Whose rating, and what it is out of 100.
    pub rated: Vec<(String, u8)>,
    #[serde(flatten)]
    pub lengths: Lengths,
    /// The Folders it is in, one for each place at most.
    pub folders: Vec<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The title cannot be empty.")]
    EmptyTitle,
    #[error("The year must be between 1 and 9999.")]
    BadYear,
    #[error("That work could not be found. It may have been deleted.")]
    NotFound,
    #[error("The end date is before the start date.")]
    DatesReversed,
    #[error("A date must be from 1900 to today.")]
    BadDate,
    #[error("The time must be from 1 to 600,000 minutes.")]
    BadTime,
    #[error("The score must be between 0 and 100.")]
    BadScore,
    #[error("This kind of work has no progress to count.")]
    NoProgress,
    #[error("Progress must be a whole number from 0 to 1,000,000, and a total from 1.")]
    BadProgress,
    #[error("The number done cannot be more than the total.")]
    DoneOverTotal,
    #[error("This work has no part like that.")]
    BadPart,
    #[error("A work cannot be linked with itself.")]
    BadLink,
    #[error("That note could not be found. It may have been deleted.")]
    NoNote,
    #[error("That canvas could not be found. It may have been deleted.")]
    NoCanvas,
    #[error("{0}")]
    BadSchedule(&'static str),
    #[error("That schedule could not be found. It may have been deleted.")]
    NoSchedule,
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

pub(crate) const STAMP: &str = "%Y-%m-%d %H:%M:%S";
const TIME: &str = "%H:%M";

fn check(title: &str, year: Option<i32>) -> Result<String, Error> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::EmptyTitle);
    }
    if year.is_some_and(|y| !(1..=9999).contains(&y)) {
        return Err(Error::BadYear);
    }
    Ok(title.to_owned())
}

/// The same days the screen offers.
fn check_days(days: &[Option<NaiveDate>], now: NaiveDateTime) -> Result<(), Error> {
    let first = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
    if days.iter().flatten().any(|d| *d < first || *d > now.date()) {
        return Err(Error::BadDate);
    }
    Ok(())
}

pub fn create(conn: &mut Connection, new: &NewWork, now: NaiveDateTime) -> Result<i64, Error> {
    let title = check(&new.title, new.year)?;
    // The time of a finish cannot be recovered later, so "Today" keeps it, as `set_status` does.
    let (finished_on, finished_time) = match (new.status, new.finished_now) {
        (Status::Finished, true) => (Some(now.date()), Some(now.format(TIME).to_string())),
        (Status::Finished, false) => (new.finished_on, None),
        _ => (None, None),
    };
    check_days(&[finished_on], now)?;
    let today = now.date().to_string();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO work (media_type, title, year, creator, synopsis, status, added_on, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![to_text(&new.media_type), title, new.year, new.creator, new.synopsis, to_text(&new.status), today, now.format(STAMP).to_string()],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO pass (work_id, finished_on, finished_time) VALUES (?1, ?2, ?3)",
        params![id, finished_on.map(|d| d.to_string()), finished_time],
    )?;
    if new.status == Status::Planned {
        tx.execute("INSERT INTO event (work_id, kind, on_date, at_time) VALUES (?1, 'planned', ?2, ?3)", params![id, today, now.format(TIME).to_string()])?;
    }
    topics::set_for_work(&tx, id, &new.topics)?;
    tx.commit()?;
    Ok(id)
}

#[derive(Debug, PartialEq)]
pub enum Created {
    New(i64),
    Existing(i64),
}

/// Adds a Planned work from a Source's record, with its codes, topics and External Ratings.
/// When any of its codes is already in the list, answers that work and writes nothing. Of an anime film, the same one from another Source is that work too, and gets the codes.
pub fn create_from_source(conn: &mut Connection, d: &Details, now: NaiveDateTime) -> Result<Created, Error> {
    let tx = conn.transaction()?;
    let created = insert_from_source(&tx, d, now)?;
    tx.commit()?;
    Ok(created)
}

/// The work that `create_from_source` would add, read back the same way; `Err` is the work already in the list. Writes nothing.
pub fn preview_from_source(conn: &mut Connection, d: &Details, now: NaiveDateTime) -> Result<Result<Work, i64>, Error> {
    let tx = conn.transaction()?; // never committed: dropping it undoes the insert
    Ok(match insert_from_source(&tx, d, now)? {
        Created::Existing(id) => Err(id),
        Created::New(id) => Ok(Work { id: 0, ..get(&tx, id)? }), // the id is free again, so nothing may use it
    })
}

fn volumes_in(d: &Details, today: NaiveDate) -> Option<u32> {
    let listed = d.extras.iter().find_map(|(_, e)| if let Extra::Volumes(all) = e { out(all, today) } else { None });
    // Of one that still comes out, a number may be older than the list.
    let most = if d.release == Some(Release::Ended) { d.volumes.or(listed) } else { d.volumes.max(listed) };
    most.filter(|n| d.media_type == MediaType::Manga && (1..=parts::COUNT_MAX).contains(n))
}

fn insert_from_source(tx: &Transaction, d: &Details, now: NaiveDateTime) -> Result<Created, Error> {
    let title = check(&d.title, None)?;
    // One bad field from a Source is dropped; the rest is saved.
    let year = d.year.filter(|y| (1..=9999).contains(y));
    let known: Vec<(String, String)> = std::iter::once((d.source.clone(), d.code.clone()))
        .chain(d.codes.iter().cloned())
        .map(|(s, c)| (s, c.trim().to_owned()))
        .filter(|(_, c)| !c.is_empty())
        .collect();
    // NeoDB is found by its title, and may be wrong: its code never says that a work is one of the list.
    for (source, code) in known.iter().filter(|(source, _)| source != "neodb") {
        let id = tx.query_row("SELECT work_id FROM work_code WHERE source = ?1 AND code = ?2", [source, code], |r| r.get(0)).optional()?;
        if let Some(id) = id {
            return Ok(Created::Existing(id));
        }
    }
    if is_anime_film(d) {
        if let Some(id) = same_film(tx, d, &title, &known)? {
            add_codes(tx, id, &known)?; // so that it is known by its code from now on
            return Ok(Created::Existing(id));
        }
    }
    let mut codes: Vec<&(String, String)> = Vec::new();
    for pair in &known {
        if !codes.iter().any(|(s, _)| *s == pair.0) {
            codes.push(pair);
        }
    }
    let today = now.date().to_string();
    let stamp = now.format(STAMP).to_string();
    let total = total_of(d);
    let latest = d.latest.as_deref().map(str::trim).filter(|l| !l.is_empty());
    tx.execute(
        "INSERT INTO work (media_type, title, year, creator, synopsis, status, added_on, changed_at, total, source, original_title, fetched_at, release, latest, latest_from, latest_on, checked_at, volumes, article, anime_film)
         VALUES (?1, ?2, ?3, ?4, ?5, 'planned', ?6, ?7, ?8, ?9, ?10, ?7, ?11, ?12, ?13, ?14, ?7, ?15, ?16, ?17)",
        params![to_text(&d.media_type), title, year, d.creator, d.synopsis, today, stamp, total, d.source, d.original_title, d.release.as_ref().map(to_text), latest, latest.and(d.latest_from.as_ref()), latest.map(|_| &today), volumes_in(d, now.date()), d.article, is_anime_film(d)],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute("INSERT INTO pass (work_id) VALUES (?1)", [id])?;
    tx.execute("INSERT INTO event (work_id, kind, on_date, at_time) VALUES (?1, 'planned', ?2, ?3)", params![id, today, now.format(TIME).to_string()])?;
    let names = topics::from_genres(tx, &d.genres)?;
    topics::set_for_work(tx, id, &names)?;
    for (source, code) in &codes {
        tx.execute("INSERT OR IGNORE INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code])?;
    }
    for r in d.ratings.iter().filter(|r| matches!(r.out_of, 5 | 10 | 100) && r.value.is_finite()) {
        tx.execute(
            "INSERT OR IGNORE INTO external_rating (work_id, origin, value, out_of, shown, votes, via, fetched_on, certified) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, r.origin, r.value, r.out_of, r.shown, r.votes, r.via, r.on.map_or_else(|| today.clone(), |d| d.to_string()), r.certified],
        )?;
    }
    write_extras(tx, id, &d.extras, &[], now.date())?;
    write_episodes(tx, id, d)?;
    Ok(Created::New(id))
}

/// Whether the record is of an anime film. The Sources of anime say its format; of a movie, its genres and its language tell.
fn is_anime_film(d: &Details) -> bool {
    let fact = |key: &str| d.extras.iter().find_map(|(_, e)| if let Extra::Facts(all) = e { all.iter().find(|f| f.key == key).map(|f| f.value.as_str()) } else { None });
    let genre = |name: &str| d.genres.iter().any(|g| g.eq_ignore_ascii_case(name));
    match d.media_type {
        MediaType::Anime => fact("format") == Some("Movie"),
        // TMDB writes a language as its code, and Wikidata as its name.
        MediaType::Movie => genre("Anime") || genre("Animation") && fact("language").is_some_and(|l| l == "ja" || l.contains("Japanese")),
        _ => false,
    }
}

/// The anime film of the list that this one is, under the codes of another Source: the same year and one name in common. Not one that a Source has under two codes.
fn same_film(tx: &Transaction, d: &Details, title: &str, known: &[(String, String)]) -> Result<Option<i64>, Error> {
    let names: Vec<String> = [Some(title), d.original_title.as_deref()].into_iter().flatten().map(same_name).filter(|n| !n.is_empty()).collect();
    let films: Vec<(i64, String, Option<String>)> = tx
        .prepare("SELECT id, title, original_title FROM work WHERE anime_film AND year = ?1 ORDER BY id")?
        .query_map([d.year], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, one, other) in films {
        let codes: Vec<(String, String)> = tx.prepare("SELECT source, code FROM work_code WHERE work_id = ?1")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        if [Some(one), other].into_iter().flatten().any(|n| names.contains(&same_name(&n))) && !at_odds(&codes, known) {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

fn add_codes(tx: &Transaction, id: i64, codes: &[(String, String)]) -> rusqlite::Result<()> {
    for (source, code) in codes {
        tx.execute("INSERT OR IGNORE INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code])?;
    }
    Ok(())
}

/// How many there are of what the type counts. Of a movie, an album or a video: how long it runs, as its facts say.
fn total_of(d: &Details) -> Option<u32> {
    let runs = || d.extras.iter().find_map(|(_, e)| if let Extra::Facts(facts) = e { facts.iter().find(|f| f.key == "runtime")?.value.strip_suffix(" min")?.parse().ok() } else { None });
    let total = if matches!(d.media_type, MediaType::Movie | MediaType::Music | MediaType::Video) { d.total.or_else(runs) } else { d.total };
    total.filter(|n| d.media_type.has_total() && (1..=1_000_000).contains(n))
}

/// Deletes the sections of the Sources in `answered`, then writes each section by kind, with its Source and `today`.
/// A section of a Source that failed stays until another one of its kind comes, and a cast or a crew that shows more stays even then. A section with nothing to show
/// writes nothing (see `Extra::row`), and where to watch keeps only the country of the settings.
pub(crate) fn write_extras(tx: &Transaction, id: i64, extras: &[(String, Extra)], answered: &[&str], today: NaiveDate) -> rusqlite::Result<()> {
    for source in answered {
        tx.execute("DELETE FROM work_extra WHERE work_id = ?1 AND source = ?2", params![id, source])?;
    }
    let country = settings::load(tx).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?.watch_country;
    for (source, extra) in extras {
        let Some(json) = extra.row(&country) else { continue };
        // The cast or crew that shows more stays, as in `merge`: a row still here is of a Source that did not answer now.
        if let Extra::Cast(people) | Extra::Crew(people) = extra {
            let kept: Option<String> = tx.query_row("SELECT json FROM work_extra WHERE work_id = ?1 AND kind = ?2", params![id, extra.kind()], |r| r.get(0)).optional()?;
            if kept.and_then(|k| serde_json::from_str::<Vec<Person>>(&k).ok()).is_some_and(|k| shows(&k) > shows(people)) {
                continue;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, extra.kind(), source, json, today.to_string()],
        )?;
    }
    Ok(())
}

/// TMDB data may be kept six months: its sections go at 180 days. Answers how many went.
pub fn purge_tmdb_extras(conn: &Connection, today: NaiveDate) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM work_extra WHERE source = 'tmdb' AND fetched_on <= ?1", [(today - chrono::Duration::days(180)).to_string()])
}

/// What a Sync writes, inside the caller's transaction. Never touches what the person recorded, nor `changed_at`.
/// Empty text is filled, and a synopsis that is still, word for word, one a better one took the place of is replaced, or one from Wikipedia, once it answered or is not needed; release and latest (with its Source and today) when the record has them; a total not below the progress, and of a finished work only when its parts come out one by one;
/// the progress of a finished work that has none;
/// each External Rating replaced by origin, unless the one there is of a later day; new codes, skipping one another work owns; a missing cover; `fetched_at`;
/// that it is an anime film, which one that did not answer never takes back;
/// the sections, as `write_extras` says, `answered` being the Sources that answered.
pub(crate) fn refresh_from_source(tx: &Transaction, id: i64, d: &Details, cover: Option<&str>, now: NaiveDateTime, answered: &[&str]) -> rusqlite::Result<()> {
    let today = now.date().to_string();
    let stamp = now.format(STAMP).to_string();
    let year = d.year.filter(|y| (1..=9999).contains(y));
    let total = total_of(d);
    let latest = d.latest.as_deref().map(str::trim).filter(|l| !l.is_empty());
    let (synopsis, article): (String, Option<String>) = tx.query_row("SELECT synopsis, article FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let replaced = article.is_some() && (answered.contains(&"wikipedia") || d.synopsis.chars().count() >= THIN) || d.older.iter().any(|old| old.trim() == synopsis.trim());
    let fill = synopsis.trim().is_empty() || !d.synopsis.is_empty() && replaced;
    tx.execute(
        "UPDATE work SET
           original_title = CASE WHEN trim(coalesce(original_title, '')) = '' THEN ?2 ELSE original_title END,
           year = coalesce(year, ?3),
           creator = CASE WHEN trim(creator) = '' THEN ?4 ELSE creator END,
           synopsis = CASE WHEN ?13 THEN ?5 ELSE synopsis END,
           article = CASE WHEN ?13 THEN ?15 ELSE article END,
           volumes = CASE WHEN volumes_own THEN volumes ELSE coalesce(?14, volumes) END,
           total = CASE WHEN (?16 OR status <> 'finished' OR total IS NULL) AND ?6 >= coalesce((SELECT done FROM pass WHERE work_id = ?1 ORDER BY id DESC LIMIT 1), 0) THEN ?6 ELSE total END,
           release = coalesce(?7, release),
           latest = coalesce(?8, latest),
           latest_from = CASE WHEN ?8 IS NULL THEN latest_from ELSE ?9 END,
           latest_on = CASE WHEN ?8 IS NULL THEN latest_on ELSE ?10 END,
           cover = coalesce(?11, cover),
           anime_film = anime_film OR ?17,
           fetched_at = ?12
         WHERE id = ?1",
        params![id, d.original_title, year, d.creator, d.synopsis, total, d.release.as_ref().map(to_text), latest, d.latest_from, today, cover, stamp, fill, volumes_in(d, now.date()), d.article, d.media_type.comes_out(), is_anime_film(d)],
    )?;
    // A finished work with nothing counted, as an import brings, is all done now that its total is known.
    tx.execute(
        "UPDATE pass SET done = (SELECT total FROM work WHERE id = ?1)
         WHERE id = (SELECT max(id) FROM pass WHERE work_id = ?1) AND done = 0 AND EXISTS (SELECT 1 FROM work WHERE id = ?1 AND status = 'finished' AND total IS NOT NULL)",
        [id],
    )?;
    for (source, code) in std::iter::once((&d.source, &d.code)).chain(d.codes.iter().map(|(s, c)| (s, c))) {
        let code = code.trim();
        if !code.is_empty() {
            tx.execute("INSERT OR IGNORE INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code])?;
        }
    }
    for r in d.ratings.iter().filter(|r| matches!(r.out_of, 5 | 10 | 100) && r.value.is_finite()) {
        tx.execute(
            "INSERT INTO external_rating (work_id, origin, value, out_of, shown, votes, via, fetched_on, certified) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (work_id, origin) DO UPDATE SET value = excluded.value, out_of = excluded.out_of, shown = excluded.shown, votes = excluded.votes, via = excluded.via, fetched_on = excluded.fetched_on, certified = excluded.certified
             WHERE excluded.fetched_on >= external_rating.fetched_on",
            params![id, r.origin, r.value, r.out_of, r.shown, r.votes, r.via, r.on.map_or_else(|| today.clone(), |d| d.to_string()), r.certified],
        )?;
    }
    write_extras(tx, id, &d.extras, answered, now.date())?;
    write_episodes(tx, id, d)
}

fn write_episodes(tx: &Transaction, id: i64, d: &Details) -> rusqlite::Result<()> {
    match &d.episodes {
        Some((source, list)) => parts::write(tx, id, d.media_type, source, list),
        None => Ok(()),
    }
}

/// The type of a work; `None` when there is no such work.
pub fn media_type_of(conn: &Connection, id: i64) -> rusqlite::Result<Option<MediaType>> {
    conn.query_row("SELECT media_type FROM work WHERE id = ?1", [id], |r| from_text(r.get(0)?)).optional()
}

/// Every (Source, code) already in the list, with its work, so a search can tell what is there.
pub fn codes_in_list(conn: &Connection) -> Result<HashMap<(String, String), i64>, Error> {
    Ok(conn.prepare("SELECT source, code, work_id FROM work_code")?.query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: i64) -> Result<Work, Error> {
    let settings = settings::load(conn).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    get_with(conn, id, &settings)
}

/// For who reads many works: the settings are loaded only once.
pub(crate) fn get_with(conn: &Connection, id: i64, settings: &Settings) -> Result<Work, Error> {
    let mut work = conn
        .query_row(
            "SELECT id, media_type, title, year, creator, synopsis, cover, status, score, review, added_on, total, source, original_title, release, latest, substr(fetched_at, 1, 10), banner, volumes, (SELECT count(*) FROM note WHERE work_id = work.id), article, edition, theaters_until, anime_film
             FROM work WHERE id = ?1",
            [id],
            |r: &Row| {
                Ok(Work {
                    id: r.get(0)?,
                    media_type: from_text(r.get(1)?)?,
                    anime_film: r.get(23)?,
                    title: r.get(2)?,
                    year: r.get(3)?,
                    creator: r.get(4)?,
                    synopsis: r.get(5)?,
                    cover: r.get(6)?,
                    banner: r.get(17)?,
                    status: from_text(r.get(7)?)?,
                    score: r.get(8)?,
                    review: r.get(9)?,
                    topics: vec![],
                    tags: vec![],
                    passes: vec![],
                    spent: Spent::default(),
                    added_on: date(r.get(10)?)?.unwrap_or_default(),
                    total: r.get(11)?,
                    volumes: r.get(18)?,
                    notes: r.get(19)?,
                    article: r.get(20)?,
                    source: r.get(12)?,
                    codes: vec![],
                    original_title: r.get(13)?,
                    release: r.get::<_, Option<String>>(14)?.map(from_text).transpose()?,
                    latest: r.get(15)?,
                    ratings: vec![],
                    // Display only: a day that does not read is left out, like a section.
                    fetched_on: r.get::<_, Option<String>>(16)?.and_then(|s| s.parse().ok()),
                    cast: None,
                    crew: None,
                    watch: None,
                    trailer: None,
                    facts: None,
                    popularity: None,
                    listed: None,
                    edition: r.get(21)?,
                    volumes_out: vec![],
                    parts: vec![],
                    links: vec![],
                    theaters_until: date(r.get(22)?)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    work.topics = conn
        .prepare("SELECT t.name FROM work_topic w JOIN topic t ON t.id = w.topic_id WHERE w.work_id = ?1 ORDER BY w.position")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    work.tags = conn
        .prepare("SELECT t.name FROM work_tag w JOIN tag t ON t.id = w.tag_id WHERE w.work_id = ?1")?
        .query_map([id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    work.tags.sort_by_cached_key(|t| t.to_lowercase());
    work.passes = conn
        .prepare("SELECT id, started_on, finished_on, done, minutes FROM pass WHERE work_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok(Pass { id: r.get(0)?, started_on: date(r.get(1)?)?, finished_on: date(r.get(2)?)?, done: r.get(3)?, minutes: r.get(4)? }))?
        .collect::<rusqlite::Result<_>>()?;
    work.codes = conn.prepare("SELECT source, code FROM work_code WHERE work_id = ?1 ORDER BY source")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    work.ratings = conn
        .prepare("SELECT origin, value, out_of, shown, votes, via, fetched_on, certified FROM external_rating WHERE work_id = ?1 ORDER BY rowid")?
        .query_map([id], |r| {
            Ok(ExternalRating { origin: r.get(0)?, value: r.get(1)?, out_of: r.get(2)?, shown: r.get(3)?, votes: r.get(4)?, via: r.get(5)?, fetched_on: date(r.get(6)?)?.unwrap_or_default(), certified: r.get(7)? })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let extras: Vec<(String, String, String, String)> =
        conn.prepare("SELECT kind, source, json, fetched_on FROM work_extra WHERE work_id = ?1")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
    work.cast = shown(&extras, "cast");
    work.crew = shown(&extras, "crew");
    work.watch = shown(&extras, "watch");
    work.trailer = shown(&extras, "trailer");
    work.facts = shown(&extras, "facts");
    work.popularity = shown(&extras, "popularity");
    work.listed = shown(&extras, "volumes");
    work.volumes_out = conn.prepare("SELECT edition, count FROM volume_out WHERE work_id = ?1 ORDER BY edition")?.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    work.parts = parts::list(conn, id)?;
    work.links = conn.prepare("SELECT iif(a = ?1, b, a) FROM work_link WHERE a = ?1 OR b = ?1 ORDER BY rowid")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut lengths = Lengths::default();
    work.facts.iter().flat_map(|f| &f.data).for_each(|f| lengths.take(&f.key, &f.value));
    let clocked = Clocked { media_type: work.media_type, total: work.total, lengths, settings };
    let newest = work.passes.last().map(|p| p.id);
    work.spent = work
        .passes
        .iter()
        // An earlier time is over, also with no day: another one only begins after it.
        .map(|p| if Some(p.id) != newest || p.finished_on.is_some() || work.status == Status::Finished { clocked.over(p.done, p.minutes) } else { clocked.part(p.done, p.minutes) })
        .sum();
    Ok(work)
}

/// The section of that kind; one that does not read is left out, and the next Sync writes it again.
fn shown<T: DeserializeOwned>(rows: &[(String, String, String, String)], kind: &str) -> Option<Shown<T>> {
    let (_, source, json, on) = rows.iter().find(|r| r.0 == kind)?;
    Some(Shown { source: source.clone(), fetched_on: on.parse().ok()?, data: serde_json::from_str(json).ok()? })
}

pub fn list(conn: &Connection) -> Result<Vec<WorkCard>, Error> {
    let lengths = crate::spent::lengths(conn)?;
    let mut topics: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT w.work_id, t.name FROM work_topic w JOIN topic t ON t.id = w.topic_id ORDER BY w.work_id, w.position")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = row?;
        topics.entry(id).or_default().push(name);
    }
    let mut tags: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT w.work_id, t.name FROM work_tag w JOIN tag t ON t.id = w.tag_id")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, name) = row?;
        tags.entry(id).or_default().push(name);
    }
    tags.values_mut().for_each(|v| v.sort_by_cached_key(|t| t.to_lowercase()));
    let mut rated: HashMap<i64, Vec<(String, u8)>> = HashMap::new();
    // Under 50 votes say little of what most people think, as `fewVotes` in compare.ts.
    let mut stmt = conn.prepare("SELECT work_id, origin, value * 100 / out_of FROM external_rating WHERE votes IS NULL OR votes >= 50")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?)))? {
        let (id, origin, percent) = row?;
        rated.entry(id).or_default().push((origin, percent.round() as u8)); // a cast stops at 0 and 255
    }
    let mut folders: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT work_id, folder_id FROM folder_work ORDER BY folder_id")?;
    for row in stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
        let (id, folder) = row?;
        folders.entry(id).or_default().push(folder);
    }
    let cards = conn
        .prepare("SELECT w.id, w.media_type, w.title, w.year, w.creator, w.cover, w.status, w.score, w.changed_at, g.finished_on, coalesce(p.done, 0), w.total, w.release, w.latest, w.original_title, w.anime_film
             FROM work w
             LEFT JOIN (SELECT work_id, max(finished_on) AS finished_on, max(id) AS newest FROM pass GROUP BY work_id) g ON g.work_id = w.id
             LEFT JOIN pass p ON p.id = g.newest
             ORDER BY w.changed_at DESC, w.id DESC")?
        .query_map([], |r| {
            let id = r.get(0)?;
            Ok(WorkCard {
                id,
                media_type: from_text(r.get(1)?)?,
                anime_film: r.get(15)?,
                title: r.get(2)?,
                year: r.get(3)?,
                creator: r.get(4)?,
                original_title: r.get(14)?,
                cover: r.get(5)?,
                status: from_text(r.get(6)?)?,
                score: r.get(7)?,
                topics: topics.remove(&id).unwrap_or_default(),
                tags: tags.remove(&id).unwrap_or_default(),
                folders: folders.remove(&id).unwrap_or_default(),
                changed_at: r.get(8)?,
                finished_on: date(r.get(9)?)?,
                done: r.get(10)?,
                total: r.get(11)?,
                release: r.get::<_, Option<String>>(12)?.map(from_text).transpose()?,
                latest: r.get(13)?,
                rated: rated.remove(&id).unwrap_or_default(),
                lengths: lengths.get(&id).copied().unwrap_or_default(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(cards)
}

pub fn edit(conn: &mut Connection, id: i64, edit: &WorkEdit, now: NaiveDateTime) -> Result<(), Error> {
    let title = check(&edit.title, edit.year)?;
    let tx = conn.transaction()?;
    let changed = tx.execute(
        "UPDATE work SET title = ?2, year = ?3, creator = ?4, article = CASE WHEN synopsis = ?5 THEN article END, synopsis = ?5, changed_at = ?6 WHERE id = ?1",
        params![id, title, edit.year, edit.creator, edit.synopsis, now.format(STAMP).to_string()],
    )?;
    if changed == 0 {
        return Err(Error::NotFound);
    }
    topics::set_for_work(&tx, id, &edit.topics)?;
    tx.commit()?;
    Ok(())
}

/// Replaces the tags of a work; see `tags::set_for_work`.
pub fn set_tags(conn: &mut Connection, id: i64, names: &[String], now: NaiveDateTime) -> Result<(), Error> {
    let tx = conn.transaction()?;
    touch(&tx, id, now)?;
    tags::set_for_work(&tx, id, names)?;
    tx.commit()?;
    Ok(())
}

pub fn delete(conn: &mut Connection, id: i64) -> Result<(), Error> {
    let tx = conn.transaction()?;
    if tx.execute("DELETE FROM work WHERE id = ?1", [id])? == 0 {
        return Err(Error::NotFound);
    }
    tx.commit()?;
    Ok(())
}

/// Deletes every work of a type with what hangs from it (passes, tags, collection places, journal), in one transaction.
/// Answers the names of the covers and banners, so the files go only after the rows.
pub fn delete_type(conn: &mut Connection, media_type: MediaType) -> Result<Vec<String>, Error> {
    let kind = to_text(&media_type);
    let tx = conn.transaction()?;
    let covers = {
        let mut ask = tx.prepare("SELECT cover FROM work WHERE media_type = ?1 AND cover IS NOT NULL UNION ALL SELECT banner FROM work WHERE media_type = ?1 AND banner IS NOT NULL")?;
        let rows = ask.query_map([&kind], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        rows
    };
    tx.execute("DELETE FROM work WHERE media_type = ?1", [&kind])?;
    tx.commit()?;
    Ok(covers)
}

// Every rule below touches changed_at; a missing work is NotFound.
pub(crate) fn touch(tx: &rusqlite::Transaction, id: i64, now: NaiveDateTime) -> Result<(), Error> {
    let n = tx.execute("UPDATE work SET changed_at = ?2 WHERE id = ?1", params![id, now.format(STAMP).to_string()])?;
    if n == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Whoever goes back to a finished work gets to what is new in it: that is not told again when they finish.
fn news_read(tx: &rusqlite::Transaction, id: i64) -> rusqlite::Result<()> {
    tx.execute("UPDATE news SET closed = 1 WHERE work_id = ?1 AND found IS NULL", [id])?;
    Ok(())
}

pub fn set_status(conn: &mut Connection, id: i64, status: Status, now: NaiveDateTime) -> Result<(), Error> {
    let today = now.date().to_string();
    let tx = conn.transaction()?;
    let old: String = tx.query_row("SELECT status FROM work WHERE id = ?1", [id], |r| r.get(0)).optional()?.ok_or(Error::NotFound)?;
    if old == to_text(&status) {
        return Ok(());
    }
    tx.execute("UPDATE work SET status = ?2 WHERE id = ?1", params![id, to_text(&status)])?;
    if old == to_text(&Status::Finished) {
        news_read(&tx, id)?;
    }
    touch(&tx, id, now)?;
    // A date the person chose wins: an automatic one is skipped if it would put the dates in reverse.
    let newest = "(SELECT max(id) FROM pass WHERE work_id = ?1)";
    match status {
        Status::InProgress => {
            tx.execute(&format!("UPDATE pass SET started_on = coalesce(started_on, ?2) WHERE id = {newest} AND (finished_on IS NULL OR finished_on >= ?2)"), params![id, today])?;
        }
        Status::Finished => {
            tx.execute(
                &format!("UPDATE pass SET finished_on = ?2, finished_time = ?3, in_journal = 1 WHERE id = {newest} AND finished_on IS NULL AND (started_on IS NULL OR started_on <= ?2)"),
                params![id, today, now.format(TIME).to_string()],
            )?;
            // A work with a known total is all done when it is finished.
            tx.execute(&format!("UPDATE pass SET done = (SELECT total FROM work WHERE id = ?1) WHERE id = {newest} AND (SELECT total FROM work WHERE id = ?1) IS NOT NULL"), [id])?;
            // Who finishes it has seen the seasons that began meanwhile, also those that no screen told of yet.
            crate::news::seasons_out(&tx, now.date())?;
            news_read(&tx, id)?;
        }
        Status::Dropped | Status::Planned => {
            // Doing it again is news: the entry comes back if it was hidden.
            tx.execute(
                "INSERT INTO event (work_id, kind, on_date, at_time) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (work_id, kind, on_date) DO UPDATE SET at_time = excluded.at_time, in_journal = 1",
                params![id, to_text(&status), today, now.format(TIME).to_string()],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn set_pass_dates(conn: &mut Connection, work_id: i64, pass_id: i64, started_on: Option<NaiveDate>, finished_on: Option<NaiveDate>, now: NaiveDateTime) -> Result<(), Error> {
    if started_on.zip(finished_on).is_some_and(|(s, f)| f < s) {
        return Err(Error::DatesReversed);
    }
    let tx = conn.transaction()?;
    // A pass of another work is as good as missing.
    let (old_start, old): (Option<String>, Option<String>) = tx
        .query_row("SELECT started_on, finished_on FROM pass WHERE id = ?1 AND work_id = ?2", [pass_id, work_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or(Error::NotFound)?;
    let started = started_on.map(|d| d.to_string());
    let finished = finished_on.map(|d| d.to_string());
    // Only the date being changed is checked: one stored while the clock was ahead must not lock the other.
    check_days(&[started_on.filter(|_| started != old_start), finished_on.filter(|_| finished != old)], now)?;
    // The time belongs to the day the person pressed Finished; another day makes it meaningless.
    tx.execute(
        "UPDATE pass SET started_on = ?2, finished_on = ?3, finished_time = CASE WHEN ?4 THEN finished_time END,
         in_journal = CASE WHEN ?3 IS NOT NULL AND NOT ?4 THEN 1 ELSE in_journal END WHERE id = ?1",
        params![pass_id, started, finished, old == finished],
    )?;
    touch(&tx, work_id, now)?;
    tx.commit()?;
    Ok(())
}

/// How long one time through it took, which wins over the length of a Source and over an Estimate.
pub fn set_pass_minutes(conn: &mut Connection, work_id: i64, pass_id: i64, minutes: Option<u32>, now: NaiveDateTime) -> Result<(), Error> {
    if minutes.is_some_and(|m| !(1..=MOST).contains(&m)) {
        return Err(Error::BadTime);
    }
    let tx = conn.transaction()?;
    // A pass of another work is as good as missing.
    if tx.execute("UPDATE pass SET minutes = ?3 WHERE id = ?1 AND work_id = ?2", params![pass_id, work_id, minutes])? == 0 {
        return Err(Error::NotFound);
    }
    touch(&tx, work_id, now)?;
    tx.commit()?;
    Ok(())
}

/// Says that two works belong together, or no longer do. It holds both ways.
pub fn set_link(conn: &mut Connection, id: i64, other: i64, linked: bool, now: NaiveDateTime) -> Result<(), Error> {
    if id == other {
        return Err(Error::BadLink);
    }
    let tx = conn.transaction()?;
    touch(&tx, id, now)?;
    media_type_of(&tx, other)?.ok_or(Error::NotFound)?;
    let how = if linked { "INSERT OR IGNORE INTO work_link (a, b) VALUES (?1, ?2)" } else { "DELETE FROM work_link WHERE a = ?1 AND b = ?2" };
    tx.execute(how, [id.min(other), id.max(other)])?;
    tx.commit()?;
    Ok(())
}

pub fn start_again(conn: &mut Connection, id: i64, now: NaiveDateTime) -> Result<(), Error> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE work SET status = 'in_progress' WHERE id = ?1", [id])?;
    news_read(&tx, id)?;
    touch(&tx, id, now)?;
    tx.execute("INSERT INTO pass (work_id, started_on) VALUES (?1, ?2)", params![id, now.date().to_string()])?;
    tx.commit()?;
    Ok(())
}

/// The type, the total and the number done of the newest pass, for the checks of the two functions below.
fn counted(tx: &Connection, id: i64) -> Result<(MediaType, Option<u32>, u32, Status), Error> {
    let (kind, total, done, status): (String, Option<u32>, u32, String) = tx
        .query_row(
            "SELECT media_type, total, coalesce((SELECT done FROM pass WHERE work_id = work.id ORDER BY id DESC LIMIT 1), 0), status FROM work WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;
    Ok((from_text(kind)?, total, done, from_text(status)?))
}

/// Writes the number done on the newest pass. A planned work starts, with the dates `set_status` gives it.
pub fn set_progress(conn: &mut Connection, id: i64, done: u32, now: NaiveDateTime) -> Result<(), Error> {
    let (kind, total, _, status) = counted(conn, id)?;
    if !kind.has_progress() {
        return Err(Error::NoProgress);
    }
    if done > 1_000_000 {
        return Err(Error::BadProgress);
    }
    if total.is_some_and(|t| done > t) {
        return Err(Error::DoneOverTotal);
    }
    if status == Status::Planned {
        set_status(conn, id, Status::InProgress, now)?;
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE pass SET done = ?2 WHERE id = (SELECT max(id) FROM pass WHERE work_id = ?1)", params![id, done])?;
    touch(&tx, id, now)?;
    let today = now.date().to_string();
    // Back where the day began, as after an Undo: nothing happened on it. An earlier pass went over the same numbers, so only this one counts.
    // shortcut: Finished chosen in the status fills `done` with no event, so an Undo right after that work goes on leaves one; keep the number of each day if it matters.
    let before: Option<u32> = tx
        .query_row(
            "SELECT done FROM event WHERE work_id = ?1 AND kind = 'progress' AND on_date < ?2
               AND on_date >= coalesce((SELECT started_on FROM pass WHERE work_id = ?1 ORDER BY id DESC LIMIT 1), '')
             ORDER BY on_date DESC LIMIT 1",
            params![id, today],
            |r| r.get(0),
        )
        .optional()?;
    if done == before.unwrap_or(0) {
        tx.execute("DELETE FROM event WHERE work_id = ?1 AND kind = 'progress' AND on_date = ?2", params![id, today])?;
    } else {
        tx.execute(
            "INSERT INTO event (work_id, kind, on_date, at_time, done) VALUES (?1, 'progress', ?2, ?3, ?4)
             ON CONFLICT (work_id, kind, on_date) DO UPDATE SET done = excluded.done, at_time = excluded.at_time, in_journal = 1",
            params![id, today, now.format(TIME).to_string(), done],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Sets or clears how many there are. The newest pass cannot be past it.
pub fn set_total(conn: &mut Connection, id: i64, total: Option<u32>, now: NaiveDateTime) -> Result<(), Error> {
    let (kind, _, done, _) = counted(conn, id)?;
    if !kind.has_total() {
        return Err(Error::NoProgress);
    }
    if total.is_some_and(|t| !(1..=1_000_000).contains(&t)) {
        return Err(Error::BadProgress);
    }
    if total.is_some_and(|t| done > t) {
        return Err(Error::DoneOverTotal);
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE work SET total = ?2 WHERE id = ?1", params![id, total])?;
    touch(&tx, id, now)?;
    tx.commit()?;
    Ok(())
}

pub fn set_score(conn: &mut Connection, id: i64, score: Option<u8>, now: NaiveDateTime) -> Result<(), Error> {
    if score.is_some_and(|s| s > 100) {
        return Err(Error::BadScore);
    }
    let today = now.date().to_string();
    let tx = conn.transaction()?;
    tx.execute("UPDATE work SET score = ?2 WHERE id = ?1", params![id, score])?;
    touch(&tx, id, now)?;
    match score {
        Some(s) => tx.execute(
            "INSERT INTO event (work_id, kind, on_date, at_time, score) VALUES (?1, 'scored', ?2, ?3, ?4)
             ON CONFLICT (work_id, kind, on_date) DO UPDATE SET score = excluded.score, at_time = excluded.at_time, in_journal = 1",
            params![id, today, now.format(TIME).to_string(), s],
        )?,
        None => tx.execute("DELETE FROM event WHERE work_id = ?1 AND kind = 'scored' AND on_date = ?2", params![id, today])?,
    };
    tx.commit()?;
    Ok(())
}

pub fn set_review(conn: &mut Connection, id: i64, review: &str, now: NaiveDateTime) -> Result<(), Error> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE work SET review = ?2 WHERE id = ?1", params![id, review])?;
    touch(&tx, id, now)?;
    if !review.trim().is_empty() {
        tx.execute(
            "INSERT INTO event (work_id, kind, on_date, at_time) VALUES (?1, 'reviewed', ?2, ?3)
             ON CONFLICT (work_id, kind, on_date) DO UPDATE SET at_time = excluded.at_time, in_journal = 1",
            params![id, now.date().to_string(), now.format(TIME).to_string()],
        )?;
    } else {
        tx.execute("DELETE FROM event WHERE work_id = ?1 AND kind = 'reviewed' AND on_date = ?2", params![id, now.date().to_string()])?;
    }
    tx.commit()?;
    Ok(())
}

/// The pictures a work can have.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Picture {
    Cover,
    Banner,
}

pub fn set_cover(conn: &mut Connection, id: i64, cover: Option<&str>, now: NaiveDateTime) -> Result<Option<String>, Error> {
    set_picture(conn, id, Picture::Cover, cover, now)
}

/// Sets or clears the name of the cover or the banner and returns the old one, so the caller can delete that file.
pub fn set_picture(conn: &mut Connection, id: i64, which: Picture, name: Option<&str>, now: NaiveDateTime) -> Result<Option<String>, Error> {
    let column = match which {
        Picture::Cover => "cover",
        Picture::Banner => "banner",
    };
    let tx = conn.transaction()?;
    let old: Option<String> = tx.query_row(&format!("SELECT {column} FROM work WHERE id = ?1"), [id], |r| r.get(0)).optional()?.ok_or(Error::NotFound)?;
    tx.execute(&format!("UPDATE work SET {column} = ?2 WHERE id = ?1"), params![id, name])?;
    if which == Picture::Cover {
        set_cover_small(&tx, id, false)?;
    }
    touch(&tx, id, now)?;
    tx.commit()?;
    Ok(old)
}

/// Whether the cover is a small one, that another Source may replace. A cover the person chose never is.
pub(crate) fn set_cover_small(conn: &Connection, id: i64, small: bool) -> rusqlite::Result<()> {
    conn.execute("UPDATE work SET cover_small = ?2 WHERE id = ?1", params![id, small]).map(|_| ())
}

pub fn all_topics(conn: &Connection) -> Result<Vec<String>, Error> {
    Ok(conn
        .prepare("SELECT name FROM topic ORDER BY name COLLATE NOCASE")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{Offer, OfferKind};

    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn new_work(title: &str) -> NewWork {
        NewWork { media_type: MediaType::Movie, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false }
    }

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn count(conn: &Connection, table: &str) -> i64 {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn delete_type_removes_only_that_type() {
        let (_d, mut c) = setup();
        let movie = create(&mut c, &new_work("Movie"), now()).unwrap();
        let book = create(&mut c, &NewWork { media_type: MediaType::Book, ..new_work("Book") }, now()).unwrap();
        set_cover(&mut c, movie, Some("own-1-1.png"), now()).unwrap();
        set_cover(&mut c, book, Some("own-2-1.png"), now()).unwrap();
        set_tags(&mut c, movie, &["Owned".into()], now()).unwrap();
        set_tags(&mut c, book, &["Owned".into()], now()).unwrap();
        let both = crate::collections::create(&c, "Mixed", "", now()).unwrap();
        crate::collections::add(&c, both, movie).unwrap();
        crate::collections::add(&c, both, book).unwrap();
        assert_eq!(delete_type(&mut c, MediaType::Movie).unwrap(), ["own-1-1.png"]);
        assert_eq!(list(&c).unwrap().iter().map(|w| w.id).collect::<Vec<_>>(), [book]);
        assert_eq!(count(&c, "pass"), 1);
        assert_eq!(get(&c, book).unwrap().tags, ["Owned"]);
        assert_eq!(crate::collections::get(&c, both).unwrap().work_ids, [book]);
        assert_eq!(delete_type(&mut c, MediaType::Movie).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn media_type_of_reads_one_work() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &NewWork { media_type: MediaType::Book, ..new_work("Dune") }, now()).unwrap();
        assert_eq!((media_type_of(&c, id).unwrap(), media_type_of(&c, id + 1).unwrap()), (Some(MediaType::Book), None));
    }

    #[test]
    fn keeps_text_exactly() {
        let (_d, mut c) = setup();
        let title = "O'Brien <b>\"進撃\" 🎬";
        let id = create(&mut c, &new_work(title), now()).unwrap();
        assert_eq!(get(&c, id).unwrap().title, title);
        assert_eq!(list(&c).unwrap()[0].title, title);
    }

    #[test]
    fn trims_title_and_rejects_empty() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("  Dune "), now()).unwrap();
        assert_eq!(get(&c, id).unwrap().title, "Dune");
        assert!(matches!(create(&mut c, &new_work("   "), now()), Err(Error::EmptyTitle)));
    }

    #[test]
    fn year_is_optional_and_checked() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        assert!(create(&mut c, &w, now()).is_ok());
        for y in [0, 10000] {
            w.year = Some(y);
            assert!(matches!(create(&mut c, &w, now()), Err(Error::BadYear)));
        }
    }

    #[test]
    fn topics_keep_order_and_merge_case() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.topics = ["Grief", "horror", "Horror", "  ", "ação", "Ação"].map(String::from).to_vec();
        let id = create(&mut c, &w, now()).unwrap();
        assert_eq!(get(&c, id).unwrap().topics, ["Grief", "Horror", "ação"]);
    }

    #[test]
    fn new_topic_is_created() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.topics = vec!["Moral decay".into()];
        create(&mut c, &w, now()).unwrap();
        assert!(all_topics(&c).unwrap().contains(&"Moral decay".to_string()));
    }

    #[test]
    fn finished_without_date_stays_blank() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.status = Status::Finished;
        let id = create(&mut c, &w, now()).unwrap();
        let passes = get(&c, id).unwrap().passes;
        assert_eq!(passes.len(), 1);
        assert_eq!(passes[0].finished_on, None);
    }

    #[test]
    fn delete_removes_everything() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.topics = vec!["Grief".into()];
        let a = create(&mut c, &w, now()).unwrap();
        let b = create(&mut c, &new_work("B"), now()).unwrap();
        delete(&mut c, a).unwrap();
        assert_eq!(count(&c, "work"), 1);
        assert_eq!(count(&c, "pass"), 1);
        assert_eq!(count(&c, "event"), 1);
        assert_eq!(count(&c, "work_topic"), 0);
        assert!(get(&c, b).is_ok());
    }

    #[test]
    fn missing_work_is_not_found() {
        let (_d, mut c) = setup();
        let e = WorkEdit { title: "A".into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![] };
        assert!(matches!(get(&c, 999), Err(Error::NotFound)));
        assert!(matches!(edit(&mut c, 999, &e, now()), Err(Error::NotFound)));
        assert!(matches!(delete(&mut c, 999), Err(Error::NotFound)));
    }

    #[test]
    fn planned_work_records_event() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        let on: String = c.query_row("SELECT on_date FROM event WHERE work_id = ?1 AND kind = 'planned'", [id], |r| r.get(0)).unwrap();
        assert_eq!(on, "2026-12-04");
        let mut w = new_work("B");
        w.status = Status::Finished;
        create(&mut c, &w, now()).unwrap();
        assert_eq!(count(&c, "event"), 1);
    }

    #[test]
    fn non_ascii_topic_merges_across_works() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.topics = vec!["ação".into()];
        create(&mut c, &w, now()).unwrap();
        w.topics = vec!["Ação".into()];
        let id = create(&mut c, &w, now()).unwrap();
        let all: Vec<_> = all_topics(&c).unwrap().into_iter().filter(|t| t.to_lowercase() == "ação").collect();
        assert_eq!(all, ["ação"]);
        assert_eq!(get(&c, id).unwrap().topics, ["ação"]);
    }

    #[test]
    fn each_time_through_a_work_has_its_own_time() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &NewWork { media_type: MediaType::Book, status: Status::Finished, ..new_work("A") }, now()).unwrap();
        c.execute_batch("UPDATE work SET total = 320; UPDATE pass SET done = 320").unwrap();
        c.execute("INSERT INTO pass (work_id, finished_on, done) VALUES (?1, '2026-01-02', 320)", [id]).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.spent, Spent { minutes: 0, estimated: 704 }, "two times, both guessed");
        set_pass_minutes(&mut c, id, w.passes[0].id, Some(500), now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!((w.passes[0].minutes, w.passes[1].minutes, w.spent), (Some(500), None, Spent { minutes: 500, estimated: 352 }));
        let ask = |c: &mut Connection, work, pass, m| set_pass_minutes(c, work, pass, m, now());
        assert!(matches!(ask(&mut c, id, w.passes[0].id, Some(0)), Err(Error::BadTime)));
        assert!(matches!(ask(&mut c, id, w.passes[0].id, Some(600_001)), Err(Error::BadTime)));
        let other = create(&mut c, &new_work("B"), now()).unwrap();
        assert!(matches!(ask(&mut c, other, w.passes[0].id, Some(5)), Err(Error::NotFound)), "a pass of another work");
        ask(&mut c, id, w.passes[0].id, None).unwrap();
        assert_eq!(get(&c, id).unwrap().spent.estimated, 704);
    }

    #[test]
    fn a_link_holds_both_ways_and_goes_with_either_work() {
        let (_d, mut c) = setup();
        let ids: Vec<i64> = ["Book", "Movie", "Game"].iter().map(|t| create(&mut c, &new_work(t), now()).unwrap()).collect();
        let links = |c: &Connection, id| get(c, id).unwrap().links;
        set_link(&mut c, ids[1], ids[0], true, now()).unwrap();
        set_link(&mut c, ids[0], ids[1], true, now()).unwrap(); // said twice is said once
        set_link(&mut c, ids[0], ids[2], true, now()).unwrap();
        assert_eq!((links(&c, ids[0]), links(&c, ids[1])), (vec![ids[1], ids[2]], vec![ids[0]]));
        assert!(matches!(set_link(&mut c, ids[0], ids[0], true, now()), Err(Error::BadLink)));
        assert!(matches!(set_link(&mut c, ids[0], 99, true, now()), Err(Error::NotFound)));
        set_link(&mut c, ids[2], ids[0], false, now()).unwrap();
        assert_eq!(links(&c, ids[0]), [ids[1]]);
        delete(&mut c, ids[1]).unwrap();
        assert!(links(&c, ids[0]).is_empty());
    }

    #[test]
    fn malformed_stored_date_is_an_error() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        c.execute("UPDATE work SET added_on = 'garbage'", []).unwrap();
        assert!(get(&c, id).is_err());
        c.execute("UPDATE work SET added_on = '2026-12-04'", []).unwrap();
        c.execute("UPDATE pass SET finished_on = '12/04/2026'", []).unwrap();
        assert!(get(&c, id).is_err());
    }

    fn day(d: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    fn events(c: &Connection, id: i64, kind: &str) -> Vec<(String, Option<i64>)> {
        c.prepare("SELECT on_date, score FROM event WHERE work_id = ?1 AND kind = ?2 ORDER BY on_date").unwrap()
            .query_map(params![id, kind], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }

    fn changed_at(c: &Connection, id: i64) -> String {
        c.query_row("SELECT changed_at FROM work WHERE id = ?1", [id], |r| r.get(0)).unwrap()
    }

    fn finished_time(c: &Connection, pass_id: i64) -> Option<String> {
        c.query_row("SELECT finished_time FROM pass WHERE id = ?1", [pass_id], |r| r.get(0)).unwrap()
    }

    #[test]
    fn starting_sets_today() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.status, Status::InProgress);
        assert_eq!(w.passes[0].started_on, Some(d(2026, 12, 4)));
        let pid = w.passes[0].id;
        set_pass_dates(&mut c, id, pid, Some(d(2026, 11, 1)), None, now()).unwrap();
        set_status(&mut c, id, Status::Planned, now()).unwrap();
        set_status(&mut c, id, Status::InProgress, day(5)).unwrap();
        assert_eq!(get(&c, id).unwrap().passes[0].started_on, Some(d(2026, 11, 1)));
    }

    #[test]
    fn finishing_sets_today() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.passes[0].finished_on, Some(d(2026, 12, 4)));
        let pid = w.passes[0].id;
        set_pass_dates(&mut c, id, pid, None, Some(d(2026, 10, 1)), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        set_status(&mut c, id, Status::Finished, day(5)).unwrap();
        assert_eq!(get(&c, id).unwrap().passes[0].finished_on, Some(d(2026, 10, 1)));
    }

    #[test]
    fn finishing_now_keeps_the_time() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        let late = d(2026, 12, 4).and_hms_opt(22, 40, 0).unwrap();
        set_status(&mut c, id, Status::Finished, late).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        assert_eq!(finished_time(&c, pid).as_deref(), Some("22:40"));
        set_pass_dates(&mut c, id, pid, None, Some(d(2026, 12, 4)), now()).unwrap();
        assert_eq!(finished_time(&c, pid).as_deref(), Some("22:40"));
        set_pass_dates(&mut c, id, pid, None, Some(d(2026, 12, 3)), now()).unwrap();
        assert_eq!(finished_time(&c, pid), None);
    }

    #[test]
    fn finished_with_a_date_keeps_date_and_blank_time() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.status = Status::Finished;
        w.finished_on = Some(d(2026, 1, 1));
        let id = create(&mut c, &w, now()).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        assert_eq!(finished_time(&c, pid), None);
        set_status(&mut c, id, Status::Dropped, now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        assert_eq!(get(&c, id).unwrap().passes[0].finished_on, Some(d(2026, 1, 1)));
        assert_eq!(finished_time(&c, pid), None);
    }

    #[test]
    fn finished_today_keeps_the_time_and_a_typed_today_does_not() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.status = Status::Finished;
        w.finished_now = true;
        w.finished_on = Some(d(2026, 1, 1)); // not read
        let id = create(&mut c, &w, now()).unwrap();
        let p = get(&c, id).unwrap().passes[0].clone();
        assert_eq!((p.finished_on, finished_time(&c, p.id).as_deref()), (Some(d(2026, 12, 4)), Some("10:30")));
        // "Another date" that happens to be today was typed by the person, who said no time.
        w.finished_now = false;
        w.finished_on = Some(d(2026, 12, 4));
        let id = create(&mut c, &w, now()).unwrap();
        let p = get(&c, id).unwrap().passes[0].clone();
        assert_eq!((p.finished_on, finished_time(&c, p.id)), (Some(d(2026, 12, 4)), None));
        // A work that is not finished has no finish.
        w.status = Status::Dropped;
        w.finished_now = true;
        let id = create(&mut c, &w, now()).unwrap();
        let p = get(&c, id).unwrap().passes[0].clone();
        assert_eq!((p.finished_on, finished_time(&c, p.id)), (None, None));
    }

    #[test]
    fn dates_go_from_1900_to_today() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.status = Status::Finished;
        for bad in [d(1899, 12, 31), d(2026, 12, 5)] {
            w.finished_on = Some(bad);
            assert!(matches!(create(&mut c, &w, now()), Err(Error::BadDate)), "{bad}");
        }
        assert_eq!(count(&c, "work"), 0);
        w.finished_on = Some(d(1900, 1, 1));
        let id = create(&mut c, &w, now()).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        for (start, end) in [(Some(d(1899, 12, 31)), None), (Some(d(2026, 12, 5)), None), (None, Some(d(2026, 12, 5)))] {
            assert!(matches!(set_pass_dates(&mut c, id, pid, start, end, now()), Err(Error::BadDate)), "{start:?} {end:?}");
        }
        assert_eq!(get(&c, id).unwrap().passes[0].finished_on, Some(d(1900, 1, 1)));
        set_pass_dates(&mut c, id, pid, Some(d(1900, 1, 1)), Some(d(2026, 12, 4)), now()).unwrap();
    }

    #[test]
    fn dates_stored_by_a_clock_that_was_ahead_can_still_be_cleared() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, day(20)).unwrap();
        set_status(&mut c, id, Status::Finished, day(21)).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        // The clock went back to the 4th: each date can be cleared on its own, as the screen sends it.
        set_pass_dates(&mut c, id, pid, None, Some(d(2026, 12, 21)), now()).unwrap();
        set_pass_dates(&mut c, id, pid, None, None, now()).unwrap();
        assert!(matches!(set_pass_dates(&mut c, id, pid, None, Some(d(2026, 12, 21)), now()), Err(Error::BadDate)));
    }

    #[test]
    fn leaving_finished_keeps_dates() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        set_status(&mut c, id, Status::Finished, day(6)).unwrap();
        set_score(&mut c, id, Some(80), now()).unwrap();
        set_review(&mut c, id, "good", now()).unwrap();
        let before = get(&c, id).unwrap();
        set_status(&mut c, id, Status::Dropped, day(7)).unwrap();
        let after = get(&c, id).unwrap();
        assert_eq!(after.status, Status::Dropped);
        assert_eq!(after.passes, before.passes);
        assert_eq!((after.score, after.review), (Some(80), "good".to_string()));
    }

    #[test]
    fn reversed_dates_are_refused() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        let r = set_pass_dates(&mut c, id, pid, Some(d(2026, 5, 2)), Some(d(2026, 5, 1)), day(9));
        assert!(matches!(r, Err(Error::DatesReversed)));
        let w = get(&c, id).unwrap();
        assert_eq!((w.passes[0].started_on, w.passes[0].finished_on), (None, None));
        let at: String = c.query_row("SELECT changed_at FROM work", [], |r| r.get(0)).unwrap();
        assert_eq!(at, "2026-12-04 10:30:00");
        set_pass_dates(&mut c, id, pid, Some(d(2026, 5, 1)), Some(d(2026, 5, 1)), day(9)).unwrap();
        let at: String = c.query_row("SELECT changed_at FROM work", [], |r| r.get(0)).unwrap();
        assert_eq!(at, "2026-12-09 10:30:00");
    }

    #[test]
    fn card_has_the_latest_finish() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        assert_eq!(list(&c).unwrap()[0].finished_on, None);
        c.execute("UPDATE pass SET finished_on = '2024-01-02' WHERE work_id = ?1", [id]).unwrap();
        c.execute("INSERT INTO pass (work_id, finished_on) VALUES (?1, '2025-03-04')", [id]).unwrap();
        c.execute("INSERT INTO pass (work_id) VALUES (?1)", [id]).unwrap();
        assert_eq!(list(&c).unwrap()[0].finished_on, Some(d(2025, 3, 4)));
    }

    #[test]
    fn again_opens_a_new_pass() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        set_score(&mut c, id, Some(70), now()).unwrap();
        set_review(&mut c, id, "r", now()).unwrap();
        start_again(&mut c, id, day(8)).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.status, Status::InProgress);
        assert_eq!(w.passes.len(), 2);
        assert_eq!((w.passes[1].started_on, w.passes[1].finished_on), (Some(d(2026, 12, 8)), None));
        assert_eq!(w.passes[0].finished_on, Some(d(2026, 12, 4)));
        assert_eq!((w.score, w.review.as_str()), (Some(70), "r"));
        assert_eq!(changed_at(&c, id), "2026-12-08 10:30:00");
        // dates now refer to the newest pass
        set_status(&mut c, id, Status::Finished, day(9)).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.passes[0].finished_on, Some(d(2026, 12, 4)));
        assert_eq!(w.passes[1].finished_on, Some(d(2026, 12, 9)));
    }

    #[test]
    fn score_limits() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        for s in [0, 100] {
            set_score(&mut c, id, Some(s), now()).unwrap();
            assert_eq!(get(&c, id).unwrap().score, Some(s));
        }
        assert!(matches!(set_score(&mut c, id, Some(101), now()), Err(Error::BadScore)));
        assert_eq!(get(&c, id).unwrap().score, Some(100));
        set_score(&mut c, id, None, now()).unwrap();
        assert_eq!(get(&c, id).unwrap().score, None);
    }

    #[test]
    fn score_does_not_need_finished() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_score(&mut c, id, Some(90), now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!((w.status, w.score), (Status::Planned, Some(90)));
    }

    #[test]
    fn same_day_score_is_one_event() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_score(&mut c, id, Some(80), now()).unwrap();
        set_score(&mut c, id, Some(90), now()).unwrap();
        assert_eq!(events(&c, id, "scored"), [("2026-12-04".to_string(), Some(90))]);
        set_score(&mut c, id, Some(95), day(5)).unwrap();
        assert_eq!(events(&c, id, "scored").len(), 2);
    }

    #[test]
    fn removing_score_same_day_removes_event() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_score(&mut c, id, Some(80), now()).unwrap();
        set_score(&mut c, id, None, now()).unwrap();
        assert!(events(&c, id, "scored").is_empty());
        set_score(&mut c, id, Some(80), now()).unwrap();
        set_score(&mut c, id, None, day(5)).unwrap();
        assert_eq!(events(&c, id, "scored").len(), 1);
    }

    #[test]
    fn dropping_records_event() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::Dropped, now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        set_status(&mut c, id, Status::Dropped, now()).unwrap();
        assert_eq!(events(&c, id, "dropped").len(), 1);
    }

    #[test]
    fn back_to_planned_records_one_event_per_day() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        set_status(&mut c, id, Status::Planned, now()).unwrap();
        assert_eq!(events(&c, id, "planned").len(), 1);
        set_status(&mut c, id, Status::InProgress, day(5)).unwrap();
        set_status(&mut c, id, Status::Planned, day(5)).unwrap();
        assert_eq!(events(&c, id, "planned").len(), 2);
    }

    #[test]
    fn same_status_changes_nothing() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        let before = get(&c, id).unwrap();
        set_status(&mut c, id, Status::Finished, day(9)).unwrap();
        assert_eq!(get(&c, id).unwrap().passes, before.passes);
        assert_eq!(changed_at(&c, id), "2026-12-04 10:30:00");
        let mut w = new_work("B");
        w.status = Status::Finished;
        let b = create(&mut c, &w, now()).unwrap();
        set_status(&mut c, b, Status::Finished, now()).unwrap();
        assert_eq!(get(&c, b).unwrap().passes[0].finished_on, None);
    }

    #[test]
    fn review_keeps_line_breaks() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_review(&mut c, id, "a\n\nb <i>", now()).unwrap();
        assert_eq!(get(&c, id).unwrap().review, "a\n\nb <i>");
    }

    #[test]
    fn changes_touch_changed_at() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_review(&mut c, id, "x", day(6)).unwrap();
        assert_eq!(list(&c).unwrap()[0].changed_at, "2026-12-06 10:30:00");
        set_score(&mut c, id, Some(1), day(7)).unwrap();
        assert_eq!(list(&c).unwrap()[0].changed_at, "2026-12-07 10:30:00");
        set_status(&mut c, id, Status::Dropped, day(8)).unwrap();
        assert_eq!(list(&c).unwrap()[0].changed_at, "2026-12-08 10:30:00");
    }

    #[test]
    fn unknown_ids_are_not_found() {
        let (_d, mut c) = setup();
        assert!(matches!(set_status(&mut c, 9, Status::Dropped, now()), Err(Error::NotFound)));
        assert!(matches!(set_pass_dates(&mut c, 9, 9, None, None, now()), Err(Error::NotFound)));
        assert!(matches!(start_again(&mut c, 9, now()), Err(Error::NotFound)));
        assert!(matches!(set_score(&mut c, 9, Some(5), now()), Err(Error::NotFound)));
        assert!(matches!(set_review(&mut c, 9, "x", now()), Err(Error::NotFound)));
        assert_eq!(count(&c, "event"), 0);
        assert_eq!(count(&c, "pass"), 0);
    }

    #[test]
    fn starting_never_contradicts_a_chosen_finish() {
        let (_d, mut c) = setup();
        let mut w = new_work("A");
        w.status = Status::Finished;
        w.finished_on = Some(d(2024, 1, 1));
        let id = create(&mut c, &w, now()).unwrap();
        set_status(&mut c, id, Status::InProgress, now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!(w.status, Status::InProgress);
        assert_eq!((w.passes[0].started_on, w.passes[0].finished_on), (None, Some(d(2024, 1, 1))));
    }

    #[test]
    fn finishing_never_contradicts_a_chosen_start() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        let pid = get(&c, id).unwrap().passes[0].id;
        set_pass_dates(&mut c, id, pid, Some(d(2026, 12, 20)), None, day(20)).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap(); // the clock of the computer went back
        let w = get(&c, id).unwrap();
        assert_eq!(w.status, Status::Finished);
        assert_eq!((w.passes[0].started_on, w.passes[0].finished_on), (Some(d(2026, 12, 20)), None));
        assert_eq!(finished_time(&c, pid), None);
    }

    #[test]
    fn an_older_score_never_takes_the_place_of_a_newer_one() {
        let (_dir, mut c) = setup();
        let on = |day: &str| NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap().and_hms_opt(10, 0, 0).unwrap();
        let score = |value: f64, on: Option<&str>| crate::found::Rating { on: on.map(|d| d.parse().unwrap()), ..crate::sources::text::rating("rotten_tomatoes", value, 100, None, Some("wikidata")) };
        let mut d = crate::sources::order::empty("tmdb", "movie/1", MediaType::Movie);
        d.title = "Rated".into();
        d.ratings = vec![score(87.0, Some("2022-11-29"))];
        let Created::New(id) = create_from_source(&mut c, &d, on("2026-12-04")).unwrap() else { panic!("not new") };
        let kept = |c: &Connection| get(c, id).unwrap().ratings.into_iter().map(|r| (r.shown, r.fetched_on.to_string())).collect::<Vec<_>>();
        assert_eq!(kept(&c), [("87%".to_string(), "2022-11-29".to_string())], "with the day the score is from");
        for (rating, want) in [(score(88.0, None), ("88%", "2026-12-05")), (score(80.0, Some("2020-01-01")), ("88%", "2026-12-05")), (score(89.0, Some("2026-12-06")), ("89%", "2026-12-06"))] {
            d.ratings = vec![rating];
            let tx = c.transaction().unwrap();
            refresh_from_source(&tx, id, &d, None, on("2026-12-05"), &[]).unwrap();
            tx.commit().unwrap();
            assert_eq!(kept(&c), [(want.0.to_string(), want.1.to_string())]);
        }
    }

    #[test]
    fn older_pass_is_left_alone() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        start_again(&mut c, id, day(8)).unwrap();
        let late = d(2026, 12, 9).and_hms_opt(8, 15, 0).unwrap();
        set_status(&mut c, id, Status::Finished, late).unwrap();
        let p = get(&c, id).unwrap().passes;
        assert_eq!((p[0].finished_on, p[1].finished_on), (Some(d(2026, 12, 4)), Some(d(2026, 12, 9))));
        assert_eq!(finished_time(&c, p[0].id).as_deref(), Some("10:30"));
        assert_eq!(finished_time(&c, p[1].id).as_deref(), Some("08:15"));
        set_pass_dates(&mut c, id, p[0].id, Some(d(2026, 11, 1)), Some(d(2026, 11, 2)), day(10)).unwrap();
        assert_eq!(get(&c, id).unwrap().passes[1], p[1]);
        assert_eq!(finished_time(&c, p[1].id).as_deref(), Some("08:15"));
    }

    // Everything one work owns, so a stray write to another work shows.
    fn snapshot(c: &Connection, id: i64) -> String {
        let ev: Vec<_> = ["planned", "dropped", "scored"].iter().map(|k| events(c, id, k)).collect();
        let w = get(c, id).unwrap();
        let times: Vec<_> = w.passes.iter().map(|p| finished_time(c, p.id)).collect();
        format!("{}|{}|{:?}|{:?}", serde_json::to_string(&w).unwrap(), changed_at(c, id), ev, times)
    }

    #[test]
    fn only_the_right_work_changes() {
        let (_d, mut c) = setup();
        let a = create(&mut c, &new_work("A"), now()).unwrap();
        start_again(&mut c, a, day(5)).unwrap(); // pass 2 belongs to A
        let b = create(&mut c, &new_work("B"), now()).unwrap(); // pass 3 is the newest of the table
        let (a_pass, b_pass) = (get(&c, a).unwrap().passes[1].id, get(&c, b).unwrap().passes[0].id);
        assert_eq!((a, b, a_pass, b_pass), (1, 2, 2, 3)); // pass id 2 equals work id 2 on purpose
        let before = snapshot(&c, b);
        set_pass_dates(&mut c, a, a_pass, None, None, day(6)).unwrap();
        set_status(&mut c, a, Status::Planned, day(6)).unwrap();
        set_status(&mut c, a, Status::InProgress, day(7)).unwrap();
        set_status(&mut c, a, Status::Finished, day(8)).unwrap();
        set_pass_dates(&mut c, a, a_pass, Some(d(2026, 12, 7)), Some(d(2026, 12, 9)), day(9)).unwrap();
        set_score(&mut c, a, Some(50), day(10)).unwrap();
        assert_eq!(snapshot(&c, b), before);
        let w = get(&c, a).unwrap();
        assert_eq!((w.passes[1].started_on, w.passes[1].finished_on, w.score), (Some(d(2026, 12, 7)), Some(d(2026, 12, 9)), Some(50)));
        assert_eq!(changed_at(&c, a), "2026-12-10 10:30:00");
        // each rule alone reaches A's newest pass and not B's
        set_pass_dates(&mut c, a, a_pass, None, None, day(11)).unwrap();
        set_status(&mut c, a, Status::InProgress, day(12)).unwrap();
        assert_eq!(get(&c, a).unwrap().passes[1].started_on, Some(d(2026, 12, 12)));
        set_status(&mut c, a, Status::Finished, day(13)).unwrap();
        assert_eq!(get(&c, a).unwrap().passes[1].finished_on, Some(d(2026, 12, 13)));
        assert_eq!(snapshot(&c, b), before);
    }

    #[test]
    fn a_pass_of_another_work_changes_nothing() {
        let (_d, mut c) = setup();
        let a = create(&mut c, &new_work("A"), now()).unwrap();
        let b = create(&mut c, &new_work("B"), now()).unwrap();
        let b_pass = get(&c, b).unwrap().passes[0].id;
        let before = snapshot(&c, b);
        let r = set_pass_dates(&mut c, a, b_pass, Some(d(2026, 1, 1)), None, day(9));
        assert!(matches!(r, Err(Error::NotFound)));
        assert_eq!(snapshot(&c, b), before);
        assert_eq!(changed_at(&c, a), "2026-12-04 10:30:00");
    }

    #[test]
    fn cover_is_set_and_the_old_name_comes_back() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("A"), now()).unwrap();
        assert_eq!(set_cover(&mut c, id, Some("own-1-1.png"), day(5)).unwrap(), None);
        assert_eq!(get(&c, id).unwrap().cover.as_deref(), Some("own-1-1.png"));
        assert_eq!(changed_at(&c, id), "2026-12-05 10:30:00");
        assert_eq!(set_cover(&mut c, id, None, day(6)).unwrap().as_deref(), Some("own-1-1.png"));
        assert_eq!(get(&c, id).unwrap().cover, None);
        assert!(matches!(set_cover(&mut c, 9, Some("own-1-2.png"), now()), Err(Error::NotFound)));
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        for e in [Error::EmptyTitle, Error::BadYear, Error::NotFound, Error::DatesReversed, Error::BadDate, Error::BadScore, Error::Sql(rusqlite::Error::QueryReturnedNoRows)] {
            whole_sentence(&e);
        }
    }

    fn typed(media_type: MediaType, total: Option<u32>, c: &mut Connection) -> i64 {
        let mut w = new_work("A");
        w.media_type = media_type;
        let id = create(c, &w, now()).unwrap();
        if total.is_some() {
            set_total(c, id, total, now()).unwrap();
        }
        id
    }

    #[test]
    fn progress_moves_a_planned_work_and_records_the_day() {
        let (_d, mut c) = setup();
        let id = typed(MediaType::Manga, Some(12), &mut c);
        set_progress(&mut c, id, 5, now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!((w.status, w.passes[0].started_on, w.passes[0].done), (Status::InProgress, Some(d(2026, 12, 4)), 5));
        let rows = |c: &Connection| -> Vec<(i64, Option<String>)> {
            c.prepare("SELECT done, at_time FROM event WHERE work_id = ?1 AND kind = 'progress'").unwrap()
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
        };
        assert_eq!(rows(&c), [(5, Some("10:30".into()))]);
        set_progress(&mut c, id, 7, day(4)).unwrap();
        assert_eq!(rows(&c), [(7, Some("10:30".into()))]);
        assert_eq!(get(&c, id).unwrap().passes[0].done, 7);
    }

    #[test]
    fn progress_put_back_where_the_day_began_leaves_nothing_on_it() {
        let (_d, mut c) = setup();
        let id = typed(MediaType::Series, Some(62), &mut c);
        let rows = |c: &Connection| -> Vec<(String, i64)> {
            c.prepare("SELECT on_date, done FROM event WHERE work_id = ?1 AND kind = 'progress' ORDER BY on_date").unwrap()
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
        };
        set_progress(&mut c, id, 1, day(4)).unwrap();
        set_progress(&mut c, id, 0, day(4)).unwrap();
        assert_eq!(rows(&c), []);
        set_progress(&mut c, id, 9, day(4)).unwrap();
        set_progress(&mut c, id, 10, day(5)).unwrap();
        set_progress(&mut c, id, 9, day(5)).unwrap();
        assert_eq!(rows(&c), [("2026-12-04".to_string(), 9)]);
        assert_eq!(get(&c, id).unwrap().passes[0].done, 9);

        // Watched again: the ninth episode is news, although the first time stopped at the same number.
        set_status(&mut c, id, Status::Finished, day(6)).unwrap();
        start_again(&mut c, id, day(7)).unwrap();
        for done in [1, 0] {
            set_progress(&mut c, id, done, day(7)).unwrap();
        }
        assert_eq!(rows(&c).len(), 1);
        for done in [8, 9] {
            set_progress(&mut c, id, done, day(7)).unwrap();
        }
        assert_eq!(rows(&c), [("2026-12-04".to_string(), 9), ("2026-12-07".to_string(), 9)]);
    }

    #[test]
    fn progress_edges() {
        let (_d, mut c) = setup();
        let id = typed(MediaType::Series, Some(10), &mut c);
        assert!(matches!(set_progress(&mut c, id, 11, now()), Err(Error::DoneOverTotal)));
        assert!(matches!(set_progress(&mut c, id, 1_000_001, now()), Err(Error::BadProgress)));
        assert_eq!(get(&c, id).unwrap().status, Status::Planned);
        set_progress(&mut c, id, 5, now()).unwrap();
        assert!(matches!(set_total(&mut c, id, Some(3), now()), Err(Error::DoneOverTotal)));
        assert!(matches!(set_total(&mut c, id, Some(0), now()), Err(Error::BadProgress)));
        assert!(matches!(set_total(&mut c, id, Some(1_000_001), now()), Err(Error::BadProgress)));
        set_total(&mut c, id, None, now()).unwrap();
        set_progress(&mut c, id, 500, now()).unwrap();
        let board = typed(MediaType::BoardGame, None, &mut c);
        assert!(matches!(set_progress(&mut c, board, 1, now()), Err(Error::NoProgress)));
        // The hours of a game are only counted: no number of them is the end.
        let game = typed(MediaType::Game, None, &mut c);
        assert!(matches!(set_total(&mut c, game, Some(27), now()), Err(Error::NoProgress)));
        set_progress(&mut c, game, 800, now()).unwrap();
        set_status(&mut c, game, Status::Finished, now()).unwrap();
        assert_eq!((get(&c, game).unwrap().passes[0].done, get(&c, game).unwrap().total), (800, None));
        assert!(matches!(set_progress(&mut c, 999, 1, now()), Err(Error::NotFound)));
        assert!(matches!(set_total(&mut c, 999, None, now()), Err(Error::NotFound)));
    }

    #[test]
    fn finish_fills_and_again_restarts() {
        let (_d, mut c) = setup();
        let id = typed(MediaType::Manga, Some(12), &mut c);
        set_progress(&mut c, id, 4, now()).unwrap();
        set_status(&mut c, id, Status::Finished, now()).unwrap();
        assert_eq!(get(&c, id).unwrap().passes[0].done, 12);
        start_again(&mut c, id, day(8)).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!((w.passes[0].done, w.passes[1].done), (12, 0));
        let card = &list(&c).unwrap()[0];
        assert_eq!((card.done, card.total), (0, Some(12)));
    }

    fn details(title: &str) -> Details {
        Details {
            source: "tmdb".into(),
            code: "1396".into(),
            media_type: MediaType::Series,
            title: title.into(),
            original_title: Some("Breaking Bad (original)".into()),
            year: Some(2008),
            creator: "Vince Gilligan".into(),
            synopsis: "A teacher cooks.".into(),
            synopsis_pt: false,
            older: vec![],
            article: None,
            lead: false,
            cover: None,
            genres: vec!["Drama".into(), "Crime".into()],
            total: Some(62),
            volumes: None,
            release: None, latest: None, latest_from: None,
            codes: vec![("imdb".into(), "tt0903747".into()), ("tmdb".into(), "9999".into())],
            ratings: vec![
                crate::found::Rating { origin: "imdb".into(), value: 9.5, out_of: 10, shown: "9.5/10".into(), votes: Some(2_000_000), via: Some("mdblist".into()), on: None, certified: false },
                crate::found::Rating { origin: "tmdb".into(), value: 89.0, out_of: 100, shown: "89%".into(), votes: None, via: None, on: None, certified: false },
            ],
            extras: vec![],
            episodes: None,
        }
    }

    fn cranston() -> Person {
        Person { name: "Bryan Cranston".into(), role: "Walter White".into(), photo: Some("https://image.tmdb.org/t/p/w185/a.jpg".into()) }
    }

    fn trailer() -> Trailer {
        Trailer { url: "https://www.youtube.com/watch?v=abc".into(), name: "Official Trailer".into() }
    }

    fn watch(country: &str) -> Watch {
        Watch { country: country.into(), offers: vec![Offer { kind: OfferKind::Stream, name: "Netflix".into(), logo: None }] }
    }

    /// (kind, source, json, fetched_on) of every section, by kind.
    #[test]
    fn the_volumes_that_are_out_are_counted_from_the_days_of_the_list() {
        let volume = |number, original: &str| Volume { number, original: Some(original.into()), ..Default::default() };
        let mut d = details("The Tide");
        d.media_type = MediaType::Manga;
        d.extras.push(("wikipedia".into(), Extra::Volumes(vec![volume(1, "2025-01-04"), volume(2, "2026-12"), volume(3, "2027-05-04")])));
        let out = |volumes, release: Option<Release>| volumes_in(&Details { volumes, release, ..d.clone() }, "2026-12-23".parse().unwrap());
        assert_eq!((out(None, None), out(Some(1), None), out(Some(9), None)), (Some(2), Some(2), Some(9)));
        assert_eq!((out(Some(1), Some(Release::Ended)), out(None, Some(Release::Ended))), (Some(1), Some(2)), "of one that ended, its Source counts them all");
    }

    fn extra_rows(c: &Connection) -> Vec<[String; 4]> {
        c.prepare("SELECT kind, source, json, fetched_on FROM work_extra ORDER BY kind").unwrap().query_map([], |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])).unwrap().map(Result::unwrap).collect()
    }

    #[test]
    fn extras_are_written_with_their_source_and_today() {
        let (_d, mut c) = setup();
        let mut d = details("Breaking Bad");
        d.extras = vec![
            ("tvmaze".into(), Extra::Cast(vec![cranston()])),
            ("tmdb".into(), Extra::Trailer(trailer())),
            ("myanimelist".into(), Extra::Popularity(Popularity { rank: Some(3), members: None })),
            // Empty lists write nothing.
            ("tmdb".into(), Extra::Facts(vec![])),
            ("tmdb".into(), Extra::Watch(vec![Watch { country: "BR".into(), offers: vec![] }])),
        ];
        create_from_source(&mut c, &d, now()).unwrap();
        assert_eq!(
            extra_rows(&c),
            [
                ["cast", "tvmaze", r#"[{"name":"Bryan Cranston","role":"Walter White","photo":"https://image.tmdb.org/t/p/w185/a.jpg"}]"#, "2026-12-04"],
                ["popularity", "myanimelist", r#"{"rank":3,"members":null}"#, "2026-12-04"],
                ["trailer", "tmdb", r#"{"url":"https://www.youtube.com/watch?v=abc","name":"Official Trailer"}"#, "2026-12-04"],
            ]
        );
        // An empty cast, or a popularity with no number, writes nothing either.
        (d.code, d.codes, d.extras) = ("2".into(), vec![], vec![("tvmaze".into(), Extra::Cast(vec![])), ("mangadex".into(), Extra::Popularity(Popularity { rank: None, members: None }))]);
        create_from_source(&mut c, &d, now()).unwrap();
        assert_eq!(extra_rows(&c).len(), 3);
    }

    #[test]
    fn only_the_chosen_country_of_where_to_watch_is_kept() {
        let (_d, mut c) = setup();
        let Created::New(id) = create_from_source(&mut c, &details("Breaking Bad"), now()).unwrap() else { panic!() };
        let extras = [("tmdb".to_string(), Extra::Watch(vec![watch("BR"), watch("US")]))];
        for (country, kept) in [("US", Some("US")), ("JP", None)] {
            crate::settings::save(&c, &crate::settings::Settings { watch_country: country.into(), ..Default::default() }).unwrap();
            let tx = c.transaction().unwrap();
            write_extras(&tx, id, &extras, &["tmdb"], now().date()).unwrap();
            tx.commit().unwrap();
            let json: Option<String> = c.query_row("SELECT json FROM work_extra WHERE work_id = ?1 AND kind = 'watch'", [id], |r| r.get(0)).optional().unwrap();
            assert_eq!(json.map(|j| serde_json::from_str::<Watch>(&j).unwrap().country), kept.map(str::to_owned), "{country}");
        }
    }

    #[test]
    fn get_reads_the_sections_the_rating_numbers_and_the_day_of_the_last_fetch() {
        let (_d, mut c) = setup();
        let mut d = details("Breaking Bad");
        let facts = vec![Fact { key: "network".into(), value: "AMC".into() }];
        d.extras = vec![
            ("tmdb".into(), Extra::Cast(vec![cranston()])),
            ("tmdb".into(), Extra::Watch(vec![watch("BR")])),
            ("tmdb".into(), Extra::Trailer(trailer())),
            ("tvmaze".into(), Extra::Facts(facts.clone())),
            ("myanimelist".into(), Extra::Popularity(Popularity { rank: Some(1284), members: Some(241_530) })),
        ];
        let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
        let w = get(&c, id).unwrap();
        let day = now().date();
        let shown = |source: &str| (source.to_owned(), day);
        assert_eq!(w.fetched_on, Some(day));
        assert_eq!(w.cast.map(|s| ((s.source, s.fetched_on), s.data)), Some((shown("tmdb"), vec![cranston()])));
        assert_eq!(w.watch.map(|s| ((s.source, s.fetched_on), s.data)), Some((shown("tmdb"), watch("BR"))));
        assert_eq!(w.trailer.map(|s| ((s.source, s.fetched_on), s.data)), Some((shown("tmdb"), trailer())));
        assert_eq!(w.facts.map(|s| ((s.source, s.fetched_on), s.data)), Some((shown("tvmaze"), facts)));
        assert_eq!(w.popularity.map(|s| ((s.source, s.fetched_on), s.data)), Some((shown("myanimelist"), Popularity { rank: Some(1284), members: Some(241_530) })));
        assert_eq!(w.ratings.iter().map(|r| (r.origin.as_str(), r.value, r.out_of, r.votes)).collect::<Vec<_>>(), [("imdb", 9.5, 10, Some(2_000_000)), ("tmdb", 89.0, 100, None)]);
        // A work made by hand was never fetched and has no sections.
        let mine = create(&mut c, &new_work("Mine"), now()).unwrap();
        let mine = get(&c, mine).unwrap();
        assert!(mine.fetched_on.is_none() && mine.cast.is_none() && mine.watch.is_none() && mine.trailer.is_none() && mine.facts.is_none() && mine.popularity.is_none());
    }

    /// A film as TMDB tells it, or an anime as Kitsu does.
    fn film(t: MediaType, title: &str, code: &str, genre: &str, fact: (&str, &str)) -> Details {
        let source = if t == MediaType::Anime { "kitsu" } else { "tmdb" };
        let facts = Extra::Facts(vec![Fact { key: fact.0.into(), value: fact.1.into() }]);
        Details { source: source.into(), code: code.into(), media_type: t, original_title: None, year: Some(2016), genres: vec![genre.into(), "Drama".into()], total: None, codes: vec![], ratings: vec![], extras: vec![(source.into(), facts)], ..details(title) }
    }

    #[test]
    fn only_an_anime_film_is_among_the_movies_and_among_the_anime() {
        use MediaType::{Anime, Movie, Series};
        let (_d, mut c) = setup();
        let mut places = |d: Details| {
            let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
            let (w, card) = (get(&c, id).unwrap(), list(&c).unwrap().into_iter().find(|w| w.id == id).unwrap());
            assert_eq!((w.media_type, w.anime_film), (card.media_type, card.anime_film));
            [Movie, Anime, Series].into_iter().filter(|t| w.media_type.is_in(w.anime_film, *t)).collect::<Vec<_>>()
        };
        assert_eq!(places(film(Movie, "Your Name.", "movie/372058", "Animation", ("language", "ja"))), [Movie, Anime]);
        assert_eq!(places(film(Anime, "A Silent Voice", "10028", "Drama", ("format", "Movie"))), [Movie, Anime]);
        // Wikidata writes the name of the language, and has a class for these films.
        assert_eq!(places(film(Movie, "Paprika", "movie/4977", "Animation", ("language", "Japanese"))), [Movie, Anime]);
        assert_eq!(places(film(Movie, "Akira", "movie/149", "Anime", ("runtime", "124 min"))), [Movie, Anime]);
        assert_eq!(places(film(Movie, "Avatar Aang", "movie/980431", "Animation", ("language", "en"))), [Movie]);
        assert_eq!(places(film(Anime, "Haikyu!!", "8133", "Sports", ("format", "TV"))), [Anime]);
        assert_eq!(places(film(Movie, "Shoplifters", "movie/505192", "Drama", ("language", "ja"))), [Movie]);
        assert_eq!(places(film(Series, "Pluto", "tv/112", "Animation", ("language", "ja"))), [Series]);
    }

    #[test]
    fn an_anime_film_of_another_source_is_the_work_that_is_in_the_list() {
        use MediaType::{Anime, Movie};
        let (_d, mut c) = setup();
        let kitsu = Details { original_title: Some("Kimi no Na wa.".into()), ..film(Anime, "Your Name", "11614", "Drama", ("format", "Movie")) };
        let Created::New(id) = create_from_source(&mut c, &kitsu, now()).unwrap() else { panic!() };
        set_score(&mut c, id, Some(95), now()).unwrap();
        let tmdb = film(Movie, "Your Name.", "movie/372058", "Animation", ("language", "ja"));
        assert_eq!(preview_from_source(&mut c, &tmdb, now()).unwrap().unwrap_err(), id);
        assert_eq!(get(&c, id).unwrap().codes.len(), 1, "looking at it writes nothing");
        assert_eq!(create_from_source(&mut c, &tmdb, now()).unwrap(), Created::Existing(id));
        let w = get(&c, id).unwrap();
        assert_eq!((w.score, w.media_type, w.codes), (Some(95), Anime, vec![("kitsu".into(), "11614".into()), ("tmdb".into(), "movie/372058".into())]));
        // Another film by that name: of another year, one that is no anime, and one that the same Source has under a code of its own.
        for other in [Details { year: Some(2019), code: "movie/1".into(), ..tmdb.clone() }, film(Movie, "Your Name", "movie/2", "Drama", ("language", "ja")), Details { code: "movie/3".into(), ..tmdb.clone() }] {
            assert!(matches!(create_from_source(&mut c, &other, now()).unwrap(), Created::New(_)), "{other:?}");
        }
    }

    #[test]
    fn a_sync_tells_that_a_movie_is_an_anime_film_and_never_takes_it_back() {
        let (_d, mut c) = setup();
        let mut d = film(MediaType::Movie, "The Dumpster Battle", "movie/1012201", "Animation", ("language", "ja"));
        let Created::New(id) = create_from_source(&mut c, &Details { extras: vec![], ..d.clone() }, now()).unwrap() else { panic!() };
        let mut sync = |d: &Details| {
            let tx = c.transaction().unwrap();
            refresh_from_source(&tx, id, d, None, now(), &["tmdb"]).unwrap();
            tx.commit().unwrap();
            get(&c, id).unwrap().anime_film
        };
        assert!(!sync(&Details { extras: vec![], ..d.clone() }));
        assert!(sync(&d));
        d.genres.clear();
        assert!(sync(&d));
    }

    #[test]
    fn a_section_that_does_not_read_is_left_out() {
        let (_d, mut c) = setup();
        let mut d = details("Breaking Bad");
        d.extras = vec![("tmdb".into(), Extra::Trailer(trailer()))];
        let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
        c.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'cast', 'tmdb', '[{\"name\":', '2026-12-04'), (?1, 'facts', 'tmdb', '[]', 'someday')", [id]).unwrap();
        // Nor does a day of the last fetch that does not read.
        c.execute("UPDATE work SET fetched_at = 'soon' WHERE id = ?1", [id]).unwrap();
        let w = get(&c, id).unwrap();
        assert!(w.cast.is_none() && w.facts.is_none() && w.fetched_on.is_none());
        assert_eq!(w.trailer.unwrap().data, trailer());
    }

    #[test]
    fn tmdb_sections_older_than_180_days_are_deleted_at_open() {
        let (_d, mut c) = setup();
        let Created::New(id) = create_from_source(&mut c, &details("Breaking Bad"), now()).unwrap() else { panic!() };
        let ago = |days: i64| (now().date() - chrono::Duration::days(days)).to_string();
        for (kind, source, days) in [("cast", "tmdb", 180), ("trailer", "tmdb", 179), ("facts", "tvmaze", 400)] {
            c.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, ?2, ?3, '[]', ?4)", params![id, kind, source, ago(days)]).unwrap();
        }
        assert_eq!(purge_tmdb_extras(&c, now().date()).unwrap(), 1);
        assert_eq!(extra_rows(&c).iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), ["facts", "trailer"]);
    }

    #[test]
    fn create_from_source_keeps_release_latest_and_when() {
        let (_d, mut c) = setup();
        let mut d = details("Breaking Bad");
        d.release = Some(Release::Running);
        d.latest = Some("S05E16".into());
        d.latest_from = Some("tvmaze".into());
        let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!("expected a new work") };
        let w = get(&c, id).unwrap();
        assert_eq!((w.release, w.latest.as_deref()), (Some(Release::Running), Some("S05E16")));
        assert_eq!((list(&c).unwrap()[0].release, list(&c).unwrap()[0].latest.clone()), (Some(Release::Running), Some("S05E16".to_owned())));
        let row: (String, String, String) = c.query_row("SELECT latest_from, latest_on, checked_at FROM work WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!((row.0.as_str(), row.1.as_str()), ("tvmaze", now().date().to_string().as_str()));
        assert!(row.2.starts_with(&now().date().to_string()));
    }

    #[test]
    fn create_from_source_writes_codes_ratings_and_topics() {
        let (_d, mut c) = setup();
        let Created::New(id) = create_from_source(&mut c, &details("Breaking Bad"), now()).unwrap() else { panic!("expected a new work") };
        let w = get(&c, id).unwrap();
        assert_eq!((w.status, w.source.as_deref(), w.original_title.as_deref(), w.total), (Status::Planned, Some("tmdb"), Some("Breaking Bad (original)"), Some(62)));
        assert_eq!(w.topics, ["Drama", "Crime"]);
        assert_eq!(w.passes.len(), 1);
        assert_eq!(count(&c, "event"), 1);
        let mut codes: Vec<(String, String)> = c.prepare("SELECT source, code FROM work_code").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<Result<_, _>>().unwrap();
        codes.sort();
        assert_eq!(codes, [("imdb".to_string(), "tt0903747".to_string()), ("tmdb".to_string(), "1396".to_string())]); // the second tmdb code is dropped
        assert_eq!(get(&c, id).unwrap().codes, codes);
        assert_eq!(w.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.via.as_deref(), r.fetched_on)).collect::<Vec<_>>(), [("imdb", "9.5/10", Some("mdblist"), now().date()), ("tmdb", "89%", None, now().date())]);
        assert_eq!(codes_in_list(&c).unwrap().get(&("imdb".to_string(), "tt0903747".to_string())), Some(&id));
    }

    #[test]
    fn the_same_code_again_answers_the_existing_work() {
        let (_d, mut c) = setup();
        let Created::New(id) = create_from_source(&mut c, &details("Breaking Bad"), now()).unwrap() else { panic!() };
        assert!(matches!(create_from_source(&mut c, &details("Again"), now()).unwrap(), Created::Existing(i) if i == id));
        let mut by_other = details("Other Source");
        by_other.source = "tvmaze".into();
        by_other.code = "169".into();
        assert!(matches!(create_from_source(&mut c, &by_other, now()).unwrap(), Created::Existing(i) if i == id)); // its imdb code is known
        assert_eq!(count(&c, "work"), 1);
        assert_eq!(count(&c, "work_code"), 2);
    }

    #[test]
    fn deleting_a_work_deletes_its_codes_and_ratings() {
        let (_d, mut c) = setup();
        let Created::New(id) = create_from_source(&mut c, &details("Breaking Bad"), now()).unwrap() else { panic!() };
        delete(&mut c, id).unwrap();
        assert_eq!((count(&c, "work_code"), count(&c, "external_rating")), (0, 0));
    }

    #[test]
    fn total_is_kept_only_for_types_with_one_and_a_movie_has_its_runtime() {
        let (_d, mut c) = setup();
        let mut total = |media_type: MediaType, total: Option<u32>, runtime: &str| {
            let mut d = details(&format!("{media_type:?} {runtime}"));
            (d.media_type, d.code, d.codes, d.total) = (media_type, format!("{media_type:?}{runtime}"), vec![], total);
            d.extras = vec![("tmdb".into(), Extra::Facts(vec![Fact { key: "runtime".into(), value: runtime.into() }]))];
            let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
            get(&c, id).unwrap().total
        };
        assert_eq!((total(MediaType::Game, Some(27), "1 min"), total(MediaType::BoardGame, Some(4), "60 min")), (None, None));
        assert_eq!((total(MediaType::Movie, None, "117 min"), total(MediaType::Movie, None, "long")), (Some(117), None));
        assert_eq!(total(MediaType::Series, None, "24 min"), None, "the runtime of one episode is not how many there are");
    }

    #[test]
    fn the_list_card_carries_the_original_title_for_search() {
        let (_d, mut c) = setup();
        let mut d = details("City of God");
        d.original_title = Some("Cidade de Deus".into());
        create_from_source(&mut c, &d, now()).unwrap();
        create(&mut c, &new_work("Mine"), now()).unwrap();
        let cards = list(&c).unwrap();
        let of = |t: &str| cards.iter().find(|w| w.title == t).unwrap().original_title.clone();
        assert_eq!((of("City of God"), of("Mine")), (Some("Cidade de Deus".to_owned()), None));
    }

    #[test]
    fn a_work_made_by_hand_has_no_source_and_no_ratings() {
        let (_d, mut c) = setup();
        let id = create(&mut c, &new_work("Mine"), now()).unwrap();
        let w = get(&c, id).unwrap();
        assert_eq!((w.source, w.original_title, w.ratings.len()), (None, None, 0));
    }

    #[test]
    fn a_second_code_of_a_known_source_still_finds_the_existing_work() {
        let (_d, mut c) = setup();
        let mut first = details("First");
        first.code = "9999".into();
        first.codes = vec![];
        let Created::New(id) = create_from_source(&mut c, &first, now()).unwrap() else { panic!() };
        let mut again = details("Again");
        again.source = "tvmaze".into();
        again.code = "5".into();
        again.codes = vec![("tmdb".into(), "7".into()), ("tmdb".into(), "9999".into())];
        assert_eq!(create_from_source(&mut c, &again, now()).unwrap(), Created::Existing(id));
        assert_eq!(count(&c, "work"), 1);
    }

    #[test]
    fn a_bad_field_from_a_source_is_dropped_and_the_rest_is_saved() {
        let (_d, mut c) = setup();
        for total in [Some(0), Some(2_000_000)] {
            let mut d = details("Odd");
            d.code = format!("t{}", total.unwrap());
            d.codes = vec![];
            d.total = total;
            d.year = Some(0);
            let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
            let w = get(&c, id).unwrap();
            assert_eq!((w.total, w.year), (None, None));
        }
        let mut d = details("Messy");
        d.code = "  ".into();
        d.codes = vec![("imdb".into(), " tt5 ".into()), ("kitsu".into(), "".into())];
        d.ratings = vec![
            crate::found::Rating { origin: "imdb".into(), value: 1.0, out_of: 7, shown: "1/7".into(), votes: None, via: None, on: None, certified: false },
            crate::found::Rating { origin: "tmdb".into(), value: f64::NAN, out_of: 10, shown: "?".into(), votes: None, via: None, on: None, certified: false },
            crate::found::Rating { origin: "tvmaze".into(), value: f64::INFINITY, out_of: 10, shown: "?".into(), votes: None, via: None, on: None, certified: false },
            crate::found::Rating { origin: "metacritic".into(), value: 81.0, out_of: 100, shown: "81/100".into(), votes: None, via: None, on: None, certified: false },
        ];
        let Created::New(id) = create_from_source(&mut c, &d, now()).unwrap() else { panic!() };
        assert_eq!(get(&c, id).unwrap().ratings.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), ["metacritic"]);
        assert_eq!(codes_in_list(&c).unwrap().into_keys().filter(|(s, _)| s == "imdb" || s == "kitsu").collect::<Vec<_>>(), [("imdb".to_string(), "tt5".to_string())]);
        d.title = " ".into();
        assert!(matches!(create_from_source(&mut c, &d, now()), Err(Error::EmptyTitle)));
    }
}
