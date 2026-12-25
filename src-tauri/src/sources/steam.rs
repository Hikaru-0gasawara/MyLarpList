//! Steam: the games of its store, no key. Its Web API gives almost all, and asks for no key in these calls; the store itself gives the genres and the score of Metacritic.
use chrono::{DateTime, Days, NaiveDate, NaiveTime};
use serde_json::{json, Value};

use super::dated::{Asking, Out};
use super::lists::{topics, word, Wanted};
use super::order::{empty, TITLE, YEAR};
use super::synopsis::portuguese;
use super::text::{encode, exact_first, facts, fold, get_json, offset, plain, rating, take, without_year, year_of, PAGE};
use crate::found::{Details, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.steampowered.com";
const STORE: &str = "https://store.steampowered.com/api";
const PICTURES: &str = "https://shared.akamai.steamstatic.com/store_item_assets";
/// "Adult only sexual content" and "Frequent nudity or sexual content", among what Steam warns of.
const ADULT: [u64; 2] = [3, 4];

/// One call of the Web API, which reads what is asked from a JSON in the address. The country says which age rating comes, and which games are sold there.
fn ask(f: &dyn Fetch, method: &str, (country, language): (&str, &str), mut input: Value) -> Result<Value, NetError> {
    input["context"] = json!({ "language": language, "country_code": country });
    let mut reply = get_json(f, &format!("{API}/{method}/v1/?input_json={}", encode(&input.to_string())))?;
    let answer = take(&mut reply, "response");
    if answer.is_object() { Ok(answer) } else { Err(NetError::Unreadable) }
}

/// Which games a list may have. A demo, a soundtrack or an expansion is not one.
fn games(adult: bool) -> Value {
    let mut only = json!({ "type_filters": { "include_games": true } });
    if !adult {
        only["content_descriptors_excluded"] = json!(ADULT);
    }
    only
}

fn found_data() -> Value {
    json!({ "include_assets": true, "include_basic_info": true, "include_release": true })
}

/// Its search has no place to start from, so each page asks for those before it too, and it never gives more than the first 1000.
pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let before = offset(page, PAGE);
    let reply = ask(f, "IStoreQueryService/SearchSuggestions", ("BR", "english"), json!({ "search_term": text, "max_results": before + PAGE, "filters": games(adult), "data_request": found_data() }))?;
    Ok((exact_first(found_in(&reply, t, before), text), before + PAGE < total(&reply).min(1000)))
}

/// The games most people play these days, best first.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    list(f, t, MOST_PLAYED, json!({ "released_only": true }), page, PAGE, adult)
}

/// The orders of its lists, by their numbers.
const MOST_PLAYED: u32 = 30;
const BEST_REVIEWED: u32 = 21;
/// Of what is not out, the ones sold before.
const MOST_SOLD: u32 = 12;
/// Only of what is not out: how many people wait for it.
const MOST_AWAITED: u32 = 23;
/// The numbers of its tags, by the topic each one is.
const TAGS: [(&str, u64); 42] = [
    ("Action", 19), ("Adventure", 21), ("Sports", 701), ("Music", 1621), ("Western", 1647), ("Satire", 1651), ("Zombies", 1659), ("Survival", 1662), ("Horror", 1667), ("Superheroes", 1671), ("War", 1678),
    ("Heist", 1680), ("Pirates", 1681), ("Fantasy", 1684), ("Comedy", 1719), ("Space", 1755), ("Post-apocalyptic", 3835), ("Food", 3920), ("Sci-fi", 3942), ("Gothic", 3952), ("History", 3987), ("Magic", 4057),
    ("Thriller", 4064), ("Cyberpunk", 4115), ("Alternate history", 4598), ("Dark fantasy", 4604), ("Romance", 4947), ("Psychological", 5186), ("Family", 5350), ("Detective", 5613), ("Mystery", 5716), ("Crime", 6378),
    ("Martial arts", 6915), ("Cosmic horror", 7432), ("Artificial intelligence", 7926), ("Samurai", 10617), ("Time travel", 10679), ("Supernatural", 10808), ("Vikings", 11634), ("Philosophy", 15277), ("Mythology", 16094),
    ("Dark comedy", 19995),
];

/// The order of a list and what narrows it.
fn query(t: MediaType, w: &Wanted) -> Option<(u32, Value)> {
    match w {
        _ if t != MediaType::Game => None,
        Wanted::Best => Some((BEST_REVIEWED, json!({ "released_only": true }))),
        Wanted::Topic(topic) => word(&TAGS, topic).map(|id| (MOST_PLAYED, json!({ "released_only": true, "tagids_must_match": [{ "tagids": [id.to_string()] }] }))),
        Wanted::New(_) => Some((MOST_SOLD, json!({ "released_only": true }))),
        Wanted::Soon(_) => Some((MOST_SOLD, json!({ "coming_soon_only": true }))),
        Wanted::Like(_) | Wanted::Chapters => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    query(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (sort, only) = query(t, w).ok_or(NetError::Refused)?;
    let Wanted::New(day) = w else { return list(f, t, sort, only, page, PAGE, adult) };
    // It has no list of what is new worth reading, so the new ones are picked out of what sells the most.
    let since = (*day - Days::new(60)).to_string();
    let (mut found, _) = list(f, t, sort, only, 1, 100, adult)?;
    found.retain(|g| g.on.as_ref().is_some_and(|on| *on >= since));
    Ok((found, false))
}

/// The games with a day in this month: of those to come the most awaited, and of those that are out the most sold.
/// The day is the one of Steam: a game may have come out before on another console.
pub fn month(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let second = |day: NaiveDate| day.and_time(NaiveTime::MIN).and_utc().timestamp();
    let days = json!({ "release_date_type": 1, "start_date": second(first), "end_date": second(last + Days::new(1)) });
    let mut out = vec![];
    for (sort, which, any) in [(MOST_AWAITED, "coming_soon_only", last >= a.today), (MOST_SOLD, "released_only", first <= a.today)] {
        if !any {
            continue;
        }
        let reply = page_of(f, a.country, sort, json!({ which: true, "release_date_filter": days }), 0, 100, a.adult)?;
        // One with only its month says a day too, the last one.
        let all = items(&reply).iter().filter(|g| matches!(g["release"]["coming_soon_display"].as_str(), None | Some("date_full"))).filter_map(|g| {
            let at = DateTime::from_timestamp(g["release"]["steam_release_date"].as_i64()?, 0)?;
            let found = Found { on: Some(at.date_naive().to_string()), ..one(g, t)? };
            Some(Out { at: Some(at), ..Out::new(found, if g["release"]["is_early_access"] == true { "early" } else { "work" }) })
        });
        out.extend(all.enumerate());
    }
    // One of each in turn: only the first ones of a month show, and neither list may fill it alone.
    out.sort_by_key(|(place, _)| *place);
    Ok(out.into_iter().map(|(_, o)| o).collect())
}

/// A page of `count` games in this order, each with its first tags, and whether there is another.
fn list(f: &dyn Fetch, t: MediaType, sort: u32, only: Value, page: u32, count: usize, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let before = offset(page, count);
    let reply = page_of(f, "BR", sort, only, before, count, adult)?;
    Ok((found_in(&reply, t, 0), before + count < total(&reply)))
}

fn page_of(f: &dyn Fetch, country: &str, sort: u32, only: Value, before: usize, count: usize, adult: bool) -> Result<Value, NetError> {
    let (mut filters, mut data) = (games(adult), found_data());
    for (name, value) in only.as_object().into_iter().flatten() {
        filters[name] = value.clone();
    }
    data["include_tag_count"] = json!(8);
    ask(f, "IStoreQueryService/Query", (country, "english"), json!({ "query": { "start": before, "count": count, "sort": sort, "filters": filters }, "data_request": data }))
}

fn total(reply: &Value) -> usize {
    reply["metadata"]["total_matching_records"].as_u64().unwrap_or(0) as usize
}

/// The games of a reply past the first `skip`.
fn found_in(reply: &Value, t: MediaType, skip: usize) -> Vec<Found> {
    items(reply).iter().skip(skip).filter_map(|item| one(item, t)).collect()
}

fn one(item: &Value, t: MediaType) -> Option<Found> {
    // 0 is a game.
    (item["type"].as_u64().unwrap_or(0) == 0).then_some(())?;
    let day = start(&item["release"]);
    let year = day.as_deref().and_then(year_of);
    Some(Found {
        source: "steam".into(),
        code: item["appid"].as_u64()?.to_string(),
        media_type: t,
        title: name(item, year)?,
        year,
        creator: makers(item, "developers").unwrap_or_default(),
        thumb: picture(item, &["library_capsule", "hero_capsule"]),
        adult: item["content_descriptorids"].as_array().is_some_and(|all| all.iter().any(|d| d.as_u64().is_some_and(|d| ADULT.contains(&d)))),
        anime_like: false,
        topics: topics(&TAGS, |id| item["tagids"].as_array().is_some_and(|all| all.iter().any(|tag| *tag == id))),
        on: day.filter(|d| d.len() == 10),
    })
}

/// None at all is no list of theirs, only an answer without one.
fn items(reply: &Value) -> &[Value] {
    reply["store_items"].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The name without the marks that lawyers put in it.
fn name(v: &Value, year: Option<i32>) -> Option<String> {
    let clean = v["name"].as_str()?.replace(['™', '®', '©'], "");
    Some(without_year(clean.trim(), year)).filter(|n| !n.is_empty())
}

/// Who made it, or who sells it.
fn makers(item: &Value, job: &str) -> Option<String> {
    let names: Vec<&str> = item["basic_info"][job].as_array()?.iter().filter_map(|m| m["name"].as_str()).filter(|n| !n.trim().is_empty()).collect();
    Some(names.join(", ")).filter(|s| !s.is_empty())
}

/// The first of these pictures the game has. The ones that lie down are never asked for, as another Source may have an upright one.
fn picture(item: &Value, wanted: &[&str]) -> Option<String> {
    let assets = &item["assets"];
    let path = assets["asset_url_format"].as_str()?;
    wanted.iter().find_map(|w| assets[*w].as_str()).map(|file| format!("{PICTURES}/{}", path.replace("${FILENAME}", file)))
}

/// The day it came out, first of all where Steam has it. A game that is not out may only say its month or its year.
fn start(release: &Value) -> Option<String> {
    let at = ["original_release_date", "steam_release_date"].iter().find_map(|k| release[*k].as_i64().filter(|n| *n > 0))?;
    let day = DateTime::from_timestamp(at, 0)?.date_naive().to_string();
    let said = match release["coming_soon_display"].as_str() {
        None | Some("date_full") => 10,
        Some("date_month") => 7,
        Some(other) if other.starts_with("date_") => 4,
        Some(_) => return None,
    };
    day.get(..said).map(str::to_string)
}

const GONE: NetError = NetError::Said("Steam does not have this game any more.");

fn platforms(on: &Value) -> Option<String> {
    let all = [("windows", "Windows"), ("mac", "macOS"), ("steamos_linux", "Linux")];
    Some(all.iter().filter(|(key, _)| on[*key] == true).map(|(_, name)| *name).collect::<Vec<_>>().join(", ")).filter(|s| !s.is_empty())
}

/// Whether the text is in Portuguese: without a translation Steam gives it in English. Most are one sentence, too short to tell without the English one beside it.
fn in_portuguese(text: &str, english: &str) -> bool {
    portuguese(text) || !english.is_empty() && fold(text) != fold(english) && text.to_lowercase().contains(['ã', 'õ', 'ç', 'á', 'é', 'ê', 'í', 'ó', 'ú', 'â', 'ô', 'à'])
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let id: u64 = code.parse().map_err(|_| GONE)?;
    let data = json!({ "include_assets": true, "include_basic_info": true, "include_platforms": true, "include_ratings": true, "include_release": true, "include_reviews": true });
    let reply = ask(f, "IStoreBrowseService/GetItems", ("BR", "brazilian"), json!({ "ids": [{ "appid": id }], "data_request": data }))?;
    let item = items(&reply).first().filter(|i| i["success"] == 1).ok_or(GONE)?;
    // The page in English has the genres, the score of Metacritic and the first title. Without it the rest stays.
    let page = get_json(f, &format!("{STORE}/appdetails?appids={id}&l=english&cc=br&filters=basic,genres,metacritic")).map(|mut r| take(&mut take(&mut r, code), "data")).unwrap_or_default();
    let out = &item["release"];
    let started = start(out);
    let year = started.as_deref().and_then(year_of);
    let (told, english) = (plain(item["basic_info"]["short_description"].as_str().unwrap_or_default()), plain(page["short_description"].as_str().unwrap_or_default()));
    let synopsis_pt = in_portuguese(&told, &english);
    let creator = makers(item, "developers").unwrap_or_default();
    let reviews = &item["reviews"]["summary_filtered"];
    let votes = reviews["review_count"].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    let liked = votes.and(reviews["percent_positive"].as_f64()).map(|v| rating("steam", v, 100, votes, None));
    let critics = page["metacritic"]["score"].as_f64().map(|v| rating("metacritic", v, 100, None, Some("steam")));
    Ok(Details {
        title: name(&page, year).or_else(|| name(item, year)).ok_or(GONE)?,
        year,
        synopsis: if synopsis_pt || english.is_empty() { told } else { english },
        synopsis_pt,
        cover: picture(item, &["library_capsule_2x", "library_capsule", "hero_capsule_2x", "hero_capsule"]),
        // How it is sold is not a genre.
        genres: page["genres"].as_array().into_iter().flatten().filter_map(|g| g["description"].as_str()).filter(|g| !matches!(*g, "Free To Play" | "Early Access")).map(str::to_string).collect(),
        release: Some(if out["is_coming_soon"] == true { Release::Upcoming } else if out["is_early_access"] == true { Release::Running } else { Release::Ended }),
        ratings: liked.into_iter().chain(critics).collect(),
        extras: facts([
            ("developer", Some(creator.clone()).filter(|c| !c.is_empty())),
            ("publisher", makers(item, "publishers")),
            ("platforms", platforms(&item["platforms"])),
            // 2 is "Single-player": a game for more people has other marks too.
            ("players", (item["categories"]["supported_player_categoryids"] == json!([2])).then(|| "1".to_string())),
            ("start", started),
            ("age_rating", item["game_rating"]["rating"].as_str().filter(|r| !r.is_empty()).map(str::to_uppercase)),
        ])
        .map(|e| ("steam".to_string(), e))
        .into_iter()
        .collect(),
        creator,
        ..empty("steam", code, t)
    })
}

/// By its own code, else by its title when only one game of its year has it.
/// IGDB gives the code at Steam of the games it has there: one it knows and gives no code of is not on Steam, and another with its title would be a remake.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let code = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.as_str());
    if let Some(own) = code("steam") {
        // One that left the store is no failure: Steam only has nothing to tell of it.
        return details(f, key, t, own).map(Some).or_else(|e| if e == GONE { Ok(None) } else { Err(e) });
    }
    let Some(title) = code(TITLE).filter(|title| !fold(title).is_empty() && code("igdb").is_none()) else { return Ok(None) };
    let (found, _) = search(f, key, t, title, 1, true)?;
    let year = code(YEAR).and_then(year_of);
    let same: Vec<&Found> = found.iter().filter(|g| fold(&g.title) == fold(title) && year.zip(g.year).is_none_or(|(a, b)| a.abs_diff(b) <= 1)).collect();
    match same[..] {
        [one] => details(f, key, t, &one.code).map(Some),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::Game;

    fn call(method: &str, input: &str) -> String {
        format!("{API}/{method}/v1/?input_json={}", encode(input))
    }

    fn searched(text: &str, most: usize, filters: &str) -> String {
        call("IStoreQueryService/SearchSuggestions", &format!(r#"{{"context":{{"country_code":"BR","language":"english"}},"data_request":{{"include_assets":true,"include_basic_info":true,"include_release":true}},"filters":{filters},"max_results":{most},"search_term":"{text}"}}"#))
    }

    fn item(id: u32) -> String {
        call("IStoreBrowseService/GetItems", &format!(r#"{{"context":{{"country_code":"BR","language":"brazilian"}},"data_request":{{"include_assets":true,"include_basic_info":true,"include_platforms":true,"include_ratings":true,"include_release":true,"include_reviews":true}},"ids":[{{"appid":{id}}}]}}"#))
    }

    fn page(id: u32) -> String {
        format!("https://store.steampowered.com/api/appdetails?appids={id}&l=english&cc=br&filters=basic,genres,metacritic")
    }

    const CLEAN: &str = r#"{"content_descriptors_excluded":[3,4],"type_filters":{"include_games":true}}"#;
    const ALL: &str = r#"{"type_filters":{"include_games":true}}"#;

    #[test]
    fn a_search_gives_the_games_and_leaves_adult_ones_out_unless_asked() {
        let rec = Recorded::new(&[(&searched("hades", 50, CLEAN), 200, Some("steam-search-hades.json")), (&searched("hades", 50, ALL), 200, Some("steam-search-adult-hand.json"))]);
        let (found, more) = search(&rec, None, Game, "hades", 1, false).unwrap();
        // the last one of the reply is a soundtrack
        assert_eq!(found.iter().map(|g| (g.code.as_str(), g.title.as_str(), g.year, g.creator.as_str(), g.adult)).collect::<Vec<_>>(), [("1145360", "Hades", Some(2020), "Supergiant Games", false), ("1145350", "Hades II", Some(2025), "Supergiant Games", false)], "the very title first");
        assert_eq!(found[0].thumb.as_deref(), Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1145360/library_600x900.jpg?t=1758127023"));
        assert!(!more);
        let (adult, _) = search(&rec, None, Game, "hades", 1, true).unwrap();
        assert_eq!((adult[0].title.as_str(), adult[0].adult, &adult[0].thumb), ("Hades After Dark", true, &None));
    }

    #[test]
    fn the_second_page_of_a_search_starts_after_the_first_and_the_last_ends_at_a_thousand() {
        let rec = Recorded::new(&[(&searched("the", 100, ALL), 200, Some("steam-search-many-hand.json")), (&searched("the", 1000, ALL), 200, Some("steam-search-many-hand.json"))]);
        let (found, more) = search(&rec, None, Game, "the", 2, true).unwrap();
        assert_eq!((found.iter().map(|g| g.code.as_str()).collect::<Vec<_>>(), more), (vec!["51", "52"], true));
        assert!(!search(&rec, None, Game, "the", 20, true).unwrap().1);
    }

    #[test]
    fn the_most_played_games_come_by_page() {
        let input = format!(r#"{{"context":{{"country_code":"BR","language":"english"}},"data_request":{{"include_assets":true,"include_basic_info":true,"include_release":true,"include_tag_count":8}},"query":{{"count":50,"filters":{},"sort":30,"start":50}}}}"#, r#"{"content_descriptors_excluded":[3,4],"released_only":true,"type_filters":{"include_games":true}}"#);
        let rec = Recorded::new(&[(&call("IStoreQueryService/Query", &input), 200, Some("steam-search-hades.json"))]);
        assert_eq!(popular(&rec, None, Game, 2, false).unwrap().0.len(), 2);
    }

    #[test]
    fn a_game_comes_whole_in_portuguese_with_the_genres_and_metacritic_of_its_page() {
        let rec = Recorded::new(&[(&item(1145360), 200, Some("steam-item-hades.json")), (&page(1145360), 200, Some("steam-page-hades.json"))]);
        let d = details(&rec, None, Game, "1145360").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.release, d.synopsis_pt), ("Hades", Some(2020), "Supergiant Games", Some(Release::Ended), true));
        assert_eq!(d.synopsis, "Fuja do submundo em uma aventura cheia de ação.");
        assert_eq!(d.cover.as_deref(), Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1145360/library_600x900_2x.jpg?t=1758127023"));
        assert_eq!(d.genres, ["Action", "Indie", "RPG"]);
        let ratings: Vec<_> = d.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.votes, r.via.as_deref())).collect();
        assert_eq!(ratings, [("steam", "97%", Some(289325), None), ("metacritic", "93/100", None, Some("steam"))]);
        assert_eq!(facts_of(&d.extras), ["developer: Supergiant Games", "publisher: Supergiant Games", "platforms: Windows, macOS", "players: 1", "start: 2020-09-17", "age_rating: 14"]);
    }

    #[test]
    fn a_game_that_is_not_out_and_has_no_page_still_comes_with_what_there_is() {
        let rec = Recorded::new(&[(&item(7), 200, Some("steam-item-hand.json")), (&page(7), 500, None)]);
        let d = details(&rec, None, Game, "7").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.release), ("Example Quest", Some(2027), "", Some(Release::Upcoming)));
        // the text in English is not said to be in Portuguese, a score of no one is no score, and the picture that lies down is no cover
        assert_eq!((d.synopsis.as_str(), d.synopsis_pt, d.ratings.len(), &d.cover, d.genres.len()), ("Catch a Pokémon in a café.", false, 0, &None, 0));
        assert_eq!(facts_of(&d.extras), ["start: 2027"]);
    }

    #[test]
    fn a_game_that_left_the_store_says_so_and_fills_no_gap() {
        let rec = Recorded::new(&[(&item(8), 200, Some("steam-item-gone.json"))]);
        assert_eq!(details(&rec, None, Game, "8").unwrap_err(), GONE);
        assert_eq!(details(&rec, None, Game, "8/../9").unwrap_err(), GONE);
        assert_eq!(lookup(&rec, None, Game, &[("steam".into(), "8".into())]), Ok(None));
    }

    #[test]
    fn a_title_matches_only_when_one_game_has_it_and_igdb_did_not_name_another() {
        let rec = Recorded::new(&[
            (&searched("HADES", 50, ALL), 200, Some("steam-search-hades.json")),
            (&searched("Hades 3", 50, ALL), 200, Some("steam-search-hades.json")),
            (&searched("Same Name", 50, ALL), 200, Some("steam-search-many-hand.json")),
            (&item(1145360), 200, Some("steam-item-hades.json")),
            (&page(1145360), 200, Some("steam-page-hades.json")),
        ]);
        let code = |codes: &[(&str, &str)]| lookup(&rec, None, Game, &codes.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect::<Vec<_>>()).unwrap().map(|d| d.code);
        assert_eq!(code(&[("wikipedia", "Q1"), ("title", "HADES")]).as_deref(), Some("1145360"));
        assert_eq!(code(&[("steam", "1145360"), ("title", "Another")]).as_deref(), Some("1145360"));
        assert_eq!(code(&[("title", "HADES"), ("year", "2019")]).as_deref(), Some("1145360"), "it came to the store a year later");
        for codes in [&[("title", "Hades 3")][..], &[("title", "HADES"), ("year", "1996")], &[("title", "Same Name")], &[("igdb", "9"), ("title", "HADES")], &[("title", "")]] {
            assert_eq!(code(codes), None, "{codes:?}");
        }
    }

    #[test]
    fn a_reply_that_is_no_object_is_unreadable() {
        let rec = Recorded::new(&[(&searched("x", 50, CLEAN), 200, Some("json-list-hand.json")), (&item(1145360), 200, Some("steam-item-hades.json")), (&page(1145360), 200, Some("json-list-hand.json"))]);
        assert_eq!(search(&rec, None, Game, "x", 1, false).unwrap_err(), NetError::Unreadable);
        assert_eq!(details(&rec, None, Game, "1145360").unwrap().title, "Hades", "only its page in English is lost");
    }

    #[test]
    fn the_lists_of_steam_come_with_topics_and_the_new_ones_are_picked_out_of_the_most_sold() {
        let ask = |sort: u32, count: u32, only: &str| call("IStoreQueryService/Query", &format!(r#"{{"context":{{"country_code":"BR","language":"english"}},"data_request":{{"include_assets":true,"include_basic_info":true,"include_release":true,"include_tag_count":8}},"query":{{"count":{count},"filters":{only},"sort":{sort},"start":0}}}}"#));
        let day = "2026-12-22".parse().unwrap();
        let out = r#"{"content_descriptors_excluded":[3,4],"released_only":true,"type_filters":{"include_games":true}}"#;
        let horror = r#"{"content_descriptors_excluded":[3,4],"released_only":true,"tagids_must_match":[{"tagids":["1667"]}],"type_filters":{"include_games":true}}"#;
        let soon = r#"{"coming_soon_only":true,"content_descriptors_excluded":[3,4],"type_filters":{"include_games":true}}"#;
        let reply = Some("steam-list.json");
        let rec = Recorded::new(&[(&ask(21, 50, out), 200, reply), (&ask(30, 50, horror), 200, reply), (&ask(12, 50, soon), 200, reply), (&ask(12, 100, out), 200, reply)]);
        for wanted in [Wanted::Best, Wanted::Topic("Horror".into()), Wanted::Soon(day)] {
            assert_eq!(listed(&rec, None, Game, &wanted, 1, false).unwrap().0.len(), 3, "{wanted:?}");
        }
        let (new, more) = listed(&rec, None, Game, &Wanted::New(day), 1, false).unwrap();
        assert_eq!((new.iter().map(|g| (g.title.as_str(), g.on.as_deref())).collect::<Vec<_>>(), more), (vec![("Call of Duty: Modern Warfare 4", Some("2026-10-23")), ("Warhammer 40,000: Dawn of War IV", Some("2026-12-03"))], false));
        assert_eq!(new[0].topics, ["Action"]);
        assert!(!gives(Game, &Wanted::Like("10".into())) && !gives(Game, &Wanted::Topic("Biography".into())));
    }

    #[test]
    fn the_games_of_a_month_are_those_with_a_day_and_of_the_month_of_today_come_what_is_out_too() {
        use crate::sources::dated::{asking, told, Span};
        let ask = |sort: u32, which: &str, from: i64, to: i64| {
            let filters = if which == "coming_soon_only" { format!(r#""coming_soon_only":true,"content_descriptors_excluded":[3,4],"release_date_filter":{{"end_date":{to},"release_date_type":1,"start_date":{from}}}"#) } else { format!(r#""content_descriptors_excluded":[3,4],"release_date_filter":{{"end_date":{to},"release_date_type":1,"start_date":{from}}},"released_only":true"#) };
            call("IStoreQueryService/Query", &format!(r#"{{"context":{{"country_code":"BR","language":"english"}},"data_request":{{"include_assets":true,"include_basic_info":true,"include_release":true,"include_tag_count":8}},"query":{{"count":100,"filters":{{{filters},"type_filters":{{"include_games":true}}}},"sort":{sort},"start":0}}}}"#))
        };
        let of = |month: &str| Span::month(month.parse().unwrap());
        let rec = Recorded::new(&[(&ask(23, "coming_soon_only", 1801440000, 1803859200), 200, Some("steam-month.json"))]);
        let february = month(&rec, None, Game, &asking(of("2027-02-01"))).unwrap();
        // The one that says only its month is left out.
        assert_eq!(told(&february), [("Persona 4 Revival", "work", None, Some("2027-02-18")), ("Outward 2", "early", None, Some("2027-02-08")), ("Fable", "work", None, Some("2027-02-23"))]);
        assert_eq!(february[0].at, "2027-02-18T05:00:00Z".parse().ok());
        // Of December both are asked, and of November only what is out.
        let (soon, out) = (ask(23, "coming_soon_only", 1796083200, 1798761600), ask(12, "released_only", 1796083200, 1798761600));
        let rec = Recorded::new(&[(&soon, 200, Some("steam-month.json")), (&out, 200, Some("steam-month.json"))]);
        let december: Vec<String> = month(&rec, None, Game, &asking(of("2026-12-01"))).unwrap().into_iter().map(|o| o.found.title).collect();
        assert_eq!(december, ["Persona 4 Revival", "Persona 4 Revival", "Outward 2", "Outward 2", "Fable", "Fable"]);
        let rec = Recorded::new(&[(&ask(12, "released_only", 1793491200, 1796083200), 200, Some("steam-month.json"))]);
        assert_eq!(month(&rec, None, Game, &asking(of("2026-11-01"))).unwrap().len(), 3);
    }
}
