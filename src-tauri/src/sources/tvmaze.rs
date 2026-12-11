//! TVmaze: series, no key.
use std::collections::HashSet;

use serde_json::Value;

use super::text::{encode, get_json, plain, rating, year_of};
use crate::found::{Details, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.tvmaze.com";

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |v, k| v.get(k))?.as_str()
}

fn anime_like(show: &Value) -> bool {
    let anime_genre = show["genres"].as_array().is_some_and(|g| g.iter().any(|x| x == "Anime"));
    str_at(show, &["language"]) == Some("Japanese") && (str_at(show, &["type"]) == Some("Animation") || anime_genre)
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, _adult: bool) -> Result<Vec<Found>, NetError> {
    let reply = get_json(f, &format!("{API}/search/shows?q={}", encode(text)))?;
    let hits = reply.as_array().ok_or(NetError::Unreadable)?;
    Ok(hits
        .iter()
        .filter_map(|hit| {
            let show = &hit["show"];
            Some(Found {
                source: "tvmaze".into(),
                code: show["id"].as_u64()?.to_string(),
                media_type: t,
                title: str_at(show, &["name"]).filter(|t| !t.trim().is_empty())?.to_string(),
                year: str_at(show, &["premiered"]).and_then(year_of),
                creator: String::new(),
                thumb: str_at(show, &["image", "medium"]).map(str::to_string),
                adult: false,
                anime_like: anime_like(show),
            })
        })
        .take(20)
        .collect())
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let show = get_json(f, &format!("{API}/shows/{}?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode", encode(code)))?;
    if !show.is_object() {
        return Err(NetError::Unreadable);
    }
    let creators: Vec<&str> = show["_embedded"]["crew"]
        .as_array()
        .map(|crew| crew.iter().filter(|c| c["type"] == "Creator").filter_map(|c| str_at(c, &["person", "name"])).collect())
        .unwrap_or_default();
    let release = match str_at(&show, &["status"]) {
        Some("Running" | "To Be Determined") => Some(Release::Running),
        Some("Ended") => Some(Release::Ended),
        Some("In Development") => Some(Release::Upcoming),
        _ => None,
    };
    // The episodes aired are those up to the previous one, so its place in the list is the count.
    let latest = show["_embedded"]["previousepisode"]["id"].as_u64().and_then(|prev| {
        let at = show["_embedded"]["episodes"].as_array()?.iter().position(|e| e["id"].as_u64() == Some(prev))?;
        Some((at + 1).to_string())
    });
    Ok(Details {
        source: "tvmaze".into(),
        code: code.to_string(),
        media_type: t,
        title: str_at(&show, &["name"]).unwrap_or_default().to_string(),
        original_title: None,
        year: str_at(&show, &["premiered"]).and_then(year_of),
        creator: creators.join(", "),
        synopsis: plain(str_at(&show, &["summary"]).unwrap_or_default()),
        synopsis_pt: false,
        cover: str_at(&show, &["image", "original"]).map(str::to_string),
        genres: show["genres"].as_array().map(|g| g.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        total: show["_embedded"]["episodes"].as_array().map(|e| e.len() as u32),
        latest_from: latest.as_ref().map(|_| "tvmaze".to_string()),
        release,
        latest,
        codes: str_at(&show, &["externals", "imdb"]).map(|i| ("imdb".to_string(), i.to_string())).into_iter().collect(),
        ratings: show["rating"]["average"].as_f64().map(|v| rating("tvmaze", v, 10, None, None)).into_iter().collect(),
        extras: vec![],
    })
}

/// The shows changed in the last `since` ("day", "week" or "month"): their codes. Asks nothing about the person.
pub fn updates(f: &dyn Fetch, since: &str) -> Result<HashSet<String>, NetError> {
    // `{ "<show id>": <seconds since 1970> }`
    let reply = get_json(f, &format!("{API}/updates/shows?since={}", encode(since)))?;
    Ok(reply.as_object().ok_or(NetError::Unreadable)?.keys().cloned().collect())
}

/// By the `imdb` code. The address answers with a redirect to the show, which `details` then reads again.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, imdb)) = codes.iter().find(|(source, _)| source == "imdb") else { return Ok(None) };
    let show = match get_json(f, &format!("{API}/lookup/shows?imdb={}", encode(imdb))) {
        Err(NetError::Status(404)) => return Ok(None),
        other => other?,
    };
    match show["id"].as_u64() {
        Some(id) => details(f, key, t, &id.to_string()).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Series;

    const SEARCH: &str = "https://api.tvmaze.com/search/shows?q=";
    const SHOW: &str = "https://api.tvmaze.com/shows/";
    const EMBED: &str = "?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode";

    #[test]
    fn tvmaze_search_reads_titles_years_and_thumbs() {
        let rec = Recorded::new(&[(&format!("{SEARCH}breaking%20bad"), 200, Some("tvmaze-search-breaking-bad.json"))]);
        let found = search(&rec, None, Series, "breaking bad", false).unwrap();
        assert_eq!(found.len(), 3);
        let first = &found[0];
        assert_eq!((first.source.as_str(), first.code.as_str(), first.title.as_str(), first.year), ("tvmaze", "169", "Breaking Bad", Some(2008)));
        assert_eq!(first.media_type, Series);
        assert_eq!(first.thumb.as_deref(), Some("https://static.tvmaze.com/uploads/images/medium_portrait/501/1253519.jpg"));
        assert!(!first.anime_like && !first.adult);
    }

    #[test]
    fn tvmaze_marks_japanese_animation_as_anime_like() {
        let rec = Recorded::new(&[(&format!("{SEARCH}cowboy"), 200, Some("tvmaze-search-anime.json"))]);
        let found = search(&rec, None, Series, "cowboy", false).unwrap();
        assert_eq!(found.iter().map(|f| f.anime_like).collect::<Vec<_>>(), vec![true, true, false]);
        assert_eq!((found[1].year, found[1].thumb.clone()), (None, None));
    }

    #[test]
    fn tvmaze_details_count_episodes_name_the_creators_and_strip_html() {
        let rec = Recorded::new(&[
            (&format!("{SHOW}169{EMBED}"), 200, Some("tvmaze-show-breaking-bad.json")),
            (&format!("{SHOW}9004{EMBED}"), 200, Some("tvmaze-show-messy.json")),
        ]);
        let d = details(&rec, None, Series, "169").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.total, d.creator.as_str()), ("Breaking Bad", Some(2008), Some(62), "Vince Gilligan"));
        assert!(d.synopsis.starts_with("Breaking Bad follows protagonist") && !d.synopsis.contains('<'));
        assert_eq!(d.codes, vec![("imdb".to_string(), "tt0903747".to_string())]);
        assert_eq!(d.genres, vec!["Drama", "Crime", "Thriller"]);
        assert_eq!(d.cover.as_deref(), Some("https://static.tvmaze.com/uploads/images/original_untouched/501/1253519.jpg"));
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].out_of), ("tvmaze", "9.2/10", 10));
        let m = details(&rec, None, Series, "9004").unwrap();
        assert_eq!(m.synopsis, "Tom & Jerry <3\nsecond line\nend 'ok' A");
        assert_eq!((m.year, m.cover, m.total, m.codes.len(), m.ratings.len()), (None, None, Some(0), 0, 0));
    }

    #[test]
    fn tvmaze_reads_the_status_and_counts_aired_episodes_to_the_previous_one() {
        let rec = Recorded::new(&[
            (&format!("{SHOW}169{EMBED}"), 200, Some("tvmaze-show-breaking-bad.json")),
            (&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json")),
            (&format!("{SHOW}9102{EMBED}"), 200, Some("tvmaze-show-to-be-determined.json")),
            (&format!("{SHOW}9103{EMBED}"), 200, Some("tvmaze-show-in-development.json")),
            (&format!("{SHOW}9004{EMBED}"), 200, Some("tvmaze-show-messy.json")),
            (&format!("{SHOW}9104{EMBED}"), 200, Some("tvmaze-show-lost-episode.json")),
        ]);
        let read = |c: &str| details(&rec, None, Series, c).unwrap();
        let (ended, running) = (read("169"), read("9101"));
        assert_eq!((ended.release, ended.latest.as_deref(), ended.latest_from.as_deref()), (Some(Release::Ended), Some("62"), Some("tvmaze")));
        // Three episodes are listed but only the first two have aired.
        assert_eq!((running.total, running.release, running.latest.as_deref()), (Some(3), Some(Release::Running), Some("2")));
        assert_eq!(read("9102").release, Some(Release::Running));
        let dev = read("9103");
        assert_eq!((dev.release, dev.latest, dev.latest_from), (Some(Release::Upcoming), None, None));
        // A previous episode that is not in the list gives no count.
        let lost = read("9104");
        assert_eq!((lost.release, lost.latest, lost.latest_from), (Some(Release::Running), None, None));
        let none = read("9004");
        assert_eq!((none.release, none.latest, none.latest_from), (None, None, None));
    }

    #[test]
    fn tvmaze_lookup_finds_a_show_by_imdb_code() {
        let rec = Recorded::new(&[
            ("https://api.tvmaze.com/lookup/shows?imdb=tt0903747", 200, Some("tvmaze-show-breaking-bad.json")),
            ("https://api.tvmaze.com/lookup/shows?imdb=tt0000000", 404, Some("not-json-example.html")),
            (&format!("{SHOW}169{EMBED}"), 200, Some("tvmaze-show-breaking-bad.json")),
        ]);
        let codes = vec![("tmdb".to_string(), "1396".to_string()), ("imdb".to_string(), "tt0903747".to_string())];
        assert_eq!(lookup(&rec, None, Series, &codes).unwrap().unwrap().code, "169");
        assert_eq!(lookup(&rec, None, Series, &[("tmdb".to_string(), "1".to_string())]).unwrap(), None);
        let missing = vec![("imdb".to_string(), "tt0000000".to_string())];
        assert_eq!(lookup(&rec, None, Series, &missing).unwrap(), None);
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&format!("{SEARCH}x"), 200, Some("not-json-example.html")), (&format!("{SHOW}1{EMBED}"), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Series, "x", false).unwrap_err(), NetError::Unreadable);
        assert_eq!(details(&rec, None, Series, "1").unwrap_err(), NetError::Unreadable);
    }
}
