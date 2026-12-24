//! Tells which work each entry of a file is: one of the list, one that a Source knows, or none for sure. Only a code, an ISBN or the exact title with its year decides; the rest is for the person.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::NaiveDateTime;
use rusqlite::Connection;
use serde::Serialize;

use super::podcasts::feed_key;
use super::{at_odds, by_maker, name, same_maker, Entry};
use crate::catalog::Catalogs;
use crate::commands::{locked, text};
use crate::found::Found;
use crate::net::{Fetch, NetError};
use crate::settings::{self, Settings};
use crate::sources::order::{self, CatalogTurn};
use crate::sources::{itunes, kitsu, openlibrary, SourceError, SOURCES};
use crate::vault::Vault;
use crate::works::{self, MediaType};

/// How many works the person picks among.
const SHOWN: usize = 5;
/// A Source that failed this many times in a row is not asked again.
const FAILS: u32 = 3;

/// A work of the list, with what tells it from the others.
pub struct Listed {
    pub id: i64,
    pub media_type: MediaType,
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    names: Vec<String>,
    pub codes: Vec<(String, String)>,
}

#[derive(Default)]
pub struct List {
    works: Vec<Listed>,
    by_code: HashMap<(String, String), usize>,
    by_name: HashMap<String, Vec<usize>>,
}

/// What the list says of an entry.
#[derive(Debug, PartialEq)]
pub enum Known {
    /// It is this one.
    Sure(i64),
    /// It may be one of these. None: it is not there.
    Maybe(Vec<i64>),
}

impl List {
    pub fn read(conn: &Connection) -> Result<List, works::Error> {
        let mut list = List::default();
        let mut codes: HashMap<i64, Vec<(String, String)>> = HashMap::new();
        for (code, id) in works::codes_in_list(conn)? {
            codes.entry(id).or_default().push(code);
        }
        let mut stmt = conn.prepare("SELECT id, media_type, title, original_title, year, creator FROM work ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            let title: String = r.get(2)?;
            let names = std::iter::once(title.clone()).chain(r.get::<_, Option<String>>(3)?).map(|t| name(&t)).filter(|n| !n.is_empty()).collect();
            Ok(Listed { id: r.get(0)?, media_type: works::from_text(r.get(1)?)?, title, year: r.get(4)?, creator: r.get(5)?, names, codes: vec![] })
        })?;
        for work in rows {
            let work = work?;
            let codes = codes.remove(&work.id).unwrap_or_default();
            list.put(Listed { codes, ..work });
        }
        Ok(list)
    }

    fn put(&mut self, work: Listed) {
        let i = self.works.len();
        for n in &work.names {
            let of = self.by_name.entry(n.clone()).or_default();
            if !of.contains(&i) {
                of.push(i);
            }
        }
        for code in &work.codes {
            self.by_code.entry(code.clone()).or_insert(i);
        }
        self.works.push(work);
    }

    /// Takes in a work that was just written out of `e`, so that another row that tells of it finds it.
    pub fn wrote(&mut self, id: i64, e: &Entry, found: Option<&Found>) {
        let mut names = e.names();
        names.extend(found.map(|f| name(&f.title)));
        let creator = found.map(|f| f.creator.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| e.creator.clone());
        let (media_type, title) = found.map_or((e.media_type, &e.title), |f| (f.media_type, &f.title));
        self.put(Listed { id, media_type, title: title.clone(), year: found.and_then(|f| f.year).or(e.year), creator, names, codes: e.codes.clone() });
    }

    /// The same for the codes that a work of the list got.
    pub fn learned(&mut self, id: i64, e: &Entry) {
        let Some(i) = self.works.iter().position(|w| w.id == id) else { return };
        for code in &e.codes {
            self.by_code.entry(code.clone()).or_insert(i);
            let w = &mut self.works[i];
            if w.media_type == e.media_type && !w.codes.iter().any(|(s, _)| *s == code.0) {
                w.codes.push(code.clone());
            }
        }
    }

    pub fn with_code(&self, source: &str, code: &str) -> Option<i64> {
        self.by_code.get(&(source.to_owned(), code.to_owned())).map(|i| self.works[*i].id)
    }

    pub fn get(&self, id: i64) -> Option<&Listed> {
        self.works.iter().find(|w| w.id == id)
    }

    /// Whether the work with this number is still the one of the candidate.
    pub fn is(&self, id: i64, c: &Candidate) -> bool {
        self.get(id).is_some_and(|w| w.media_type == c.found.media_type && w.title == c.found.title) || c.codes.iter().any(|(s, code)| self.with_code(s, code) == Some(id))
    }

    pub fn known(&self, e: &Entry) -> Known {
        let coded: Vec<&Listed> = e.codes.iter().filter_map(|c| self.by_code.get(c)).map(|i| &self.works[*i]).collect();
        if let Some(w) = coded.iter().find(|w| !at_odds(&w.codes, &e.codes)) {
            return Known::Sure(w.id);
        }
        // Two seasons that one Source has as one work: the codes of another Source tell them apart. This one may have its own work here, by its title.
        let (mut sure, mut maybe): (Vec<i64>, Vec<i64>) = (vec![], coded.first().map(|w| w.id).into_iter().collect());
        let mut seen = HashSet::new();
        for w in e.names().iter().filter_map(|n| self.by_name.get(n)).flatten().filter(|i| seen.insert(**i)).map(|i| &self.works[*i]) {
            if at_odds(&w.codes, &e.codes) {
                continue;
            }
            if w.media_type != e.media_type {
                // A film or a series that the person keeps as an anime, or the other way round.
                let screen = |t| matches!(t, MediaType::Movie | MediaType::Series | MediaType::Anime);
                if screen(w.media_type) && screen(e.media_type) && w.year.is_some() && w.year == e.year {
                    maybe.push(w.id);
                }
                continue;
            }
            let same = if by_maker(e.media_type) {
                if w.creator.is_empty() || e.creator.is_empty() { None } else { Some(same_maker(&w.creator, &e.creator)) }
            } else {
                // Two sites may tell of two years: the one of a festival and the one of the cinemas.
                w.year.zip(e.year).and_then(|(a, b)| if (a - b).abs() == 1 { None } else { Some(a == b) })
            };
            match same {
                Some(true) => sure.push(w.id),
                None => maybe.push(w.id),
                Some(false) => {}
            }
        }
        match sure[..] {
            [one] => Known::Sure(one),
            [] => Known::Maybe(maybe),
            _ => Known::Maybe(sure),
        }
    }
}

/// A work that an entry may be.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    /// It is in the list already.
    pub work_id: Option<i64>,
    pub found: Found,
    /// It has the title of the file.
    pub exact: bool,
    /// Its address, or its code, is the one of the file.
    #[serde(skip)]
    pub certain: bool,
    #[serde(skip)]
    pub codes: Vec<(String, String)>,
}

impl Candidate {
    /// What its Source says of it, to look for in the list.
    pub fn told(&self) -> Entry {
        let f = &self.found;
        Entry { year: f.year, creator: f.creator.clone(), codes: self.codes.clone(), ..Entry::new(f.media_type, &f.title) }
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    pub entry: Entry,
    /// The best first.
    pub found: Vec<Candidate>,
    /// The first of them is the one.
    pub sure: bool,
    /// Whether everything that could tell was asked. False when it was stopped, or a Source failed.
    pub looked: bool,
}

impl Row {
    pub fn new(entry: Entry) -> Row {
        Row { entry, found: vec![], sure: false, looked: false }
    }

    fn settle(&mut self, found: Vec<Candidate>, sure: bool) {
        (self.found, self.sure, self.looked) = (found, sure, true);
    }
}

fn plain(t: MediaType, source: &str, code: &str, title: &str, year: Option<i32>, creator: &str) -> Found {
    Found { source: source.into(), code: code.into(), media_type: t, title: title.into(), year, creator: creator.into(), thumb: None, adult: false, anime_like: false, topics: vec![], on: None }
}

/// The works of the list as candidates for an entry. One that only shares a code with it, and has another code of the same Source, is not the one of its title.
fn of_list(list: &List, e: &Entry, ids: &[i64]) -> Vec<Candidate> {
    ids.iter().filter_map(|id| list.get(*id)).map(|w| Candidate { work_id: Some(w.id), found: plain(w.media_type, "", "", &w.title, w.year, &w.creator), exact: !at_odds(&w.codes, &e.codes), certain: false, codes: vec![] }).collect()
}

/// What the search needs, none of it changed by it.
pub struct Ask<'a> {
    pub conn: &'a Mutex<Result<Connection, String>>,
    pub f: &'a dyn Fetch,
    pub vault: &'a dyn Vault,
    pub catalogs: &'a Catalogs,
    pub stop: &'a AtomicBool,
    pub now: NaiveDateTime,
    /// How many entries are done, out of how many.
    pub tell: &'a dyn Fn(usize, usize),
}

/// The Sources that can be asked now.
pub fn ready(conn: &Connection, vault: &dyn Vault, s: &Settings) -> Result<HashSet<&'static str>, SourceError> {
    let mut out = HashSet::new();
    for def in SOURCES {
        if order::ready(conn, vault, s, def)?.is_some() {
            out.insert(def.id);
        }
    }
    Ok(out)
}

/// The code of the Source that completes a new work: the first of its type, in the person's order, that is ready. With none ready, the first that may be one day.
fn base(s: &Settings, ready: &HashSet<&str>, t: MediaType, codes: &[(String, String)]) -> Option<(String, String)> {
    let of = |all: bool| order::in_order(s, t).into_iter().filter(|d| all || ready.contains(d.id)).find_map(|d| codes.iter().find(|(source, _)| source == d.id));
    of(false).or_else(|| of(true)).cloned()
}

/// Looks for the entries not looked for yet. Answers what went wrong on the way, if anything: the entries it kept from being found stay as not looked for.
pub fn find(ask: &Ask, rows: &mut [Row]) -> Result<Option<String>, String> {
    let (list, (s, ready)) = locked(ask.conn, |c| Ok((List::read(c).map_err(text)?, what_is_on(c, ask.vault)?)))?;
    let mut run = Run { ask, list, s, ready, skip: BTreeMap::new(), given_up: HashSet::new(), fails: HashMap::new(), problem: None, total: rows.len(), done: 0 };
    for row in rows.iter_mut().filter(|r| !r.looked) {
        run.in_list(row);
    }
    let unasked = run.by_number(rows)?;
    run.by_isbn(rows)?;
    for (_, row) in rows.iter_mut().enumerate().filter(|(i, r)| !r.looked && !unasked.contains(i)) {
        run.by_code(row);
    }
    run.count(rows);
    for i in 0..rows.len() {
        if ask.stop.load(Ordering::Relaxed) {
            break;
        }
        if !rows[i].looked && !unasked.contains(&i) {
            run.search(&mut rows[i])?;
            run.count(rows);
        }
    }
    // One that waits shows the works of the list that may be it, or it could be added by hand beside them.
    for row in rows.iter_mut().filter(|r| !r.looked && r.found.is_empty()) {
        if let Known::Maybe(ids) = run.list.known(&row.entry) {
            row.found = of_list(&run.list, &row.entry, &ids);
        }
    }
    if run.problem.is_none() && !run.ready.contains("kitsu") && rows.iter().any(|r| !r.looked && r.entry.title.is_empty()) {
        run.problem = Some("The file gives only the numbers of some works. Turn Kitsu on in Settings › Sources to have their titles.".into());
    }
    Ok(run.problem)
}

fn what_is_on(conn: &Connection, vault: &dyn Vault) -> Result<(Settings, HashSet<&'static str>), String> {
    let s = settings::load(conn).map_err(text)?;
    let ready = ready(conn, vault, &s).map_err(text)?;
    Ok((s, ready))
}

struct Run<'a> {
    ask: &'a Ask<'a>,
    list: List,
    s: Settings,
    ready: HashSet<&'static str>,
    /// The Sources that are not asked any more for a type.
    skip: BTreeMap<MediaType, Vec<String>>,
    /// The ones asked in a way of their own that are not asked any more.
    given_up: HashSet<&'static str>,
    fails: HashMap<&'static str, u32>,
    problem: Option<String>,
    total: usize,
    done: usize,
}

impl Run<'_> {
    fn count(&mut self, rows: &[Row]) {
        self.done = rows.iter().filter(|r| r.looked).count();
        (self.ask.tell)(self.done, self.total);
    }

    fn stopped(&self) -> bool {
        self.ask.stop.load(Ordering::Relaxed)
    }

    /// Whether this Source can be asked now. Read again each time: one that the person turns off while the search goes on gets nothing more.
    fn can_ask(&mut self, source: &str) -> Result<bool, String> {
        (self.s, self.ready) = locked(self.ask.conn, |c| what_is_on(c, self.ask.vault))?;
        Ok(!self.stopped() && self.ready.contains(source) && !self.given_up.contains(source))
    }

    /// The sentence of a call that failed, kept for the screen. True: the Source is not asked again.
    fn failed(&mut self, source: &'static str, e: NetError) -> bool {
        let fails = self.fails.entry(source).or_default();
        *fails += 1;
        let over = !e.passes() || *fails >= FAILS;
        let Some(def) = SOURCES.iter().find(|d| d.id == source) else { return true };
        let said = locked(self.ask.conn, |c| Ok(order::named_failure(c, def, e, self.ask.now).to_string())).unwrap_or_else(|e| e);
        if over {
            self.problem = Some(said);
        }
        over
    }

    fn in_list(&self, row: &mut Row) {
        if let Known::Sure(id) = self.list.known(&row.entry) {
            row.settle(of_list(&self.list, &row.entry, &[id]), true);
        }
    }

    /// Asks Kitsu for the works of MyAnimeList: it needs no key, gives the titles a file lacks, and tells the novels from the manga.
    /// Answers the rows it could not ask about. Without what Kitsu says, one of the list could enter again, so nothing else settles them: they wait for another search.
    fn by_number(&mut self, rows: &mut [Row]) -> Result<HashSet<usize>, String> {
        let mut unasked = HashSet::new();
        if !self.ready.contains("kitsu") {
            return Ok(unasked);
        }
        for t in [MediaType::Anime, MediaType::Manga] {
            let number = |r: &Row| r.entry.codes.iter().find(|(s, _)| s == "myanimelist").and_then(|(_, c)| c.split_once('/')).map(|(_, id)| id.to_owned());
            let wanted: Vec<(usize, String)> = rows.iter().enumerate().filter(|(_, r)| !r.looked && r.entry.media_type == t).filter_map(|(i, r)| Some((i, number(r)?))).collect();
            for some in wanted.chunks(kitsu::MAPPED) {
                let places = some.iter().map(|(i, _)| *i);
                if !self.can_ask("kitsu")? {
                    unasked.extend(places);
                    continue;
                }
                let ids: Vec<&str> = some.iter().map(|(_, id)| id.as_str()).collect();
                let mapped = match kitsu::mapped(self.ask.f, t, &ids) {
                    Ok(mapped) => {
                        self.fails.remove("kitsu");
                        mapped
                    }
                    Err(e) => {
                        if self.failed("kitsu", e) {
                            self.given_up.insert("kitsu");
                        }
                        unasked.extend(places);
                        continue;
                    }
                };
                for (i, id) in some {
                    let Some(m) = mapped.iter().find(|m| m.id == *id) else { continue };
                    let row = &mut rows[*i];
                    let e = &mut row.entry;
                    if e.title.is_empty() {
                        e.title = m.found.title.clone();
                    }
                    e.also.extend(m.also.iter().cloned());
                    e.year = e.year.or(m.found.year);
                    if m.novel {
                        // The chapters of a novel are not the pages of a book.
                        (e.media_type, e.done, e.total) = (MediaType::Book, 0, None);
                        self.in_list(row);
                        continue;
                    }
                    e.code("kitsu", m.found.code.clone());
                    self.in_list(row);
                    if !row.looked {
                        self.by_code(row);
                        if let Some(c) = row.found.last_mut().filter(|c| c.work_id.is_none()) {
                            (c.found.thumb, c.found.adult) = (m.found.thumb.clone(), m.found.adult);
                        }
                    }
                }
                self.count(rows);
            }
        }
        Ok(unasked)
    }

    /// Only of books: Open Library has no audiobook, and the ISBN of one would make it a book.
    fn by_isbn(&mut self, rows: &mut [Row]) -> Result<(), String> {
        let wanted: Vec<(usize, String)> = rows.iter().enumerate().filter(|(_, r)| !r.looked && r.entry.media_type == MediaType::Book).flat_map(|(i, r)| r.entry.isbn.iter().map(move |isbn| (i, isbn.clone()))).collect();
        for some in wanted.chunks(openlibrary::BY_ISBN) {
            if !self.can_ask("openlibrary")? {
                break;
            }
            let asked: Vec<&str> = some.iter().map(|(_, isbn)| isbn.as_str()).collect();
            let books = match openlibrary::by_isbn(self.ask.f, &asked) {
                Ok(books) => {
                    self.fails.remove("openlibrary");
                    books
                }
                Err(e) => {
                    if self.failed("openlibrary", e) {
                        self.given_up.insert("openlibrary");
                    }
                    continue;
                }
            };
            for (i, isbn) in some {
                if let (false, Some((_, found))) = (rows[*i].looked, books.iter().find(|(b, _)| b == isbn)) {
                    let e = &mut rows[*i].entry;
                    e.code("openlibrary", found.code.clone());
                    // The file may have a longer title than the list.
                    e.also.push(found.title.clone());
                    let found = Found { year: e.year, creator: if found.creator.is_empty() { e.creator.clone() } else { found.creator.clone() }, ..found.clone() };
                    let row = &mut rows[*i];
                    self.in_list(row);
                    if !row.looked {
                        self.new_or_listed(row, found);
                    }
                }
            }
            self.count(rows);
        }
        Ok(())
    }

    /// The code of an entry says which work it is, so it is asked for by nobody.
    fn by_code(&self, row: &mut Row) {
        let e = &row.entry;
        if e.title.is_empty() {
            return;
        }
        if let Some((source, code)) = base(&self.s, &self.ready, e.media_type, &e.codes) {
            let found = plain(e.media_type, &source, &code, &e.title, e.year, &e.creator);
            self.new_or_listed(row, found);
        }
    }

    /// This is the work, unless the list has one that may be it: then the person says.
    fn new_or_listed(&self, row: &mut Row, found: Found) {
        let Known::Maybe(ids) = self.list.known(&row.entry) else { return };
        let mut all = of_list(&self.list, &row.entry, &ids);
        let sure = all.is_empty();
        all.push(Candidate { work_id: None, exact: true, certain: true, codes: vec![(found.source.clone(), found.code.clone())], found });
        row.settle(all, sure);
    }

    /// Asks the Catalog, and then the Sources, for the title.
    fn search(&mut self, row: &mut Row) -> Result<(), String> {
        let t = row.entry.media_type;
        let Known::Maybe(ids) = self.list.known(&row.entry) else {
            self.in_list(row);
            return Ok(());
        };
        let mut all = of_list(&self.list, &row.entry, &ids);
        if row.entry.title.is_empty() {
            row.settle(all, false);
            // Only Kitsu tells the title of a number. While it is off, the row waits for it.
            row.looked = self.ready.contains("kitsu");
            return Ok(());
        }
        let e = &row.entry;
        let maker = e.creator.split(',').next().unwrap_or_default().trim();
        let words = if by_maker(t) && t != MediaType::Podcast && !maker.is_empty() { format!("{} {maker}", e.title) } else { e.title.clone() };
        let with_year = e.year.map_or_else(|| words.clone(), |y| if by_maker(t) { words.clone() } else { format!("{words} {y}") });
        // Not of a game: the Catalog has only the visual novels, and another game may have the name of one. Nor of a podcast with a feed: only its address says which one it is.
        if t != MediaType::Game && e.feed.is_none() {
            if let CatalogTurn::Found(_, hits) = order::search_catalog(&self.s, self.ask.catalogs, t, &with_year, &[]) {
                all.extend(hits.into_iter().map(|h| self.candidate(e, h.found, h.codes)));
            }
        }
        let mut looked = true;
        // One that is the only exact one here needs no one else.
        if self.the_one(e, &all).is_none() {
            match self.ask_live(t, e, &words)? {
                Some(found) => all.extend(found),
                None => looked = false,
            }
        }
        // One of the list that may be it leaves the person to say, or it would enter twice.
        if let Some(i) = self.the_one(e, &all).filter(|i| ids.is_empty() || all[*i].work_id.is_some()) {
            // The list may have it by the title of the Source, which is not the one of the file.
            let known = if all[i].work_id.is_some() { Known::Maybe(vec![]) } else { self.list.known(&all[i].told()) };
            match known {
                Known::Sure(id) => {
                    row.settle(of_list(&self.list, &row.entry, &[id]), true);
                    return Ok(());
                }
                Known::Maybe(ids) if ids.is_empty() => {
                    let one = all.swap_remove(i);
                    row.settle(vec![one], true);
                    return Ok(());
                }
                Known::Maybe(_) => {}
            }
        }
        let mut listed = vec![];
        for c in all.iter().filter(|c| c.work_id.is_none()) {
            let ids = match self.list.known(&c.told()) {
                Known::Sure(id) => vec![id],
                Known::Maybe(ids) => ids,
            };
            listed.extend(of_list(&self.list, e, &ids).into_iter().map(|w| Candidate { exact: w.exact && c.exact, ..w }));
        }
        all.extend(listed);
        // The nearest first, and each once: a Catalog and a Source may both have it. The title goes before the list, which may have many of one name.
        all.sort_by_key(|c| (!c.exact, c.work_id.is_none(), c.found.year.zip(e.year).map_or(i32::MAX, |(a, b)| (a - b).abs())));
        let mut seen = HashSet::new();
        all.retain(|c| {
            seen.insert(match c.work_id {
                Some(id) => (id.to_string(), None, String::new()),
                None => (name(&c.found.title), c.found.year, name(&c.found.creator)),
            })
        });
        all.truncate(SHOWN);
        row.settle(all, false);
        row.looked = looked;
        Ok(())
    }

    fn candidate(&self, e: &Entry, found: Found, mut codes: Vec<(String, String)>) -> Candidate {
        codes.insert(0, (found.source.clone(), found.code.clone()));
        let work_id = codes.iter().find_map(|(s, c)| self.list.with_code(s, c));
        Candidate { work_id, exact: e.names().contains(&name(&found.title)), certain: false, found, codes }
    }

    /// The only one with the title and the year, or the maker, of the entry. An entry without them has none for sure.
    fn the_one(&self, e: &Entry, all: &[Candidate]) -> Option<usize> {
        let is = |c: &Candidate| c.certain || c.exact && c.found.media_type == e.media_type && if by_maker(e.media_type) { same_maker(&c.found.creator, &e.creator) } else { e.year.is_some() && c.found.year == e.year };
        let mut same = all.iter().enumerate().filter(|(_, c)| is(c));
        let (first, one) = same.next()?;
        // The same work in the Catalog and in a Source is one; two works with one title and one year are for the person.
        same.all(|(_, c)| c.found.source != one.found.source && !at_odds(&c.codes, &one.codes)).then_some(first)
    }

    /// None: no Source answered.
    fn ask_live(&mut self, t: MediaType, e: &Entry, words: &str) -> Result<Option<Vec<Candidate>>, String> {
        if let (MediaType::Podcast, Some(feed)) = (t, &e.feed) {
            // Only its address says which one it is, so it is asked for in no other way.
            if !self.can_ask("itunes")? {
                return Ok(None);
            }
            match itunes::with_feeds(self.ask.f, &e.title) {
                Ok(all) => {
                    self.fails.remove("itunes");
                    // The address of its feed says which one it is.
                    if let Some((_, found)) = all.iter().find(|(address, _)| feed_key(address) == *feed) {
                        let one = Candidate { exact: true, certain: true, ..self.candidate(e, found.clone(), vec![]) };
                        return Ok(Some(vec![one]));
                    }
                    return Ok(Some(all.into_iter().map(|(_, found)| self.candidate(e, found, vec![])).collect()));
                }
                Err(err) => {
                    if self.failed("itunes", err) {
                        self.given_up.insert("itunes");
                    }
                    return Ok(None);
                }
            }
        }
        // A subtitle that one site has and another does not hides the book from a search of the whole title.
        let short = e.title.split_once(':').filter(|_| by_maker(t)).map(|(short, _)| words.replacen(&e.title, short, 1));
        for words in std::iter::once(words.to_owned()).chain(short) {
            loop {
                // Read again for each call: see `can_ask`.
                self.s = locked(self.ask.conn, |c| settings::load(c).map_err(text))?;
                let skip = self.skip.get(&t).cloned().unwrap_or_default();
                let planned = locked(self.ask.conn, |c| match order::plan_search(c, self.ask.vault, &self.s, t, self.ask.now.date(), &skip) {
                    Err(SourceError::DailyCap(said)) => Ok(Err(said)),
                    other => other.map(Ok).map_err(text),
                })?;
                let asked = match planned {
                    Ok(Some(asked)) => asked,
                    Ok(None) => return Ok(None),
                    Err(said) => {
                        self.problem = Some(said.to_owned());
                        return Ok(None);
                    }
                };
                match order::run_search(self.ask.f, &asked, t, &words, 1, self.s.show_adult) {
                    Ok((found, _)) => {
                        self.fails.remove(asked.source());
                        if !found.is_empty() {
                            return Ok(Some(found.into_iter().map(|f| self.candidate(e, f, vec![])).collect()));
                        }
                        break;
                    }
                    Err(err) => {
                        if !self.failed(asked.source(), err) {
                            return Ok(None);
                        }
                        self.skip.entry(t).or_default().push(asked.source().to_owned());
                    }
                }
            }
        }
        Ok(Some(vec![]))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::RefCell;

    use rusqlite::params;

    use super::*;
    use crate::catalog::find::catalogs_with;
    use crate::net::Recorded;
    use crate::vault::MemoryVault;
    use crate::works::MediaType::{Anime, Audiobook, Book, Game, Manga, Movie, Podcast, Series};
    use crate::works::Status;

    /// A list of these works: type, title, year, maker, Status and codes.
    pub type Work<'a> = (MediaType, &'a str, Option<i32>, &'a str, Status, &'a [(&'a str, &'a str)]);

    pub fn list(works: &[Work]) -> (tempfile::TempDir, Mutex<Result<Connection, String>>) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        for (t, title, year, creator, status, codes) in works {
            conn.execute(
                "INSERT INTO work (media_type, title, year, creator, status, added_on, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, '2026-01-01', '2026-01-01 00:00:00')",
                params![works::to_text(t), title, year, creator, works::to_text(status)],
            )
            .unwrap();
            let id = conn.last_insert_rowid();
            conn.execute("INSERT INTO pass (work_id) VALUES (?1)", [id]).unwrap();
            for (source, code) in *codes {
                conn.execute("INSERT INTO work_code (work_id, source, code) VALUES (?1, ?2, ?3)", params![id, source, code]).unwrap();
            }
        }
        (dir, Mutex::new(Ok(conn)))
    }

    pub fn entry(t: MediaType, title: &str, year: Option<i32>, codes: &[(&str, &str)]) -> Entry {
        Entry { year, codes: codes.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect(), ..Entry::new(t, title) }
    }

    /// Looks for the entries with these answers and this key of TMDB, and gives the rows, what went wrong and what the screen was told.
    fn look(conn: &Mutex<Result<Connection, String>>, answers: &[(&str, u16, Option<&str>)], tmdb: bool, catalogs: &[&str], entries: Vec<Entry>) -> (Vec<Row>, Option<String>, Vec<(usize, usize)>) {
        let vault = MemoryVault::default();
        if tmdb {
            vault.set("tmdb", "0123456789abcdef0123456789abcdef").unwrap();
        }
        let (_d, catalogs) = catalogs_with(catalogs);
        let (rec, told) = (Recorded::new(answers), RefCell::new(vec![]));
        let mut rows: Vec<Row> = entries.into_iter().map(Row::new).collect();
        let tell = |done, total| told.borrow_mut().push((done, total));
        let ask = Ask { conn, f: &rec, vault: &vault, catalogs: &catalogs, stop: &AtomicBool::new(false), now: "2026-12-23T10:00:00".parse().unwrap(), tell: &tell };
        let problem = find(&ask, &mut rows).unwrap();
        (rows, problem, told.into_inner())
    }

    fn first(row: &Row) -> (bool, Option<i64>, &str, &str) {
        let c = &row.found[0];
        (row.sure, c.work_id, c.found.source.as_str(), c.found.code.as_str())
    }

    const TMDB_HEAT: (&str, u16, Option<&str>) = ("https://api.themoviedb.org/3/search/movie?query=Heat&include_adult=false&language=en-US&page=1&api_key=", 200, Some("import-tmdb-heat-hand.json"));

    #[test]
    fn a_work_of_the_list_is_known_by_code_or_by_title_and_year() {
        let (_d, conn) = list(&[
            (Movie, "Heat", Some(1995), "", Status::Planned, &[("tmdb", "movie/949")]),
            (Movie, "Tide", None, "", Status::Planned, &[]),
            (Anime, "Spirit", Some(2001), "", Status::Planned, &[]),
            (Book, "The Glass Harbor", Some(1950), "Ana Prado", Status::Planned, &[]),
            (Movie, "Twin", Some(2001), "", Status::Planned, &[]),
            (Movie, "Twin", Some(2001), "", Status::Planned, &[]),
        ]);
        let list = List::read(conn.lock().unwrap().as_ref().unwrap()).unwrap();
        let known = |t, title, year, codes: &[(&str, &str)]| list.known(&entry(t, title, year, codes));
        assert_eq!(known(Movie, "Other", None, &[("tmdb", "movie/949")]), Known::Sure(1));
        assert_eq!(known(Movie, "HEAT!", Some(1995), &[("imdb", "tt0113277")]), Known::Sure(1));
        assert_eq!(known(Movie, "Heat", Some(1995), &[("tmdb", "movie/5")]), Known::Maybe(vec![]), "another code of the same Source is another work");
        assert_eq!(known(Movie, "Heat", Some(1986), &[]), Known::Maybe(vec![]));
        assert_eq!(known(Movie, "", None, &[("imdb", "tt2"), ("tmdb", "movie/949")]), Known::Sure(1));
        assert_eq!(known(Movie, "Heat", Some(1996), &[]), Known::Maybe(vec![1]), "the year of a festival");
        assert_eq!(known(Movie, "Tide", Some(2010), &[]), Known::Maybe(vec![2]));
        assert_eq!(known(Movie, "Spirit", Some(2001), &[("imdb", "tt1")]), Known::Maybe(vec![3]), "it may be the anime film");
        assert_eq!(known(Game, "Spirit", Some(2001), &[]), Known::Maybe(vec![]));
        assert_eq!(known(Movie, "Twin", Some(2001), &[]), Known::Maybe(vec![5, 6]));
        let book = |by: &str| list.known(&Entry { creator: by.into(), ..entry(Book, "The glass harbor", Some(2019), &[]) });
        assert_eq!([book("Ana Prado, Rui Leme"), book("Tom Beck"), book("")], [Known::Sure(4), Known::Maybe(vec![]), Known::Maybe(vec![4])]);
    }

    #[test]
    fn a_code_needs_no_search() {
        let (_d, conn) = list(&[(Anime, "Spirit", Some(2001), "", Status::Planned, &[])]);
        let both = [("tmdb", "movie/1"), ("imdb", "tt1")];
        let entries = || vec![entry(Movie, "Heat", Some(1995), &both), entry(Movie, "Spirit", Some(2001), &both), entry(Series, "Long", Some(2015), &[("imdb", "tt0100003")])];
        let (rows, problem, _) = look(&conn, &[], true, &[], entries());
        assert_eq!((first(&rows[0]), problem), ((true, None, "tmdb", "movie/1"), None));
        assert_eq!((first(&rows[1]), rows[1].found.len()), ((false, Some(1), "", ""), 2), "the anime of the list may be this film");
        assert_eq!(first(&rows[2]), (true, None, "imdb", "tt0100003"));
        // With no key, the one that is ready completes it.
        assert_eq!(first(&look(&conn, &[], false, &[], entries()).0[0]), (true, None, "imdb", "tt1"));
    }

    #[test]
    fn a_title_is_sure_only_with_its_year() {
        let (_d, conn) = list(&[]);
        let (rows, _, told) = look(&conn, &[TMDB_HEAT], true, &[], vec![entry(Movie, "Heat", Some(1995), &[]), entry(Movie, "Heat", None, &[]), entry(Movie, "Heat", Some(1994), &[])]);
        assert_eq!(first(&rows[0]), (true, None, "tmdb", "movie/949"));
        assert_eq!((rows[0].found.len(), rows[1].sure, rows[1].found.len()), (1, false, 3));
        assert_eq!((rows[2].sure, rows[2].found[0].found.year), (false, Some(1995)), "the nearest year comes first");
        assert_eq!(told.last(), Some(&(3, 3)));
    }

    #[test]
    fn the_catalog_answers_before_anyone_is_asked() {
        let (_d, conn) = list(&[]);
        let (rows, ..) = look(&conn, &[], true, &["imdb"], vec![entry(Movie, "Amelie", Some(2001), &[])]);
        assert_eq!(first(&rows[0]), (true, None, "imdb", "tt0100001"));
    }

    #[test]
    fn a_film_the_list_has_as_an_anime_never_enters_by_itself() {
        let (_d, conn) = list(&[(Anime, "Heat", Some(1995), "", Status::Planned, &[])]);
        let (rows, ..) = look(&conn, &[TMDB_HEAT], true, &[], vec![entry(Movie, "Heat", Some(1995), &[])]);
        assert_eq!((first(&rows[0]), rows[0].found[1].found.code.as_str()), ((false, Some(1), "", ""), "movie/949"));
    }

    #[test]
    fn kitsu_tells_the_title_and_the_novels_of_a_number() {
        let (_d, conn) = list(&[(Book, "The Glass Harbor", None, "Ana Prado", Status::Planned, &[]), (Anime, "Tide Second", Some(2016), "", Status::Planned, &[("kitsu", "anime/72")])]);
        let url = |t: &str, ids: &str| format!("https://kitsu.app/api/edge/mappings?filter%5BexternalSite%5D=myanimelist%2F{t}&filter%5BexternalId%5D={ids}&include=item&page%5Blimit%5D=20&fields%5B{t}%5D=canonicalTitle,titles,subtype,startDate,posterImage,nsfw,ageRating");
        let (anime, manga) = (url("anime", "900001,900002,900003"), url("manga", "13"));
        let mal = |t, title, code| entry(t, title, None, &[("myanimelist", code)]);
        let entries = vec![mal(Anime, "", "anime/900001"), mal(Anime, "Tide 2", "anime/900002"), mal(Anime, "Unknown There", "anime/900003"), mal(Manga, "Minato", "manga/13")];
        let search = "https://openlibrary.org/search.json?q=Minato&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";
        let (rows, ..) = look(&conn, &[(&anime, 200, Some("import-kitsu-anime-hand.json")), (&manga, 200, Some("import-kitsu-manga-hand.json")), (search, 200, Some("import-openlibrary-search-hand.json"))], false, &[], entries);
        assert_eq!((first(&rows[0]), rows[0].entry.title.as_str(), rows[0].entry.year), ((true, None, "kitsu", "anime/71"), "Sea Lantern", Some(2014)));
        assert_eq!(rows[0].found[0].found.thumb.as_deref(), Some("https://media.kitsu.app/anime/71/small.jpg"));
        assert_eq!(first(&rows[1]), (true, Some(2), "", ""), "the list has it, by the code of Kitsu");
        assert_eq!(first(&rows[2]), (true, None, "myanimelist", "anime/900003"), "it waits for the key");
        assert_eq!((rows[3].entry.media_type, rows[3].sure, rows[3].found[0].work_id), (Book, false, Some(1)), "a novel is a book, and its title is not enough");
    }

    #[test]
    fn a_book_is_sure_by_its_isbn_or_its_maker() {
        let (_d, conn) = list(&[(Book, "Harbor", None, "", Status::Planned, &[("openlibrary", "OL81W")])]);
        let isbn = "https://openlibrary.org/api/books?bibkeys=ISBN:9780261103573,ISBN:9780439420891&format=json&jscmd=details";
        let search = "https://openlibrary.org/search.json?q=Salt%20Roads%20Mia%20Holt&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";
        let again = "https://openlibrary.org/search.json?q=Salt%20Roads%20Tom%20Beck&limit=50&page=1&fields=key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";
        let book = |title: &str, by: &str, isbn: &str| Entry { creator: by.into(), isbn: vec![isbn.to_owned()].into_iter().filter(|i| !i.is_empty()).collect(), ..entry(Book, title, Some(2018), &[]) };
        let answers = [(isbn, 200, Some("import-openlibrary-isbn-hand.json")), (search, 200, Some("import-openlibrary-search-hand.json")), (again, 200, Some("import-openlibrary-search-hand.json"))];
        let (rows, ..) = look(&conn, &answers, false, &[], vec![book("The Glass Harbor", "Ana Prado", "9780261103573"), book("Salt Roads", "Mia Holt", "9780439420891"), book("Salt Roads", "Tom Beck", "")]);
        assert_eq!((first(&rows[0]), rows[0].found[0].found.year), ((true, None, "openlibrary", "OL71W"), Some(2018)));
        assert_eq!(first(&rows[1]), (true, None, "openlibrary", "OL82W"));
        assert_eq!((first(&rows[2]).0, first(&rows[2]).1), (true, Some(1)), "the list has it by its code");
    }

    #[test]
    fn an_audiobook_is_never_made_a_book_by_its_isbn() {
        let (_d, conn) = list(&[]);
        ["itunes", "librivox", "wikipedia"].iter().for_each(|s| turn_off(&conn, s));
        let e = Entry { creator: "Ana Prado".into(), isbn: vec!["9780261103573".into()], ..entry(Audiobook, "The Tide Table", None, &[]) };
        let (rows, ..) = look(&conn, &[], false, &[], vec![e]);
        assert!(rows[0].found.is_empty() && rows[0].entry.codes.is_empty(), "Open Library was not asked");
    }

    const PODCAST: &str = "https://itunes.apple.com/search?media=podcast&term=The%20Harbor%20Podcast&limit=50&country=BR&lang=en_us";

    fn podcast(title: &str) -> Entry {
        Entry { feed: Some(feed_key("https://feeds.example/harbor")), ..entry(Podcast, title, None, &[]) }
    }

    #[test]
    fn a_work_the_list_has_by_the_title_of_the_source_is_shown() {
        let look = |conn: &Mutex<_>| look(conn, &[(PODCAST, 200, Some("import-itunes-feeds-hand.json"))], false, &[], vec![podcast("The Harbor Podcast")]).0.remove(0);
        // With no maker in the list, only the person can say.
        let (_d, conn) = list(&[(Podcast, "Harbor Stories (old)", None, "", Status::Planned, &[])]);
        let row = look(&conn);
        assert_eq!((row.sure, row.found.iter().map(|c| c.work_id).collect::<Vec<_>>()), (false, vec![Some(1), None]));
        let (_d, conn) = list(&[(Podcast, "Harbor Stories (old)", None, "Ana Prado", Status::Planned, &[])]);
        assert_eq!(first(&look(&conn)), (true, Some(1), "", ""));
    }

    #[test]
    fn the_same_title_is_shown_before_the_others_of_the_list() {
        let mine: Work = (Movie, "The Heat", Some(1995), "", Status::Planned, &[]);
        let (_d, conn) = list(&[mine; 5]);
        let (rows, ..) = look(&conn, &[TMDB_HEAT], true, &[], vec![entry(Movie, "Heat", None, &[])]);
        let shown: Vec<_> = rows[0].found.iter().map(|c| (c.work_id.is_some(), c.exact)).collect();
        assert_eq!((rows[0].sure, shown), (false, vec![(false, true), (false, true), (true, false), (true, false), (true, false)]));
    }

    #[test]
    fn a_podcast_waits_when_apple_is_given_up() {
        let (_d, conn) = list(&[]);
        let (rows, problem, _) = look(&conn, &[(PODCAST, 400, Some("import-itunes-feeds-hand.json"))], false, &[], vec![podcast("The Harbor Podcast"), podcast("Another")]);
        assert!(rows.iter().all(|r| !r.looked && r.found.is_empty()) && problem.is_some());
    }

    #[test]
    fn the_catalogs_do_not_say_which_podcast_a_feed_is_nor_which_game_a_title_is() {
        let (_d, conn) = list(&[]);
        let url = "https://itunes.apple.com/search?media=podcast&term=Field%20Notes&limit=50&country=BR&lang=en_us";
        let mine = Entry { feed: Some(feed_key("https://private.example/secret")), ..entry(Podcast, "Field Notes", None, &[]) };
        let (rows, ..) = look(&conn, &[(url, 200, Some("import-itunes-feeds-hand.json"))], false, &["podcastindex"], vec![mine]);
        assert!(!rows[0].sure && rows[0].found.iter().all(|c| c.found.source == "itunes"));
        // The Catalog has a novel with this title and this year.
        let steam = "https://api.steampowered.com/IStoreQueryService/SearchSuggestions/v1/?input_json=%7B%22context%22%3A%7B%22country_code%22%3A%22BR%22%2C%22language%22%3A%22english%22%7D%2C%22data_request%22%3A%7B%22include_assets%22%3Atrue%2C%22include_basic_info%22%3Atrue%2C%22include_release%22%3Atrue%7D%2C%22filters%22%3A%7B%22content_descriptors_excluded%22%3A%5B3%2C4%5D%2C%22type_filters%22%3A%7B%22include_games%22%3Atrue%7D%7D%2C%22max_results%22%3A50%2C%22search_term%22%3A%22Snow%20Harbor%22%7D";
        let (rows, ..) = look(&conn, &[(steam, 200, Some("steam-search-hades.json"))], false, &["vndb"], vec![entry(Game, "Snow Harbor", Some(2020), &[])]);
        assert!(!rows[0].sure && !rows[0].found.is_empty() && rows[0].found.iter().all(|c| c.found.source == "steam"));
    }

    #[test]
    fn a_podcast_is_the_one_with_its_feed() {
        let (_d, conn) = list(&[]);
        let url = "https://itunes.apple.com/search?media=podcast&term=Harbor%20Stories&limit=50&country=BR&lang=en_us";
        let one = |feed: &str| Entry { feed: Some(feed_key(feed)), ..entry(Podcast, "Harbor Stories", None, &[]) };
        let (rows, ..) = look(&conn, &[(url, 200, Some("import-itunes-feeds-hand.json"))], false, &[], vec![one("https://feeds.example/harbor"), one("https://private.example/secret")]);
        assert_eq!((first(&rows[0]), rows[0].found.len()), ((true, None, "itunes", "502"), 1));
        assert_eq!((rows[1].sure, rows[1].found[0].found.code.as_str(), rows[1].found.len()), (false, "501", 2));
    }

    const KITSU: &str = "https://kitsu.app/api/edge/mappings?filter%5BexternalSite%5D=myanimelist%2Fanime&filter%5BexternalId%5D=900001,900002&include=item&page%5Blimit%5D=20&fields%5Banime%5D=canonicalTitle,titles,subtype,startDate,posterImage,nsfw,ageRating";

    /// One with no title and one that the list has by another title.
    fn numbers() -> Vec<Entry> {
        vec![entry(Anime, "", None, &[("myanimelist", "anime/900001")]), entry(Anime, "Tide 2", None, &[("myanimelist", "anime/900002")])]
    }

    #[test]
    fn what_kitsu_could_not_say_waits_for_another_search() {
        let (_d, conn) = list(&[(Anime, "Tide Second", Some(2016), "", Status::Planned, &[("kitsu", "anime/72")])]);
        let (mut rows, problem, _) = look(&conn, &[(KITSU, 200, None)], false, &[], numbers());
        assert!(rows.iter().all(|r| !r.looked && !r.sure && r.found.is_empty()), "none enters as new, and none is lost");
        // What the list may have of it is shown all the same.
        let (_d3, mine) = list(&[(Anime, "Tide 2", Some(2016), "", Status::Planned, &[])]);
        let shown = look(&mine, &[(KITSU, 200, None)], false, &[], numbers()).0;
        assert_eq!((shown[1].looked, shown[1].sure, shown[1].found[0].work_id), (false, false, Some(1)));
        assert_eq!(problem, None, "once may be nothing");
        let (_d2, catalogs) = catalogs_with(&[]);
        let (vault, rec) = (MemoryVault::default(), Recorded::new(&[(KITSU, 200, Some("import-kitsu-anime-hand.json"))]));
        let ask = Ask { conn: &conn, f: &rec, vault: &vault, catalogs: &catalogs, stop: &AtomicBool::new(false), now: "2026-12-23T10:00:00".parse().unwrap(), tell: &|_, _| {} };
        find(&ask, &mut rows).unwrap();
        assert_eq!((first(&rows[0]), first(&rows[1])), ((true, None, "kitsu", "anime/71"), (true, Some(1), "", "")));
    }

    #[test]
    fn a_number_alone_waits_while_kitsu_is_off() {
        let (_d, conn) = list(&[]);
        turn_off(&conn, "kitsu");
        let (rows, problem, _) = look(&conn, &[], false, &[], numbers());
        assert_eq!(rows.iter().map(|r| r.looked).collect::<Vec<_>>(), [false, true]);
        assert!(problem.unwrap().contains("Turn Kitsu on"));
    }

    fn turn_off(conn: &Mutex<Result<Connection, String>>, source: &str) {
        locked(conn, |c| {
            let mut s = settings::load(c).map_err(text)?;
            s.sources_off.push(source.into());
            settings::save(c, &s).map_err(text)
        })
        .unwrap();
    }

    #[test]
    fn a_source_turned_off_in_the_middle_gets_nothing_more() {
        let (_d, conn) = list(&[]);
        let (_d2, catalogs) = catalogs_with(&[]);
        let (vault, rec) = (MemoryVault::default(), Recorded::new(&[TMDB_HEAT]));
        vault.set("tmdb", "0123456789abcdef0123456789abcdef").unwrap();
        turn_off(&conn, "wikipedia");
        // The first film is found, and then the person turns TMDB off: a second call would be one that was not recorded.
        let tell = |done, _| {
            if done == 1 {
                turn_off(&conn, "tmdb");
            }
        };
        let ask = Ask { conn: &conn, f: &rec, vault: &vault, catalogs: &catalogs, stop: &AtomicBool::new(false), now: "2026-12-23T10:00:00".parse().unwrap(), tell: &tell };
        let mut rows = [entry(Movie, "Heat", Some(1995), &[]), entry(Movie, "Ship", Some(1999), &[])].map(Row::new);
        find(&ask, &mut rows).unwrap();
        assert_eq!(rows.each_ref().map(|r| (r.sure, r.looked)), [(true, true), (false, false)]);
    }

    #[test]
    fn a_book_of_the_list_is_known_by_the_title_of_its_isbn() {
        let (_d, conn) = list(&[(Book, "The Glass Harbor: A Novel", None, "Ana Prado", Status::Planned, &[])]);
        let isbn = "https://openlibrary.org/api/books?bibkeys=ISBN:9780261103573&format=json&jscmd=details";
        let e = Entry { creator: "Ana Prado".into(), isbn: vec!["9780261103573".into()], ..entry(Book, "The Glass Harbor, or the Sea and Back", Some(2018), &[]) };
        let (rows, ..) = look(&conn, &[(isbn, 200, Some("import-openlibrary-isbn-hand.json"))], false, &[], vec![e]);
        assert_eq!((rows[0].sure, rows[0].found[0].work_id), (true, Some(1)));
    }

    #[test]
    fn a_season_that_shares_a_code_is_still_known_by_its_title() {
        let (_d, conn) = list(&[(Anime, "Tide", Some(2014), "", Status::Planned, &[("kitsu", "anime/72"), ("myanimelist", "anime/1")]), (Anime, "Tide Part 2", Some(2016), "", Status::Planned, &[])]);
        let list = List::read(conn.lock().unwrap().as_ref().unwrap()).unwrap();
        let codes = [("myanimelist", "anime/2"), ("kitsu", "anime/72")];
        assert_eq!(list.known(&entry(Anime, "Tide Part 2", Some(2016), &codes)), Known::Sure(2));
        assert_eq!(list.known(&entry(Anime, "Tide Part 2", None, &codes)), Known::Maybe(vec![1, 2]));
    }

    #[test]
    fn the_other_season_of_a_shared_code_does_not_have_the_title() {
        let (_d, conn) = list(&[(Anime, "Tide", Some(2016), "", Status::Planned, &[("kitsu", "anime/72"), ("myanimelist", "anime/900001")])]);
        let one = KITSU.replace("900001,", "");
        let (rows, ..) = look(&conn, &[(&one, 200, Some("import-kitsu-anime-hand.json"))], false, &[], vec![entry(Anime, "Tide Part 2", None, &[("myanimelist", "anime/900002")])]);
        assert_eq!(rows[0].found.iter().map(|c| (c.work_id, c.exact)).collect::<Vec<_>>(), [(Some(1), false), (None, true)]);
        assert!(!rows[0].sure);
    }

    #[test]
    fn a_source_that_fails_is_told_and_the_rest_can_be_looked_for_again() {
        let (_d, conn) = list(&[]);
        let gone = (TMDB_HEAT.0, 200, None);
        let films = |n: usize| (0..n).map(|_| entry(Movie, "Heat", Some(1995), &[])).collect::<Vec<_>>();
        let (rows, problem, _) = look(&conn, &[gone], true, &[], films(2));
        assert_eq!((rows.iter().filter(|r| r.looked).count(), problem), (0, None), "once or twice may be nothing");
        let (rows, problem, _) = look(&conn, &[gone], true, &[], films(5));
        assert!(problem.unwrap().contains("TMDB could not be searched"));
        assert!(rows.iter().all(|r| r.found.is_empty()));
        // The same rows, with the site back.
        let (_d2, catalogs) = catalogs_with(&[]);
        let (vault, rec) = (MemoryVault::default(), Recorded::new(&[TMDB_HEAT]));
        vault.set("tmdb", "0123456789abcdef0123456789abcdef").unwrap();
        let mut rows = rows;
        let stop = AtomicBool::new(true);
        let ask = Ask { conn: &conn, f: &rec, vault: &vault, catalogs: &catalogs, stop: &stop, now: "2026-12-23T10:00:00".parse().unwrap(), tell: &|_, _| {} };
        find(&ask, &mut rows).unwrap();
        assert!(rows.iter().all(|r| !r.sure), "a stop asks for nothing");
        stop.store(false, Ordering::Relaxed);
        find(&ask, &mut rows).unwrap();
        assert!(rows.iter().all(|r| r.sure && r.looked));
    }
}
