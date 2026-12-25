//! Which movies each cinema of Brazil showed lately, as the cinemas tell ANCINE, the agency of the country, which gives it to everyone as open data.
//! Its file has every session since 2014, over a gigabyte, so only the end of it is read: the list of what is inside, and the last weeks.
//! What is read is the same for every city: nobody is told where the person is.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use zip::result::ZipError;
use zip::ZipArchive;

use crate::discover::{keep, kept_for, Kept};
use crate::import::csv::{cell, Table};
use crate::net::{Fetch, NetError};
use crate::works::MediaType::Movie as MOVIE;

const SESSIONS: &str = "https://dados.ancine.gov.br/dados-abertos/bilheteria-diaria-obras-por-exibidoras-csv.zip";
const REGISTER: &str = "https://dados.ancine.gov.br/dados-abertos/salas-de-exibicao-e-complexos.csv";
/// Its name among the kept files.
const NAME: &str = "cinemas";
/// The end of the file, with the list of what is inside: 83 KB of it in 2026.
const TAIL: u64 = 256 * 1024;
const PIECE: u64 = 2 * 1024 * 1024;
/// Each has up to 7 days. The public cinemas tell theirs two weeks late.
const WEEKS: usize = 5;
/// The text of one of them has 19 MB.
const WEEK_CAP: u64 = 100 * 1024 * 1024;
/// A cinema that says nothing for this many days is closed, or does not tell.
const SILENT: u64 = 21;
const KEPT_DAYS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cinema {
    pub id: String,
    pub name: String,
    /// "Cinemark", or "Spcine", the public ones of São Paulo. `None`: it stands alone.
    pub chain: Option<String>,
    /// "São Paulo, SP".
    pub city: String,
    pub district: String,
    /// The last day it told of.
    pub told: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub cinema: String,
    /// The last day it was shown there.
    pub last: NaiveDate,
    /// It was shown there in the week before the last one that was told, and no more.
    pub left: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movie {
    /// As it is called in Brazil.
    pub title: String,
    pub original: Option<String>,
    /// When it was registered to be shown: an old movie may be there again, but none is newer than this.
    pub year: Option<i32>,
    pub at: Vec<Run>,
}

/// What is kept of the whole country.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Told {
    /// Another one means that there is more to read.
    version: String,
    until: NaiveDate,
    cinemas: Vec<Cinema>,
    movies: Vec<Movie>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Playing {
    /// `None`: it was never read.
    pub asked_at: Option<NaiveDateTime>,
    /// The last day that most cinemas told of.
    pub until: Option<NaiveDate>,
    pub cities: BTreeSet<String>,
    /// Those of the city, and what they show.
    pub cinemas: Vec<Cinema>,
    pub movies: Vec<Movie>,
    pub problem: Option<String>,
}

/// What the cinemas of this city show. The site is asked once a day, or now with `again`, and read only when it has something new. Never runs on the async thread.
pub fn playing(f: &dyn Fetch, data_dir: &Path, city: Option<&str>, again: bool, now: NaiveDateTime) -> Playing {
    let mut kept: Option<Kept<Told>> = kept_for(data_dir, NAME, MOVIE, now, KEPT_DAYS);
    let mut problem = None;
    if again || !kept.as_ref().is_some_and(|k| k.fresh(now)) {
        match read(f, kept.as_ref().map(|k| k.lists.version.as_str()), now.date()) {
            Ok(new) => {
                kept = new.or(kept.map(|k| k.lists)).map(|lists| Kept { asked_at: now, partial: false, lists });
                if let Some(k) = &kept {
                    keep(data_dir, NAME, MOVIE, Kept { asked_at: now, partial: false, lists: &k.lists });
                }
            }
            Err(e) => problem = Some(e.to_string()), // what was read before stays
        }
    }
    let Some(Kept { asked_at, lists: told, .. }) = kept else { return Playing { problem, ..Playing::default() } };
    let cities = told.cinemas.iter().map(|c| c.city.clone()).collect();
    let cinemas: Vec<Cinema> = told.cinemas.into_iter().filter(|c| Some(c.city.as_str()) == city).collect();
    let here = |r: &Run| cinemas.iter().any(|c| c.id == r.cinema);
    let movies = told.movies.into_iter().map(|m| Movie { at: m.at.into_iter().filter(here).collect(), ..m }).filter(|m| !m.at.is_empty()).collect();
    Playing { asked_at: Some(asked_at), until: Some(told.until), cities, cinemas, movies, problem }
}

/// `None`: nothing changed since the version that is kept.
fn read(f: &dyn Fetch, version: Option<&str>, today: NaiveDate) -> Result<Option<Told>, NetError> {
    let (mut archive, size) = open(f)?;
    let mut names: Vec<String> = archive.file_names().filter_map(|n| n.ok().map(|n| n.into_owned())).filter(|n| n.ends_with(".csv")).collect();
    names.sort();
    let now = format!("{size} {}", names.last().ok_or(NetError::Unreadable)?);
    if version == Some(&now) {
        return Ok(None);
    }
    let mut shown = Shown::default();
    for name in &names[names.len().saturating_sub(WEEKS)..] {
        let mut text = String::new();
        archive.by_name(name).map_err(broken)?.take(WEEK_CAP).read_to_string(&mut text).map_err(lost)?;
        shown.add(&table(&text)?, today).ok_or(NetError::Unreadable)?;
    }
    let register = String::from_utf8(f.get(REGISTER, &[])?.body).map_err(|_| NetError::Unreadable)?;
    let (until, cinemas, movies) = shown.told(&table(&register)?).ok_or(NetError::Unreadable)?;
    Ok(Some(Told { version: now, until, cinemas, movies }))
}

fn table(text: &str) -> Result<Table, NetError> {
    Table::read(text.trim_start_matches('\u{feff}')).ok_or(NetError::Unreadable)
}

fn lost(e: io::Error) -> NetError {
    e.downcast().unwrap_or(NetError::Unreadable)
}

fn broken(e: ZipError) -> NetError {
    match e {
        ZipError::Io(e) => lost(e),
        _ => NetError::Unreadable,
    }
}

/// A file that stays at its site: a piece is asked for when it is read.
struct Remote<'a> {
    f: &'a dyn Fetch,
    size: u64,
    at: u64,
    /// Where the piece at hand starts.
    first: u64,
    piece: Vec<u8>,
}

/// A site that answers with the whole file is not read: it is larger than what a call may bring.
fn piece(f: &dyn Fetch, range: &str) -> Result<Vec<u8>, NetError> {
    let reply = f.get(SESSIONS, &[("Range", range), ("Accept-Encoding", "identity")])?;
    if reply.status == 206 { Ok(reply.body) } else { Err(NetError::Unreadable) }
}

/// The file with its size.
fn open(f: &dyn Fetch) -> Result<(ZipArchive<Remote<'_>>, u64), NetError> {
    let tail = piece(f, &format!("bytes=-{TAIL}"))?;
    // The record at the end says how long the list of files is and where it starts, so also how long the whole is.
    // shortcut: these numbers have 32 bits, read those of 64 when the file nears 4 GB (it grows 0.1 GB a year).
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or(NetError::Unreadable)?;
    let number = |at: usize| tail.get(end + at..end + at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes).map(u64::from).ok_or(NetError::Unreadable);
    let size = number(12)? + number(16)? + (tail.len() - end) as u64;
    let first = size.checked_sub(tail.len() as u64).ok_or(NetError::Unreadable)?;
    Ok((ZipArchive::new(Remote { f, size, at: 0, first, piece: tail }).map_err(broken)?, size))
}

impl Read for Remote<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size {
            return Ok(0);
        }
        if !(self.first..self.first + self.piece.len() as u64).contains(&self.at) {
            self.piece = piece(self.f, &format!("bytes={}-{}", self.at, (self.at + PIECE).min(self.size) - 1)).map_err(io::Error::other)?;
            self.first = self.at;
        }
        let n = (&self.piece[(self.at - self.first) as usize..]).read(buf)?;
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Remote<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.size.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// The days each movie was shown at each cinema.
#[derive(Default)]
struct Shown {
    movies: HashMap<String, Movie>,
    days: BTreeMap<(String, String), BTreeSet<NaiveDate>>,
}

impl Shown {
    /// `None`: it is not the table that was expected.
    fn add(&mut self, t: &Table, today: NaiveDate) -> Option<()> {
        let [day, original, title, code, cinema] = ["DATA_EXIBICAO", "TITULO_ORIGINAL", "TITULO_BRASIL", "CPB_ROE", "REGISTRO_COMPLEXO"].map(|name| t.place(name));
        let (day, original, title, code, cinema) = (day?, original?, title?, code?, cinema?);
        for row in &t.rows {
            let Some(on) = NaiveDate::parse_from_str(cell(row, day), "%d/%m/%Y").ok().filter(|d| *d <= today) else { continue };
            let (original, title) = (cell(row, original), cell(row, title));
            let key = Some(cell(row, code)).filter(|c| !c.is_empty()).unwrap_or(original);
            if !self.movies.contains_key(key) {
                // "E2600336300000" was registered in 2026.
                let year = key.get(1..3).and_then(|y| y.parse::<i32>().ok()).map(|y| 2000 + y);
                let name = if title.is_empty() { original } else { title };
                self.movies.insert(key.to_owned(), Movie { title: titled(name), original: Some(titled(original)).filter(|o| !o.is_empty() && *o != titled(name)), year, at: vec![] });
            }
            self.days.entry((key.to_owned(), cell(row, cinema).to_owned())).or_default().insert(on);
        }
        Some(())
    }

    /// The last day that most cinemas told of, those that tell, and what is shown. `None`: nobody told anything, or the register is another table.
    fn told(mut self, register: &Table) -> Option<(NaiveDate, Vec<Cinema>, Vec<Movie>)> {
        let mut told = HashMap::<String, NaiveDate>::new();
        for ((_, cinema), days) in &self.days {
            let last = *days.last()?;
            told.entry(cinema.clone()).and_modify(|d| *d = last.max(*d)).or_insert(last);
        }
        let mut ends = BTreeMap::<NaiveDate, usize>::new();
        told.values().for_each(|d| *ends.entry(*d).or_default() += 1);
        let until = ends.into_iter().max_by_key(|(d, n)| (*n, *d))?.0;
        told.retain(|_, d| *d + Days::new(SILENT) >= until);
        if !register.has(&["REGISTRO_COMPLEXO", "NOME_COMPLEXO", "MUNICIPIO_COMPLEXO", "UF_COMPLEXO"]) {
            return None;
        }
        // The register has a row for each screen.
        let mut cinemas = BTreeMap::new();
        for row in &register.rows {
            let of = |name: &str| register.cell(row, name);
            let id = of("REGISTRO_COMPLEXO");
            if let (Some(day), false) = (told.get(id), cinemas.contains_key(id)) {
                let chain = Some(of("NOME_GRUPO_EXIBIDOR")).filter(|g| !g.is_empty() && !g.starts_with("NÃO PERTENCE")).map(titled);
                let name = titled(of("NOME_COMPLEXO").trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').trim_end_matches('.'));
                // Of a museum or a university, who keeps it says more than its name.
                let name = if of("OPERACAO_USUAL").starts_with("NÃO") { format!("{name} ({})", titled(of("NOME_EXIBIDOR"))) } else { name };
                let city = format!("{}, {}", titled(of("MUNICIPIO_COMPLEXO")), of("UF_COMPLEXO"));
                cinemas.insert(id.to_owned(), Cinema { id: id.to_owned(), name, chain, city, district: titled(of("BAIRRO_COMPLEXO")), told: *day });
            }
        }
        for ((movie, cinema), days) in self.days {
            let (Some(at), Some(last), Some(movie)) = (cinemas.get(&cinema), days.last(), self.movies.get_mut(&movie)) else { continue };
            let week = week_of(at.told);
            if *last + Days::new(7) >= week {
                movie.at.push(Run { cinema, last: *last, left: *last < week });
            }
        }
        // A code with a G is not of a movie, but of what else a screen shows: a match, a concert, a festival.
        let mut movies: Vec<(String, Movie)> = self.movies.into_iter().filter(|(code, m)| !m.at.is_empty() && !code.starts_with("G0")).collect();
        movies.sort_by(|a, b| a.0.cmp(&b.0));
        Some((until, cinemas.into_values().collect(), movies.into_iter().map(|(_, m)| m).collect()))
    }
}

/// The first day of the last week that a cinema told enough of. What it shows changes on Thursdays, and a movie of the weekend is not there before the Saturday.
fn week_of(told: NaiveDate) -> NaiveDate {
    let day = told - Days::new(2);
    day - Days::new(u64::from((day.weekday().num_days_from_monday() + 4) % 7))
}

/// "CINE BELAS ARTES DO CENTRO" as a person writes it.
fn titled(text: &str) -> String {
    const SMALL: [&str; 16] = ["a", "e", "o", "as", "os", "de", "da", "do", "das", "dos", "em", "na", "no", "com", "of", "the"];
    const SIGLAS: [&str; 16] = ["UCI", "CEU", "JK", "VIP", "SP", "RJ", "GNC", "AFA", "CM", "LT3", "USP", "II", "III", "IV", "XIII", "D.C."];
    let mut out = String::new();
    let mut words = text.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let small = word.to_lowercase();
        // A name after a dash or a colon starts again, and the last word is never small: "Cine A".
        let begins = out.is_empty() || out.ends_with(['-', ':']) || words.peek().is_none();
        out.push_str(if out.is_empty() { "" } else { " " });
        if SIGLAS.contains(&word) {
            out.push_str(word);
        } else if SMALL.contains(&small.as_str()) && !begins {
            out.push_str(&small);
        } else {
            let mut up = true;
            for c in small.chars() {
                if up && c.is_alphanumeric() { out.extend(c.to_uppercase()) } else { out.push(c) }
                up = !c.is_alphanumeric() && c != '\'' && c != '’';
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Reply;
    use std::io::{Cursor, Write};
    use std::sync::Mutex;

    /// The site of ANCINE, with these weeks. It counts the bytes of each call.
    struct Site {
        zip: Vec<u8>,
        register: String,
        down: bool,
        calls: Mutex<Vec<usize>>,
    }

    impl Fetch for Site {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
            if self.down {
                return Err(NetError::NoAnswer);
            }
            let reply = match headers.iter().find(|h| h.0 == "Range").and_then(|h| h.1.strip_prefix("bytes=")?.split_once('-')) {
                _ if url == REGISTER => Reply { status: 200, body: self.register.clone().into_bytes() },
                Some(("", last)) => Reply { status: 206, body: self.zip[self.zip.len().saturating_sub(last.parse().unwrap())..].to_vec() },
                Some((from, to)) => Reply { status: 206, body: self.zip[from.parse().unwrap()..=to.parse().unwrap()].to_vec() },
                None => panic!("the whole file is never asked for"),
            };
            self.calls.lock().unwrap().push(reply.body.len());
            Ok(reply)
        }

        fn post_json(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            Err(NetError::Refused)
        }
    }

    /// Each session is "day | code | original | title | cinema".
    fn site(weeks: &[(&str, &[&str])]) -> Site {
        let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, sessions) in weeks {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            write!(zip, "\u{feff}DATA_EXIBICAO;SESSAO;TITULO_ORIGINAL;TITULO_BRASIL;CPB_ROE;REGISTRO_COMPLEXO\r\n").unwrap();
            for s in *sessions {
                let [day, code, original, title, cinema] = s.split('|').map(str::trim).collect::<Vec<_>>().try_into().unwrap();
                write!(zip, "{day};{day} 20:00:00;{original};{title};{code};{cinema}\r\n").unwrap();
            }
        }
        let register = "NOME_SALA;NOME_COMPLEXO;REGISTRO_COMPLEXO;BAIRRO_COMPLEXO;MUNICIPIO_COMPLEXO;UF_COMPLEXO;OPERACAO_USUAL;NOME_EXIBIDOR;NOME_GRUPO_EXIBIDOR\n\
            1;2102 GRANDE REDE DO PARQUE;10;AGUA BRANCA;SÃO PAULO;SP;COMERCIAL;GRANDE REDE S.A;GRANDE REDE\n\
            2;2102 GRANDE REDE DO PARQUE;10;AGUA BRANCA;SÃO PAULO;SP;COMERCIAL;GRANDE REDE S.A;GRANDE REDE\n\
            1;SALA DE ARTE;20;BELA VISTA;SÃO PAULO;SP;NÃO COMERCIAL;MUSEU DA CIDADE;NÃO PERTENCE A NENHUM GRUPO EXIBIDOR\n\
            1;CINE DO SUL;30;CENTRO;PORTO ALEGRE;RS;COMERCIAL;CINE DO SUL LTDA;NÃO PERTENCE A NENHUM GRUPO EXIBIDOR\n\
            1;CINE FECHADO;40;CENTRO;SÃO PAULO;SP;COMERCIAL;CINE FECHADO LTDA;NÃO PERTENCE A NENHUM GRUPO EXIBIDOR\n";
        Site { zip: zip.finish().unwrap().into_inner(), register: register.into(), down: false, calls: Mutex::default() }
    }

    fn at(when: &str) -> NaiveDateTime {
        when.parse().unwrap()
    }

    const NOW: &str = "2026-12-22T15:00:00";
    const SP: Option<&str> = Some("São Paulo, SP");

    fn shows(p: &Playing) -> Vec<String> {
        p.movies.iter().map(|m| format!("{} {:?}", m.title, m.at.iter().map(|r| (r.cinema.as_str(), r.last.to_string(), r.left)).collect::<Vec<_>>())).collect()
    }

    // 17 December 2026 is a Thursday.
    const WEEKS_TOLD: [(&str, &[&str]); 3] = [
        ("x-2026-11-s04.csv", &["22/11/2026 | E2600000100000 | LONG AGO | HÁ MUITO TEMPO | 40"]),
        ("x-2026-12-s02.csv", &[
            "08/12/2026 | E2600000200000 | GONE | FOI EMBORA | 10",
            "13/12/2026 | E2600000300000 | THE BIG ONE: PART TWO | O GRANDE: A PARTE DOIS | 10",
            "14/12/2026 | B2600000400000 | VERÃO DE ALGUÉM |  | 20",
        ]),
        ("x-2026-12-s03.csv", &[
            "16/12/2026 | E2600000500000 | ENDED | ACABOU | 10",
            "16/12/2026 | E2600000300000 | THE BIG ONE: PART TWO | O GRANDE: A PARTE DOIS | 20",
            "20/12/2026 | E2600000300000 | THE BIG ONE: PART TWO | O GRANDE: A PARTE DOIS | 10",
            "20/12/2026 | G0000000000001 | Eventos Esportivos |  | 10",
            "20/12/2026 | E1600000600000 | OGRE | OGRE | 30",
            "31/12/2026 | E2600000500000 | ENDED | ACABOU | 10",
        ]),
    ];

    #[test]
    fn a_city_has_its_cinemas_and_what_each_shows_in_its_last_week() {
        let dir = tempfile::tempdir().unwrap();
        let p = playing(&site(&WEEKS_TOLD), dir.path(), SP, false, at(NOW));
        assert_eq!((p.problem.as_deref(), p.until.unwrap().to_string().as_str()), (None, "2026-12-20"));
        assert_eq!(p.cities.iter().map(String::as_str).collect::<Vec<_>>(), ["Porto Alegre, RS", "São Paulo, SP"]);
        // The one that said nothing for a month is not there.
        assert_eq!(p.cinemas.iter().map(|c| (c.name.as_str(), c.chain.as_deref(), c.district.as_str())).collect::<Vec<_>>(), [("Grande Rede do Parque", Some("Grande Rede"), "Agua Branca"), ("Sala de Arte (Museu da Cidade)", None, "Bela Vista")]);
        // Cinema 10 told until Sunday 20, so its week began on Thursday 17. Cinema 20 stopped on Wednesday 16, so its last whole week is the one of the 10.
        assert_eq!(shows(&p), [
            r#"Verão de Alguém [("20", "2026-12-14", false)]"#,
            r#"O Grande: A Parte Dois [("10", "2026-12-20", false), ("20", "2026-12-16", false)]"#,
            r#"Acabou [("10", "2026-12-16", true)]"#,
        ]);
        assert_eq!((p.movies[0].original.as_deref(), p.movies[1].original.as_deref(), p.movies[1].year), (None, Some("The Big One: Part Two"), Some(2026)));
    }

    #[test]
    fn the_site_is_asked_once_a_day_and_read_only_when_it_has_more() {
        let (dir, mut site) = (tempfile::tempdir().unwrap(), site(&WEEKS_TOLD));
        let calls = |s: &Site| std::mem::take(&mut *s.calls.lock().unwrap()).len();
        assert_eq!(playing(&site, dir.path(), None, false, at(NOW)).cinemas, [], "no city was chosen");
        assert!(calls(&site) >= 2);
        // Another city needs no other call.
        assert_eq!(shows(&playing(&site, dir.path(), Some("Porto Alegre, RS"), false, at(NOW))), [r#"Ogre [("30", "2026-12-20", false)]"#]);
        assert_eq!(calls(&site), 0);
        // The day after, only the end of the file, which is the same.
        let p = playing(&site, dir.path(), SP, false, at("2026-12-23T16:00:00"));
        assert_eq!((calls(&site), p.asked_at, p.movies.len()), (1, Some(at("2026-12-23T16:00:00")), 3));
        // Down, it says so, and what was read stays.
        site.down = true;
        let p = playing(&site, dir.path(), SP, true, at("2026-12-24T16:00:00"));
        assert_eq!((p.problem, p.asked_at, p.movies.len()), (Some(NetError::NoAnswer.to_string()), Some(at("2026-12-23T16:00:00")), 3));
        let p = playing(&site, tempfile::tempdir().unwrap().path(), SP, false, at(NOW));
        assert!(p.problem.is_some() && p.asked_at.is_none() && p.cities.is_empty());
    }

    #[test]
    fn a_large_file_is_read_by_pieces_and_never_whole() {
        // Many old weeks that do not get smaller, and the last ones.
        let mut noise = 7u32;
        let old: Vec<String> = (0..60_000).map(|_| { noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); format!("01/01/2020 | E19{noise:010}0 | {noise:x} {:x} | | 10", noise.rotate_left(9) ^ 0x5bd1) }).collect();
        let old: Vec<&str> = old.iter().map(String::as_str).collect();
        let names: Vec<String> = (1..=9).map(|n| format!("x-2020-01-s0{n}.csv")).collect();
        let weeks: Vec<(&str, &[&str])> = names.iter().map(|n| (n.as_str(), &old[..])).chain(["x-2026-12-s00.csv", "x-2026-12-s01.csv"].map(|n| (n, &[][..]))).chain(WEEKS_TOLD).collect();
        let site = site(&weeks);
        assert!(site.zip.len() as u64 > PIECE * 2, "{}", site.zip.len());
        let p = playing(&site, tempfile::tempdir().unwrap().path(), SP, false, at(NOW));
        assert_eq!((p.problem, p.movies.len()), (None, 3));
        let read: usize = site.calls.lock().unwrap().iter().sum();
        assert!(read < site.zip.len() / 2, "{read} of {}", site.zip.len());
    }

    #[test]
    fn what_is_not_the_file_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let page = Site { zip: b"<html>Em manutencao</html>".to_vec(), ..site(&[]) };
        assert_eq!(playing(&page, dir.path(), SP, false, at(NOW)).problem, Some(NetError::Unreadable.to_string()));
        assert_eq!(playing(&site(&[]), dir.path(), SP, false, at(NOW)).problem, Some(NetError::Unreadable.to_string()), "an empty one");
        let other = Site { register: "A;B\n1;2\n".into(), ..site(&WEEKS_TOLD) };
        assert_eq!(playing(&other, dir.path(), SP, false, at(NOW)).problem, Some(NetError::Unreadable.to_string()));
    }

    #[test]
    fn names_are_written_as_a_person_does() {
        for (from, to) in [("CEU SÃO MIGUEL", "CEU São Miguel"), ("UCI PLAZA SUL", "UCI Plaza Sul"), ("JOGOS VORAZES - A ESPERANÇA", "Jogos Vorazes - A Esperança"), ("JOSUE'S CINE", "Josue's Cine"), ("O  AUTO DA COMPADECIDA", "O Auto da Compadecida"), ("CINE A", "Cine A"), ("", "")] {
            assert_eq!(titled(from), to);
        }
    }
}
