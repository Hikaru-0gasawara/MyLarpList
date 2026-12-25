//! Open Library: books, no key.
use serde_json::{json, Value};

use super::brasilapi;
use super::lists::{word, Wanted};
use super::synopsis::{better, of_editions, portuguese};
use super::text::{crew, encode, facts, fold, get_json, rating, take, year_of, PAGE};
use crate::found::{Details, Extra, Found};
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

/// The works most people have in their reading logs, best known first. Only those that a hundred people have, some nine thousand: to put all of its books in order takes it more than the ten seconds it gives itself, and it answers with a 503.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get_json(f, &format!("{SITE}/search.json?q={}&sort=readinglog&limit={PAGE}&page={page}&fields={FOUND_FIELDS}", encode("readinglog_count:[100 TO *]")))?, t, page)
}

/// Its subjects, by the topic each one is.
const SUBJECTS: [(&str, &str); 40] = [
    ("Action", "action"), ("Adventure", "adventure"), ("Comedy", "humor"), ("Drama", "drama"), ("Fantasy", "fantasy"), ("Horror", "horror"), ("Mystery", "mystery"), ("Romance", "romance"),
    ("Sci-fi", "science fiction"), ("Thriller", "thriller"), ("Crime", "crime"), ("History", "history"), ("War", "war"), ("Western", "western"), ("Family", "family"), ("Sports", "sports"),
    ("Supernatural", "supernatural"), ("Psychological", "psychological fiction"), ("Satire", "satire"), ("Gothic", "gothic"), ("Dystopia", "dystopian"), ("Space", "space"), ("Time travel", "time travel"),
    ("Superheroes", "superheroes"), ("Vikings", "vikings"), ("Pirates", "pirates"), ("Magic", "magic"), ("Mythology", "mythology"), ("Vampires", "vampires"), ("Zombies", "zombies"), ("Ghosts", "ghosts"),
    ("Detective", "detective"), ("Spies", "spies"), ("Politics", "politics"), ("Philosophy", "philosophy"), ("Religion", "religion"), ("Friendship", "friendship"), ("Coming of age", "coming of age"),
    ("Biography", "biography"), ("True crime", "true crime"),
];

/// The address of a list, up to its page.
fn path(t: MediaType, w: &Wanted) -> Option<String> {
    let search = |q: &str, sort: &str| format!("search.json?q={}&sort={sort}&", encode(q));
    match w {
        _ if t != MediaType::Book => None,
        // Out of all books, the order by rating takes them more time than they give it.
        Wanted::Best => Some(search("ratings_count:[200 TO *]", "rating")),
        Wanted::Topic(topic) => word(&SUBJECTS, topic).map(|s| search(&format!("subject_key:{}", s.replace(' ', "_")), "readinglog")),
        // What people took to read this week: it has no list of what is new.
        Wanted::New(_) => Some("trending/weekly.json?".into()),
        Wanted::Like(_) | Wanted::Soon(_) | Wanted::Chapters => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    path(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let mut reply = get_json(f, &format!("{SITE}/{}limit={PAGE}&page={page}&fields={FOUND_FIELDS}%2Csubject", path(t, w).ok_or(NetError::Refused)?))?;
    if let Wanted::New(_) = w {
        reply = json!({ "docs": take(&mut reply, "works") });
    }
    let (mut found, more) = found_in(&reply, t, page)?;
    // Readers write the subjects, dozens for a known book: one far down the list, such as "science fiction" for a tale of wizards, says little.
    if let Wanted::Topic(topic) = w {
        found.retain(|f| f.topics.is_empty() || f.topics.contains(topic));
    }
    Ok((found, more))
}

/// The first four topics its subjects stand for.
fn topics_of(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    // "Fiction, science fiction, general" has one too.
    for part in doc["subject"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|s| s.split(", ")) {
        if let Some((topic, _)) = SUBJECTS.iter().find(|(topic, s)| s.eq_ignore_ascii_case(part) && !out.iter().any(|o| o == topic)) {
            out.push(topic.to_string());
        }
    }
    out.truncate(4);
    out
}

/// The works of a reply to `search`, `popular` or `listed`, and whether there is another page.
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
                topics: topics_of(doc),
                on: None,
            })
        })
        .take(PAGE)
        .collect();
    Ok((found, more))
}

/// The Brazilian and Portuguese editions of the work. Without an answer the book only loses what they tell.
fn editions(f: &dyn Fetch, code: &str) -> Vec<Value> {
    let url = format!("{SITE}/query.json?type=/type/edition&works=/works/{}&languages=/languages/por&description=&title=&isbn_13=&isbn_10=&limit=100", encode(code));
    get_json(f, &url).ok().and_then(|reply| reply.as_array().cloned()).unwrap_or_default()
}

/// The title most of these editions have, when it is not the one of the work.
fn title_pt<'a>(editions: &'a [Value], title: &str) -> Option<&'a str> {
    let titles: Vec<&str> = editions.iter().filter_map(|e| e["title"].as_str()).filter(|t| !t.trim().is_empty()).collect();
    let same = |a: &str| titles.iter().filter(|b| fold(a) == fold(b)).count();
    // The first of those with as many: `max_by_key` alone gives the last.
    titles.iter().rev().max_by_key(|t| same(t)).copied().filter(|t| fold(t) != fold(title))
}

/// Who wrote it, with the photo of the first two authors that have one: one call for both.
fn authors_crew(f: &dyn Fetch, work: &Value, doc: &Value) -> Option<Extra> {
    let keys: Vec<&str> = work["authors"].as_array().into_iter().flatten().filter_map(|a| a["author"]["key"].as_str()).take(2).collect();
    let asked = json!({ "type": "/type/author", "key": keys, "name": null, "photos": null }).to_string();
    let known = if keys.is_empty() { Value::Null } else { get_json(f, &format!("{SITE}/query.json?query={}", encode(&asked))).unwrap_or_default() };
    let photo = |name: &str| {
        let author = known.as_array()?.iter().find(|a| a["name"] == name)?;
        // A photo that was taken away stays in the list as -1.
        author["photos"].as_array()?.iter().find(|p| p.as_i64().is_some_and(|id| id > 0))?;
        Some(format!("https://covers.openlibrary.org/a/olid/{}-M.jpg?default=false", encode(author["key"].as_str()?.strip_prefix("/authors/")?)))
    };
    let names = doc["author_name"].as_array().into_iter().flatten().filter_map(Value::as_str);
    crew(&names.map(|n| ("Author", n, photo(n))).collect::<Vec<_>>())
}

/// A text of theirs comes alone or inside a value.
fn text_of(v: &Value) -> &str {
    v.as_str().or_else(|| v["value"].as_str()).unwrap_or_default()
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
    let mut synopsis = text_of(&work["description"]).trim().to_string();
    let mut synopsis_pt = portuguese(&synopsis);
    let mut older = vec![];
    let title = work["title"].as_str().unwrap_or_default().to_string();
    let editions = editions(f, code);
    let told = of_editions(editions.iter().map(|e| text_of(&e["description"]))).or_else(|| {
        let isbns = |key: &'static str| editions.iter().flat_map(move |e| e[key].as_array()).flatten().filter_map(|i| i.as_str().map(str::to_string));
        (!synopsis_pt).then(|| brasilapi::synopsis(f, &isbns("isbn_13").chain(isbns("isbn_10")).collect::<Vec<_>>()))?
    });
    if let Some(told) = told.filter(|told| better((&synopsis, synopsis_pt), (told, true))) {
        older.push(std::mem::replace(&mut synopsis, told));
        synopsis_pt = true;
    }
    let votes = doc["ratings_count"].as_u64().map(|v| v as u32);
    let year = doc["first_publish_year"].as_i64().and_then(|y| year_of(&y.to_string()));
    let facts = facts([("start", year.map(|y| y.to_string())), ("also_known_as", title_pt(&editions, &title).map(str::to_string))]);
    Ok(Details {
        source: "openlibrary".into(),
        code: code.to_string(),
        media_type: t,
        title,
        original_title: None,
        year,
        creator: authors(doc),
        synopsis,
        synopsis_pt,
        older,
        article: None,
        lead: false,
        cover: work["covers"].as_array().and_then(|c| c.iter().filter_map(Value::as_i64).find(|id| *id > 0)).map(|id| cover(id, 'L')),
        genres: work["subjects"].as_array().map(|s| s.iter().filter_map(|x| x.as_str().map(str::to_string)).take(10).collect()).unwrap_or_default(),
        total: doc["number_of_pages_median"].as_u64().map(|p| p as u32),
        volumes: None,
        release: None, latest: None, latest_from: None,
        codes: Vec::new(),
        ratings: doc["ratings_average"].as_f64().filter(|_| votes != Some(0)).map(|v| rating("openlibrary", v, 5, votes, None)).into_iter().collect(),
        extras: [authors_crew(f, &work, doc), facts].into_iter().flatten().map(|e| ("openlibrary".to_string(), e)).collect(),
        episodes: None,
    })
}

/// By its own code: completes a book from the Open Library Catalog.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == "openlibrary") else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

/// How many books one call asks for.
pub const BY_ISBN: usize = 40;

/// The works that these ISBNs are editions of, at most `BY_ISBN`. One that it does not have is not in the answer.
pub fn by_isbn(f: &dyn Fetch, isbns: &[&str]) -> Result<Vec<(String, Found)>, NetError> {
    let asked = isbns.iter().map(|i| format!("ISBN:{i}")).collect::<Vec<_>>().join(",");
    let reply = get_json(f, &format!("{SITE}/api/books?bibkeys={asked}&format=json&jscmd=details"))?;
    let all = reply.as_object().ok_or(NetError::Unreadable)?.iter().filter_map(|(key, book)| {
        let d = &book["details"];
        let found = Found {
            source: "openlibrary".into(),
            code: d["works"][0]["key"].as_str()?.strip_prefix("/works/")?.to_string(),
            media_type: MediaType::Book,
            title: d["title"].as_str().filter(|t| !t.trim().is_empty())?.to_string(),
            // The one of the edition, which is not the one of the work.
            year: None,
            creator: d["authors"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).take(3).collect::<Vec<_>>().join(", "),
            thumb: d["covers"][0].as_i64().filter(|id| *id > 0).map(|id| cover(id, 'M')),
            adult: false,
            anime_like: false,
            topics: vec![],
            on: None,
        };
        Some((key.strip_prefix("ISBN:")?.to_string(), found))
    });
    Ok(all.collect())
}

/// The small cover of its own code.
pub fn picture(f: &dyn Fetch, _key: Option<&str>, _t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    let reply = get_json(f, &format!("{SITE}/search.json?q={}&fields=cover_i", encode(&format!("key:/works/{code}"))))?;
    Ok(reply["docs"][0]["cover_i"].as_i64().map(|id| cover(id, 'M')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{facts_of, Person};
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
        let url = |page: u32| format!("https://openlibrary.org/search.json?q=readinglog_count%3A%5B100%20TO%20%2A%5D&sort=readinglog&limit=50&page={page}&fields={FIELDS}");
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
    fn an_edition_in_portuguese_tells_more_than_the_work() {
        let editions = "https://openlibrary.org/query.json?type=/type/edition&works=/works/OL2W&languages=/languages/por&description=&title=&isbn_13=&isbn_10=&limit=100";
        let get = |status, file| {
            let rec = Recorded::new(&[
                ("https://openlibrary.org/works/OL2W.json", 200, Some("openlibrary-work-value.json")),
                (&extra("OL2W"), 200, Some("openlibrary-extra-value.json")),
                (editions, status, file),
            ]);
            details(&rec, None, Book, "OL2W").unwrap()
        };
        let d = get(200, Some("openlibrary-editions-hand.json"));
        assert!(d.synopsis_pt && d.synopsis.starts_with("Uma faroleira") && !d.synopsis.contains("Prêmio"), "{}", d.synopsis);
        assert_eq!(d.older, ["A description inside a value."], "a work saved with it gets the new one");
        // Without an answer the book keeps the text of the work.
        assert_eq!(get(500, None).synopsis, "A description inside a value.");
    }

    #[test]
    fn the_editions_in_portuguese_give_a_title_and_the_isbns_that_find_a_synopsis() {
        let rec = Recorded::new(&[
            ("https://openlibrary.org/works/OL2W.json", 200, Some("openlibrary-work-value.json")),
            (&extra("OL2W"), 200, Some("openlibrary-extra-value.json")),
            ("https://openlibrary.org/query.json?type=/type/edition&works=/works/OL2W&languages=/languages/por&description=&title=&isbn_13=&isbn_10=&limit=100", 200, Some("openlibrary-editions-1984.json")),
            ("https://brasilapi.com.br/api/isbn/v1/9788535914849?providers=cbl", 200, Some("brasilapi-isbn-1984.json")),
        ]);
        let d = details(&rec, None, Book, "OL2W").unwrap();
        assert!(d.synopsis_pt && d.synopsis.starts_with("Um funcionário"), "{}", d.synopsis);
        assert_eq!(facts_of(&d.extras), ["start: 1999", "also_known_as: 1984"], "the title that most of them have");
    }

    #[test]
    fn each_author_is_in_the_crew_with_a_photo_only_when_there_is_one() {
        let authors = "https://openlibrary.org/query.json?query=%7B%22key%22%3A%5B%22%2Fauthors%2FOL79034A%22%2C%22%2Fauthors%2FOL1A%22%5D%2C%22name%22%3Anull%2C%22photos%22%3Anull%2C%22type%22%3A%22%2Ftype%2Fauthor%22%7D";
        let get = |status, file| {
            let rec = Recorded::new(&[
                ("https://openlibrary.org/works/OL3W.json", 200, Some("openlibrary-work-authors-hand.json")),
                (&extra("OL3W"), 200, Some("openlibrary-extra-authors-hand.json")),
                (authors, status, file),
            ]);
            details(&rec, None, Book, "OL3W").unwrap()
        };
        let person = |name: &str, photo: Option<&str>| Person { name: name.into(), role: "Author".into(), photo: photo.map(str::to_string) };
        let photo = "https://covers.openlibrary.org/a/olid/OL79034A-M.jpg?default=false";
        let d = get(200, Some("openlibrary-authors-hand.json"));
        assert_eq!(d.extras[0].1, Extra::Crew(vec![person("Frank Herbert", Some(photo)), person("Second Example", None), person("Third Example", None)]));
        assert!(d.ratings.is_empty(), "no votes, no score");
        // Without an answer the names stay.
        assert_eq!(get(500, None).extras[0].1, Extra::Crew(["Frank Herbert", "Second Example", "Third Example"].map(|n| person(n, None)).to_vec()));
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

    #[test]
    fn the_lists_of_open_library_are_the_best_rated_a_subject_and_the_week() {
        let page = |path: &str| format!("{SITE}/{path}&limit=50&page=1&fields={FOUND_FIELDS}%2Csubject");
        let best = page("search.json?q=ratings_count%3A%5B200%20TO%20%2A%5D&sort=rating");
        let topic = page("search.json?q=subject_key%3Ascience_fiction&sort=readinglog");
        let week = format!("{SITE}/trending/weekly.json?limit=50&page=1&fields={FOUND_FIELDS}%2Csubject");
        let rec = Recorded::new(&[(&best, 200, Some("openlibrary-search-dune.json")), (&topic, 200, Some("openlibrary-subject-hand.json")), (&week, 200, Some("openlibrary-trending.json"))]);
        let ask = |w: Wanted| listed(&rec, None, Book, &w, 1, false).unwrap();
        assert_eq!(ask(Wanted::Best).0.len(), 3);
        // The tale of wizards has the subject too, after four others.
        let of_topic: Vec<(String, Vec<String>)> = ask(Wanted::Topic("Sci-fi".into())).0.into_iter().map(|f| (f.title, f.topics)).collect();
        let topics = |all: &[&str]| all.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(of_topic, [("Example of Sand".to_string(), topics(&["Politics", "Sci-fi"])), ("Example without Subjects".to_string(), vec![])]);
        let (found, more) = ask(Wanted::New("2026-12-22".parse().unwrap()));
        assert_eq!((found[0].title.as_str(), found[0].creator.as_str(), found[0].year, found.len(), more), ("Atomic Habits", "James Clear", Some(2016), 2, false));
        assert!(!gives(Book, &Wanted::Topic("Cyberpunk".into())));
    }
}
