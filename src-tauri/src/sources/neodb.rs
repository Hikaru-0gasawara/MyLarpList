//! NeoDB: the score its members give, and a synopsis for a work without a good one, no key.
//! Its terms ask that the person can open or copy the page of the work there: `https://neodb.social/<code>`.
//! `catalog/fetch`, which finds a work by its address elsewhere, is never called: for an address it does not know it makes a public page.
use serde_json::Value;

use super::order::{empty, CREATOR, TITLE, YEAR};
use super::synopsis::{foreign, portuguese, tidy};
use super::text::{encode, fold, get_json, plain, rating, year_of};
use crate::found::Details;
use crate::net::{Fetch, NetError};
use crate::works::MediaType::{self, Book, Game, Music, Podcast};

const API: &str = "https://neodb.social/api";
/// What comes before the code of a work in the addresses of other Sources, as NeoDB keeps them.
const LINKS: [(&str, &str); 4] = [("steam", "store.steampowered.com/app/"), ("igdb", "/igdbId-"), ("musicbrainz", "musicbrainz.org/release-group/"), ("itunes", "/podcast/id")];

fn code_of<'a>(codes: &'a [(String, String)], source: &str) -> Option<&'a str> {
    codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.as_str())
}

/// Whether its links say that it is the work of these codes (`true`) or another one (`false`). `None`: they do not say.
fn linked(item: &Value, codes: &[(String, String)]) -> Option<bool> {
    let links: Vec<&str> = item["external_resources"].as_array()?.iter().filter_map(|r| r["url"].as_str()).collect();
    let said = |(source, before): (&str, &str)| {
        let code = code_of(codes, source)?;
        let theirs: Vec<&str> = links.iter().filter_map(|url| url.split_once(before)?.1.split(['/', '?']).next()).collect();
        (!theirs.is_empty()).then(|| theirs.contains(&code))
    };
    LINKS.into_iter().filter_map(said).reduce(|a, b| a || b)
}

fn has_title(item: &Value, title: &str) -> bool {
    let local = item["localized_title"].as_array().into_iter().flatten().map(|t| &t["text"]);
    [&item["title"], &item["orig_title"]].into_iter().chain(local).filter_map(Value::as_str).any(|t| fold(t) == title)
}

fn has_name(item: &Value, names: &[String]) -> bool {
    item["credits"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str()).any(|n| names.contains(&fold(n)))
}

/// The one of these that is the work: by the code of another Source, else by an equal title and a name in common.
/// Its editions are many, so the one with most votes stands for them. A title alone is enough only when a single one has it.
fn choose<'a>(items: &'a [Value], codes: &[(String, String)], title: &str, creator: &str) -> Option<&'a Value> {
    let votes = |i: &&Value| i["rating_count"].as_u64();
    if let Some(same) = items.iter().filter(|i| linked(i, codes) == Some(true)).max_by_key(votes) {
        return Some(same);
    }
    let title = fold(title);
    let alike = items.iter().filter(|i| linked(i, codes).is_none() && !title.is_empty() && has_title(i, &title));
    let names: Vec<String> = creator.split(", ").flat_map(|n| n.split(" & ").chain([n])).chain([creator]).map(fold).filter(|n| !n.is_empty()).collect();
    if names.is_empty() {
        let all: Vec<&Value> = alike.collect();
        return if let [one] = all[..] { Some(one) } else { None };
    }
    // An edition is never older than its work, and the one of the same year is no namesake: an artist may give two albums one name.
    let ours = code_of(codes, YEAR).and_then(year_of);
    let out = |i: &Value| i["release_date"].as_str().and_then(year_of);
    alike.filter(|i| has_name(i, &names) && out(i).zip(ours).is_none_or(|(theirs, ours)| theirs >= ours)).max_by_key(|i| (votes(i) > Some(0) && ours.is_some() && out(i) == ours, votes(i)))
}

/// The text of the work in Portuguese, or else in English: most are in Chinese.
fn told(item: &Value) -> (String, bool) {
    let texts: Vec<String> = item["localized_description"].as_array().into_iter().flatten().filter_map(|d| d["text"].as_str()).map(|text| tidy(&plain(text))).collect();
    let pick = |right: fn(&str) -> bool| texts.iter().find(|text| !text.is_empty() && right(text)).cloned();
    pick(portuguese).map(|text| (text, true)).or_else(|| Some((pick(|text| !foreign(text))?, false))).unwrap_or_default()
}

pub fn lookup(f: &dyn Fetch, _key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    // The first word is how a search names the type, and the second how its codes start.
    let (category, kind) = match t {
        Book => ("book", "book"),
        Music => ("music", "album"),
        Game => ("game", "game"),
        Podcast => ("podcast", "podcast"),
        _ => return Ok(None),
    };
    let (title, creator) = (code_of(codes, TITLE).unwrap_or_default(), code_of(codes, CREATOR).unwrap_or_default());
    let reply;
    let item = if let Some((_, id)) = code_of(codes, "neodb").and_then(|c| c.split_once('/')).filter(|(k, _)| *k == kind) {
        reply = match get_json(f, &format!("{API}/{kind}/{}", encode(id))) {
            Err(NetError::Status(404)) => return Ok(None),
            reply => reply?,
        };
        Some(&reply)
    } else if title.trim().is_empty() {
        None
    } else {
        // A book or an album has many namesakes, and whoever made it brings it first.
        let by = if matches!(t, Book | Music) { creator.split(", ").next().and_then(|n| n.split(" & ").next()).unwrap_or_default() } else { "" };
        reply = get_json(f, &format!("{API}/catalog/search?query={}&category={category}", encode(format!("{title} {by}").trim())))?;
        choose(reply["data"].as_array().ok_or(NetError::Unreadable)?, codes, title, creator)
    };
    let Some(item) = item else { return Ok(None) };
    // Its page there is `/book/<letters and digits>`, and the code is that without the first slash.
    let page = item["url"].as_str().and_then(|u| u.strip_prefix(&format!("/{kind}/"))).filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric())).ok_or(NetError::Unreadable)?;
    let votes = item["rating_count"].as_u64().map(|n| n as u32).filter(|n| *n > 0);
    // What it tells of a game is the page of the store.
    let (synopsis, synopsis_pt) = if t == Game { Default::default() } else { told(item) };
    Ok(Some(Details {
        synopsis,
        synopsis_pt,
        // It gives no score with a few votes only.
        ratings: item["rating"].as_f64().zip(votes).map(|(v, n)| rating("neodb", v, 10, Some(n), None)).into_iter().collect(),
        // No title, for it may be in Chinese, and no genres, for they are tags like "owned".
        ..empty("neodb", &format!("{kind}/{page}"), t)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Comic;
    use serde_json::json;

    fn find(rec: &Recorded, t: MediaType, codes: &[(&str, &str)]) -> Option<Details> {
        lookup(rec, None, t, &codes.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect::<Vec<_>>()).unwrap()
    }

    fn search(query: &str) -> String {
        format!("https://neodb.social/api/catalog/search?query={query}")
    }

    #[test]
    fn a_book_gets_the_score_of_the_edition_with_most_votes_of_its_author() {
        let rec = Recorded::new(&[(&search("Dune%20Frank%20Herbert&category=book"), 200, Some("neodb-search-dune.json")), (&search("Dune&category=book"), 200, Some("neodb-search-dune.json")), (&search("Dune%20Example&category=book"), 200, Some("neodb-search-dune.json"))]);
        let d = find(&rec, Book, &[("title", "Dune"), ("creator", "Frank Herbert")]).unwrap();
        assert_eq!((d.source.as_str(), d.code.as_str(), d.ratings), ("neodb", "book/4NiRUWu5WvDdgJvZgZKzRX", vec![rating("neodb", 8.5, 10, Some(24), None)]));
        assert_eq!((d.synopsis.as_str(), d.title.as_str()), ("", ""), "nothing in Chinese");
        assert_eq!(find(&rec, Book, &[("title", "Dune")]), None, "three books have this title");
        assert_eq!(find(&rec, Book, &[("title", "Dune"), ("creator", "Example")]), None);
        assert_eq!(find(&rec, Comic, &[("title", "Dune")]), None, "never asked for a comic");
    }

    #[test]
    fn a_game_is_known_by_its_code_at_the_store_and_never_by_the_one_of_another() {
        let rec = Recorded::new(&[(&search("Elden%20Ring&category=game"), 200, Some("neodb-search-elden-ring.json"))]);
        let ask = |code| find(&rec, Game, &[("steam", code), ("title", "Elden Ring"), ("creator", "FromSoftware, Inc.")]);
        let d = ask("1245620").unwrap();
        assert_eq!((d.code.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].votes, d.synopsis.as_str()), ("game/20FxvVRlkkHZKWugWfQWTK", "9.0/10", Some(233), ""));
        assert_eq!(ask("1"), None, "the same title and maker, but a remake for all we know");
        assert!(find(&rec, Game, &[("title", "Elden Ring"), ("creator", "FromSoftware, Inc.")]).is_some());
    }

    #[test]
    fn an_album_named_after_its_artist_gets_the_score_of_its_year() {
        let album = |year: &str, votes: Option<u32>| json!({ "title": "The Tide", "credits": [{ "name": "One" }], "release_date": format!("{year}-05-10"), "rating_count": votes });
        let all = [album("1994", Some(45)), album("2001", Some(21)), album("2008", None), album("2012", Some(3))];
        let of = |year: &str, by: &str| choose(&all, &[(YEAR.to_owned(), year.to_owned())], "The Tide", by).and_then(|i| i["release_date"].as_str());
        assert_eq!([of("1994", "One"), of("2001", "One"), of("2008", "One & Two")], [Some("1994-05-10"), Some("2001-05-10"), Some("2012-05-10")], "one with no votes gives its place to a later edition");
        assert_eq!((of("2020", "One"), of("", "One")), (None, Some("1994-05-10")));
    }

    #[test]
    fn its_own_code_needs_no_search_and_a_page_that_is_gone_is_no_failure() {
        let rec = Recorded::new(&[("https://neodb.social/api/book/3wi4lNRcX82hZWR1AterGw", 200, Some("neodb-book-dune.json")), ("https://neodb.social/api/book/gone", 404, Some("neodb-book-dune.json"))]);
        let d = find(&rec, Book, &[("title", "Dune"), ("neodb", "book/3wi4lNRcX82hZWR1AterGw")]).unwrap();
        assert!(d.synopsis.starts_with("A boy goes to live") && !d.synopsis_pt);
        assert_eq!(find(&rec, Book, &[("neodb", "book/gone")]), None);
    }

    #[test]
    fn portuguese_comes_before_english_and_no_text_is_in_chinese() {
        let text = |lang: &str, text: &str| json!({ "lang": lang, "text": text });
        let pt = "Um menino vai morar com a família em um planeta de areia.";
        assert_eq!(told(&json!({ "localized_description": [text("en", "The boy and the sand."), text("pt-br", pt)] })), (pt.to_string(), true));
        assert_eq!(told(&json!({ "localized_description": [text("en", "这是一个例子")] })), (String::new(), false), "said to be in English");
        assert_eq!(told(&json!({})), (String::new(), false));
    }
}
