//! Open Library: books, no key.
use serde_json::Value;

use super::text::{encode, facts, get_json, rating, year_of, PAGE};
use crate::found::{Details, Found};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const SITE: &str = "https://openlibrary.org";
/// The `fields` a search and a popular list ask for.
const FOUND_FIELDS: &str = "key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";

fn authors(doc: &Value) -> String {
    let names = doc["author_name"].as_array().map(|a| a.iter().filter_map(Value::as_str).take(3).collect::<Vec<_>>());
    names.unwrap_or_default().join(", ")
}

fn cover(id: i64, size: char) -> String {
    format!("https://covers.openlibrary.org/b/id/{id}-{size}.jpg")
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get_json(f, &format!("{SITE}/search.json?q={}&limit={PAGE}&page={page}&fields={FOUND_FIELDS}", encode(text)))?, t, page)
}

/// The works most people have in their reading logs, best known first.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get_json(f, &format!("{SITE}/search.json?q=*%3A*&sort=readinglog&limit={PAGE}&page={page}&fields={FOUND_FIELDS}"))?, t, page)
}

/// The works of a reply to `search` or `popular`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, page: u32) -> Result<(Vec<Found>, bool), NetError> {
    let docs = reply["docs"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["numFound"].as_u64().is_some_and(|n| u64::from(page) * (PAGE as u64) < n);
    let found = docs
        .iter()
        .filter_map(|doc| {
            Some(Found {
                source: "openlibrary".into(),
                code: doc["key"].as_str()?.trim_start_matches("/works/").to_string(),
                media_type: t,
                title: doc["title"].as_str().filter(|t| !t.trim().is_empty())?.to_string(),
                year: doc["first_publish_year"].as_i64().map(|y| y as i32),
                creator: authors(doc),
                thumb: doc["cover_i"].as_i64().map(|id| cover(id, 'M')),
                adult: false,
                anime_like: false,
            })
        })
        .take(PAGE)
        .collect();
    Ok((found, more))
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let work = get_json(f, &format!("{SITE}/works/{}.json", encode(code)))?;
    if !work.is_object() {
        return Err(NetError::Unreadable);
    }
    let extra_url = format!(
        "{SITE}/search.json?q={}&fields=author_name%2Cfirst_publish_year%2Cnumber_of_pages_median%2Cratings_average%2Cratings_count",
        encode(&format!("key:/works/{code}"))
    );
    let extra = get_json(f, &extra_url)?;
    let doc = &extra["docs"][0];
    let description = match &work["description"] {
        Value::String(s) => s.as_str(),
        other => other["value"].as_str().unwrap_or_default(),
    };
    let votes = doc["ratings_count"].as_u64().map(|v| v as u32);
    let year = doc["first_publish_year"].as_i64().and_then(|y| year_of(&y.to_string()));
    Ok(Details {
        source: "openlibrary".into(),
        code: code.to_string(),
        media_type: t,
        title: work["title"].as_str().unwrap_or_default().to_string(),
        original_title: None,
        year,
        creator: authors(doc),
        synopsis: description.trim().to_string(),
        synopsis_pt: false,
        cover: work["covers"].as_array().and_then(|c| c.iter().filter_map(Value::as_i64).find(|id| *id > 0)).map(|id| cover(id, 'L')),
        genres: work["subjects"].as_array().map(|s| s.iter().filter_map(|x| x.as_str().map(str::to_string)).take(10).collect()).unwrap_or_default(),
        total: doc["number_of_pages_median"].as_u64().map(|p| p as u32),
        release: None, latest: None, latest_from: None,
        codes: Vec::new(),
        ratings: doc["ratings_average"].as_f64().map(|v| rating("openlibrary", v, 5, votes, None)).into_iter().collect(),
        extras: facts([("start", year.map(|y| y.to_string()))]).map(|e| ("openlibrary".to_string(), e)).into_iter().collect(),
        episodes: None,
    })
}

/// By its own code: completes a book from the Open Library Catalog.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == "openlibrary") else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

/// The small cover of its own code.
pub fn picture(f: &dyn Fetch, _key: Option<&str>, _t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    let reply = get_json(f, &format!("{SITE}/search.json?q={}&fields=cover_i", encode(&format!("key:/works/{code}"))))?;
    Ok(reply["docs"][0]["cover_i"].as_i64().map(|id| cover(id, 'M')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Book;

    const FIELDS: &str = "key%2Ctitle%2Cauthor_name%2Cfirst_publish_year%2Ccover_i";
    const EXTRA: &str = "author_name%2Cfirst_publish_year%2Cnumber_of_pages_median%2Cratings_average%2Cratings_count";

    fn extra(code: &str) -> String {
        format!("https://openlibrary.org/search.json?q=key%3A%2Fworks%2F{code}&fields={EXTRA}")
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn openlibrary_search_reads_works_and_authors() {
        let rec = Recorded::new(&[(&format!("https://openlibrary.org/search.json?q=dune&limit=50&page=1&fields={FIELDS}"), 200, Some("openlibrary-search-dune.json"))]);
        let found = search(&rec, None, Book, "dune", false).unwrap();
        assert_eq!(found.len(), 3);
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.creator.as_str()), ("openlibrary", "OL893414W", "Dune", Some(1965), "Frank Herbert"));
        assert_eq!(f.thumb.as_deref(), Some("https://covers.openlibrary.org/b/id/11481354-M.jpg"));
        assert_eq!(f.media_type, Book);
    }

    #[test]
    fn openlibrary_popular_reads_works_as_a_search_does() {
        let url = |page: u32| format!("https://openlibrary.org/search.json?q=*%3A*&sort=readinglog&limit=50&page={page}&fields={FIELDS}");
        let rec = Recorded::new(&[(&url(1), 200, Some("openlibrary-search-dune.json")), (&url(2), 200, Some("search-more-hand.json")), (&url(3), 200, Some("search-more-hand.json"))]);
        let popular = |page| popular(&rec, None, Book, page, false).unwrap();
        let (found, _) = popular(1);
        assert_eq!((found.len(), found[0].code.as_str(), found[0].title.as_str(), found[0].creator.as_str()), (3, "OL893414W", "Dune", "Frank Herbert"));
        assert_eq!([popular(2).1, popular(3).1], [true, false], "120 works are three pages");
    }

    #[test]
    fn openlibrary_details_read_a_description_given_as_text_or_as_value() {
        let rec = Recorded::new(&[
            ("https://openlibrary.org/works/OL893414W.json", 200, Some("openlibrary-work-dune.json")),
            (&extra("OL893414W"), 200, Some("openlibrary-extra-dune.json")),
            ("https://openlibrary.org/works/OL2W.json", 200, Some("openlibrary-work-value.json")),
            (&extra("OL2W"), 200, Some("openlibrary-extra-value.json")),
        ]);
        let d = details(&rec, None, Book, "OL893414W").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.total, d.creator.as_str()), ("Dune", Some(1965), Some(605), "Frank Herbert"));
        assert!(d.synopsis.starts_with("Set on the desert planet Arrakis"));
        assert_eq!(d.cover.as_deref(), Some("https://covers.openlibrary.org/b/id/11481354-L.jpg"));
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].votes), ("openlibrary", "4.3/5", Some(470)));
        assert!(!d.genres.is_empty());
        let v = details(&rec, None, Book, "OL2W").unwrap();
        assert_eq!((v.synopsis.as_str(), v.creator.as_str(), v.year), ("A description inside a value.", "A, B, C", Some(1999)));
        assert_eq!(v.cover.as_deref(), Some("https://covers.openlibrary.org/b/id/77-L.jpg"));
    }

    #[test]
    fn a_work_without_year_cover_or_synopsis_still_comes_back() {
        let rec = Recorded::new(&[
            ("https://openlibrary.org/works/OL1W.json", 200, Some("openlibrary-work-bare.json")),
            (&extra("OL1W"), 200, Some("openlibrary-extra-bare.json")),
        ]);
        let d = details(&rec, None, Book, "OL1W").unwrap();
        assert_eq!((d.title.as_str(), d.synopsis.as_str(), d.year, d.cover, d.total, d.creator.as_str()), ("Bare Example", "", None, None, None, ""));
        assert!(d.ratings.is_empty() && d.genres.is_empty());
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&format!("https://openlibrary.org/search.json?q=x&limit=50&page=1&fields={FIELDS}"), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Book, "x", false).unwrap_err(), NetError::Unreadable);
    }
}
