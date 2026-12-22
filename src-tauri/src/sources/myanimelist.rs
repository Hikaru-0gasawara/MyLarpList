//! MyAnimeList: anime and manga, with the person's client id.
use serde_json::Value;

use super::text::{encode, facts, get_json_with, minutes, offset, pretty, rating, schedule, year_of, PAGE};
use crate::found::{Details, Extra, Found, Popularity, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.myanimelist.net/v2";
/// The `fields` a search and a popular list ask for.
const FOUND_FIELDS: &str = "id,title,main_picture,alternative_titles,start_date,media_type,nsfw";
/// The `fields` a work's details ask for.
pub(crate) const DETAILS_FIELDS: &str = "id,title,main_picture,alternative_titles,start_date,synopsis,mean,num_scoring_users,genres,media_type,num_episodes,studios,num_chapters,status,authors{first_name,last_name},popularity,num_list_users,source,end_date,broadcast,average_episode_duration,rating";

fn kind(t: MediaType) -> &'static str {
    if t == MediaType::Manga { "manga" } else { "anime" }
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty())
}

fn get(f: &dyn Fetch, key: Option<&str>, path: &str) -> Result<Value, NetError> {
    let key = key.ok_or(NetError::Refused)?;
    get_json_with(f, &format!("{API}/{path}"), &[("X-MAL-CLIENT-ID", key)])
}

/// The English title when there is one, else the one it is listed under.
fn title_of(n: &Value) -> Option<String> {
    str_at(&n["alternative_titles"], "en").or_else(|| str_at(n, "title")).map(str::to_string)
}

pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    key.ok_or(NetError::Refused)?;
    // MyAnimeList answers 400 to a shorter `q`, so it is not asked.
    if text.trim().chars().count() < 3 {
        return Err(NetError::Said("MyAnimeList needs at least 3 letters to search."));
    }
    found_in(&get(f, key, &format!("{}?q={}&limit={PAGE}&offset={}&nsfw={adult}&fields={FOUND_FIELDS}", kind(t), encode(text.trim()), offset(page, PAGE)))?, t, adult)
}

/// The works most people have in their lists, best known first.
pub fn popular(f: &dyn Fetch, key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get(f, key, &format!("{}/ranking?ranking_type=bypopularity&limit={PAGE}&offset={}&nsfw={adult}&fields={FOUND_FIELDS}", kind(t), offset(page, PAGE)))?, t, adult)
}

/// The works of a reply to `search` or `popular`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let k = kind(t);
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["paging"]["next"].is_string();
    let found = hits
        .iter()
        .filter_map(|hit| {
            let n = &hit["node"];
            if t == MediaType::Manga && matches!(str_at(n, "media_type"), Some("light_novel" | "novel")) {
                return None;
            }
            let is_adult = n["nsfw"] == "black";
            (adult || !is_adult).then_some(())?;
            Some(Found {
                source: "myanimelist".into(),
                code: format!("{k}/{}", n["id"].as_u64()?),
                media_type: t,
                title: title_of(n)?,
                year: str_at(n, "start_date").and_then(year_of),
                creator: String::new(),
                thumb: str_at(&n["main_picture"], "medium").map(str::to_string),
                adult: is_adult,
                anime_like: false,
            })
        })
        .take(PAGE)
        .collect();
    Ok((found, more))
}

/// The sections of the work's page: the popularity and the facts. One with nothing in it is left out.
fn extras(d: &Value, ended: bool) -> Vec<(String, Extra)> {
    // A position or a count of 0 is none. `rank` is the position by score, so the position is `popularity`.
    let count = |key: &str| d[key].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    let popularity = Popularity { rank: count("popularity"), members: count("num_list_users") };
    let popularity = (popularity.rank.is_some() || popularity.members.is_some()).then_some(Extra::Popularity(popularity));
    let text = |key: &str| str_at(d, key).map(str::to_string);
    let (broadcast, titles) = (&d["broadcast"], &d["alternative_titles"]);
    let synonyms = titles["synonyms"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.is_empty());
    let others: Vec<&str> = str_at(titles, "ja").into_iter().chain(synonyms).take(3).collect();
    let facts = facts([
        ("format", str_at(d, "media_type").filter(|m| *m != "unknown").map(pretty)),
        ("schedule", schedule(&[str_at(broadcast, "day_of_the_week").unwrap_or_default()], str_at(broadcast, "start_time").unwrap_or_default(), Some("JST"))),
        ("runtime", minutes(d["average_episode_duration"].as_u64().map(|seconds| seconds / 60))),
        ("start", text("start_date")),
        // A work still coming out may already say when it is planned to end.
        ("end", text("end_date").filter(|_| ended)),
        ("based_on", str_at(d, "source").filter(|s| *s != "unknown").map(pretty)),
        ("age_rating", str_at(d, "rating").map(|r| r.to_uppercase().replace('_', "-"))),
        ("also_known_as", Some(others.join("; ")).filter(|s| !s.is_empty())),
    ]);
    [popularity, facts].into_iter().flatten().map(|e| ("myanimelist".to_string(), e)).collect()
}

pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let k = kind(t);
    let id = code.rsplit('/').next().unwrap_or(code);
    let d = get(f, key, &format!("{k}/{}?fields={DETAILS_FIELDS}", encode(id)))?;
    if !d.is_object() {
        return Err(NetError::Unreadable);
    }
    let names = |list: &Value, name: &dyn Fn(&Value) -> String| -> Vec<String> {
        list.as_array().map(|l| l.iter().map(name).filter(|n| !n.is_empty()).collect()).unwrap_or_default()
    };
    let mut creators = names(&d["studios"], &|s| str_at(s, "name").unwrap_or_default().to_string());
    if creators.is_empty() {
        creators = names(&d["authors"], &|a| format!("{} {}", str_at(&a["node"], "first_name").unwrap_or_default(), str_at(&a["node"], "last_name").unwrap_or_default()).trim().to_string());
    }
    let release = match str_at(&d, "status") {
        Some("currently_airing" | "currently_publishing" | "on_hiatus") => Some(Release::Running),
        Some("finished_airing" | "finished" | "discontinued") => Some(Release::Ended),
        Some("not_yet_aired" | "not_yet_published") => Some(Release::Upcoming),
        _ => None,
    };
    let votes = d["num_scoring_users"].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    Ok(Details {
        source: "myanimelist".into(),
        code: code.to_string(),
        media_type: t,
        title: title_of(&d).unwrap_or_default(),
        original_title: str_at(&d, "title").map(str::to_string),
        year: str_at(&d, "start_date").and_then(year_of),
        creator: creators.join(", "),
        synopsis: str_at(&d, "synopsis").unwrap_or_default().replace("[Written by MAL Rewrite]", "").trim().to_string(),
        synopsis_pt: false,
        cover: str_at(&d["main_picture"], "large").or_else(|| str_at(&d["main_picture"], "medium")).map(str::to_string),
        genres: d["genres"].as_array().map(|g| g.iter().filter_map(|x| str_at(x, "name").map(str::to_string)).collect()).unwrap_or_default(),
        // The count of a running work is a guess, so it is a total only once the work is over.
        total: d["num_episodes"].as_u64().or_else(|| d["num_chapters"].as_u64()).filter(|n| *n > 0 && release == Some(Release::Ended)).map(|n| n as u32),
        release,
        latest: None,
        latest_from: None,
        codes: vec![],
        ratings: d["mean"].as_f64().filter(|v| *v > 0.0).map(|v| rating("myanimelist", v, 10, votes, None)).into_iter().collect(),
        extras: extras(&d, release == Some(Release::Ended)),
        episodes: None,
    })
}

/// By the `myanimelist` code of the work's kind, like `anime/21`: Kitsu keeps a manga's code on an anime too.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let kind = format!("{}/", kind(t));
    let Some((_, code)) = codes.iter().find(|(source, code)| source == "myanimelist" && code.starts_with(&kind)) else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::{Anime, Manga};
    use serde_json::json;

    const FIELDS: &str = "fields=id,title,main_picture,alternative_titles,start_date,media_type,nsfw";
    const KEY: &str = "mal-test-client-id";

    fn url(kind: &str, q: &str, adult: bool) -> String {
        format!("{API}/{kind}?q={q}&limit=50&offset=0&nsfw={adult}&{FIELDS}")
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn mal_title_is_english_when_there_is_one() {
        let rec = Recorded::new(&[(&url("anime", "one%20piece", true), 200, Some("myanimelist-search-anime.json"))]);
        let found = search(&rec, Some(KEY), Anime, "one piece", true).unwrap();
        assert_eq!(found.len(), 4);
        assert_eq!((found[0].code.as_str(), found[0].title.as_str(), found[0].year), ("anime/21", "One Piece", Some(1999)));
        // The English title wins over `title`; an empty one falls back to it.
        assert_eq!(found[3].title, "Attack on Example");
        assert_eq!(found[0].thumb.as_deref(), Some("https://api-cdn.myanimelist.net/images/anime/1244/138851.jpg"));
        assert_eq!((found[1].title.as_str(), found[1].year), ("Nihon Dake", Some(2004)));
        assert!(found[2].adult);
        // Adult works are dropped unless asked for.
        let rec = Recorded::new(&[(&url("anime", "one%20piece", false), 200, Some("myanimelist-search-anime.json"))]);
        assert_eq!(search(&rec, Some(KEY), Anime, "one piece", false).unwrap().len(), 3);
        let d = details_rec();
        let a = details(&d, Some(KEY), Anime, "anime/21").unwrap();
        assert_eq!((a.title.as_str(), a.original_title.as_deref(), a.creator.as_str(), a.total), ("One Piece", Some("One Piece"), "Toei Animation", None));
        assert_eq!((a.ratings[0].origin.as_str(), a.ratings[0].shown.as_str(), a.ratings[0].votes), ("myanimelist", "8.7/10", Some(1200000)));
        let m = details(&d, Some(KEY), Manga, "manga/13").unwrap();
        assert_eq!((m.creator.as_str(), m.total, m.synopsis.as_str()), ("Eiichiro Oda", Some(1100), "Monkey D. Luffy sails."));
        assert_eq!(m.cover.as_deref(), Some("https://api-cdn.myanimelist.net/images/manga/2/253146.jpg"));
    }

    fn details_rec() -> Recorded {
        let f = format!("fields={DETAILS_FIELDS}");
        Recorded::new(&[(&format!("{API}/anime/21?{f}"), 200, Some("myanimelist-anime.json")), (&format!("{API}/manga/13?{f}"), 200, Some("myanimelist-manga.json"))])
    }

    #[test]
    fn a_kitsu_anime_is_filled_only_by_a_myanimelist_code_of_its_kind() {
        // Kitsu keeps MyAnimeList's anime and manga mappings both, in its own order.
        let codes = |c: &[(&str, &str)]| c.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect::<Vec<_>>();
        let both = codes(&[("kitsu", "anime/12"), ("myanimelist", "manga/13"), ("myanimelist", "anime/21")]);
        assert_eq!(lookup(&details_rec(), Some(KEY), Anime, &both).unwrap().unwrap().code, "anime/21");
        let none = Recorded::new(&[]); // panics on any call
        assert_eq!(lookup(&none, Some(KEY), Anime, &codes(&[("kitsu", "anime/12"), ("myanimelist", "manga/13")])).unwrap(), None);
    }

    #[test]
    fn myanimelist_reads_status_and_gives_a_total_only_when_finished() {
        let f = format!("fields={DETAILS_FIELDS}");
        let rec = Recorded::new(&[
            (&format!("{API}/anime/22?{f}"), 200, Some("myanimelist-anime-airing.json")),
            (&format!("{API}/anime/23?{f}"), 200, Some("myanimelist-anime-finished.json")),
            (&format!("{API}/anime/24?{f}"), 200, Some("myanimelist-anime-upcoming.json")),
            (&format!("{API}/manga/14?{f}"), 200, Some("myanimelist-manga-hiatus.json")),
            (&format!("{API}/manga/15?{f}"), 200, Some("myanimelist-manga-discontinued.json")),
            (&format!("{API}/manga/13?{f}"), 200, Some("myanimelist-manga.json")),
        ]);
        let read = |t, c: &str| details(&rec, Some(KEY), t, c).unwrap();
        // Twenty-four episodes are listed, but the work is still airing.
        let airing = read(Anime, "anime/22");
        assert_eq!((airing.release, airing.total), (Some(Release::Running), None));
        // It says when it is planned to end, but it is still airing.
        assert_eq!(facts_of(&airing.extras), ["format: TV"]);
        let finished = read(Anime, "anime/23");
        assert_eq!((finished.release, finished.total), (Some(Release::Ended), Some(12)));
        assert_eq!(read(Anime, "anime/24").release, Some(Release::Upcoming));
        let hiatus = read(Manga, "manga/14");
        assert_eq!((hiatus.release, hiatus.total), (Some(Release::Running), None));
        let dropped = read(Manga, "manga/15");
        assert_eq!((dropped.release, dropped.total), (Some(Release::Ended), Some(30)));
        let done = read(Manga, "manga/13");
        assert_eq!((done.release, done.total, done.latest, done.latest_from), (Some(Release::Ended), Some(1100), None, None));
    }

    #[test]
    fn mal_pictures_pass_the_image_host_check() {
        let rec = Recorded::new(&[(&url("anime", "one%20piece", true), 200, Some("myanimelist-search-anime.json"))]);
        let thumb = search(&rec, Some(KEY), Anime, "one piece", true).unwrap().remove(0).thumb.unwrap();
        let other = thumb.replace("api-cdn", "cdn");
        let image = Recorded::new(&[(&thumb, 200, Some("image-example.png")), (&other, 200, Some("image-example.png"))]);
        assert!(crate::net::fetch_image(&image, "myanimelist", &thumb).is_ok());
        assert!(crate::net::fetch_image(&image, "myanimelist", &other).is_ok());
    }

    #[test]
    fn mal_synopsis_loses_the_rewrite_note() {
        let a = details(&details_rec(), Some(KEY), Anime, "anime/21").unwrap();
        assert_eq!(a.synopsis, "Gol D. Roger was known as the Pirate King.");
    }

    #[test]
    fn mal_drops_light_novels_from_manga() {
        let rec = Recorded::new(&[(&url("manga", "one%20piece", true), 200, Some("myanimelist-search-manga.json"))]);
        let found = search(&rec, Some(KEY), Manga, "one piece", true).unwrap();
        assert_eq!(found.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), vec!["One Piece"]);
    }

    #[test]
    fn mal_popular_reads_works_as_a_search_does() {
        let url = |kind: &str, offset: u32, adult: bool| format!("{API}/{kind}/ranking?ranking_type=bypopularity&limit=50&offset={offset}&nsfw={adult}&{FIELDS}");
        let rec = Recorded::new(&[
            (&url("anime", 0, true), 200, Some("myanimelist-search-anime.json")),
            (&url("anime", 0, false), 200, Some("myanimelist-search-anime.json")),
            (&url("anime", 50, false), 200, Some("search-more-hand.json")),
            (&url("manga", 0, true), 200, Some("myanimelist-search-manga.json")),
        ]);
        let popular = |t, page, adult| popular(&rec, Some(KEY), t, page, adult).unwrap();
        let (found, more) = popular(Anime, 1, true);
        assert_eq!((found[0].code.as_str(), found[0].title.as_str(), found[0].year, found.len(), more), ("anime/21", "One Piece", Some(1999), 4, false));
        assert_eq!(popular(Anime, 1, false).0.len(), 3, "adult works only when asked");
        assert!(popular(Anime, 2, false).1);
        assert_eq!(popular(Manga, 1, true).0.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["One Piece"], "light novels are not manga");
    }

    #[test]
    fn mal_refuses_a_short_search_without_asking() {
        let none = Recorded::new(&[]); // panics on any call
        assert_eq!(search(&none, Some(KEY), Anime, " ab ", false).unwrap_err().to_string(), "MyAnimeList needs at least 3 letters to search.");
    }

    #[test]
    fn mal_lookup_uses_its_own_code() {
        assert!(lookup(&details_rec(), Some(KEY), Anime, &[("myanimelist".into(), "anime/21".into())]).unwrap().is_some());
        assert!(lookup(&details_rec(), Some(KEY), Anime, &[("imdb".into(), "tt1".into())]).unwrap().is_none());
    }

    #[test]
    fn myanimelist_anime_reads_popularity_and_facts() {
        let a = details(&details_rec(), Some(KEY), Anime, "anime/21").unwrap();
        assert!(a.extras.iter().all(|(s, _)| s == "myanimelist"));
        assert_eq!(a.extras[0].1, Extra::Popularity(Popularity { rank: Some(1284), members: Some(241530) }));
        // `average_episode_duration` is 1440 seconds.
        assert_eq!(
            facts_of(&a.extras),
            ["format: TV", "schedule: Sundays at 00:30 (JST)", "runtime: 24 min", "start: 1999-10-20", "end: 2026-11-29", "based_on: Light novel", "age_rating: PG-13", "also_known_as: ワンピース; OP Example"]
        );
        // MyAnimeList's "unknown" is no format, and no source either.
        assert!(extras(&json!({ "media_type": "unknown" }), false).is_empty());
        assert!(extras(&json!({ "source": "unknown" }), false).is_empty());
    }

    #[test]
    fn myanimelist_gives_three_other_titles_at_most_as_mangadex_does() {
        let titles = json!({ "alternative_titles": { "ja": "ワンピース", "synonyms": ["One Example", "Two Example", "Three Example"] } });
        assert_eq!(facts_of(&extras(&titles, false)), ["also_known_as: ワンピース; One Example; Two Example"]);
    }

    #[test]
    fn myanimelist_manga_reads_format_dates_and_other_titles() {
        let m = details(&details_rec(), Some(KEY), Manga, "manga/13").unwrap();
        // The empty synonym is left out.
        assert_eq!(facts_of(&m.extras), ["format: Manga", "start: 1997-07-22", "end: 2026-11-30", "also_known_as: ワンピース; Wan Pisu Example"]);
    }

    #[test]
    fn a_myanimelist_work_without_rank_or_members_has_no_popularity() {
        let m = details(&details_rec(), Some(KEY), Manga, "manga/13").unwrap();
        assert!(m.extras.iter().all(|(_, e)| e.kind() != "popularity"));
        // A rank or a count of 0 is none.
        assert!(extras(&json!({ "popularity": 0, "num_list_users": 0 }), true).is_empty());
        assert_eq!(extras(&json!({ "popularity": 0, "num_list_users": 7 }), true), [("myanimelist".to_string(), Extra::Popularity(Popularity { rank: None, members: Some(7) }))]);
    }
}
