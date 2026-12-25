//! LibriVox: audiobooks in the public domain, no key.
use serde_json::Value;

use super::order::empty;
use super::synopsis::{portuguese, tidy};
use super::text::{credits, encode, facts, fold, get_json, offset, plain, PAGE};
use crate::found::{Details, Episode, Found};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const ID: &str = "librivox";
const API: &str = "https://librivox.org/api/feed/audiobooks/?format=json&coverart=1";
/// LibriVox keeps its titles without the article they start with: "Alienista", "Adventures of Sherlock Holmes".
const ARTICLES: [&str; 7] = ["the", "a", "an", "o", "os", "as", "um"];

/// A title without the article it starts with.
pub(super) fn bare(title: &str) -> &str {
    title.split_once(' ').filter(|(first, _)| ARTICLES.contains(&first.to_lowercase().as_str())).map_or(title, |(_, rest)| rest)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// Their numbers come as numbers or as text.
fn number(v: &Value) -> Option<u32> {
    v.as_u64().map_or_else(|| v.as_str()?.parse().ok(), |n| n.try_into().ok()).filter(|n| *n > 0)
}

fn text_of(v: &Value) -> String {
    plain(v.as_str().unwrap_or_default())
}

/// The audiobooks of an answer. None at all is said with a 404.
fn ask(f: &dyn Fetch, what: &str) -> Result<Vec<Value>, NetError> {
    match get_json(f, &format!("{API}&{what}")) {
        Ok(mut reply) => reply.get_mut("books").and_then(Value::as_array_mut).map(std::mem::take).ok_or(NetError::Unreadable),
        Err(NetError::Status(404)) => Ok(vec![]),
        Err(e) => Err(e),
    }
}

/// The whole names of the authors or of the translators.
fn names(people: &Value) -> Vec<String> {
    let name = |p: &Value| format!("{} {}", text_of(&p["first_name"]), text_of(&p["last_name"])).trim().to_string();
    list(people).iter().map(name).filter(|n| !n.is_empty()).collect()
}

/// The square cover, asked straight from the Internet Archive: some of their addresses are of an older site that only sends there.
fn cover(url: &Value) -> Option<String> {
    url.as_str()?.split_once("archive.org/").map(|(_, path)| format!("https://archive.org/{path}"))
}

/// Their search reads only the start of a title, or the last name of an author. Both are asked: first the titles, again without the article when there is none, then the works of the author.
pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let text = text.trim();
    let paged = format!("limit={PAGE}&offset={}", offset(page, PAGE));
    let title = |start: &str| ask(f, &format!("title={}&{paged}", encode(&format!("^{start}"))));
    let mut books = title(text)?;
    if books.is_empty() && bare(text) != text {
        books = title(bare(text))?;
    }
    let by = ask(f, &format!("author={}&{paged}", encode(text.split_whitespace().last().unwrap_or_default())));
    // With titles to show, an author's call that fails costs only the works of the author.
    let by = if books.is_empty() { by? } else { by.unwrap_or_default() };
    let more = books.len() == PAGE || by.len() == PAGE;
    // Others have the same last name.
    let words: Vec<String> = text.split_whitespace().map(fold).collect();
    for book in by {
        if names(&book["authors"]).iter().any(|n| words.iter().all(|w| fold(n).contains(w))) && !books.iter().any(|b| b["id"] == book["id"]) {
            books.push(book);
        }
    }
    let found = books
        .iter()
        .filter_map(|b| {
            Some(Found {
                source: ID.into(),
                code: number(&b["id"])?.to_string(),
                media_type: t,
                title: Some(text_of(&b["title"])).filter(|t| !t.is_empty())?,
                year: number(&b["copyright_year"]).map(|y| y as i32),
                creator: names(&b["authors"]).join(", "),
                thumb: cover(&b["coverart_thumbnail"]),
                adult: false,
                anime_like: false,
                topics: vec![],
                on: None,
            })
        })
        .collect();
    Ok((found, more))
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let books = ask(f, &format!("extended=1&id={}", encode(code)))?;
    // A record with no title is one that LibriVox no longer has.
    let Some(book) = books.first() else { return Ok(empty(ID, code, t)) };
    let sections = list(&book["sections"]);
    let readers = |s: &Value| -> Vec<String> { list(&s["readers"]).iter().map(|r| text_of(&r["display_name"])).filter(|n| !n.is_empty()).collect() };
    let mut voices: Vec<String> = sections.iter().flat_map(readers).collect();
    let mut seen = std::collections::HashSet::new();
    voices.retain(|v| seen.insert(v.clone()));
    let episodes: Vec<Episode> = sections
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let title = text_of(&s["title"]);
            // Who reads each section is worth saying only when they are several.
            let title = if voices.len() > 1 && !readers(s).is_empty() { format!("{title} (read by {})", readers(s).join(", ")) } else { title };
            // Their own number may start from 0, for a preface.
            Episode { season: 1, number: i as u32 + 1, title, aired_on: None, airs_at: None, rating: None }
        })
        .collect();
    let (authors, translators) = (names(&book["authors"]), names(&book["translators"]));
    let made = [("Author", &authors), ("Translator", &translators), ("Narrator", &voices)];
    let crew = credits(made.iter().flat_map(|(role, names)| names.iter().map(|n| (*role, n.as_str()))));
    let facts = facts([("publisher", Some("LibriVox".to_string())), ("language", book["language"].as_str().filter(|l| !l.is_empty()).map(str::to_string))]);
    let synopsis = tidy(&text_of(&book["description"]));
    Ok(Details {
        title: text_of(&book["title"]),
        // The year of the text that is read: LibriVox does not say when it was recorded.
        year: number(&book["copyright_year"]).map(|y| y as i32),
        creator: authors.join(", "),
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: cover(&book["coverart_jpg"]),
        genres: list(&book["genres"]).iter().map(|g| text_of(&g["name"])).filter(|g| !g.is_empty()).collect(),
        total: number(&book["totaltimesecs"]).map(|s| ((s + 30) / 60).max(1)),
        extras: [crew, facts].into_iter().flatten().map(|e| (ID.to_string(), e)).collect(),
        episodes: (!episodes.is_empty()).then(|| (ID.to_string(), episodes)),
        ..empty(ID, code, t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{facts_of, Extra};
    use crate::net::Recorded;
    use crate::works::MediaType::Audiobook;

    fn asked(what: &str) -> String {
        format!("https://librivox.org/api/feed/audiobooks/?format=json&coverart=1&{what}")
    }

    fn titled(start: &str) -> String {
        asked(&format!("title=%5E{start}&limit=50&offset=0"))
    }

    fn by(last: &str) -> String {
        asked(&format!("author={last}&limit=50&offset=0"))
    }

    #[test]
    fn a_search_reads_the_start_of_a_title_with_or_without_its_article() {
        let rec = Recorded::new(&[
            (&titled("dracula"), 200, Some("librivox-search-dracula.json")),
            (&titled("The%20Dracula"), 404, Some("not-json-example.html")),
            (&titled("Dracula"), 200, Some("librivox-search-dracula.json")),
            (&by("dracula"), 404, Some("not-json-example.html")),
            (&by("Dracula"), 500, None),
        ]);
        let (found, more) = search(&rec, None, Audiobook, " dracula ", 1, false).unwrap();
        assert_eq!((found.len(), more), (3, false));
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.creator.as_str(), f.year), ("librivox", "271", "Dracula", "Bram Stoker", Some(1897)));
        assert_eq!(f.thumb.as_deref(), Some("https://archive.org/download/dracula_librivox/Dracula_1104_thumb.jpg"));
        assert_eq!(found[2].thumb.as_deref(), Some("https://archive.org/download/LibrivoxCdCovers3/dracula_1010_thumb.jpg"), "the older address goes straight to the Archive");
        assert_eq!(search(&rec, None, Audiobook, "The Dracula", 1, false).unwrap().0.len(), 3);
    }

    #[test]
    fn a_search_also_gives_the_works_of_an_author() {
        let none = Some("not-json-example.html");
        let rec = Recorded::new(&[
            (&titled("machado%20de%20assis"), 404, none),
            (&by("assis"), 200, Some("librivox-search-assis.json")),
            (&titled("joana%20assis"), 404, none),
            (&titled("assis"), 200, Some("librivox-search-assis.json")),
            (&titled("nobody"), 404, none),
            (&by("nobody"), 500, none),
            (&titled("x"), 200, none),
        ]);
        let titles = |text| search(&rec, None, Audiobook, text, 1, false).map(|(found, _)| found.into_iter().map(|f| f.title).collect::<Vec<_>>());
        assert_eq!(titles("machado de assis").unwrap(), ["Alienista", "Dom Casmurro"]);
        assert_eq!(titles("assis").unwrap(), ["Alienista", "Dom Casmurro"], "each one once");
        assert!(titles("joana assis").unwrap().is_empty(), "another author of the same last name");
        assert_eq!(titles("nobody").unwrap_err(), NetError::Status(500));
        assert_eq!(titles("x").unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn an_audiobook_brings_its_sections_and_who_reads_them() {
        let rec = Recorded::new(&[(&asked("extended=1&id=13988"), 200, Some("librivox-audiobook.json")), (&asked("extended=1&id=1"), 404, Some("not-json-example.html")), (&asked("extended=1&id=2"), 200, Some("librivox-bare-hand.json"))]);
        let d = details(&rec, None, Audiobook, "13988").unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.year, d.total), ("Dom Casmurro", "Joaquim Maria Machado de Assis", Some(1899), Some(509)));
        assert!(d.synopsis_pt && d.synopsis.starts_with("Um texto inventado"));
        assert_eq!(d.cover.as_deref(), Some("https://archive.org/download/dom_casmurro_2102_librivox/domcasmurro_2102.jpg"));
        assert_eq!(d.genres, ["Fictional Biographies & Memoirs", "Romance"]);
        assert_eq!(facts_of(&d.extras), ["publisher: LibriVox", "language: Portuguese"]);
        let Some((_, Extra::Crew(crew))) = d.extras.first() else { panic!("no crew") };
        assert_eq!(crew.iter().map(|p| (p.name.as_str(), p.role.as_str())).collect::<Vec<_>>(), [("Joaquim Maria Machado de Assis", "Author"), ("Leni", "Narrator"), ("Rachel Moraes", "Narrator")]);
        let (source, sections) = d.episodes.unwrap();
        assert_eq!((source.as_str(), sections.len(), sections[1].season, sections[1].number, sections[1].title.as_str()), ("librivox", 3, 1, 2, "Capítulos VI a X (read by Rachel Moraes)"));
        // What a record lacks is left out, and a single reader is not said at each section.
        let bare = details(&rec, None, Audiobook, "2").unwrap();
        assert_eq!((bare.title.as_str(), bare.year, bare.cover, bare.total), ("Tom & Jerry", None, None, None));
        assert_eq!(bare.episodes.unwrap().1[0].title, "Chapter 1");
        assert_eq!(details(&rec, None, Audiobook, "1").unwrap().title, "", "one that is gone");
    }

    #[test]
    fn a_reply_that_is_no_object_is_unreadable() {
        let rec = Recorded::new(&[(&asked("id=1&extended=1"), 200, Some("json-list-hand.json"))]);
        assert_eq!(ask(&rec, "id=1&extended=1").unwrap_err(), NetError::Unreadable);
    }
}
