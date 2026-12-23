//! Kitsu: anime and manga, no key.
use chrono::{DateTime, FixedOffset, NaiveDate};
use serde_json::Value;

use super::lists::{is_number, next_season, whole_day, word, Wanted};
use super::synopsis::tidy;
use super::text::{crew, encode, facts, get_json_with, minutes, offset, pretty, rating, weekly, without_year, year_of, youtube};
use crate::found::{Details, Extra, Found, Person, Release, Trailer, PEOPLE_MAX};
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
    list(f, t, "sort=popularityRank", page, adult)
}

/// Its categories, by the topic each one is. It has two hundred more, most of them of no use here.
const CATEGORIES: [(&str, &str); 42] = [
    ("Action", "action"), ("Adventure", "adventure"), ("Comedy", "comedy"), ("Drama", "drama"), ("Fantasy", "fantasy"), ("Horror", "horror"), ("Mystery", "mystery"), ("Romance", "romance"),
    ("Sci-fi", "science-fiction"), ("Thriller", "thriller"), ("Crime", "crime"), ("History", "historical"), ("War", "war"), ("Family", "family"), ("Sports", "sports"), ("Slice of life", "slice-of-life"),
    ("Supernatural", "supernatural"), ("Psychological", "psychological"), ("Satire", "satire"), ("Dark fantasy", "dark-fantasy"), ("Dystopia", "dystopia"), ("Post-apocalyptic", "post-apocalypse"),
    ("Cyberpunk", "cyberpunk"), ("Space", "space"), ("Time travel", "time-travel"), ("Superheroes", "superhero"), ("Martial arts", "martial-arts"), ("Samurai", "samurai"), ("Pirates", "pirate"),
    ("Magic", "magic"), ("Vampires", "vampire"), ("Zombies", "zombie"), ("Ghosts", "ghost"), ("Detective", "detective"), ("Politics", "politics"), ("Religion", "religion"), ("Revenge", "revenge"),
    ("Friendship", "friendship"), ("Coming of age", "coming-of-age"), ("School", "school-life"), ("Music", "music"), ("Food", "cooking"),
];

/// What a list asks for, without its page.
fn query(t: MediaType, w: &Wanted) -> Option<String> {
    if !matches!(t, MediaType::Anime | MediaType::Manga) {
        return None;
    }
    let season = |(year, season): (i32, &str)| (t == MediaType::Anime).then(|| format!("filter%5Bseason%5D={season}&filter%5BseasonYear%5D={year}&sort=popularityRank"));
    match w {
        Wanted::Best => Some("sort=ratingRank".into()),
        Wanted::Topic(topic) => word(&CATEGORIES, topic).map(|slug| format!("filter%5Bcategories%5D={slug}&sort=popularityRank")),
        Wanted::New(day) => season(super::lists::season(*day)),
        Wanted::Soon(day) => season(next_season(*day)),
        Wanted::Like(_) | Wanted::Chapters => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    query(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    list(f, t, &query(t, w).ok_or(NetError::Refused)?, page, adult)
}

/// A page of a list, each work with its categories.
fn list(f: &dyn Fetch, t: MediaType, query: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let url = format!("{API}/{}?{query}&include=categories&fields%5Bcategories%5D=title&page%5Blimit%5D=20&page%5Boffset%5D={}", kind(t), offset(page, 20));
    found_in(&get_json_with(f, &url, &ACCEPT)?, t, adult)
}

/// How many anime one call may ask the sequels of.
pub const SEQUELS: usize = 20;

/// The anime that go on from each of these, by its code: only those with a day to come out, which `on` has.
pub fn sequels(f: &dyn Fetch, codes: &[String], adult: bool) -> Result<Vec<(String, Found)>, NetError> {
    let ids: Vec<&str> = codes.iter().filter_map(|c| c.strip_prefix("anime/")).filter(|id| is_number(id)).take(SEQUELS).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let url = format!("{API}/anime?filter%5Bid%5D={}&page%5Blimit%5D={SEQUELS}&include=mediaRelationships.destination&fields%5BmediaRelationships%5D=role,destination", ids.join(","));
    let reply = get_json_with(f, &url, &ACCEPT)?;
    let included = reply["included"].as_array().map(Vec::as_slice).unwrap_or_default();
    let named = |to: &Value| included.iter().find(|i| i["id"] == to["id"] && i["type"] == to["type"]);
    let mut out = vec![];
    for row in reply["data"].as_array().ok_or(NetError::Unreadable)? {
        let Some(id) = row["id"].as_str() else { continue };
        for relation in row["relationships"]["mediaRelationships"]["data"].as_array().into_iter().flatten().filter_map(named).filter(|r| r["attributes"]["role"] == "sequel") {
            let Some(next) = named(&relation["relationships"]["destination"]["data"]).filter(|n| n["type"] == "anime") else { continue };
            if let Some(found) = one(next, &[], MediaType::Anime, adult).filter(|f| f.on.is_some()) {
                out.push((format!("anime/{id}"), found));
            }
        }
    }
    Ok(out)
}

/// The works of a reply to `search` or to a list, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["links"]["next"].is_string();
    let included = reply["included"].as_array().map(Vec::as_slice).unwrap_or_default();
    Ok((hits.iter().filter_map(|hit| one(hit, included, t, adult)).take(20).collect(), more))
}

/// One work. `included`: where the names of its categories are.
fn one(hit: &Value, included: &[Value], t: MediaType, adult: bool) -> Option<Found> {
    let attrs = &hit["attributes"];
    if attrs["subtype"] == "novel" {
        return None;
    }
    let is_adult = attrs["nsfw"] == true || attrs["ageRating"] == "R18";
    (adult || !is_adult).then_some(())?;
    let categories = hit["relationships"]["categories"]["data"].as_array().into_iter().flatten();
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
        topics: categories.filter_map(|c| included.iter().find(|i| i["id"] == c["id"] && i["type"] == "categories")).filter_map(|c| str_at(&c["attributes"], "title")).map(str::to_string).collect(),
        on: whole_day(&attrs["startDate"]),
    })
}

/// The sections of the work's page: the trailer and the facts. One with nothing in it is left out.
fn extras(attrs: &Value) -> Vec<(String, Extra)> {
    let trailer = str_at(attrs, "youtubeVideoId").and_then(youtube).map(|url| Trailer { url, name: "Trailer".into() });
    let text = |key: &str| str_at(attrs, key).map(str::to_string);
    let start = str_at(attrs, "startDate").and_then(|d| d.parse::<NaiveDate>().ok());
    // Kitsu tells the hour of the next episode only for a few long ones.
    let next = str_at(attrs, "nextRelease").and_then(|d| DateTime::parse_from_rfc3339(d).ok()).map(|d| d.with_timezone(&FixedOffset::east_opt(9 * 3600).unwrap()).format("%Y-%m-%dT%H:%M").to_string());
    let (end, count) = (str_at(attrs, "endDate"), attrs["episodeCount"].as_u64());
    // One with no end in sight may have changed its weekday since it began: One Piece did.
    let one = next.or(start.filter(|_| end.is_some() || count.is_some()).map(|d| d.to_string())).filter(|_| str_at(attrs, "status") != Some("finished"));
    let airs = weekly(str_at(attrs, "subtype"), one, start, end, count);
    let facts = facts([
        ("format", str_at(attrs, "subtype").map(pretty)),
        ("start", text("startDate")),
        // A work still airing may already say when it is planned to end.
        ("end", text("endDate").filter(|_| str_at(attrs, "status") == Some("finished"))),
        ("runtime", minutes(attrs["episodeLength"].as_u64())),
        ("age_rating", text("ageRating")),
    ].into_iter().chain(airs));
    [trailer.map(Extra::Trailer), facts].into_iter().flatten().map(|e| ("kitsu".to_string(), e)).collect()
}

/// The attributes of what a row of a reply points to under this name.
fn linked<'a>(reply: &'a Value, row: &Value, name: &str) -> Option<&'a Value> {
    let to = &row["relationships"][name]["data"];
    reply["included"].as_array()?.iter().find(|i| i["id"] == to["id"] && i["type"] == to["type"]).map(|i| &i["attributes"])
}

/// Who gives the voices of an anime, each with their character, or the characters of a manga, the main ones first; and who made the work.
/// Two more calls, never worth losing the work: one that fails gives none.
fn people(f: &dyn Fetch, t: MediaType, id: &str) -> Vec<(String, Extra)> {
    const FIELDS: &str = "page%5Blimit%5D=20&fields%5Bcharacters%5D=canonicalName,image&fields%5Bpeople%5D=name,image";
    let ask = |path: String| get_json_with(f, &format!("{API}/{path}&{FIELDS}"), &ACCEPT).unwrap_or_default();
    let rows = |reply: &'_ Value| reply["data"].as_array().cloned().unwrap_or_default();
    // The smaller copies that Kitsu makes of these photos are broken, washed out to white; only the one that was sent to it is whole.
    let photo = |who: &Value| str_at(&who["image"], "original").or_else(|| str_at(&who["image"], "medium")).map(str::to_string);
    let (media, voices) = if t == MediaType::Manga { ("Manga", "") } else { ("Anime", "&filter%5Blanguage%5D=Japanese") };
    let reply = ask(format!("castings?filter%5BmediaType%5D={media}&filter%5BmediaId%5D={id}&filter%5BisCharacter%5D=true{voices}&include=character,person&sort=-featured"));
    let mut cast: Vec<Person> = vec![];
    for row in rows(&reply) {
        let Some(character) = linked(&reply, &row, "character") else { continue };
        let part = str_at(character, "canonicalName").unwrap_or_default().to_string();
        let one = match linked(&reply, &row, "person") {
            Some(voice) => Person { name: str_at(voice, "name").unwrap_or_default().to_string(), role: part, photo: photo(voice) },
            None if t == MediaType::Manga => Person { name: part, role: String::new(), photo: photo(character) },
            None => continue,
        };
        if !one.name.is_empty() && cast.len() < PEOPLE_MAX && !cast.iter().any(|p| p.name == one.name) {
            cast.push(one);
        }
    }
    let reply = ask(format!("{}/{id}/staff?include=person", kind(t)));
    let staff: Vec<(String, String, Option<String>)> = rows(&reply)
        .iter()
        .filter_map(|row| Some((str_at(&row["attributes"], "role")?.to_string(), linked(&reply, row, "person")?)))
        .flat_map(|(roles, who)| roles.split(", ").map(|job| (job.to_string(), str_at(who, "name").unwrap_or_default().to_string(), photo(who))).collect::<Vec<_>>())
        .collect();
    let made: Vec<(&str, &str, Option<String>)> = staff.iter().map(|(job, name, photo)| (job.as_str(), name.as_str(), photo.clone())).collect();
    [(!cast.is_empty()).then_some(Extra::Cast(cast)), crew(&made)].into_iter().flatten().map(|e| ("kitsu".to_string(), e)).collect()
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
    let raw = str_at(attrs, "synopsis").unwrap_or_default().trim();
    Ok(Details {
        source: "kitsu".into(),
        code: code.to_string(),
        media_type: t,
        title: title_of(attrs).unwrap_or_default(),
        original_title: str_at(attrs, "canonicalTitle").map(str::to_string),
        year: str_at(attrs, "startDate").and_then(year_of),
        creator: String::new(),
        synopsis: tidy(raw),
        synopsis_pt: false,
        older: vec![raw.to_string()],
        article: None,
        lead: false,
        cover: str_at(&attrs["posterImage"], "large").map(str::to_string),
        genres: of_type("categories").filter_map(|c| str_at(c, "title").map(str::to_string)).collect(),
        total: attrs["episodeCount"].as_u64().or_else(|| attrs["chapterCount"].as_u64()).map(|n| n as u32),
        volumes: attrs["volumeCount"].as_u64().filter(|n| *n > 0).map(|n| n as u32),
        release,
        latest: None,
        latest_from: None,
        codes,
        ratings: average.map(|v| rating("kitsu", v, 100, None, None)).into_iter().collect(),
        extras: people(f, t, &encode(id)).into_iter().chain(extras(attrs)).collect(),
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
        list_url(kind, "sort=popularityRank", offset)
    }

    fn list_url(kind: &str, query: &str, offset: u32) -> String {
        format!("{SEARCH}/{kind}?{query}&include=categories&fields%5Bcategories%5D=title&page%5Blimit%5D=20&page%5Boffset%5D={offset}")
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
        assert_eq!(seen.len(), 5, "the voices and the staff are two more");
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
    fn kitsu_reads_the_voices_the_characters_and_the_staff() {
        const FIELDS: &str = "page%5Blimit%5D=20&fields%5Bcharacters%5D=canonicalName,image&fields%5Bpeople%5D=name,image";
        let castings = |media: &str, voices: &str| format!("{SEARCH}/castings?filter%5BmediaType%5D={media}&filter%5BmediaId%5D=12&filter%5BisCharacter%5D=true{voices}&include=character,person&sort=-featured&{FIELDS}");
        let rec = Recorded::new(&[
            (&castings("Anime", "&filter%5Blanguage%5D=Japanese"), 200, Some("kitsu-castings-hand.json")),
            (&castings("Manga", ""), 200, Some("kitsu-castings-hand.json")),
            (&format!("{SEARCH}/anime/12/staff?include=person&{FIELDS}"), 200, Some("kitsu-staff-hand.json")),
        ]);
        let row = |e: &(String, Extra)| match &e.1 {
            Extra::Cast(p) | Extra::Crew(p) => p.iter().map(|p| (p.name.clone(), p.role.clone(), p.photo.clone())).collect::<Vec<_>>(),
            _ => panic!("no people"),
        };
        let one = |name: &str, role: &str, photo: Option<&str>| (name.to_string(), role.to_string(), photo.map(|p| format!("https://media.kitsu.app/{p}.jpeg")));
        let anime = people(&rec, Anime, "12");
        assert_eq!(anime.iter().map(|(s, e)| (s.as_str(), e.kind())).collect::<Vec<_>>(), [("kitsu", "cast"), ("kitsu", "crew")]);
        // A voice with two characters comes once, and a character with no voice does not.
        assert_eq!(row(&anime[0]), [one("Casey Mock", "The Keeper", Some("person/1/original"))]);
        assert_eq!(row(&anime[1]), [one("Avery Sample", "Director, Writer", Some("person/2/medium"))]);
        // A manga has characters, and here one of them has a voice too.
        assert_eq!(row(&people(&rec, Manga, "12")[0])[1], one("The Tide", "", None));
    }

    #[test]
    fn a_kitsu_work_still_airing_has_no_end_though_it_says_when() {
        let airing = json!({ "status": "current", "startDate": "2026-10-04", "endDate": "2026-12-20" });
        assert_eq!(facts_of(&extras(&airing)), ["start: 2026-10-04"]);
    }

    #[test]
    fn a_kitsu_series_still_airing_says_one_day_of_its_week_and_the_last() {
        let airs = |more: Value| {
            let mut attrs = json!({ "status": "current", "subtype": "TV", "startDate": "2026-10-04" });
            attrs.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            facts_of(&extras(&attrs))[2..].to_vec()
        };
        assert!(airs(json!({})).is_empty());
        assert_eq!(airs(json!({ "nextRelease": "2026-12-27T09:30:00.000+09:00" })), ["airs: 2026-12-27T09:30"]);
        assert_eq!(airs(json!({ "episodeCount": 12 })), ["airs: 2026-10-04", "until: 2026-12-20"]);
        // The planned end wins over the count, and the next episode, in any zone, over the first.
        assert_eq!(airs(json!({ "episodeCount": 12, "endDate": "2026-12-27", "nextRelease": "2026-12-27T00:30:00.000+00:00" })), ["airs: 2026-12-27T09:30", "until: 2026-12-27"]);
        assert_eq!(airs(json!({ "status": "finished" })), [""; 0]);
        assert!(airs(json!({ "subtype": "movie", "endDate": "2026-10-04" })).is_empty());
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

    #[test]
    fn the_lists_of_kitsu_come_with_the_categories_of_each_work() {
        let day = "2026-12-22".parse().unwrap();
        let lists = [
            (Anime, "anime", Wanted::Best, "sort=ratingRank"),
            (Manga, "manga", Wanted::Topic("Sci-fi".into()), "filter%5Bcategories%5D=science-fiction&sort=popularityRank"),
            (Anime, "anime", Wanted::Soon(day), "filter%5Bseason%5D=winter&filter%5BseasonYear%5D=2027&sort=popularityRank"),
            (Anime, "anime", Wanted::New(day), "filter%5Bseason%5D=fall&filter%5BseasonYear%5D=2026&sort=popularityRank"),
        ];
        for (t, kind, wanted, query) in lists {
            let rec = Recorded::new(&[(&list_url(kind, query, 0), 200, Some("kitsu-season.json"))]);
            let (found, more) = listed(&rec, None, t, &wanted, 1, false).unwrap();
            assert_eq!((found.len(), more), (3, true), "{wanted:?}");
            assert_eq!((found[0].topics.contains(&"Action".to_string()), found[0].on.as_deref()), (true, Some("2026-10-01")));
        }
        assert!(!gives(Manga, &Wanted::New(day)) && !gives(Anime, &Wanted::Like("anime/1".into())) && !gives(Anime, &Wanted::Topic("Western".into())));
    }

    #[test]
    fn the_sequels_of_several_anime_come_in_one_call_and_nothing_else_related_does() {
        let url = format!("{SEARCH}/anime?filter%5Bid%5D=1376,7442&page%5Blimit%5D=20&include=mediaRelationships.destination&fields%5BmediaRelationships%5D=role,destination");
        let rec = Recorded::new(&[(&url, 200, Some("kitsu-sequels.json"))]);
        let codes = ["anime/1376", "manga/14916", "anime/7442", "anime/../7"].map(String::from);
        let found: Vec<_> = sequels(&rec, &codes, false).unwrap().into_iter().map(|(of, f)| (of, f.code, f.title, f.on)).collect();
        assert_eq!(found, [("anime/7442".to_string(), "anime/8671".to_string(), "Attack on Titan Season 2".to_string(), Some("2017-04-01".to_string()))]);
        // Nothing to ask with is no call.
        assert!(sequels(&Recorded::new(&[]), &["manga/14916".to_string()], false).unwrap().is_empty());
    }
}
