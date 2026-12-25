//! Writes what the person chose, after a backup and all at once. It never makes a second copy of a work and never changes what is recorded: of a work of the list, only what is empty is filled.
use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use super::place::{Candidate, Known, List, Row};
use super::{at_odds, joined, name, Entry, Left, Pass};
use crate::sources::SOURCES;
use crate::works::{to_text, Error, MediaType, Status, STAMP};
use crate::{collections, tags};

/// What the person says of a row.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    Out,
    /// Added with what the file says, and no Source.
    Hand,
    /// The candidate in this place.
    One(usize),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Options {
    /// The lists of the service become Collections.
    pub lists: bool,
    /// Its shelves and tags become Tags.
    pub tags: bool,
    /// The works that are only planned in the list take the Status of the file.
    pub plans: bool,
    /// The Status of a new work of which the file says none.
    pub unsaid: Status,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub added: usize,
    pub filled: usize,
    /// In the list already, with nothing to fill.
    pub same: usize,
    /// What did not come in, and why.
    pub left: Vec<Left>,
    /// The works whose Status in the list is not the one of the file: it stays.
    pub kept: Vec<Left>,
    /// The new works that wait for the key of a Source, by its name.
    pub waiting: Vec<(&'static str, usize)>,
}

fn word(s: Status) -> &'static str {
    match s {
        Status::Planned => "Planned",
        Status::InProgress => "In progress",
        Status::Finished => "Finished",
        Status::Dropped => "Dropped",
    }
}

/// One pick for each row. `about`: what each list says of itself. `ready`: the Sources that can be asked now.
pub fn write(tx: &Transaction, rows: &[Row], picks: &[Pick], about: &[(String, String)], ready: &HashSet<&'static str>, o: &Options, now: NaiveDateTime) -> Result<Report, Error> {
    // It grows as the works enter: two rows may be one work.
    let mut list = List::read(tx)?;
    let mut report = Report::default();
    // What came of each work that was there, and the ones that this import made.
    let (mut there, mut fresh): (BTreeMap<i64, bool>, HashSet<i64>) = Default::default();
    let mut listed: Vec<(&str, u32, i64)> = vec![];
    let mut waiting: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (row, pick) in rows.iter().zip(picks) {
        let e = &row.entry;
        let c = match pick {
            Pick::One(i) => row.found.get(*i),
            _ => None,
        };
        if c.is_none() && *pick != Pick::Hand || c.is_none() && e.title.is_empty() {
            let why = match (row.found.is_empty(), row.looked) {
                (false, _) => "You left it out.",
                _ if e.title.is_empty() => "The file gives only its number, and no Source that is on gave its title.",
                (_, true) => "No Source that is on knows it.",
                (_, false) => "It was not looked for.",
            };
            report.left.push(Left { title: e.shown(), why: why.into() });
            continue;
        }
        // The list may have changed since the search, and a number may be of another work by now.
        let gone = c.is_some_and(|c| c.work_id.is_some_and(|id| !list.is(id, c)));
        if gone {
            report.left.push(Left { title: e.shown(), why: "Your list changed after the search. Import the file again.".into() });
            continue;
        }
        // The work as the file tells of it, and as the Source of the pick does.
        let mut told = Entry { codes: c.map_or_else(Vec::new, |c| c.codes.clone()), ..e.clone() };
        e.codes.iter().for_each(|(source, code)| told.code(source, code.clone()));
        let found = c.map(|c| Entry { codes: told.codes.clone(), ..c.told() });
        let mut id = c.and_then(|c| c.work_id);
        let mut maybe = vec![];
        for says in std::iter::once(&told).chain(&found) {
            match list.known(says) {
                Known::Sure(one) => id = id.or(Some(one)),
                Known::Maybe(some) => maybe.extend(some),
            }
        }
        if id.is_none() {
            // Of the works that the review showed, the person was asked. Of one that came in since, no one was.
            let shown = |id: i64| row.found.iter().any(|c| c.work_id == Some(id));
            if let Some(twin) = maybe.iter().filter(|id| !shown(**id)).filter_map(|id| list.get(*id)).find(|w| !at_odds(&w.codes, &told.codes)) {
                let why = if fresh.contains(&twin.id) {
                    if !told.title.is_empty() && name(&told.title) != name(&twin.title) {
                        // They met by a title that only Kitsu or the file has. Kept, the next import asks.
                        // shortcut: the page of the work shows it as its original title; a table of other titles would say what it is.
                        tx.execute("UPDATE work SET original_title = ?2 WHERE id = ?1 AND trim(coalesce(original_title, '')) = ''", params![twin.id, told.title])?;
                    }
                    format!("It may be the same as {}, which came in with these files. Import them again to choose.", twin.title)
                } else {
                    format!("It may be the same as {} of your list. Import it again to choose.", twin.title)
                };
                report.left.push(Left { title: e.shown(), why });
                continue;
            }
        }
        let id = match id {
            Some(id) => match fill(tx, id, e, o, fresh.contains(&id), &mut report)? {
                Some(changed) => {
                    if !fresh.contains(&id) {
                        *there.entry(id).or_default() |= changed;
                    }
                    list.learned(id, &told);
                    id
                }
                None => continue,
            },
            None => {
                let id = add(tx, e, c, o, now)?;
                fresh.insert(id);
                list.wrote(id, &told, c.map(|c| &c.found));
                let from: Option<String> = tx.query_row("SELECT source FROM work WHERE id = ?1", [id], |r| r.get(0))?;
                if let Some(def) = SOURCES.iter().find(|d| from.as_deref() == Some(d.id)).filter(|d| !ready.contains(d.id)) {
                    *waiting.entry(def.name).or_default() += 1;
                }
                id
            }
        };
        if o.lists {
            listed.extend(e.lists.iter().map(|(name, place)| (name.as_str(), *place, id)));
        }
    }
    for id in collect(tx, listed, about, now)? {
        if let Some(changed) = there.get_mut(&id) {
            *changed = true;
        }
    }
    report.added = fresh.len();
    report.filled = there.values().filter(|c| **c).count();
    report.same = there.len() - report.filled;
    report.waiting = waiting.into_iter().collect();
    Ok(report)
}

fn day(d: Option<NaiveDate>) -> Option<String> {
    d.map(|d| d.to_string())
}

/// An event on the day it happened. One of a day that the file does not say is not written: today is not it.
fn event(tx: &Transaction, id: i64, kind: &str, on: Option<NaiveDate>, score: Option<u8>) -> rusqlite::Result<()> {
    if let Some(on) = on {
        tx.execute("INSERT OR IGNORE INTO event (work_id, kind, on_date, score) VALUES (?1, ?2, ?3, ?4)", params![id, kind, on.to_string(), score])?;
    }
    Ok(())
}

/// What the file says, without the numbers that count something else here: the one episode of an anime film is no minute of a movie, nor are the chapters of a novel its pages.
fn in_unit(e: &Entry, t: MediaType) -> Entry {
    let episodes = |t| matches!(t, MediaType::Series | MediaType::Anime);
    let same = e.media_type == t || episodes(e.media_type) && episodes(t);
    Entry { done: if same { e.done } else { 0 }, total: e.total.filter(|_| same), ..e.clone() }
}

fn add(tx: &Transaction, e: &Entry, c: Option<&Candidate>, o: &Options, now: NaiveDateTime) -> Result<i64, Error> {
    let found = c.map(|c| &c.found);
    let t = found.map_or(e.media_type, |f| f.media_type);
    let e = &in_unit(e, t);
    let status = e.status.unwrap_or(o.unsaid);
    let creator = found.map(|f| f.creator.as_str()).filter(|c| !c.trim().is_empty()).unwrap_or(&e.creator);
    // News count from the last time it was finished, or from here: of one finished on a day nobody knows, all that is out was seen.
    let unknown = status == Status::Finished && t.comes_out() && !e.passes.iter().any(|p| p.finished.is_some());
    let added_on = e.added_on.filter(|_| !unknown).unwrap_or(now.date());
    // The Library shows what changed last first: this happened then, not now.
    let changed_at = e.last_day().and_then(|d| d.and_hms_opt(0, 0, 0)).unwrap_or(now);
    let total = e.total.filter(|_| t.has_total());
    tx.execute(
        "INSERT INTO work (media_type, title, year, creator, status, score, review, added_on, changed_at, total, source) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            to_text(&t),
            found.map_or(&e.title, |f| &f.title),
            found.and_then(|f| f.year).filter(|y| (1..=9999).contains(y)).or(e.year),
            creator,
            to_text(&status),
            e.score,
            e.review,
            added_on.to_string(),
            changed_at.format(STAMP).to_string(),
            total,
            found.map(|f| &f.source)
        ],
    )?;
    let id = tx.last_insert_rowid();
    for (source, code) in c.into_iter().flat_map(|c| &c.codes).chain(&e.codes) {
        tx.execute("INSERT OR IGNORE INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code])?;
    }
    // A code belongs to one work. When another season has it, a code that is of this one alone says where the work comes from.
    tx.execute("UPDATE work SET source = (SELECT min(source) FROM work_code WHERE work_id = ?1) WHERE id = ?1 AND source IS NOT NULL AND source NOT IN (SELECT source FROM work_code WHERE work_id = ?1)", [id])?;
    if status == Status::Planned {
        event(tx, id, "planned", e.added_on, None)?;
    }
    if e.score.is_some() {
        event(tx, id, "scored", e.scored_on, e.score)?;
    }
    if !e.review.is_empty() {
        event(tx, id, "reviewed", e.reviewed_on, None)?;
    }
    stand(tx, id, e, status, t)?;
    if o.tags {
        tags::set_for_work(tx, id, &e.tags)?;
    }
    parts(tx, id, e, t)?;
    Ok(id)
}

/// Writes where a work with nothing recorded stands: its times, the last one being the one of now.
fn stand(tx: &Transaction, id: i64, e: &Entry, status: Status, t: MediaType) -> Result<(), Error> {
    let total = e.total.filter(|_| t.has_total());
    let mut all: Vec<(Pass, u32)> = e.passes.iter().map(|p| (*p, total.unwrap_or(0))).collect();
    let done = if t.has_progress() { e.done } else { 0 };
    if status != Status::Finished {
        all.push((Pass { started: e.begun, finished: None }, done));
    } else if let Some((_, last)) = all.last_mut() {
        *last = total.unwrap_or(done);
    } else {
        all.push((Pass::default(), total.unwrap_or(done)));
    }
    for (p, done) in all {
        tx.execute("INSERT INTO pass (work_id, started_on, finished_on, done) VALUES (?1, ?2, ?3, ?4)", params![id, day(p.started), day(p.finished), done])?;
    }
    if status == Status::Dropped {
        event(tx, id, "dropped", e.dropped_on, None)?;
    }
    Ok(())
}

/// The scores of the episodes that have none. Answers whether any was written.
fn parts(tx: &Transaction, id: i64, e: &Entry, t: MediaType) -> Result<bool, Error> {
    let mut wrote = false;
    for s in e.episodes.iter().filter(|s| s.number > 0 && matches!(t, MediaType::Series | MediaType::Anime | MediaType::Podcast)) {
        wrote |= tx.execute(
            "INSERT INTO part (work_id, unit, season, number, score) VALUES (?1, 'episode', ?2, ?3, ?4)
             ON CONFLICT (work_id, unit, season, number) DO UPDATE SET score = excluded.score WHERE part.score IS NULL",
            params![id, s.season, s.number, s.score],
        )? > 0;
    }
    Ok(wrote)
}

/// Fills what is empty of a work of the list. Answers whether anything was; None when the work is gone. `fresh`: it came in with this import.
fn fill(tx: &Transaction, id: i64, e: &Entry, o: &Options, fresh: bool, report: &mut Report) -> Result<Option<bool>, Error> {
    let work = tx
        .query_row("SELECT media_type, status, score IS NULL, trim(review) = '', title FROM work WHERE id = ?1", [id], |r| {
            Ok((crate::works::from_text::<MediaType>(r.get(0)?)?, crate::works::from_text::<Status>(r.get(1)?)?, r.get::<_, bool>(2)?, r.get::<_, bool>(3)?, r.get::<_, String>(4)?))
        })
        .optional()?;
    let Some((t, status, unscored, unreviewed, title)) = work else { return Ok(None) };
    let e = &in_unit(e, t);
    let mut changed = false;
    if let (true, Some(score)) = (unscored, e.score) {
        changed |= tx.execute("UPDATE work SET score = ?2 WHERE id = ?1", params![id, score])? > 0;
        event(tx, id, "scored", e.scored_on, e.score)?;
    }
    if unreviewed && !e.review.is_empty() {
        changed |= tx.execute("UPDATE work SET review = ?2 WHERE id = ?1", params![id, e.review])? > 0;
        event(tx, id, "reviewed", e.reviewed_on, None)?;
    }
    changed |= tx.execute("UPDATE work SET year = ?2 WHERE id = ?1 AND year IS NULL AND ?2 IS NOT NULL", params![id, e.year])? > 0;
    changed |= tx.execute("UPDATE work SET creator = ?2 WHERE id = ?1 AND trim(creator) = '' AND ?2 <> ''", params![id, e.creator])? > 0;
    if t == e.media_type {
        // Of another type they are the codes of something else, as the whole series is of one season of an anime.
        for (source, code) in &e.codes {
            tx.execute("INSERT OR IGNORE INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code])?;
        }
        changed |= parts(tx, id, e, t)?;
    }
    if o.tags && !e.tags.is_empty() {
        let mut names: Vec<String> = tx.prepare("SELECT t.name FROM work_tag w JOIN tag t ON t.id = w.tag_id WHERE w.work_id = ?1")?.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        let new: Vec<String> = e.tags.iter().filter(|t| !names.iter().any(|n| n.to_lowercase() == t.to_lowercase())).cloned().collect();
        if !new.is_empty() {
            names.extend(new);
            tags::set_for_work(tx, id, &names)?;
            changed = true;
        }
    }
    changed |= times(tx, id, e, (t, status), o.plans || fresh, &title, report)?;
    Ok(Some(changed))
}

/// One time through a work, as the list has it.
struct Told {
    id: Option<i64>,
    pass: Pass,
    /// HH:MM, how much was done, whether the Journal shows it and how long it took.
    rest: (Option<String>, u32, bool, Option<u32>),
}

/// Adds the times that the file tells of and the list does not have, and the days it lacks. The Status stays, but for a planned work when `plans`.
fn times(tx: &Transaction, id: i64, e: &Entry, (t, status): (MediaType, Status), plans: bool, title: &str, report: &mut Report) -> Result<bool, Error> {
    let date = |s: Option<String>| crate::works::date(s);
    let mut have: Vec<Told> = tx
        .prepare("SELECT id, started_on, finished_on, finished_time, done, in_journal, minutes FROM pass WHERE work_id = ?1 ORDER BY id")?
        .query_map([id], |r| Ok(Told { id: r.get(0)?, pass: Pass { started: date(r.get(1)?)?, finished: date(r.get(2)?)? }, rest: (r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?) }))?
        .collect::<rusqlite::Result<_>>()?;
    let other = e.status.filter(|s| *s != status && *s != Status::Planned);
    if let (Status::Planned, Some(to), true) = (status, other, plans) {
        // Nothing was recorded of it but the plan.
        if have.iter().all(|p| p.pass == Pass::default() && p.rest.1 == 0 && p.rest.3.is_none()) {
            tx.execute("DELETE FROM pass WHERE work_id = ?1", [id])?;
            tx.execute("UPDATE work SET status = ?2, total = coalesce(total, ?3) WHERE id = ?1", params![id, to_text(&to), e.total.filter(|_| t.has_total())])?;
            let total: Option<u32> = tx.query_row("SELECT total FROM work WHERE id = ?1", [id], |r| r.get(0))?;
            let done = total.map_or(e.done, |n| e.done.min(n));
            stand(tx, id, &Entry { total, done, ..e.clone() }, to, t)?;
            return Ok(true);
        }
    }
    let mut changed = false;
    // The time of now, which is not over.
    let current = if status == Status::Finished { None } else { have.pop_if(|p| p.pass.finished.is_none()) };
    let mut told: Vec<Pass> = e.passes.clone();
    let mut unsure = false;
    if status != Status::Finished {
        // Of a work that is not finished in the file, all of them are earlier than the time of now. Of another, one that did not end before that time began may be that same one.
        let began = current.as_ref().and_then(|c| c.pass.started);
        let earlier = e.status.is_some_and(|s| s != Status::Finished);
        told.retain(|p| {
            let keep = p.finished.map_or(earlier, |f| began.map_or(earlier, |b| f < b));
            unsure |= !keep && !have.iter().any(|h| h.pass.finished == p.finished);
            keep
        });
    }
    if let Some(to) = other {
        report.kept.push(Left { title: title.to_owned(), why: format!("It is {} in your list and {} in the file.", word(status), word(to)) });
    } else if unsure {
        report.kept.push(Left { title: title.to_owned(), why: "The file has a finished time that may be the one you have open in your list, so it was not added.".into() });
    }
    let total: Option<u32> = tx.query_row("SELECT total FROM work WHERE id = ?1", [id], |r| r.get(0))?;
    // A finished time went through all of it.
    let whole = if t.has_progress() { total.or(e.total).unwrap_or(if e.status == Some(Status::Finished) { e.done } else { 0 }) } else { 0 };
    /// Where a time goes among the others, by the day it ended or, with none, the one it began.
    fn place(have: &[Told], p: &Pass) -> usize {
        have.iter().position(|h| h.pass.finished.or(h.pass.started) > p.finished.or(p.started)).unwrap_or(have.len())
    }
    let known: Vec<Pass> = have.iter().map(|p| p.pass).collect();
    let all = joined(&known, &told);
    for p in all.iter().filter(|p| p.finished.is_some()) {
        let mut one = match have.iter().position(|h| h.pass.finished == p.finished) {
            Some(i) => {
                if have[i].pass.started != p.started {
                    have[i].pass.started = p.started;
                    changed = true;
                }
                continue;
            }
            // A time with no day is this one, unless it began later.
            None => match have.iter().position(|h| h.pass.finished.is_none() && h.pass.started.is_none_or(|s| Some(s) <= p.finished)) {
                Some(i) => have.remove(i),
                None => Told { id: None, pass: Pass::default(), rest: (None, whole, true, None) },
            },
        };
        one.pass = Pass { started: one.pass.started.or(p.started), finished: p.finished };
        have.insert(place(&have, &one.pass), one);
        changed = true;
    }
    let mut missing = all.iter().filter(|p| p.finished.is_none()).count().saturating_sub(have.iter().filter(|h| h.pass.finished.is_none()).count());
    // The day one began says something also of a time with no end.
    for p in all.iter().filter(|p| p.finished.is_none() && p.started.is_some()) {
        // One that began that day and has an end by now is the same time.
        if have.iter().any(|h| h.pass.started == p.started) {
            continue;
        }
        let one = match have.iter().position(|h| h.pass == Pass::default()) {
            Some(i) => have.remove(i),
            None if missing > 0 => {
                missing -= 1;
                Told { id: None, pass: *p, rest: (None, whole, true, None) }
            }
            None => break,
        };
        have.insert(place(&have, p), Told { pass: *p, ..one });
        changed = true;
    }
    for _ in 0..missing {
        have.insert(0, Told { id: None, pass: Pass::default(), rest: (None, whole, true, None) });
        changed = true;
    }
    if let Some(mut now_on) = current {
        if status == Status::InProgress && e.status == Some(Status::InProgress) {
            if now_on.pass.started.is_none() && e.begun.is_some() {
                now_on.pass.started = e.begun;
                changed = true;
            }
            let done = total.map_or(e.done, |n| e.done.min(n));
            if now_on.rest.1 == 0 && done > 0 && t.has_progress() {
                now_on.rest.1 = done;
                changed = true;
            }
        }
        have.push(now_on);
    }
    if !changed {
        return Ok(false);
    }
    // The time of now is the one with the highest number, so the numbers go around: each time keeps what is recorded of it.
    let mut ids: Vec<i64> = have.iter().filter_map(|p| p.id).collect();
    ids.sort_unstable();
    let mut ids = ids.into_iter();
    for Told { pass, rest: (time, done, shown, minutes), .. } in have {
        match ids.next() {
            Some(row) => tx.execute("UPDATE pass SET started_on = ?2, finished_on = ?3, finished_time = ?4, done = ?5, in_journal = ?6, minutes = ?7 WHERE id = ?1", params![row, day(pass.started), day(pass.finished), time, done, shown, minutes])?,
            None => tx.execute("INSERT INTO pass (work_id, started_on, finished_on, finished_time, done, in_journal, minutes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![id, day(pass.started), day(pass.finished), time, done, shown, minutes])?,
        };
    }
    Ok(true)
}

/// Puts the works in the Collections with the names of their lists, in the order of each list. Answers the works that were not in one yet.
fn collect(tx: &Transaction, mut listed: Vec<(&str, u32, i64)>, about: &[(String, String)], now: NaiveDateTime) -> Result<Vec<i64>, Error> {
    listed.sort_by_key(|(_, place, _)| *place);
    let mut known: HashMap<String, i64> = tx.prepare("SELECT id, name FROM collection")?.query_map([], |r| Ok((r.get::<_, String>(1)?.to_lowercase(), r.get(0)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut new = vec![];
    for (list, _, work) in listed {
        // As long as a Collection takes.
        let name: String = list.trim().chars().take(collections::MAX_NAME).collect::<String>().trim().to_owned();
        if name.is_empty() {
            continue;
        }
        let id = match known.get(&name.to_lowercase()) {
            Some(id) => *id,
            None => {
                let says = about.iter().find(|(n, _)| n == list).map_or("", |(_, says)| says);
                tx.execute("INSERT INTO collection (name, description, created_at) VALUES (?1, ?2, ?3)", params![name, says, now.format(STAMP).to_string()])?;
                let id = tx.last_insert_rowid();
                known.insert(name.to_lowercase(), id);
                id
            }
        };
        let n = tx.execute(
            "INSERT OR IGNORE INTO collection_work (collection_id, work_id, position) VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM collection_work WHERE collection_id = ?1))",
            params![id, work],
        )?;
        if n > 0 {
            new.push(work);
        }
    }
    Ok(new)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::super::place::tests::{entry, list, Work};
    use super::super::tests::{day, on};
    use super::super::Scored;
    use super::*;
    use crate::found::Found;
    use crate::works::MediaType::{Anime, BoardGame, Book, Movie, Series};
    use crate::works::{self, Work as Full};

    const ALL: Options = Options { lists: true, tags: true, plans: false, unsaid: Status::Planned };

    fn now() -> NaiveDateTime {
        "2026-12-23T10:00:00".parse().unwrap()
    }

    /// A row whose first candidate is this one of TMDB, or this work of the list.
    fn row(e: Entry, code: &str, work_id: Option<i64>) -> Row {
        let source = if code.is_empty() { "" } else { "tmdb" };
        let found = Found { source: source.into(), code: code.into(), media_type: e.media_type, title: e.title.clone(), year: e.year, creator: String::new(), thumb: None, adult: false, anime_like: false, topics: vec![], on: None };
        let codes = if code.is_empty() { vec![] } else { vec![("tmdb".to_owned(), code.to_owned())] };
        Row { found: vec![Candidate { work_id, found, exact: true, certain: true, codes }], sure: true, looked: true, ..Row::new(e) }
    }

    fn run(conn: &mut Connection, rows: &[Row], o: &Options) -> Report {
        let picks = vec![Pick::One(0); rows.len()];
        let tx = conn.transaction().unwrap();
        let report = write(&tx, rows, &picks, &[("Sunday".into(), "Slow".into())], &HashSet::new(), o, now()).unwrap();
        tx.commit().unwrap();
        report
    }

    fn counts(r: &Report) -> (usize, usize, usize) {
        (r.added, r.filled, r.same)
    }

    fn with(works: &[Work], f: impl FnOnce(&mut Connection)) {
        let (_d, conn) = list(works);
        f(conn.lock().unwrap().as_mut().unwrap());
    }

    fn times(w: &Full) -> Vec<Pass> {
        w.passes.iter().map(|p| Pass { started: p.started_on, finished: p.finished_on }).collect()
    }

    fn heat() -> Entry {
        let mut e = entry(Movie, "Heat", Some(1995), &[]);
        e.status = Some(Status::Finished);
        e.passes = vec![Pass::default(), on("2024-02-09"), on("2024-06-01")];
        (e.score, e.scored_on, e.review, e.reviewed_on) = (Some(90), Some(day("2024-02-10")), "Good.".into(), Some(day("2024-06-01")));
        (e.added_on, e.tags, e.lists) = (Some(day("2024-01-05")), vec!["noir".into()], vec![("Sunday".into(), 1)]);
        e
    }

    fn events(conn: &Connection) -> Vec<(String, String)> {
        conn.prepare("SELECT kind, on_date FROM event ORDER BY on_date, kind").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    }

    #[test]
    fn a_new_work_comes_with_its_past_and_nothing_of_today() {
        with(&[], |conn| {
            let report = run(conn, &[row(heat(), "movie/949", None)], &ALL);
            assert_eq!((counts(&report), report.waiting.as_slice()), ((1, 0, 0), &[("TMDB", 1)][..]));
            let w = works::get(conn, 1).unwrap();
            assert_eq!((w.status, w.score, w.review.as_str(), w.source.as_deref()), (Status::Finished, Some(90), "Good.", Some("tmdb")));
            assert_eq!(times(&w), [Pass::default(), on("2024-02-09"), on("2024-06-01")]);
            assert_eq!(events(conn), [("scored".to_owned(), "2024-02-10".to_owned()), ("reviewed".into(), "2024-06-01".into())]);
            let (added, changed): (String, String) = conn.query_row("SELECT added_on, changed_at FROM work", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!((added.as_str(), changed.as_str()), ("2024-01-05", "2024-06-01 00:00:00"));
            let c = &collections::list(conn).unwrap()[0];
            assert_eq!((c.name.as_str(), c.description.as_str(), c.work_ids.as_slice()), ("Sunday", "Slow", &[1][..]));
        });
    }

    #[test]
    fn the_same_file_twice_adds_nothing() {
        with(&[], |conn| {
            let tide = Entry { status: Some(Status::InProgress), begun: Some(day("2024-01-01")), done: 2, episodes: vec![Scored { season: 1, number: 2, score: 80 }], ..entry(Series, "Tide", Some(2022), &[("imdb", "tt7")]) };
            let game = Entry { status: Some(Status::Finished), passes: vec![Pass::default(); 3], ..entry(BoardGame, "Harbor", None, &[("boardgamegeek", "13")]) };
            let rows = [row(heat(), "movie/949", None), row(tide, "tv/95", None), row(game, "", None)];
            assert_eq!(counts(&run(conn, &rows, &ALL)), (3, 0, 0));
            let dump = |c: &Connection| -> Vec<String> {
                ["SELECT group_concat(id || status || changed_at) FROM work", "SELECT group_concat(id || ifnull(started_on, '') || ifnull(finished_on, '') || done) FROM pass", "SELECT count(*) || '' FROM event", "SELECT count(*) || '' FROM collection_work", "SELECT group_concat(score) FROM part"].iter().map(|q| c.query_row(q, [], |r| r.get(0)).unwrap()).collect()
            };
            let before = dump(conn);
            let again = run(conn, &rows, &ALL);
            assert_eq!((counts(&again), again.kept.len()), ((0, 0, 3), 0));
            assert_eq!(dump(conn), before);
        });
    }

    #[test]
    fn what_the_person_recorded_stays() {
        with(&[(Movie, "Heat", Some(1995), "Mine", Status::Finished, &[])], |conn| {
            conn.execute_batch("UPDATE work SET score = 40, review = 'My words'; UPDATE pass SET finished_on = '2024-06-01', finished_time = '21:30', in_journal = 0, minutes = 175").unwrap();
            let report = run(conn, &[row(heat(), "", Some(1))], &ALL);
            assert_eq!(counts(&report), (0, 1, 0));
            let w = works::get(conn, 1).unwrap();
            assert_eq!((w.score, w.review.as_str(), w.creator.as_str()), (Some(40), "My words", "Mine"));
            assert_eq!(times(&w), [Pass::default(), on("2024-02-09"), on("2024-06-01")], "the times it lacks");
            assert_eq!(w.passes.iter().map(|p| p.minutes).collect::<Vec<_>>(), [None, None, Some(175)], "how long it took goes with its own time");
            let last: (Option<String>, i64) = conn.query_row("SELECT finished_time, in_journal FROM pass ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!(last, (Some("21:30".into()), 0), "its hour and what was hidden go with the day");
            assert!(events(conn).is_empty(), "a score that did not enter is no event");
        });
    }

    #[test]
    fn a_time_with_no_day_gets_the_one_of_the_file() {
        with(&[(Movie, "Heat", Some(1995), "", Status::Finished, &[])], |conn| {
            let e = Entry { status: Some(Status::Finished), passes: vec![on("2024-02-09")], ..entry(Movie, "Heat", Some(1995), &[]) };
            run(conn, &[row(e, "", Some(1))], &ALL);
            assert_eq!(times(&works::get(conn, 1).unwrap()), [on("2024-02-09")]);
        });
    }

    #[test]
    fn the_status_only_changes_when_the_person_says_so() {
        let works: &[Work] = &[(Movie, "Heat", Some(1995), "", Status::Planned, &[]), (Series, "Tide", None, "", Status::InProgress, &[])];
        let tide = || Entry { status: Some(Status::Finished), passes: vec![on("2019-05-05"), on("2024-05-05")], ..entry(Series, "Tide", None, &[]) };
        with(works, |conn| {
            conn.execute("UPDATE pass SET started_on = '2024-01-01', done = 4 WHERE work_id = 2", []).unwrap();
            let report = run(conn, &[row(heat(), "", Some(1)), row(tide(), "", Some(2))], &ALL);
            assert_eq!(report.kept.iter().map(|k| k.why.as_str()).collect::<Vec<_>>(), ["It is Planned in your list and Finished in the file.", "It is In progress in your list and Finished in the file."]);
            let (heat, tide) = (works::get(conn, 1).unwrap(), works::get(conn, 2).unwrap());
            assert_eq!((heat.status, times(&heat)), (Status::Planned, vec![Pass::default()]));
            // The time that ended before the one of now began is another one, and the one of now stays the last.
            assert_eq!((tide.status, tide.passes[1].done, times(&tide)), (Status::InProgress, 4, vec![on("2019-05-05"), Pass { started: Some(day("2024-01-01")), finished: None }]));
        });
        with(works, |conn| {
            let report = run(conn, &[row(heat(), "", Some(1)), row(tide(), "", Some(2))], &Options { plans: true, ..ALL });
            assert_eq!((report.kept.len(), counts(&report)), (1, (0, 1, 1)));
            let heat = works::get(conn, 1).unwrap();
            assert_eq!((heat.status, times(&heat).len()), (Status::Finished, 3));
        });
    }

    #[test]
    fn what_the_file_counts_in_something_else_is_left_out() {
        let seen = |t, total| Entry { status: Some(Status::Finished), passes: vec![on("2024-05-05")], done: total, total: Some(total), ..entry(t, "Spirit", Some(2001), &[]) };
        let numbers = |conn: &Connection| (works::get(conn, 1).unwrap().total, works::get(conn, 1).unwrap().passes[0].done);
        let plans = Options { plans: true, ..ALL };
        let film = |code: &str, id| {
            let mut film = row(seen(Anime, 1), code, id);
            film.found[0].found.media_type = Movie;
            film
        };
        // An anime film has one episode, and the movie of the list counts minutes.
        with(&[(Movie, "Spirit", Some(2001), "", Status::Planned, &[])], |conn| {
            run(conn, &[film("", Some(1))], &plans);
            assert_eq!((numbers(conn), times(&works::get(conn, 1).unwrap())), ((None, 0), vec![on("2024-05-05")]));
        });
        // So does a new one, when a movie was picked for it.
        with(&[], |conn| {
            run(conn, &[film("movie/129", None)], &ALL);
            assert_eq!(numbers(conn), (None, 0));
        });
        with(&[(Series, "Spirit", Some(2001), "", Status::Planned, &[])], |conn| {
            let mut show = row(seen(Anime, 12), "", Some(1));
            show.found[0].found.media_type = Series;
            run(conn, &[show], &plans);
            assert_eq!(numbers(conn), (Some(12), 12), "both count episodes");
        });
    }

    #[test]
    fn two_rows_of_one_work_make_one() {
        with(&[], |conn| {
            let planned = Entry { status: Some(Status::Planned), ..entry(Movie, "Calor", Some(1995), &[]) };
            let report = run(conn, &[row(planned, "movie/949", None), row(heat(), "movie/949", None)], &ALL);
            assert_eq!(counts(&report), (1, 0, 0));
            let w = works::get(conn, 1).unwrap();
            assert_eq!((w.title.as_str(), w.status, times(&w).len(), w.score), ("Calor", Status::Finished, 3, Some(90)));
        });
    }

    /// A finished entry with these times.
    fn done(t: MediaType, title: &str, passes: &[Pass]) -> Entry {
        Entry { status: Some(Status::Finished), passes: passes.to_vec(), ..entry(t, title, None, &[]) }
    }

    #[test]
    fn two_seasons_that_share_a_code_are_two_works() {
        let season = |n: &str, score| {
            let mut r = row(Entry { score: Some(score), status: Some(Status::Finished), ..entry(Anime, &format!("Tide {n}"), Some(2016), &[("myanimelist", n), ("kitsu", "anime/12")]) }, "", None);
            (r.found[0].found.source, r.found[0].codes) = ("kitsu".into(), vec![("kitsu".into(), "anime/12".into())]);
            r
        };
        with(&[], |conn| {
            let rows = [season("anime/21", 90), season("anime/22", 60)];
            let tx = conn.transaction().unwrap();
            let report = write(&tx, &rows, &[Pick::One(0); 2], &[], &HashSet::from(["kitsu"]), &ALL, now()).unwrap();
            tx.commit().unwrap();
            assert_eq!((counts(&report), report.waiting.as_slice()), ((2, 0, 0), &[("MyAnimeList", 1)][..]));
            let (one, two) = (works::get(conn, 1).unwrap(), works::get(conn, 2).unwrap());
            assert_eq!(((one.score, one.source.as_deref()), (two.score, two.source.as_deref())), ((Some(90), Some("kitsu")), (Some(60), Some("myanimelist"))));
            assert_eq!(counts(&run(conn, &rows, &ALL)), (0, 0, 2), "each finds its own");
        });
        // The person said that it is not the season of the list.
        with(&[(Anime, "Tide 1", Some(2016), "", Status::Finished, &[("myanimelist", "anime/21"), ("kitsu", "anime/12")])], |conn| {
            assert_eq!(counts(&run(conn, &[season("anime/22", 60)], &ALL)), (1, 0, 0));
        });
    }

    #[test]
    fn a_pick_that_the_list_has_by_its_own_title_is_that_work() {
        with(&[(Book, "The Glass Harbor", None, "Ana Prado", Status::Planned, &[])], |conn| {
            let mut r = row(Entry { creator: "Ana Prado".into(), score: Some(80), ..entry(Book, "The Glass Harbor, or the Sea", Some(2018), &[]) }, "x", None);
            (r.found[0].found.title, r.found[0].found.creator) = ("The Glass Harbor".into(), "Ana Prado".into());
            assert_eq!(counts(&run(conn, &[r], &ALL)), (0, 1, 0));
        });
    }

    #[test]
    fn one_work_of_two_files_enters_once() {
        with(&[], |conn| {
            // The two have the same title only by the one of their Sources.
            let mut other = row(Entry { also: vec!["La haine".into()], score: Some(70), ..entry(Movie, "O Ódio", Some(1995), &[("imdb", "tt9")]) }, "", None);
            other.found[0].codes = vec![("imdb".into(), "tt9".into())];
            let rows = [row(entry(Movie, "La Haine", Some(1995), &[]), "movie/1", None), other];
            assert_eq!(counts(&run(conn, &rows, &ALL)), (1, 0, 0));
            assert_eq!(works::get(conn, 1).unwrap().score, Some(70));
            // An anime and a film may be one, and the review asked nothing of it.
            let rows = [row(entry(Anime, "Spirit", Some(2001), &[("myanimelist", "anime/1")]), "", None), row(entry(Movie, "Spirit", Some(2001), &[]), "movie/2", None), row(entry(Movie, "Spirit", Some(2002), &[]), "movie/3", None)];
            let report = run(conn, &rows, &ALL);
            assert_eq!((counts(&report), report.left[0].why.as_str()), ((2, 0, 0), "It may be the same as Spirit, which came in with these files. Import them again to choose."));
        });
    }

    #[test]
    fn one_that_was_left_out_for_another_is_asked_of_the_next_time() {
        with(&[], |conn| {
            let anime = row(Entry { also: vec!["Sea Lantern".into()], ..entry(Anime, "Umi no Akari", Some(2014), &[("myanimelist", "anime/1")]) }, "", None);
            let series = || row(entry(Series, "Sea Lantern", Some(2014), &[]), "tv/1", None);
            let report = run(conn, &[anime, series()], &ALL);
            assert_eq!((counts(&report), report.left.len()), ((1, 0, 0), 1));
            assert_eq!(List::read(conn).unwrap().known(&series().entry), Known::Maybe(vec![1]));
            // The review of before did not show it: it is not added beside the other.
            let report = run(conn, &[series()], &ALL);
            assert_eq!(report.left[0].why, "It may be the same as Umi no Akari of your list. Import it again to choose.");
            let mut asked = series();
            asked.found.push(Candidate { work_id: Some(1), ..asked.found[0].clone() });
            assert_eq!(counts(&run(conn, &[asked], &ALL)), (1, 0, 0), "the person saw it and said that it is another");
        });
    }

    #[test]
    fn the_day_a_time_began_enters_with_no_end_too() {
        let began = Pass { started: Some(day("2024-03-01")), finished: None };
        for (mine, told, now) in [("NULL", vec![began], vec![began]), ("'2020-01-01'", vec![began, on("2020-01-01")], vec![on("2020-01-01"), began])] {
            with(&[(Book, "Slow", None, "Ana", Status::Finished, &[])], |conn| {
                conn.execute(&format!("UPDATE pass SET finished_on = {mine}"), []).unwrap();
                let rows = [row(done(Book, "Slow", &told), "", Some(1))];
                assert_eq!(counts(&run(conn, &rows, &ALL)), (0, 1, 0));
                assert_eq!(times(&works::get(conn, 1).unwrap()), now);
                assert_eq!(counts(&run(conn, &rows, &ALL)), (0, 0, 1));
            });
        }
    }

    #[test]
    fn the_day_one_time_began_is_not_given_to_another() {
        let began = Pass { started: Some(day("2024-03-01")), finished: None };
        let over = Pass { finished: Some(day("2024-04-10")), ..began };
        with(&[(Book, "Slow", None, "Ana", Status::Finished, &[])], |conn| {
            let file = |told: &[Pass]| [row(done(Book, "Slow", told), "", Some(1))];
            conn.execute("UPDATE pass SET started_on = '2024-03-01', finished_on = NULL", []).unwrap();
            assert_eq!(counts(&run(conn, &file(&[Pass::default(), on("2024-04-10")]), &ALL)), (0, 1, 0));
            assert_eq!(times(&works::get(conn, 1).unwrap()), [Pass::default(), over], "the time that got its end keeps its start");
            assert_eq!(counts(&run(conn, &file(&[Pass::default(), began]), &ALL)), (0, 0, 1), "the person wrote down its end since that file");
            assert_eq!(times(&works::get(conn, 1).unwrap()), [Pass::default(), over]);
        });
    }

    #[test]
    fn a_start_the_person_recorded_stays() {
        let open = Pass { started: Some(day("2024-03-01")), finished: None };
        for (told, now) in [
            (vec![on("2019-05-05")], vec![on("2019-05-05"), open]),
            (vec![on("2019-05-05"), on("2024-04-10")], vec![on("2019-05-05"), Pass { finished: Some(day("2024-04-10")), ..open }]),
        ] {
            with(&[(Book, "Slow", None, "Ana", Status::Finished, &[])], |conn| {
                conn.execute("UPDATE pass SET started_on = '2024-03-01'", []).unwrap();
                let rows = [row(done(Book, "Slow", &told), "", Some(1))];
                run(conn, &rows, &ALL);
                assert_eq!(times(&works::get(conn, 1).unwrap()), now);
                assert_eq!(counts(&run(conn, &rows, &ALL)), (0, 0, 1));
            });
        }
    }

    #[test]
    fn a_time_that_enters_went_through_all_of_it() {
        with(&[(Series, "Tide", None, "", Status::Finished, &[])], |conn| {
            conn.execute_batch("UPDATE work SET total = 10; UPDATE pass SET finished_on = '2020-01-01', done = 10").unwrap();
            run(conn, &[row(done(Series, "Tide", &[on("2023-05-05")]), "", Some(1))], &ALL);
            let w = works::get(conn, 1).unwrap();
            assert_eq!(w.passes.iter().map(|p| p.done).collect::<Vec<_>>(), [10, 10]);
        });
    }

    #[test]
    fn earlier_times_enter_and_what_does_not_is_told() {
        let reading = |status, passes: &[Pass]| [row(Entry { status, ..done(Book, "Slow", passes) }, "", Some(1))];
        with(&[(Book, "Slow", None, "Ana", Status::InProgress, &[])], |conn| {
            let report = run(conn, &reading(Some(Status::InProgress), &[on("2019-05-05")]), &ALL);
            assert_eq!((counts(&report), report.kept.len()), ((0, 1, 0), 0), "the file says it is not the one of now");
            assert_eq!(times(&works::get(conn, 1).unwrap()), [on("2019-05-05"), Pass::default()]);
            // Here the file does not say it.
            let report = run(conn, &reading(None, &[on("2019-05-05"), on("2024-05-05")]), &ALL);
            assert_eq!((counts(&report), report.kept.len()), ((0, 0, 1), 1));
        });
        with(&[(Book, "Slow", None, "Ana", Status::Finished, &[])], |conn| {
            let report = run(conn, &reading(Some(Status::Dropped), &[]), &ALL);
            assert_eq!(report.kept.iter().map(|k| k.why.as_str()).collect::<Vec<_>>(), ["It is Finished in your list and Dropped in the file."]);
        });
    }

    #[test]
    fn what_stays_out_says_why() {
        with(&[], |conn| {
            let none = |title: &str, looked| Row { looked, ..Row::new(entry(Movie, title, None, &[])) };
            let rows = [none("A", true), none("B", false), row(heat(), "movie/1", None), none("By hand", true), Row { looked: true, ..Row::new(entry(Movie, "", None, &[("myanimelist", "anime/1")])) }];
            let tx = conn.transaction().unwrap();
            let report = write(&tx, &rows, &[Pick::Out, Pick::Out, Pick::Out, Pick::Hand, Pick::Hand], &[], &HashSet::new(), &ALL, now()).unwrap();
            tx.commit().unwrap();
            assert_eq!(report.left.iter().map(|l| (l.title.as_str(), l.why.as_str())).collect::<Vec<_>>(), [
                ("A", "No Source that is on knows it."),
                ("B", "It was not looked for."),
                ("Heat", "You left it out."),
                ("anime/1", "The file gives only its number, and no Source that is on gave its title."),
            ]);
            let w = works::get(conn, 1).unwrap();
            assert_eq!((w.title.as_str(), w.status, w.source), ("By hand", Status::Planned, None));
        });
    }

    #[test]
    fn tags_and_lists_only_enter_when_wanted() {
        with(&[(Movie, "Heat", Some(1995), "", Status::Finished, &[])], |conn| {
            tags::set_for_work(&conn.transaction().unwrap(), 1, &[]).unwrap();
            run(conn, &[row(heat(), "", Some(1))], &Options { lists: false, tags: false, ..ALL });
            assert!(works::get(conn, 1).unwrap().tags.is_empty() && collections::list(conn).unwrap().is_empty());
            run(conn, &[row(heat(), "", Some(1))], &ALL);
            assert_eq!((works::get(conn, 1).unwrap().tags.len(), collections::list(conn).unwrap().len()), (1, 1));
        });
    }
}
