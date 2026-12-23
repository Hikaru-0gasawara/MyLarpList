//! MyAnimeList: anime and manga, with the person's client id.
use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};
use serde_json::{json, Value};

use super::dated::{Asking, Out, Span};
use super::lists::{is_number, next_season, whole_day, Wanted};
use super::text::{encode, facts, get_json_with, minutes, offset, pretty, rating, schedule, take, weekly, year_of, PAGE};
use crate::found::{Details, Extra, Found, Popularity, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.myanimelist.net/v2";
/// The `fields` a search and a popular list ask for.
const FOUND_FIELDS: &str = "id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres";
/// The `fields` a work's details ask for.
pub(crate) const DETAILS_FIELDS: &str = "id,title,main_picture,alternative_titles,start_date,synopsis,mean,num_scoring_users,genres,media_type,num_episodes,studios,num_chapters,num_volumes,status,authors{first_name,last_name},popularity,num_list_users,source,end_date,broadcast,average_episode_duration,rating";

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

/// The address of a list, without its page. What it takes for alike comes with the work itself, in one page.
fn path(t: MediaType, w: &Wanted) -> Option<String> {
    if !matches!(t, MediaType::Anime | MediaType::Manga) {
        return None;
    }
    let (k, anime) = (kind(t), t == MediaType::Anime);
    let season = |(year, season): (i32, &str)| anime.then(|| format!("anime/season/{year}/{season}?sort=anime_num_list_users&fields={FOUND_FIELDS}"));
    match w {
        // Among the manga this leaves the novels out.
        Wanted::Best => Some(format!("{k}/ranking?ranking_type={}&fields={FOUND_FIELDS}", if anime { "all" } else { "manga" })),
        Wanted::Like(code) => code.strip_prefix(k)?.strip_prefix('/').filter(|id| is_number(id)).map(|id| format!("{k}/{id}?fields=recommendations%7B{FOUND_FIELDS}%7D")),
        Wanted::New(day) => season(super::lists::season(*day)),
        Wanted::Soon(day) => season(next_season(*day)),
        Wanted::Topic(_) | Wanted::Chapters => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    path(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let path = path(t, w).ok_or(NetError::Refused)?;
    if let Wanted::Like(_) = w {
        let mut work = get(f, key, &path)?;
        return found_in(&json!({ "data": take(&mut work, "recommendations") }), t, adult);
    }
    found_in(&get(f, key, &format!("{path}&limit={PAGE}&offset={}&nsfw={adult}", offset(page, PAGE)))?, t, adult)
}

/// The anime of a season, the best known first. Of the one that is on now, those that began before it and are still on the air too.
pub fn season(f: &dyn Fetch, key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    const MORE: &str = "end_date,broadcast,num_episodes,status,start_season";
    let Span::Season(first) = a.span else { return Err(NetError::Refused) };
    let (year, name) = super::lists::season(first);
    let mut lists = vec![format!("anime/season/{year}/{name}?sort=anime_num_list_users&fields={FOUND_FIELDS},{MORE}&limit=500&nsfw={}", a.adult)];
    if a.span.days(a.today).0 <= a.today && a.today <= a.span.days(a.today).1 {
        lists.push(format!("anime/ranking?ranking_type=airing&fields={FOUND_FIELDS},{MORE}&limit=100&nsfw={}", a.adult));
    }
    let mut out: Vec<Out> = vec![];
    for path in lists {
        let reply = get(f, key, &path)?;
        for hit in reply["data"].as_array().ok_or(NetError::Unreadable)? {
            let n = &hit["node"];
            // A clip of a song and an ad are no anime to follow.
            let Some(kind) = str_at(n, "media_type").filter(|k| !matches!(*k, "music" | "cm" | "pv")) else { continue };
            let Some(found) = one(n, t, a.adult).filter(|f| !out.iter().any(|o| o.found.code == f.code)) else { continue };
            let here = n["start_season"]["year"] == year && n["start_season"]["season"] == name;
            let [(_, airs), (_, until)] = on_air(n, str_at(n, "status") == Some("finished_airing"));
            // Only what comes by the week goes on from one season to the next.
            if here || airs.is_some() {
                out.push(Out { airs, until, ..Out::new(found, if here { kind } else { "continuing" }) });
            }
        }
    }
    Ok(out)
}

/// The works of a reply to `search`, `popular` or `listed`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["paging"]["next"].is_string();
    let found = hits
        .iter()
        .filter_map(|hit| one(&hit["node"], t, adult))
        .take(PAGE)
        .collect();
    Ok((found, more))
}

fn one(n: &Value, t: MediaType, adult: bool) -> Option<Found> {
    if t == MediaType::Manga && matches!(str_at(n, "media_type"), Some("light_novel" | "novel")) {
        return None;
    }
    let is_adult = n["nsfw"] == "black";
    (adult || !is_adult).then_some(())?;
    Some(Found {
        source: "myanimelist".into(),
        code: format!("{}/{}", kind(t), n["id"].as_u64()?),
        media_type: t,
        title: title_of(n)?,
        year: str_at(n, "start_date").and_then(year_of),
        creator: String::new(),
        thumb: str_at(&n["main_picture"], "medium").map(str::to_string),
        adult: is_adult,
        anime_like: false,
        topics: n["genres"].as_array().into_iter().flatten().filter_map(|g| str_at(g, "name")).map(str::to_string).collect(),
        on: whole_day(&n["start_date"]),
    })
}

/// The day of the week of an anime that did not end, as facts.
fn on_air(d: &Value, ended: bool) -> [(&'static str, Option<String>); 2] {
    let (broadcast, count) = (&d["broadcast"], d["num_episodes"].as_u64().filter(|n| *n > 0));
    let start = str_at(d, "start_date").and_then(|d| d.parse::<NaiveDate>().ok());
    let hour = str_at(broadcast, "start_time").filter(|h| NaiveTime::parse_from_str(h, "%H:%M").is_ok()).map(|h| format!("T{h}")).unwrap_or_default();
    // The first broadcast day from the start on. Without one, the start says the weekday only of what has an end or a count: something on the air for years has moved since.
    let known = str_at(d, "end_date").is_some() || count.is_some();
    let weekday = str_at(broadcast, "day_of_the_week").and_then(|d| d.parse::<Weekday>().ok());
    let first = start.and_then(|start| weekday.and_then(|day| start.iter_days().take(7).find(|d| d.weekday() == day)).or(known.then_some(start)));
    weekly(str_at(d, "media_type"), first.filter(|_| !ended).map(|on| format!("{on}{hour}")), first, str_at(d, "end_date"), count)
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
    ].into_iter().chain(on_air(d, ended)));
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
        older: vec![],
        article: None,
        lead: false,
        cover: str_at(&d["main_picture"], "large").or_else(|| str_at(&d["main_picture"], "medium")).map(str::to_string),
        genres: d["genres"].as_array().map(|g| g.iter().filter_map(|x| str_at(x, "name").map(str::to_string)).collect()).unwrap_or_default(),
        // The count of a running work is a guess, so it is a total only once the work is over.
        total: d["num_episodes"].as_u64().or_else(|| d["num_chapters"].as_u64()).filter(|n| *n > 0 && release == Some(Release::Ended)).map(|n| n as u32),
        volumes: d["num_volumes"].as_u64().filter(|n| *n > 0 && release == Some(Release::Ended)).map(|n| n as u32),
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

    const FIELDS: &str = "fields=id,title,main_picture,alternative_titles,start_date,media_type,nsfw,genres";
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
    fn a_myanimelist_series_still_airing_says_the_hour_of_its_week_in_japan() {
        let mut d = json!({ "media_type": "tv", "start_date": "2026-10-02", "num_episodes": 12, "broadcast": { "day_of_the_week": "sunday", "start_time": "00:30" } });
        let airs = |d: &Value, ended: bool| facts_of(&extras(d, ended)).into_iter().filter(|f| f.starts_with("airs") || f.starts_with("until")).collect::<Vec<_>>();
        assert_eq!(airs(&d, false), ["airs: 2026-10-04T00:30", "until: 2026-12-20"]);
        assert!(airs(&d, true).is_empty());
        // Neither a broadcast day, nor an end, nor a count: no guess.
        let vague = json!({ "media_type": "ona", "start_date": "2027-01-05", "num_episodes": 0 });
        assert!(airs(&vague, false).is_empty());
        assert_eq!(airs(&json!({ "media_type": "ona", "start_date": "2027-01-05", "num_episodes": 2 }), false), ["airs: 2027-01-05", "until: 2027-01-12"]);
        // Only a month: no day to count from.
        d["start_date"] = "2026-10".into();
        assert!(airs(&d, false).is_empty());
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

    #[test]
    fn the_lists_of_my_anime_list_are_a_ranking_two_seasons_and_what_is_alike() {
        let day = "2026-12-22".parse().unwrap();
        let page = |path: &str| format!("{API}/{path}&fields={FOUND_FIELDS}&limit=50&offset=0&nsfw=false");
        let lists = [
            (Anime, Wanted::Best, "anime/ranking?ranking_type=all"),
            (Manga, Wanted::Best, "manga/ranking?ranking_type=manga"),
            (Anime, Wanted::New(day), "anime/season/2026/fall?sort=anime_num_list_users"),
            (Anime, Wanted::Soon(day), "anime/season/2027/winter?sort=anime_num_list_users"),
        ];
        for (t, wanted, path) in lists {
            let rec = Recorded::new(&[(&page(path), 200, Some("myanimelist-search-example.json"))]);
            assert_eq!(listed(&rec, Some("mal-id"), t, &wanted, 1, false).unwrap().0.len(), 1, "{wanted:?}");
        }
        let alike = format!("{API}/anime/7?fields=recommendations%7B{FOUND_FIELDS}%7D");
        let rec = Recorded::new(&[(&alike, 200, Some("myanimelist-alike-hand.json"))]);
        let (found, more) = listed(&rec, Some("mal-id"), Anime, &Wanted::Like("anime/7".into()), 1, false).unwrap();
        assert_eq!((found.len(), more, found[0].code.as_str()), (2, false, "anime/31"));
        assert_eq!((&found[0].topics, found[0].on.as_deref()), (&vec!["Sci-Fi".to_string(), "Psychological".into()], Some("2026-10-01")));
        assert_eq!((found[1].year, &found[1].on), (Some(1998), &None), "a year is no day");
        assert!(!gives(Manga, &Wanted::New(day)) && !gives(Anime, &Wanted::Like("manga/7".into())) && !gives(Anime, &Wanted::Topic("Horror".into())));
    }

    #[test]
    fn a_season_has_its_anime_by_format_and_what_goes_on_from_the_ones_before() {
        use crate::sources::dated::{asking, told, Span};
        let more = format!("fields={FOUND_FIELDS},end_date,broadcast,num_episodes,status,start_season");
        let of = |name: &str| format!("{API}/anime/season/{name}?sort=anime_num_list_users&{more}&limit=500&nsfw=false");
        let airing = format!("{API}/anime/ranking?ranking_type=airing&{more}&limit=100&nsfw=false");
        let rec = Recorded::new(&[(&of("2026/fall"), 200, Some("myanimelist-month-hand.json")), (&airing, 200, Some("myanimelist-airing-hand.json"))]);
        let all = season(&rec, Some(KEY), Anime, &asking(Span::season("2026-12-23".parse().unwrap()))).unwrap();
        assert_eq!(told(&all), [("Example of Fall", "tv", None, Some("2026-10-04")), ("Example Movie", "movie", None, None), ("Example Without End", "continuing", None, Some("1999-10-20"))]);
        assert_eq!((all[0].airs.as_deref(), all[0].until.as_deref()), (Some("2026-10-04T00:30"), Some("2026-12-27")));
        assert_eq!((all[2].airs.as_deref(), &all[2].until), (Some("1999-10-24T23:15"), &None));
    }
}
