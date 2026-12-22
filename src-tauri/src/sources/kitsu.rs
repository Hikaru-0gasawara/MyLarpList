//! Kitsu: anime and manga, no key.
use serde_json::Value;

use super::text::{encode, facts, get_json_with, minutes, offset, pretty, rating, without_year, year_of, youtube};
use crate::found::{Details, Extra, Found, Release, Trailer};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://kitsu.app/api/edge";
const ACCEPT: [(&str, &str); 1] = [("Accept", "application/vnd.api+json")];

fn kind(t: MediaType) -> &'static str {
    if t == MediaType::Manga { "manga" } else { "anime" }
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty())
}

/// The English title when there is one, else the canonical one.
fn title_of(attrs: &Value) -> Option<String> {
    let title = str_at(&attrs["titles"], "en").or_else(|| str_at(attrs, "canonicalTitle"))?;
    Some(without_year(title, str_at(attrs, "startDate").and_then(year_of)))
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get_json_with(f, &format!("{API}/{}?filter%5Btext%5D={}&page%5Blimit%5D=20&page%5Boffset%5D={}", kind(t), encode(text), offset(page, 20)), &ACCEPT)?, t, adult)
}

/// The works most people have in their lists, best known first.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get_json_with(f, &format!("{API}/{}?sort=popularityRank&page%5Blimit%5D=20&page%5Boffset%5D={}", kind(t), offset(page, 20)), &ACCEPT)?, t, adult)
}

/// The works of a reply to `search` or `popular`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["links"]["next"].is_string();
    let found = hits
        .iter()
        .filter_map(|hit| {
            let attrs = &hit["attributes"];
            if attrs["subtype"] == "novel" {
                return None;
            }
            let is_adult = attrs["nsfw"] == true || attrs["ageRating"] == "R18";
            (adult || !is_adult).then_some(())?;
            Some(Found {
                source: "kitsu".into(),
                code: format!("{}/{}", kind(t), hit["id"].as_str()?),
                media_type: t,
                title: title_of(attrs)?,
                year: str_at(attrs, "startDate").and_then(year_of),
                creator: String::new(),
                thumb: str_at(&attrs["posterImage"], "small").map(str::to_string),
                adult: is_adult,
                anime_like: false,
            })
        })
        .take(20)
        .collect();
    Ok((found, more))
}

/// The sections of the work's page: the trailer and the facts. One with nothing in it is left out.
fn extras(attrs: &Value) -> Vec<(String, Extra)> {
    let trailer = str_at(attrs, "youtubeVideoId").and_then(youtube).map(|url| Trailer { url, name: "Trailer".into() });
    let text = |key: &str| str_at(attrs, key).map(str::to_string);
    let facts = facts([
        ("format", str_at(attrs, "subtype").map(pretty)),
        ("start", text("startDate")),
        // A work still airing may already say when it is planned to end.
        ("end", text("endDate").filter(|_| str_at(attrs, "status") == Some("finished"))),
        ("runtime", minutes(attrs["episodeLength"].as_u64())),
        ("age_rating", text("ageRating")),
    ]);
    [trailer.map(Extra::Trailer), facts].into_iter().flatten().map(|e| ("kitsu".to_string(), e)).collect()
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let id = code.rsplit('/').next().unwrap_or(code);
    let reply = get_json_with(f, &format!("{API}/{}/{}?include=categories,mappings", kind(t), encode(id)), &ACCEPT)?;
    let attrs = &reply["data"]["attributes"];
    if !attrs.is_object() {
        return Err(NetError::Unreadable);
    }
    let included = reply["included"].as_array().map(Vec::as_slice).unwrap_or_default();
    let of_type = |name: &'static str| included.iter().filter(move |i| i["type"] == name).map(|i| &i["attributes"]);
    let codes = of_type("mappings")
        .filter_map(|m| {
            let site = m["externalSite"].as_str()?.strip_prefix("myanimelist/").filter(|s| *s == kind(t))?;
            Some(("myanimelist".to_string(), format!("{site}/{}", m["externalId"].as_str()?)))
        })
        .collect();
    let release = match str_at(attrs, "status") {
        Some("current") => Some(Release::Running),
        Some("finished") => Some(Release::Ended),
        Some("tba" | "unreleased" | "upcoming") => Some(Release::Upcoming),
        _ => None,
    };
    let average = str_at(attrs, "averageRating").and_then(|v| v.parse::<f64>().ok());
    Ok(Details {
        source: "kitsu".into(),
        code: code.to_string(),
        media_type: t,
        title: title_of(attrs).unwrap_or_default(),
        original_title: str_at(attrs, "canonicalTitle").map(str::to_string),
        year: str_at(attrs, "startDate").and_then(year_of),
        creator: String::new(),
        synopsis: str_at(attrs, "synopsis").unwrap_or_default().trim().to_string(),
        synopsis_pt: false,
        cover: str_at(&attrs["posterImage"], "large").map(str::to_string),
        genres: of_type("categories").filter_map(|c| str_at(c, "title").map(str::to_string)).collect(),
        total: attrs["episodeCount"].as_u64().or_else(|| attrs["chapterCount"].as_u64()).map(|n| n as u32),
        release,
        latest: None,
        latest_from: None,
        codes,
        ratings: average.map(|v| rating("kitsu", v, 100, None, None)).into_iter().collect(),
        extras: extras(attrs),
        episodes: None,
    })
}

/// By its own code, of the same kind as `t`, as the manami Catalog gives it.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let kind = format!("{}/", kind(t));
    let Some((_, code)) = codes.iter().find(|(source, code)| source == "kitsu" && code.starts_with(&kind)) else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

/// The small poster of its own code.
pub fn picture(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    let id = code.rsplit('/').next().unwrap_or(code);
    let reply = get_json_with(f, &format!("{API}/{k}/{}?fields%5B{k}%5D=posterImage", encode(id), k = kind(t)), &ACCEPT)?;
    Ok(str_at(&reply["data"]["attributes"]["posterImage"], "small").map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::{Recorded, Reply};
    use crate::works::MediaType::{Anime, Manga};
    use serde_json::json;
    use std::sync::Mutex;

    const SEARCH: &str = "https://kitsu.app/api/edge";

    fn url(kind: &str, text: &str) -> String {
        format!("{SEARCH}/{kind}?filter%5Btext%5D={text}&page%5Blimit%5D=20&page%5Boffset%5D=0")
    }

    fn popular_url(kind: &str, offset: u32) -> String {
        format!("{SEARCH}/{kind}?sort=popularityRank&page%5Blimit%5D=20&page%5Boffset%5D={offset}")
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn kitsu_search_prefers_the_english_title_and_keeps_the_original() {
        let rec = Recorded::new(&[(&url("anime", "one%20piece"), 200, Some("kitsu-search-anime-one-piece.json")), (&url("manga", "one%20piece"), 200, Some("kitsu-search-manga-one-piece.json"))]);
        let found = search(&rec, None, Anime, "one piece", false).unwrap();
        assert_eq!(found.len(), 3);
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.media_type), ("kitsu", "anime/12", "One Piece", Some(1999), Anime));
        assert_eq!(f.thumb.as_deref(), Some("https://media.kitsu.app/anime/poster_images/12/small.jpg"));
        let m = search(&rec, None, Manga, "one piece", false).unwrap();
        assert_eq!((m[0].code.as_str(), m[0].media_type), ("manga/38", Manga));
        // No English title: the canonical one is used.
        let rec = Recorded::new(&[(&url("manga", "x"), 200, Some("kitsu-search-hand.json"))]);
        let hand = search(&rec, None, Manga, "x", true).unwrap();
        assert_eq!(hand.last().unwrap().title, "Nihon Only Example");
        assert_eq!(hand[0].title, "Adult Flag Example");
    }

    #[test]
    fn kitsu_details_read_the_myanimelist_code_from_mappings() {
        let rec = Recorded::new(&[
            (&format!("{SEARCH}/anime/12?include=categories,mappings"), 200, Some("kitsu-anime-one-piece.json")),
            (&format!("{SEARCH}/manga/7?include=categories,mappings"), 200, Some("kitsu-manga-hand.json")),
        ]);
        let d = details(&rec, None, Anime, "anime/12").unwrap();
        assert_eq!((d.title.as_str(), d.original_title.as_deref(), d.year, d.total), ("One Piece", Some("One Piece"), Some(1999), None));
        assert_eq!(d.codes, vec![("myanimelist".to_string(), "anime/21".to_string())]);
        assert!(d.synopsis.starts_with("Gol D. Roger") && !d.synopsis_pt);
        assert_eq!(d.cover.as_deref(), Some("https://media.kitsu.app/anime/poster_images/12/large.jpg"));
        assert_eq!(d.genres.first().map(String::as_str), Some("Pirate"));
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].out_of), ("kitsu", "84.0%", 100));
        let m = details(&rec, None, Manga, "manga/7").unwrap();
        assert_eq!((m.total, m.codes), (Some(5), vec![("myanimelist".to_string(), "manga/99".to_string())]));
        assert_eq!(m.ratings[0].shown, "78.5%");
    }

    #[test]
    fn a_myanimelist_code_of_the_other_kind_is_not_kept() {
        let path = |id: &str| format!("{SEARCH}/anime/{id}?include=categories,mappings");
        let rec = Recorded::new(&[(&path("61"), 200, Some("kitsu-anime-wrong-kind.json")), (&path("62"), 200, Some("kitsu-anime-both-kinds.json"))]);
        assert!(details(&rec, None, Anime, "anime/61").unwrap().codes.is_empty());
        assert_eq!(details(&rec, None, Anime, "anime/62").unwrap().codes, vec![("myanimelist".to_string(), "anime/400".to_string())]);
    }

    #[test]
    fn kitsu_reads_status() {
        let path = |id: &str| format!("{SEARCH}/anime/{id}?include=categories,mappings");
        let rec = Recorded::new(&[
            (&path("12"), 200, Some("kitsu-anime-one-piece.json")),
            (&path("91"), 200, Some("kitsu-anime-tba.json")),
            (&path("92"), 200, Some("kitsu-anime-unreleased.json")),
            (&path("93"), 200, Some("kitsu-anime-upcoming.json")),
            (&format!("{SEARCH}/manga/7?include=categories,mappings"), 200, Some("kitsu-manga-hand.json")),
        ]);
        let release = |t, c: &str| details(&rec, None, t, c).unwrap().release;
        assert_eq!(release(Anime, "anime/12"), Some(Release::Running));
        assert_eq!(release(Manga, "manga/7"), Some(Release::Ended));
        for id in ["91", "92", "93"] {
            assert_eq!(release(Anime, &format!("anime/{id}")), Some(Release::Upcoming));
        }
        let d = details(&rec, None, Anime, "anime/12").unwrap();
        assert_eq!((d.latest, d.latest_from), (None, None));
    }

    /// Remembers the headers of every GET.
    struct Spy(Recorded, Mutex<Vec<Vec<(String, String)>>>);
    impl Fetch for Spy {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
            self.1.lock().unwrap().push(headers.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect());
            self.0.get(url, headers)
        }
        fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError> {
            self.0.post_json(url, headers, body)
        }
    }

    #[test]
    fn kitsu_sends_the_json_api_accept_header() {
        let spy = Spy(
            Recorded::new(&[(&url("anime", "x"), 200, Some("kitsu-search-anime-one-piece.json")), (&popular_url("anime", 0), 200, Some("kitsu-search-anime-one-piece.json")), (&format!("{SEARCH}/anime/12?include=categories,mappings"), 200, Some("kitsu-anime-one-piece.json"))]),
            Mutex::new(vec![]),
        );
        search(&spy, None, Anime, "x", false).unwrap();
        popular(&spy, None, Anime, 1, false).unwrap();
        details(&spy, None, Anime, "anime/12").unwrap();
        let seen = spy.1.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert!(seen.iter().all(|h| *h == vec![("Accept".to_string(), "application/vnd.api+json".to_string())]));
    }

    #[test]
    fn adult_works_are_dropped_unless_the_person_shows_them() {
        let rec = Recorded::new(&[(&url("manga", "x"), 200, Some("kitsu-search-hand.json"))]);
        let titles = |adult| search(&rec, None, Manga, "x", adult).unwrap().into_iter().map(|f| (f.title, f.adult)).collect::<Vec<_>>();
        assert_eq!(titles(false), vec![("Nihon Only Example".to_string(), false)]);
        assert_eq!(titles(true).iter().map(|t| t.1).collect::<Vec<_>>(), vec![true, true, false]);
    }

    #[test]
    fn kitsu_popular_reads_works_as_a_search_does() {
        let rec = Recorded::new(&[
            (&popular_url("anime", 0), 200, Some("kitsu-search-anime-one-piece.json")),
            (&popular_url("anime", 20), 200, Some("search-more-hand.json")),
            (&popular_url("manga", 0), 200, Some("kitsu-search-hand.json")),
        ]);
        let titles = |t, page, adult| popular(&rec, None, t, page, adult).map(|(found, more)| (found.into_iter().map(|f| f.title).collect::<Vec<_>>(), more)).unwrap();
        assert_eq!(titles(Anime, 1, false).0[0], "One Piece");
        assert!(titles(Anime, 2, false).1, "there is a next page while Kitsu gives its address");
        // Neither the light novel nor, unless asked for, the adult works.
        assert_eq!(titles(Manga, 1, false), (vec!["Nihon Only Example".to_string()], false));
        assert_eq!(titles(Manga, 1, true).0.len(), 3);
    }

    #[test]
    fn light_novels_are_not_manga() {
        let rec = Recorded::new(&[(&url("manga", "x"), 200, Some("kitsu-search-hand.json"))]);
        assert!(search(&rec, None, Manga, "x", true).unwrap().iter().all(|f| f.title != "Light Novel Example"));
    }

    #[test]
    fn kitsu_reads_the_trailer_and_the_facts() {
        let rec = Recorded::new(&[(&format!("{SEARCH}/anime/12?include=categories,mappings"), 200, Some("kitsu-anime-one-piece.json"))]);
        let d = details(&rec, None, Anime, "anime/12").unwrap();
        assert!(d.extras.iter().all(|(s, _)| s == "kitsu"));
        let trailer = d.extras.iter().find_map(|(_, e)| if let Extra::Trailer(t) = e { Some(t.clone()) } else { None });
        assert_eq!(trailer, Some(Trailer { url: "https://www.youtube.com/watch?v=OnePieceT_1".into(), name: "Trailer".into() }));
        // `endDate` is null.
        assert_eq!(facts_of(&d.extras), ["format: TV", "start: 1999-10-20", "runtime: 24 min", "age_rating: PG"]);
        let movie = json!({ "status": "finished", "subtype": "movie", "startDate": "2001-07-20", "endDate": "2001-07-20" });
        assert_eq!(facts_of(&extras(&movie)), ["format: Movie", "start: 2001-07-20", "end: 2001-07-20"]);
    }

    #[test]
    fn a_kitsu_work_still_airing_has_no_end_though_it_says_when() {
        let airing = json!({ "status": "current", "startDate": "2026-10-04", "endDate": "2026-12-20" });
        assert_eq!(facts_of(&extras(&airing)), ["start: 2026-10-04"]);
    }

    #[test]
    fn kitsu_ignores_a_video_id_that_is_not_youtube_shaped() {
        for id in ["https://example.com/x", "OnePieceT_12", "OnePiece T1", ""] {
            assert!(extras(&json!({ "youtubeVideoId": id })).is_empty(), "{id}");
        }
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&url("anime", "x"), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Anime, "x", false).unwrap_err(), NetError::Unreadable);
    }
}
