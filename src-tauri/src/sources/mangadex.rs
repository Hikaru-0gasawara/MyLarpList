//! MangaDex: manga, no key.
use chrono::Days;
use serde_json::Value;

use super::lists::Wanted;
use super::order::TITLE;
use super::synopsis::{better, tidy};
use super::text::{credits, encode, exact_first, facts, get_json, offset, rating, PAGE};
use crate::found::{Details, Extra, Found, Popularity, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.mangadex.org";

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty())
}

/// The value in `lang` among the alternative titles.
fn alt<'a>(attrs: &'a Value, lang: &str) -> Option<&'a str> {
    attrs["altTitles"].as_array()?.iter().find_map(|a| str_at(a, lang))
}

/// `title.en`, else the first English alternative, else the first title.
fn title_of(attrs: &Value) -> Option<String> {
    let first = attrs["title"].as_object().and_then(|o| o.values().find_map(Value::as_str));
    str_at(&attrs["title"], "en").or_else(|| alt(attrs, "en")).or(first).map(str::to_string)
}

fn original_of(attrs: &Value) -> Option<String> {
    str_at(&attrs["title"], "ja-ro").or_else(|| alt(attrs, "ja-ro")).map(str::to_string)
}

fn file_name(manga: &Value) -> Option<&str> {
    manga["relationships"].as_array()?.iter().find(|r| r["type"] == "cover_art").and_then(|r| str_at(&r["attributes"], "fileName"))
}

fn cover(manga: &Value, size: u16) -> Option<String> {
    Some(format!("https://uploads.mangadex.org/covers/{}/{}.{size}.jpg", manga["id"].as_str()?, file_name(manga)?))
}

fn number(text: Option<&str>) -> Option<&str> {
    text.filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The API answers an object keyed by number, or an array when the keys happen to run 0, 1, 2...
fn items(v: &Value) -> Vec<&Value> {
    match v {
        Value::Object(o) => o.values().collect(),
        Value::Array(a) => a.iter().collect(),
        _ => vec![],
    }
}

/// The highest volume in the aggregate. The chapters without a volume yet come under "none".
fn highest_volume(aggregate: &Value) -> Option<u32> {
    items(&aggregate["volumes"]).into_iter().filter_map(|v| str_at(v, "volume")?.parse().ok()).max()
}

/// The highest chapter number in the aggregate, as written; text that is not a number is ignored.
fn highest_chapter(aggregate: &Value) -> Option<String> {
    items(&aggregate["volumes"])
        .into_iter()
        .flat_map(|volume| items(&volume["chapters"]))
        .filter_map(|c| str_at(c, "chapter"))
        .filter_map(|text| Some((text.parse::<f64>().ok().filter(|n| n.is_finite())?, text)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, text)| text.to_string())
}

/// The sections of the work's page: the follows as its popularity, and the facts. One with nothing in it is left out.
fn extras(attrs: &Value, follows: Option<u64>) -> Vec<(String, Extra)> {
    let popularity = follows.filter(|n| *n > 0).map(|n| Extra::Popularity(Popularity { rank: None, members: Some(n as u32) }));
    let others: Vec<&str> = attrs["altTitles"].as_array().into_iter().flatten().filter_map(Value::as_object).flat_map(|o| o.values()).filter_map(Value::as_str).filter(|s| !s.is_empty()).take(3).collect();
    let facts = facts([("language", str_at(attrs, "originalLanguage").map(str::to_string)), ("also_known_as", Some(others.join("; ")).filter(|s| !s.is_empty()))]);
    [popularity, facts].into_iter().flatten().map(|e| ("mangadex".to_string(), e)).collect()
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (found, more) = list(f, t, &format!("title={}", encode(text)), "&order%5Brelevance%5D=desc", page, adult)?;
    Ok((exact_first(found, text), more))
}

/// What a list asks for: what to look for, and in which order.
fn query(t: MediaType, w: &Wanted) -> Option<(String, &'static str)> {
    if t != MediaType::Manga {
        return None;
    }
    match w {
        // Only those that people follow already: hundreds come in every day.
        Wanted::New(day) => Some((format!("createdAtSince={}T00%3A00%3A00", *day - Days::new(90)), "&order%5BfollowedCount%5D=desc")),
        Wanted::Chapters => Some(("hasAvailableChapters=true".into(), "&order%5BlatestUploadedChapter%5D=desc")),
        // `listed` first asks which ones they are.
        Wanted::Like(code) => (code.len() == 36 && code.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')).then(|| (code.clone(), "")),
        Wanted::Best | Wanted::Topic(_) | Wanted::Soon(_) => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    query(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (what, order) = query(t, w).ok_or(NetError::Refused)?;
    let Wanted::Like(_) = w else { return list(f, t, &what, order, page, adult) };
    let reply = get_json(f, &format!("{API}/manga/{what}/recommendation"))?;
    let mut alike: Vec<(f64, &str)> = vec![];
    for row in reply["data"].as_array().ok_or(NetError::Unreadable)? {
        let other = row["relationships"].as_array().into_iter().flatten().filter_map(|r| r["id"].as_str()).find(|id| *id != what);
        alike.extend(other.map(|id| (row["attributes"]["score"].as_f64().unwrap_or(0.0), id)));
    }
    alike.sort_by(|a, b| b.0.total_cmp(&a.0));
    if alike.is_empty() {
        return Ok((vec![], false));
    }
    let ids: Vec<String> = alike.iter().take(PAGE).map(|(_, id)| format!("ids%5B%5D={}", encode(id))).collect();
    let (mut found, _) = list(f, t, &ids.join("&"), "", 1, adult)?;
    found.sort_by_key(|f| alike.iter().position(|(_, id)| *id == f.code));
    Ok((found, false))
}

/// A page of manga, and whether there is another.
fn list(f: &dyn Fetch, t: MediaType, what: &str, order: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let extra = if adult { "&contentRating%5B%5D=erotica&contentRating%5B%5D=pornographic" } else { "" };
    let url = format!(
        "{API}/manga?{what}&limit={PAGE}&offset={}{order}&includes%5B%5D=cover_art&includes%5B%5D=author&contentRating%5B%5D=safe&contentRating%5B%5D=suggestive{extra}",
        offset(page, PAGE)
    );
    let reply = get_json(f, &url)?;
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    // MangaDex gives no more than the first 10,000.
    let more = reply["total"].as_u64().is_some_and(|n| n.min(10_000) > (offset(page, PAGE) + PAGE) as u64);
    let found = hits
        .iter()
        .filter_map(|hit| {
            let attrs = &hit["attributes"];
            let is_adult = matches!(attrs["contentRating"].as_str(), Some("erotica" | "pornographic"));
            (adult || !is_adult).then_some(())?;
            let authors: Vec<&str> = hit["relationships"].as_array().map(|r| r.iter().filter(|r| r["type"] == "author").filter_map(|r| str_at(&r["attributes"], "name")).collect()).unwrap_or_default();
            Some(Found {
                source: "mangadex".into(),
                code: hit["id"].as_str()?.to_string(),
                media_type: t,
                title: title_of(attrs)?,
                year: attrs["year"].as_i64().map(|y| y as i32),
                creator: authors.join(", "),
                thumb: cover(hit, 256),
                adult: is_adult,
                anime_like: false,
                topics: attrs["tags"].as_array().into_iter().flatten().filter_map(|g| str_at(&g["attributes"]["name"], "en")).map(str::to_string).collect(),
                on: None,
            })
        })
        .take(PAGE)
        .collect();
    Ok((found, more))
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let id = encode(code);
    let reply = get_json(f, &format!("{API}/manga/{id}?includes%5B%5D=cover_art&includes%5B%5D=author"))?;
    let manga = &reply["data"];
    if !manga["attributes"].is_object() {
        return Err(NetError::Unreadable);
    }
    let attrs = &manga["attributes"];
    let stats = get_json(f, &format!("{API}/statistics/manga/{id}"))?;
    // A chapter list that fails to load costs only `latest` and the volumes of a work still coming out.
    let aggregate = get_json(f, &format!("{API}/manga/{id}/aggregate")).unwrap_or_default();
    let latest = highest_chapter(&aggregate);
    // A list that lost its chapters to a licence may stop before the last volume.
    let volumes = number(str_at(attrs, "lastVolume")).and_then(|n| n.parse().ok()).max(highest_volume(&aggregate)).filter(|n| *n > 0);
    let release = match str_at(attrs, "status") {
        Some("ongoing" | "hiatus") => Some(Release::Running),
        Some("completed" | "cancelled") => Some(Release::Ended),
        _ => None,
    };
    let bayesian = stats["statistics"][code]["rating"]["bayesian"].as_f64();
    let raw = |lang| str_at(&attrs["description"], lang).unwrap_or_default().trim().to_string();
    let texts = [("en", false), ("pt-br", true)].map(|(lang, pt)| (tidy(&raw(lang)), pt));
    let synopsis_pt = better((&texts[0].0, false), (&texts[1].0, true));
    let [en, pt] = texts.map(|(text, _)| text);
    let (synopsis, other) = if synopsis_pt { (pt, en) } else { (en, pt) };
    let authors: Vec<&str> = manga["relationships"].as_array().map(|r| r.iter().filter(|r| r["type"] == "author").filter_map(|r| str_at(&r["attributes"], "name")).collect()).unwrap_or_default();
    let mut codes = Vec::new();
    if let Some(n) = number(str_at(&attrs["links"], "mal")) {
        codes.push(("myanimelist".to_string(), format!("manga/{n}")));
    }
    if let Some(n) = number(str_at(&attrs["links"], "kt")) {
        codes.push(("kitsu".to_string(), format!("manga/{n}")));
    }
    Ok(Details {
        source: "mangadex".into(),
        code: code.to_string(),
        media_type: t,
        title: title_of(attrs).unwrap_or_default(),
        original_title: original_of(attrs),
        year: attrs["year"].as_i64().map(|y| y as i32),
        creator: authors.join(", "),
        synopsis,
        synopsis_pt,
        older: vec![raw("en"), raw("pt-br"), other],
        article: None,
        lead: false,
        cover: cover(manga, 512),
        genres: attrs["tags"]
            .as_array()
            .map(|tags| tags.iter().filter(|g| matches!(g["attributes"]["group"].as_str(), Some("genre" | "theme"))).filter_map(|g| str_at(&g["attributes"]["name"], "en").map(str::to_string)).collect())
            .unwrap_or_default(),
        total: number(str_at(attrs, "lastChapter")).and_then(|n| n.parse().ok()),
        volumes,
        release,
        latest_from: latest.as_ref().map(|_| "mangadex".to_string()),
        latest,
        codes,
        ratings: bayesian.map(|v| rating("mangadex", v, 10, None, None)).into_iter().collect(),
        extras: extras(attrs, stats["statistics"][code]["follows"].as_u64()).into_iter().chain(credits(authors.iter().map(|n| ("Author", *n))).map(|e| ("mangadex".to_string(), e))).collect(),
        episodes: None,
    })
}

/// MangaDex answers no search by another Source's code, so it is asked for the title, and its answer counts only when it links to the same work of MyAnimeList or Kitsu.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let code = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.rsplit('/').next().unwrap_or(code));
    if let Some((_, own)) = codes.iter().find(|(s, _)| s == "mangadex") {
        return details(f, key, t, own).map(Some);
    }
    let (Some(title), mal, kitsu) = (codes.iter().find(|(s, _)| s == TITLE).map(|(_, title)| title), code("myanimelist"), code("kitsu")) else { return Ok(None) };
    if mal.or(kitsu).is_none() {
        return Ok(None);
    }
    let reply = get_json(f, &format!("{API}/manga?title={}&limit=10&order%5Brelevance%5D=desc", encode(title)))?;
    let same = |link: &str, code: Option<&str>, m: &Value| code.is_some() && str_at(&m["attributes"]["links"], link) == code;
    let hit = reply["data"].as_array().ok_or(NetError::Unreadable)?.iter().find(|m| same("mal", mal, m) || same("kt", kitsu, m));
    match hit.and_then(|m| m["id"].as_str()) {
        Some(id) => details(f, key, t, id).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Manga;
    use serde_json::json;

    const API: &str = "https://api.mangadex.org";
    const BASE: &str = "&limit=50&offset=0&order%5Brelevance%5D=desc&includes%5B%5D=cover_art&includes%5B%5D=author&contentRating%5B%5D=safe&contentRating%5B%5D=suggestive";
    const ADULT: &str = "&contentRating%5B%5D=erotica&contentRating%5B%5D=pornographic";
    const ONE_PIECE: &str = "a1c7c817-4e59-43b7-9365-09675a149a6f";

    fn search_url(text: &str, adult: bool) -> String {
        format!("{API}/manga?title={text}{BASE}{}", if adult { ADULT } else { "" })
    }

    fn manga_url(id: &str) -> String {
        format!("{API}/manga/{id}?includes%5B%5D=cover_art&includes%5B%5D=author")
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn mangadex_search_builds_the_cover_address_and_names_the_authors() {
        let rec = Recorded::new(&[(&search_url("one%20piece", false), 200, Some("mangadex-search-one-piece.json")), (&search_url("x", false), 200, Some("mangadex-search-hand.json"))]);
        let found = search(&rec, None, Manga, "one piece", false).unwrap();
        assert_eq!(found.len(), 3);
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.media_type), ("mangadex", ONE_PIECE, "One Piece", Some(1997), Manga));
        assert!(f.creator.contains("Oda") || f.creator.contains("ODA"), "{}", f.creator);
        let thumb = f.thumb.as_deref().unwrap();
        assert!(thumb.starts_with(&format!("https://uploads.mangadex.org/covers/{ONE_PIECE}/")) && thumb.ends_with(".256.jpg"), "{thumb}");
        // title: English alternative, else the first title; two authors are joined
        let hand = search(&rec, None, Manga, "x", false).unwrap();
        assert_eq!((hand[0].title.as_str(), hand[0].thumb.clone()), ("English Alt Example", None));
        assert_eq!((hand[1].title.as_str(), hand[1].creator.as_str()), ("Nihongo Only", "Author One, Author Two"));
    }

    fn aggregate_url(id: &str) -> String {
        format!("{API}/manga/{id}/aggregate")
    }

    #[test]
    fn mangadex_details_prefer_the_portuguese_description() {
        let id = "00000000-0000-0000-0000-000000000002";
        let rec = Recorded::new(&[
            (&manga_url(ONE_PIECE), 200, Some("mangadex-manga-one-piece.json")),
            (&format!("{API}/statistics/manga/{ONE_PIECE}"), 200, Some("mangadex-stats-one-piece.json")),
            (&aggregate_url(ONE_PIECE), 500, None),
            (&manga_url(id), 200, Some("mangadex-manga-hand.json")),
            (&format!("{API}/statistics/manga/{id}"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url(id), 200, Some("mangadex-aggregate-hand.json")),
        ]);
        let d = details(&rec, None, Manga, ONE_PIECE).unwrap();
        assert!(d.synopsis_pt && !d.synopsis.is_empty());
        assert_eq!((d.title.as_str(), d.year, d.total), ("One Piece", Some(1997), None));
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].out_of, d.ratings[0].shown.as_str()), ("mangadex", 10, "9.6/10"));
        assert!(d.cover.as_deref().unwrap().ends_with(".512.jpg") && d.cover.as_deref().unwrap().contains(ONE_PIECE));
        assert!(!d.genres.is_empty());
        let h = details(&rec, None, Manga, id).unwrap();
        assert_eq!((h.synopsis.as_str(), h.synopsis_pt, h.total, h.genres.clone()), ("English text.", false, Some(12), vec!["Action".to_string(), "School Life".to_string()]));
        assert!(h.ratings.is_empty());
    }

    #[test]
    fn mangadex_reads_mal_and_kitsu_codes_from_links() {
        let id = "00000000-0000-0000-0000-000000000002";
        let rec = Recorded::new(&[
            (&manga_url(ONE_PIECE), 200, Some("mangadex-manga-one-piece.json")),
            (&format!("{API}/statistics/manga/{ONE_PIECE}"), 200, Some("mangadex-stats-one-piece.json")),
            (&aggregate_url(ONE_PIECE), 500, None),
            (&manga_url(id), 200, Some("mangadex-manga-hand.json")),
            (&format!("{API}/statistics/manga/{id}"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url(id), 200, Some("mangadex-aggregate-hand.json")),
        ]);
        // the recorded kt is a slug, so only the myanimelist code comes through
        assert_eq!(details(&rec, None, Manga, ONE_PIECE).unwrap().codes, vec![("myanimelist".to_string(), "manga/13".to_string())]);
        assert_eq!(details(&rec, None, Manga, id).unwrap().codes, vec![("myanimelist".to_string(), "manga/55".to_string()), ("kitsu".to_string(), "manga/123".to_string())]);
    }

    #[test]
    fn mangadex_reads_status_and_the_highest_chapter_of_the_aggregate() {
        let hand = "00000000-0000-0000-0000-000000000002";
        let rec = Recorded::new(&[
            (&manga_url(ONE_PIECE), 200, Some("mangadex-manga-one-piece.json")),
            (&format!("{API}/statistics/manga/{ONE_PIECE}"), 200, Some("mangadex-stats-one-piece.json")),
            (&aggregate_url(ONE_PIECE), 500, None),
            (&manga_url(hand), 200, Some("mangadex-manga-hand.json")),
            (&format!("{API}/statistics/manga/{hand}"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url(hand), 200, Some("mangadex-aggregate-hand.json")),
            (&manga_url("hiatus"), 200, Some("mangadex-manga-hiatus.json")),
            (&format!("{API}/statistics/manga/hiatus"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url("hiatus"), 200, Some("not-json-example.html")),
            (&manga_url("cancelled"), 200, Some("mangadex-manga-cancelled.json")),
            (&format!("{API}/statistics/manga/cancelled"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url("cancelled"), 500, None),
        ]);
        let read = |c: &str| details(&rec, None, Manga, c).unwrap();
        // "12", "12.5" and "100" are listed, and "extra" is no number; the highest number wins, written as the Source wrote it.
        let h = read(hand);
        assert_eq!((h.release, h.latest.as_deref(), h.latest_from.as_deref(), h.total), (Some(Release::Ended), Some("100"), Some("mangadex"), Some(12)));
        // A failed aggregate leaves `latest` empty and the details whole.
        let op = read(ONE_PIECE);
        assert_eq!((op.release, op.latest, op.latest_from, op.title.as_str()), (Some(Release::Running), None, None, "One Piece"));
        assert_eq!(read("hiatus").release, Some(Release::Running));
        assert_eq!(read("hiatus").latest, None);
        assert_eq!(read("cancelled").release, Some(Release::Ended));
    }

    #[test]
    fn mangadex_reads_follows_as_popularity() {
        let hand = "00000000-0000-0000-0000-000000000002";
        let rec = Recorded::new(&[
            (&manga_url(ONE_PIECE), 200, Some("mangadex-manga-one-piece.json")),
            (&format!("{API}/statistics/manga/{ONE_PIECE}"), 200, Some("mangadex-stats-one-piece.json")),
            (&aggregate_url(ONE_PIECE), 500, None),
            (&manga_url(hand), 200, Some("mangadex-manga-hand.json")),
            (&format!("{API}/statistics/manga/{hand}"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url(hand), 200, Some("mangadex-aggregate-hand.json")),
        ]);
        let op = details(&rec, None, Manga, ONE_PIECE).unwrap();
        assert_eq!(op.extras[0], ("mangadex".to_string(), Extra::Popularity(Popularity { rank: None, members: Some(142766) })));
        assert!(matches!(&op.extras.last().unwrap().1, Extra::Crew(all) if all[0].name.starts_with("Oda Eiichirou") && all[0].role == "Author"), "{:?}", op.extras);
        // No statistics for the hand work, and 0 follows is none.
        assert!(details(&rec, None, Manga, hand).unwrap().extras.iter().all(|(_, e)| e.kind() != "popularity"));
        assert!(extras(&json!({}), Some(0)).is_empty());
    }

    #[test]
    fn the_highest_chapter_is_a_number_not_the_last_text() {
        let agg = |s: &str| highest_chapter(&serde_json::from_str(s).unwrap());
        assert_eq!(agg(r#"{"volumes":{"2":{"chapters":{"9":{"chapter":"9"},"10":{"chapter":"10"}}},"1":{"chapters":{"2":{"chapter":"2"}}}}}"#).as_deref(), Some("10"));
        // An empty aggregate is an array, and a chapter list may be one too.
        assert_eq!(agg(r#"{"volumes":[]}"#), None);
        assert_eq!(agg(r#"{"volumes":{"1":{"chapters":[{"chapter":"3"},{"chapter":"3.5"}]}}}"#).as_deref(), Some("3.5"));
    }

    #[test]
    fn a_work_of_another_source_is_found_by_its_title_only_with_the_same_code() {
        let id = "00000000-0000-0000-0000-000000000002";
        let title = format!("{API}/manga?title=The%20Work&limit=10&order%5Brelevance%5D=desc");
        let rec = Recorded::new(&[
            (&title, 200, Some("mangadex-title-hand.json")),
            (&manga_url(id), 200, Some("mangadex-manga-hand.json")),
            (&format!("{API}/statistics/manga/{id}"), 200, Some("mangadex-stats-hand.json")),
            (&aggregate_url(id), 200, Some("mangadex-aggregate-hand.json")),
        ]);
        let codes = |list: &[(&str, &str)]| list.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect::<Vec<_>>();
        let find = |list: &[(&str, &str)]| lookup(&rec, None, Manga, &codes(list)).unwrap().map(|d| (d.code, d.volumes, d.latest));
        let found = Some((id.to_string(), Some(3), Some("100".to_string())));
        assert_eq!(find(&[("myanimelist", "manga/55"), (TITLE, "The Work")]), found);
        assert_eq!(find(&[("kitsu", "manga/123"), (TITLE, "The Work")]), found);
        assert_eq!(find(&[("mangadex", id)]), found, "its own code needs no search");
        assert_eq!(find(&[("myanimelist", "manga/7"), (TITLE, "The Work")]), None, "another work of the same name");
        assert_eq!(find(&[(TITLE, "The Work")]), None);
    }

    #[test]
    fn the_volumes_are_the_last_one_named_or_listed() {
        let agg = |s: &str| highest_volume(&serde_json::from_str(s).unwrap());
        assert_eq!(agg(r#"{"volumes":{"none":{"volume":"none"},"9":{"volume":"9"},"10":{"volume":"10"}}}"#), Some(10));
        assert_eq!(agg(r#"{"volumes":[]}"#), None);
    }

    #[test]
    fn adult_works_are_dropped_unless_the_person_shows_them() {
        let rec = Recorded::new(&[(&search_url("x", false), 200, Some("mangadex-search-hand.json")), (&search_url("x", true), 200, Some("mangadex-search-hand.json"))]);
        let shown = |adult| search(&rec, None, Manga, "x", adult).unwrap().into_iter().map(|f| (f.title, f.adult)).collect::<Vec<_>>();
        assert_eq!(shown(false).len(), 2);
        let all = shown(true);
        assert_eq!(all.len(), 3);
        assert_eq!(all[2], ("Erotica Example".to_string(), true));
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&search_url("x", false), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Manga, "x", false).unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn what_is_alike_comes_in_the_order_of_the_first_answer_and_the_other_lists_in_theirs() {
        const OF: &str = "801513ba-a712-498c-8f57-cae55b38cc92";
        const TAIL: &str = "&includes%5B%5D=cover_art&includes%5B%5D=author&contentRating%5B%5D=safe&contentRating%5B%5D=suggestive";
        let alike = format!("{API}/manga?ids%5B%5D=0164b90d-860e-45b0-876c-0ba89bb29200&ids%5B%5D=14846783-dc71-4b23-90ae-d442c7f3dcb8&limit=50&offset=0{TAIL}");
        let rec = Recorded::new(&[(&format!("{API}/manga/{OF}/recommendation"), 200, Some("mangadex-recommendation.json")), (&alike, 200, Some("mangadex-alike.json"))]);
        let (found, more) = listed(&rec, None, Manga, &Wanted::Like(OF.into()), 1, false).unwrap();
        assert_eq!((found.iter().map(|f| f.code.as_str()).collect::<Vec<_>>(), more), (vec!["0164b90d-860e-45b0-876c-0ba89bb29200", "14846783-dc71-4b23-90ae-d442c7f3dcb8"], false));
        assert!(!found[0].topics.is_empty());
        let day = "2026-12-22".parse().unwrap();
        for (wanted, asks) in [(Wanted::New(day), "createdAtSince=2026-09-23T00%3A00%3A00&limit=50&offset=50&order%5BfollowedCount%5D=desc"), (Wanted::Chapters, "hasAvailableChapters=true&limit=50&offset=50&order%5BlatestUploadedChapter%5D=desc")] {
            let rec = Recorded::new(&[(&format!("{API}/manga?{asks}{TAIL}"), 200, Some("mangadex-alike.json"))]);
            assert_eq!(listed(&rec, None, Manga, &wanted, 2, false).unwrap().0.len(), 2, "{wanted:?}");
        }
        assert!(!gives(Manga, &Wanted::Like("../account/me".into())) && !gives(Manga, &Wanted::Best));
    }
}
