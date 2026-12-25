//! MangaUpdates: manga, no key.
use serde_json::Value;

use super::synopsis::tidy;
use super::text::{encode, facts, get_json, plain, post_json, rating, year_of, PAGE};
use crate::found::{Details, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.mangaupdates.com/v1";

fn genres(record: &Value) -> Vec<String> {
    record["genres"].as_array().map(|g| g.iter().filter_map(|x| x["genre"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let body = format!("{{\"search\":{},\"page\":{page},\"perpage\":{PAGE}}}", Value::from(text));
    let reply = post_json(f, &format!("{API}/series/search"), &body)?;
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["total_hits"].as_u64().is_some_and(|n| u64::from(page) * reply["per_page"].as_u64().unwrap_or(PAGE as u64) < n);
    let found = hits
        .iter()
        .filter_map(|hit| {
            let record = &hit["record"];
            if record["type"] == "Novel" {
                return None;
            }
            let is_adult = genres(record).iter().any(|g| matches!(g.as_str(), "Adult" | "Hentai" | "Smut"));
            (adult || !is_adult).then_some(())?;
            Some(Found {
                source: "mangaupdates".into(),
                code: record["series_id"].as_u64()?.to_string(),
                media_type: t,
                title: record["title"].as_str().filter(|t| !t.trim().is_empty())?.to_string(),
                year: record["year"].as_str().and_then(year_of),
                creator: String::new(),
                thumb: record["image"]["url"]["thumb"].as_str().map(str::to_string),
                adult: is_adult,
                anime_like: false,
                topics: vec![],
                on: None,
            })
        })
        .take(PAGE)
        .collect();
    Ok((found, more))
}

/// The release from the status in the country of origin, such as "1131 Chapters (Ongoing)": the word in brackets, in any case.
fn release_of(status: &str) -> Option<Release> {
    status.split('(').skip(1).filter_map(|part| part.split_once(')')).find_map(|(word, _)| match word.trim().to_lowercase().as_str() {
        "ongoing" | "hiatus" => Some(Release::Running),
        "complete" | "completed" | "discontinued" | "cancelled" => Some(Release::Ended),
        _ => None,
    })
}

/// How many volumes there are, from the same status: "14 Volumes (Complete)", and other editions on the next lines.
fn volumes_of(status: &str) -> Option<u32> {
    let mut words = status.split_whitespace();
    let mut before = words.next()?;
    for word in words {
        if matches!(word.to_lowercase().as_str(), "volume" | "volumes") {
            return before.parse().ok().filter(|n| *n > 0);
        }
        before = word;
    }
    None
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let series = get_json(f, &format!("{API}/series/{}", encode(code)))?;
    if !series.is_object() {
        return Err(NetError::Unreadable);
    }
    let authors: Vec<&str> = series["authors"].as_array().map(|a| a.iter().filter(|a| a["type"] == "Author").filter_map(|a| a["name"].as_str()).collect()).unwrap_or_default();
    let latest = series["latest_chapter"].as_number().map(|n| n.to_string());
    // `completed` says only that every chapter was translated ("completely scanlated"), not that the series ended.
    let scanlated = series["completed"].as_bool() == Some(true);
    let release = series["status"].as_str().and_then(release_of);
    let raw = plain(series["description"].as_str().unwrap_or_default());
    Ok(Details {
        source: "mangaupdates".into(),
        code: code.to_string(),
        media_type: t,
        title: series["title"].as_str().unwrap_or_default().to_string(),
        original_title: None,
        year: series["year"].as_str().and_then(year_of),
        creator: authors.join(", "),
        synopsis: tidy(&raw),
        synopsis_pt: false,
        older: vec![raw],
        article: None,
        lead: false,
        cover: series["image"]["url"]["original"].as_str().map(str::to_string),
        genres: genres(&series),
        // The latest chapter is the whole story only once the series ended and every chapter was translated.
        total: series["latest_chapter"].as_u64().filter(|_| scanlated && release == Some(Release::Ended)).map(|n| n as u32),
        volumes: series["status"].as_str().and_then(volumes_of),
        release,
        latest_from: latest.as_ref().map(|_| "mangaupdates".to_string()),
        latest,
        codes: Vec::new(),
        ratings: series["bayesian_rating"].as_f64().map(|v| rating("mangaupdates", v, 10, None, None)).into_iter().collect(),
        extras: facts([("format", series["type"].as_str().filter(|s| !s.is_empty()).map(str::to_string))]).map(|e| ("mangaupdates".to_string(), e)).into_iter().collect(),
        episodes: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Manga;

    const API: &str = "https://api.mangaupdates.com/v1";

    fn post(text: &str) -> String {
        format!("POST {API}/series/search {{\"search\":\"{text}\",\"page\":1,\"perpage\":50}}")
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn mangaupdates_search_posts_the_text() {
        let rec = Recorded::new(&[(&post("one piece"), 200, Some("mangaupdates-search-one-piece.json"))]);
        // the second recorded work is an adult one, so it shows only when asked for
        assert_eq!(search(&rec, None, Manga, "one piece", false).unwrap().len(), 2);
        let found = search(&rec, None, Manga, "one piece", true).unwrap();
        assert_eq!(found.len(), 3);
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.media_type), ("mangaupdates", "55099564912", "One Piece", Some(1997), Manga));
        assert_eq!(f.thumb.as_deref(), Some("https://cdn.mangaupdates.com/image/thumb/i543411.jpg"));
        // the text is JSON-escaped
        let rec = Recorded::new(&[(&post("a\\\"b"), 200, Some("mangaupdates-search-hand.json"))]);
        assert_eq!(search(&rec, None, Manga, "a\"b", true).unwrap().len(), 4);
    }

    #[test]
    fn the_status_says_how_many_volumes_there_are() {
        for (status, n) in [("14 Volumes (Complete)", Some(14)), ("1 Volume (Ongoing)\n2 Omnibus Volumes", Some(1)), ("42 Volumes (Ongoing) \n\n21 Bunko Volumes", Some(42)), ("201 Chapters (Complete)", None), ("Original: 5 volumes", Some(5)), ("", None)] {
            assert_eq!(volumes_of(status), n, "{status}");
        }
    }

    #[test]
    fn mangaupdates_details_read_the_series() {
        let rec = Recorded::new(&[(&format!("{API}/series/55099564912"), 200, Some("mangaupdates-series-one-piece.json"))]);
        let d = details(&rec, None, Manga, "55099564912").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.original_title), ("One Piece", Some(1997), "ODA Eiichiro", None));
        assert!(d.synopsis.starts_with("As a child, Monkey D. Luffy") && !d.synopsis.contains("Official") && !d.synopsis.contains(['<', '*']));
        assert!(d.older[0].starts_with("From Viz:"), "a work saved with the whole text gets the clean one");
        assert_eq!(d.cover.as_deref(), Some("https://cdn.mangaupdates.com/image/i543411.jpg"));
        assert_eq!((d.total, d.genres[0].as_str()), (None, "Action"));
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].out_of), ("mangaupdates", "8.9/10", 10));
    }

    #[test]
    fn mangaupdates_release_comes_from_the_status_and_the_total_only_once_ended_and_scanlated() {
        let rec = Recorded::new(&[
            (&format!("{API}/series/55099564912"), 200, Some("mangaupdates-series-one-piece.json")),
            (&format!("{API}/series/2"), 200, Some("mangaupdates-series-completed.json")),
            (&format!("{API}/series/3"), 200, Some("mangaupdates-series-finished-hand.json")),
        ]);
        let running = details(&rec, None, Manga, "55099564912").unwrap();
        assert_eq!((running.latest.as_deref(), running.latest_from.as_deref(), running.release, running.total), (Some("1201"), Some("mangaupdates"), Some(Release::Running), None));
        let done = details(&rec, None, Manga, "2").unwrap();
        assert_eq!((done.latest.as_deref(), done.latest_from.as_deref(), done.release, done.total), (Some("1131"), Some("mangaupdates"), Some(Release::Ended), Some(1131)));
        // Ended, but not every chapter translated: no total, for the latest translated may not be the last.
        let ended = details(&rec, None, Manga, "3").unwrap();
        assert_eq!((ended.latest.as_deref(), ended.release, ended.total), (Some("40"), Some(Release::Ended), None));
    }

    #[test]
    fn mangaupdates_status_reads_the_word_in_brackets_in_any_case() {
        use Release::*;
        let cases = [
            ("176 Chapters (Ongoing)", Some(Running)),
            ("12 Volumes (HIATUS)", Some(Running)),
            ("40 Chapters (Complete)", Some(Ended)),
            ("40 Chapters (completed)", Some(Ended)),
            ("3 Volumes (Discontinued)", Some(Ended)),
            ("3 Volumes (Cancelled)", Some(Ended)),
            ("5 Volumes (Raw)\n40 Chapters (Ongoing)", Some(Running)),
            ("40 Chapters (Licensed)", None),
            ("Ongoing", None),
            ("", None),
        ];
        for (status, release) in cases {
            assert_eq!(release_of(status), release, "{status}");
        }
    }

    #[test]
    fn adult_works_are_dropped_unless_the_person_shows_them() {
        let rec = Recorded::new(&[(&post("x"), 200, Some("mangaupdates-search-hand.json"))]);
        let shown = |adult| search(&rec, None, Manga, "x", adult).unwrap().into_iter().map(|f| (f.title, f.adult)).collect::<Vec<_>>();
        assert_eq!(shown(false), vec![("Plain Example".to_string(), false)]);
        assert_eq!(shown(true).iter().filter(|t| t.1).count(), 3);
    }

    #[test]
    fn light_novels_are_not_manga() {
        let rec = Recorded::new(&[(&post("x"), 200, Some("mangaupdates-search-hand.json"))]);
        assert!(search(&rec, None, Manga, "x", true).unwrap().iter().all(|f| f.title != "Novel Example"));
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&post("x"), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Manga, "x", false).unwrap_err(), NetError::Unreadable);
    }
}
