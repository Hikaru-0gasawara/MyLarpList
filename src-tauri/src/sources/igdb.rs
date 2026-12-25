//! IGDB: games of every platform, with the key of a Twitch application: `client id:client secret`.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use serde_json::Value;

use super::dated::{Asking, Out};
use super::lists::{is_number, topics, word, Wanted};
use super::order::{empty, TITLE, YEAR};
use super::text::{about, encode, facts, fold, offset, rating, year_of, youtube, PAGE};
use crate::found::{Details, Extra, Found, Person, Release, Trailer, PEOPLE_MAX};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.igdb.com/v4";
const TOKEN: &str = "https://id.twitch.tv/oauth2/token";
const GONE: NetError = NetError::Said("IGDB does not have this game any more.");
const REFUSED: NetError = NetError::Status(401);
/// The types that are works: a main game, a standalone expansion, a remake, a remaster and an expanded game. The others are parts of a game, bundles, mods and ports.
const TYPES: &str = "(0,4,8,9,10)";
/// The theme of the erotic games.
const EROTIC: u64 = 42;
/// The number of Steam among the other sites it knows the games of.
const STEAM: u64 = 1;
const FOUND_FIELDS: &str = "name,first_release_date,release_dates.date,release_dates.date_format,themes,cover.image_id,involved_companies.developer,involved_companies.company.name";
const FIELDS: &str = "name,summary,storyline,first_release_date,release_dates.date,release_dates.date_format,game_status,cover.image_id,genres.name,platforms.name,\
involved_companies.developer,involved_companies.publisher,involved_companies.company.name,rating,rating_count,external_games.uid,external_games.external_game_source,videos.name,videos.video_id,\
game_modes.name,multiplayer_modes.onlinemax,multiplayer_modes.offlinemax,alternative_names.name,age_ratings.organization,age_ratings.rating_category.rating";

/// Each key with its token, and until when it is good. Only in memory: it is as secret as the key.
static TOKENS: Mutex<Vec<(String, String, Instant)>> = Mutex::new(vec![]);

/// The token of this key, asked for once and kept. `refused` is one the site no longer takes.
fn token(f: &dyn Fetch, key: &str, refused: Option<&str>) -> Result<String, NetError> {
    // Locked until the answer comes, so that two calls at the same time ask for one token.
    let mut all = TOKENS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(_, token, until)| Some(token.as_str()) != refused && Instant::now() < *until);
    if let Some((_, token, _)) = all.iter().find(|(k, ..)| k == key) {
        return Ok(token.clone());
    }
    let (id, secret) = key.split_once(':').ok_or(REFUSED)?;
    let body = format!("client_id={}&client_secret={}&grant_type=client_credentials", encode(id.trim()), encode(secret.trim()));
    let reply = f.post_json(TOKEN, &[("Content-Type", "application/x-www-form-urlencoded")], &body).map_err(|e| match e {
        // Twitch answers 400 to an id it does not know, and 403 to a wrong secret.
        NetError::Status(400) => REFUSED,
        other => other,
    })?;
    let reply: Value = serde_json::from_slice(&reply.body).map_err(|_| NetError::Unreadable)?;
    let token = reply["access_token"].as_str().ok_or(NetError::Unreadable)?.to_string();
    // It is good for about two months. A minute less, so that it does not end on the way.
    let good = Duration::from_secs(reply["expires_in"].as_u64().unwrap_or(0).min(60 * 24 * 60 * 60).saturating_sub(60));
    all.push((key.to_string(), token.clone(), Instant::now() + good));
    Ok(token)
}

/// One query. A token can end before its time: a new one is asked for, once.
fn ask(f: &dyn Fetch, key: Option<&str>, about: &str, query: &str) -> Result<Value, NetError> {
    let key = key.ok_or(NetError::Refused)?;
    let id = key.split(':').next().unwrap_or_default().trim();
    let send = |token: &str| f.post_json(&format!("{API}/{about}"), &[("Client-ID", id), ("Authorization", &format!("Bearer {token}")), ("Content-Type", "text/plain")], query);
    let first = token(f, key, None)?;
    let reply = match send(&first) {
        Err(REFUSED) => send(&token(f, key, Some(&first))?)?,
        other => other?,
    };
    serde_json::from_slice(&reply.body).map_err(|_| NetError::Unreadable)
}

/// The cheapest call that needs the key, with a new token: an old one may still work after its secret was changed.
pub fn check(f: &dyn Fetch, key: &str) -> Result<(), NetError> {
    TOKENS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, ..)| k != key);
    ask(f, Some(key), "games", "fields id; limit 1;").map(|_| ())
}

pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    // A quote would end the text, and they do not say how to write one inside it.
    list(f, key, t, page, adult, &format!("search \"{}\";", text.replace(['"', '\\'], " ")), "")
}

/// The games with the most ratings, of people and of critics, best known first.
pub fn popular(f: &dyn Fetch, key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    list(f, key, t, page, adult, "sort total_rating_count desc;", " & total_rating_count > 0")
}

/// The numbers of its themes, by the topic each one is.
const THEMES: [(&str, u64); 12] = [("Action", 1), ("Fantasy", 17), ("Sci-fi", 18), ("Horror", 19), ("Thriller", 20), ("Survival", 21), ("History", 22), ("Comedy", 27), ("Drama", 31), ("War", 39), ("Mystery", 43), ("Romance", 44)];

fn second(day: NaiveDate) -> i64 {
    day.and_time(chrono::NaiveTime::MIN).and_utc().timestamp()
}

/// The order of a list and what narrows it.
fn query(t: MediaType, w: &Wanted) -> Option<(String, String)> {
    if t != MediaType::Game {
        return None;
    }
    // Before a game is out there are only those who wait for it, which it calls hypes.
    let awaited = |only: String| Some(("sort hypes desc;".to_string(), format!(" & hypes > 0 & {only}")));
    match w {
        Wanted::Best => Some(("sort total_rating desc;".into(), " & total_rating_count > 100".into())),
        Wanted::Topic(topic) => word(&THEMES, topic).map(|id| ("sort total_rating_count desc;".into(), format!(" & total_rating_count > 0 & themes = ({id})"))),
        Wanted::New(day) => awaited(format!("first_release_date >= {} & first_release_date < {}", second(*day - Days::new(60)), second(*day + Days::new(1)))),
        Wanted::Soon(day) => awaited(format!("first_release_date >= {}", second(*day + Days::new(1)))),
        // `listed` asks for the game itself, which names them.
        Wanted::Like(code) => is_number(code).then(Default::default),
        Wanted::Chapters => None,
    }
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    query(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (order, only) = query(t, w).ok_or(NetError::Refused)?;
    let Wanted::Like(code) = w else { return list(f, key, t, page, adult, &order, &only) };
    let fields: Vec<String> = FOUND_FIELDS.split(',').map(|name| format!("similar_games.{name}")).collect();
    let reply = ask(f, key, "games", &format!("fields {}; where id = {code}; limit 1;", fields.join(",")))?;
    let found = each(&reply.as_array().ok_or(NetError::Unreadable)?.first().unwrap_or(&Value::Null)["similar_games"]).filter_map(|game| one(game, t)).filter(|f| adult || !f.adult).collect();
    Ok((found, false))
}

/// The games that come out on a day of this month for the first time, the most awaited first.
pub fn month(f: &dyn Fetch, key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let only = format!(" & (hypes > 0 | total_rating_count > 0) & first_release_date >= {} & first_release_date < {}", second(first), second(last + Days::new(1)));
    let (found, _) = list(f, key, t, 1, a.adult, "sort hypes desc;", &only)?;
    Ok(found.into_iter().filter(|g| g.on.is_some()).map(|g| Out::new(g, "work")).collect())
}

/// A page of games, and whether there is another. An edition of a game is not one more game.
fn list(f: &dyn Fetch, key: Option<&str>, t: MediaType, page: u32, adult: bool, order: &str, only: &str) -> Result<(Vec<Found>, bool), NetError> {
    let clean = if adult { String::new() } else { format!(" & (themes = null | themes != ({EROTIC}))") };
    let reply = ask(f, key, "games", &format!("{order} fields {FOUND_FIELDS}; where game_type = {TYPES} & version_parent = null{only}{clean}; limit {PAGE}; offset {};", offset(page, PAGE)))?;
    let games = reply.as_array().ok_or(NetError::Unreadable)?;
    Ok((games.iter().filter_map(|game| one(game, t)).collect(), games.len() == PAGE))
}

fn one(game: &Value, t: MediaType) -> Option<Found> {
    let out = day(&game["first_release_date"]);
    let has = |id: u64| each(&game["themes"]).any(|theme| *theme == id);
    Some(Found {
        source: "igdb".into(),
        code: game["id"].as_u64()?.to_string(),
        media_type: t,
        title: game["name"].as_str()?.to_string(),
        year: out.map(|d| d.year()),
        creator: companies(game, "developer").unwrap_or_default(),
        thumb: picture(&game["cover"], "t_cover_big"),
        adult: has(EROTIC),
        anime_like: false,
        topics: topics(&THEMES, has),
        on: start(game).filter(|d| d.len() == 10), // only a day they know, not the last one of "2027"
    })
}

fn each(all: &Value) -> impl Iterator<Item = &Value> {
    all.as_array().into_iter().flatten()
}

fn day(at: &Value) -> Option<NaiveDate> {
    DateTime::from_timestamp(at.as_i64()?, 0).map(|d| d.date_naive())
}

/// The name of each, joined.
fn names<'a>(all: impl Iterator<Item = &'a Value>, separator: &str) -> Option<String> {
    let mut out: Vec<&str> = vec![];
    for name in all.filter_map(|x| x["name"].as_str()) {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    (!out.is_empty()).then(|| out.join(separator))
}

/// Who made it, or who sells it.
fn companies(game: &Value, job: &str) -> Option<String> {
    names(each(&game["involved_companies"]).filter(|c| c[job] == true).map(|c| &c["company"]), ", ")
}

fn picture(image: &Value, size: &str) -> Option<String> {
    let id = image["image_id"].as_str().filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))?;
    Some(format!("https://images.igdb.com/igdb/image/upload/{size}/{id}.jpg"))
}

/// The day it first came out, only as exact as they know it: a game of "2027" has the last day of that year.
fn start(game: &Value) -> Option<String> {
    let first = &game["first_release_date"];
    let said = match each(&game["release_dates"]).filter(|r| r["date"] == *first).filter_map(|r| r["date_format"].as_u64()).min() {
        None | Some(0) => 10,
        Some(1) => 7,
        Some(_) => 4,
    };
    day(first)?.to_string().get(..said).map(str::to_string)
}

/// "1", or up to how many: "1–4".
fn players(game: &Value) -> Option<String> {
    let alone = each(&game["game_modes"]).any(|m| m["name"] == "Single player");
    if alone && each(&game["game_modes"]).count() == 1 {
        return Some("1".into());
    }
    let most = each(&game["multiplayer_modes"]).flat_map(|m| [&m["onlinemax"], &m["offlinemax"]]).filter_map(Value::as_u64).max().filter(|n| *n > 1)?;
    Some(if alone { format!("1–{most}") } else if most == 2 { "2".into() } else { format!("2–{most}") })
}

/// The rating of Brazil, else the one of the United States, else the one of Europe.
fn age_rating(game: &Value) -> Option<String> {
    [(6, ""), (1, "ESRB "), (2, "PEGI ")].iter().find_map(|(who, said)| {
        let one = each(&game["age_ratings"]).find(|r| r["organization"] == *who)?;
        Some(format!("{said}{}", one["rating_category"]["rating"].as_str()?))
    })
}

/// One call for all: the game, how long it takes and its characters.
pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let id: u64 = code.parse().map_err(|_| GONE)?;
    let reply = ask(
        f,
        key,
        "multiquery",
        &format!(
            "query games \"game\" {{ fields {FIELDS}; where id = {id}; limit 1; }}; query game_time_to_beats \"time\" {{ fields hastily,normally; where game_id = {id}; limit 1; }}; \
             query characters \"cast\" {{ fields name,mug_shot.image_id; where games = ({id}); limit {PEOPLE_MAX}; }};"
        ),
    )?;
    let part = |name: &str| reply.as_array().and_then(|all| all.iter().find(|p| p["name"] == name)).map(|p| &p["result"]).unwrap_or(&Value::Null);
    let game = part("game").as_array().ok_or(NetError::Unreadable)?.first().ok_or(GONE)?;
    let title = game["name"].as_str().ok_or(NetError::Unreadable)?.to_string();
    let date = day(&game["first_release_date"]);
    let creator = companies(game, "developer").unwrap_or_default();
    // To the end of the story, else with some of the rest too.
    let time = &part("time")[0];
    let seconds = [&time["hastily"], &time["normally"]].into_iter().filter_map(Value::as_u64).find(|s| *s > 0);
    let votes = game["rating_count"].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    // The other editions it sells have a code too, and the game itself came first.
    let steam = each(&game["external_games"]).filter(|e| e["external_game_source"] == STEAM).filter_map(|e| e["uid"].as_str()?.parse::<u64>().ok()).min();
    let cast = each(part("cast")).filter_map(|c| Some(Person { name: c["name"].as_str()?.to_string(), role: String::new(), photo: picture(&c["mug_shot"], "t_cover_big") })).collect::<Vec<_>>();
    let is_trailer = |v: &&Value| v["name"].as_str().is_some_and(|n| n.to_lowercase().contains("trailer"));
    let trailer = each(&game["videos"]).find(is_trailer).or_else(|| each(&game["videos"]).next()).and_then(|v| Some(Trailer { url: youtube(v["video_id"].as_str()?)?, name: v["name"].as_str().unwrap_or("Trailer").to_string() }));
    let sections = [
        (!cast.is_empty()).then_some(Extra::Cast(cast)),
        trailer.map(Extra::Trailer),
        facts([
            ("developer", Some(creator.clone()).filter(|c| !c.is_empty())),
            ("publisher", companies(game, "publisher")),
            ("platforms", names(each(&game["platforms"]), ", ")),
            ("players", players(game)),
            ("time_to_beat", seconds.map(|s| about((s + 1800) / 3600))),
            ("start", start(game)),
            ("age_rating", age_rating(game)),
            ("also_known_as", names(each(&game["alternative_names"]).filter(|n| n["name"] != title.as_str()), "; ")),
        ]),
    ];
    Ok(Details {
        year: date.map(|d| d.year()),
        synopsis: ["summary", "storyline"].iter().find_map(|k| game[*k].as_str()).unwrap_or_default().trim().to_string(),
        cover: picture(&game["cover"], "t_cover_big_2x"),
        genres: each(&game["genres"]).filter_map(|g| g["name"].as_str()).map(str::to_string).collect(),
        release: match (game["game_status"].as_u64(), date) {
            // Alpha, beta and early access.
            (Some(2..=4), _) => Some(Release::Running),
            // Shut down, cancelled, and no longer sold.
            (Some(5 | 6 | 8), _) => Some(Release::Ended),
            (_, Some(day)) => Some(if day > Utc::now().date_naive() { Release::Upcoming } else { Release::Ended }),
            _ => None,
        },
        codes: steam.map(|n| ("steam".to_string(), n.to_string())).into_iter().collect(),
        ratings: votes.and(game["rating"].as_f64()).map(|v| rating("igdb", v, 100, votes, None)).into_iter().collect(),
        extras: sections.into_iter().flatten().map(|e| ("igdb".to_string(), e)).collect(),
        title,
        creator,
        ..empty("igdb", code, t)
    })
}

/// By its own code, else by its code at Steam, else by its title when only one game has it.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let code = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.as_str());
    if let Some(own) = code("igdb") {
        // Another Source gave this code, and it can be an old one.
        return details(f, key, t, own).map(Some).or_else(|e| if e == GONE { Ok(None) } else { Err(e) });
    }
    if let Some(steam) = code("steam").and_then(|c| c.parse::<u64>().ok()) {
        let reply = ask(f, key, "external_games", &format!("fields game; where uid = \"{steam}\" & external_game_source = {STEAM} & game.game_type = {TYPES} & game.version_parent = null; limit 10;"))?;
        let mut games: Vec<u64> = each(&reply).filter_map(|e| e["game"].as_u64()).collect();
        games.sort_unstable();
        games.dedup();
        if let [one] = games[..] {
            return details(f, key, t, &one.to_string()).map(Some);
        }
    }
    let Some(title) = code(TITLE).filter(|title| !fold(title).is_empty()) else { return Ok(None) };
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
    use crate::net::{Recorded, Reply};
    use crate::works::MediaType::Game;

    const KEY: &str = "example-id:example&secret";
    const TOKEN_CALL: &str = "POST https://id.twitch.tv/oauth2/token client_id=example-id&client_secret=example%26secret&grant_type=client_credentials";

    fn games(order: &str, only: &str, offset: usize) -> String {
        format!("POST {API}/games {order} fields {FOUND_FIELDS}; where game_type = (0,4,8,9,10) & version_parent = null{only}; limit 50; offset {offset};")
    }

    fn game(id: u32) -> String {
        format!("POST {API}/multiquery query games \"game\" {{ fields {FIELDS}; where id = {id}; limit 1; }}; query game_time_to_beats \"time\" {{ fields hastily,normally; where game_id = {id}; limit 1; }}; query characters \"cast\" {{ fields name,mug_shot.image_id; where games = ({id}); limit 20; }};")
    }

    fn at_steam(code: &str) -> String {
        format!("POST {API}/external_games fields game; where uid = \"{code}\" & external_game_source = 1 & game.game_type = (0,4,8,9,10) & game.version_parent = null; limit 10;")
    }

    /// Answers the calls of the API with these statuses in turn, and each call for a token with a new one. Keeps the token of each call.
    struct Site {
        statuses: Mutex<Vec<u16>>,
        token_status: u16,
        calls: Mutex<Vec<String>>,
    }

    impl Site {
        fn new(token_status: u16, statuses: &[u16]) -> Self {
            Site { statuses: Mutex::new(statuses.to_vec()), token_status, calls: Mutex::new(vec![]) }
        }
    }

    impl Fetch for Site {
        fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<Reply, NetError> {
            panic!("IGDB only takes POST")
        }

        fn post_json(&self, url: &str, headers: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            let header = |name: &str| headers.iter().find(|(n, _)| *n == name).map_or("", |(_, v)| v);
            let mut calls = self.calls.lock().unwrap();
            let (status, body) = if url == TOKEN {
                assert_eq!(header("Content-Type"), "application/x-www-form-urlencoded");
                calls.push("token".into());
                (self.token_status, format!(r#"{{"access_token":"t{}","expires_in":5000}}"#, calls.len()))
            } else {
                assert!(!url.contains('?'));
                calls.push(format!("{} {}", header("Client-ID"), header("Authorization")));
                (self.statuses.lock().unwrap().remove(0), "[]".into())
            };
            if status == 200 { Ok(Reply { status, body: body.into_bytes() }) } else { Err(NetError::Status(status)) }
        }
    }

    #[test]
    fn a_result_has_a_day_only_when_the_day_is_known() {
        let on = |format: Option<u64>| {
            let game = serde_json::json!({ "id": 7, "name": "Example", "first_release_date": 1830211200, "release_dates": [{ "date": 1830211200, "date_format": format }] });
            let found = one(&game, Game).unwrap();
            (found.year, found.on)
        };
        assert_eq!((on(Some(0)), on(None)), ((Some(2027), Some("2027-12-31".into())), (Some(2027), Some("2027-12-31".into()))));
        assert!([1, 2, 3].iter().all(|format| on(Some(*format)) == (Some(2027), None)), "a month, a year or a quarter");
    }

    #[test]
    fn one_token_serves_all_calls_until_it_is_refused_and_then_another_is_asked_for_once() {
        let key = Some("renew:secret");
        let site = Site::new(200, &[200, 200, 401, 200, 401, 401]);
        for _ in 0..3 {
            popular(&site, key, Game, 1, true).unwrap();
        }
        assert_eq!(*site.calls.lock().unwrap(), ["token", "renew Bearer t1", "renew Bearer t1", "renew Bearer t1", "token", "renew Bearer t5"]);
        assert_eq!(popular(&site, key, Game, 1, true).unwrap_err(), NetError::Status(401));
    }

    #[test]
    fn a_key_check_asks_for_a_new_token_and_says_when_the_id_or_the_secret_is_refused() {
        let site = Site::new(200, &[200, 200]);
        check(&site, "check:secret").unwrap();
        check(&site, "check:secret").unwrap();
        assert_eq!(site.calls.lock().unwrap().iter().filter(|c| *c == "token").count(), 2);
        assert_eq!(check(&Site::new(400, &[]), "wrong-id:secret"), Err(NetError::Status(401)));
        assert_eq!(check(&Site::new(403, &[]), "id:wrong-secret"), Err(NetError::Status(403)));
        assert_eq!(check(&Site::new(500, &[]), "id:secret"), Err(NetError::Status(500)));
        assert_eq!(check(&Site::new(200, &[]), "no-secret"), Err(NetError::Status(401)));
        assert_eq!(search(&Site::new(200, &[]), None, Game, "x", 1, true).unwrap_err(), NetError::Refused);
    }

    #[test]
    fn a_search_asks_for_works_only_and_leaves_erotic_games_out_unless_asked() {
        let rec = Recorded::new(&[
            (TOKEN_CALL, 200, Some("igdb-token.json")),
            (&games("search \"a  b \";", " & (themes = null | themes != (42))", 50), 200, Some("igdb-search-hand.json")),
            (&games("sort total_rating_count desc;", " & total_rating_count > 0", 0), 200, Some("igdb-search-hand.json")),
        ]);
        // a quote in the text cannot end it
        let (found, more) = search(&rec, Some(KEY), Game, "a \"b\"", 2, false).unwrap();
        assert_eq!((found[0].code.as_str(), found[0].title.as_str(), found[0].year, found[0].creator.as_str(), found[0].adult, more), ("11", "Example Quest", Some(2020), "Example Studio", false, false));
        assert_eq!(found[0].thumb.as_deref(), Some("https://images.igdb.com/igdb/image/upload/t_cover_big/co1abc.jpg"));
        let (found, _) = popular(&rec, Some(KEY), Game, 1, true).unwrap();
        assert_eq!((found[1].year, found[1].adult, &found[1].thumb), (None, true, &None), "a strange picture is no picture");
    }

    #[test]
    fn a_game_comes_whole_in_one_call() {
        let rec = Recorded::new(&[(TOKEN_CALL, 200, Some("igdb-token.json")), (&game(11), 200, Some("igdb-game-hand.json"))]);
        let d = details(&rec, Some(KEY), Game, "11").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.release, d.total), ("Example Quest", Some(2020), "Example Studio", Some(Release::Ended), None));
        assert_eq!((d.synopsis.as_str(), d.cover.as_deref()), ("A hero climbs out of the underworld.", Some("https://images.igdb.com/igdb/image/upload/t_cover_big_2x/co1abc.jpg")));
        assert_eq!(d.genres, ["Role-playing (RPG)", "Adventure"]);
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].votes), ("igdb", "87.5/100", Some(1234)));
        assert_eq!(d.codes, [("steam".to_string(), "1145360".to_string())]);
        assert_eq!(
            facts_of(&d.extras),
            ["developer: Example Studio", "publisher: Example Studio, Example Press", "platforms: PC (Microsoft Windows), Nintendo Switch", "players: 1–4", "time_to_beat: About 22 hours", "start: 2020-09-17", "age_rating: 14", "also_known_as: 例のクエスト; EQ"]
        );
        let person = |name: &str, photo: Option<&str>| Person { name: name.into(), role: String::new(), photo: photo.map(str::to_string) };
        assert_eq!(d.extras[0].1, Extra::Cast(vec![person("The Keeper", Some("https://images.igdb.com/igdb/image/upload/t_cover_big/ch1abc.jpg")), person("The Tide", None)]));
        assert_eq!(d.extras[1].1, Extra::Trailer(Trailer { url: "https://www.youtube.com/watch?v=bbbbbbbbbbb".into(), name: "Launch Trailer".into() }));
    }

    #[test]
    fn a_game_with_little_known_says_only_what_is_known() {
        let rec = Recorded::new(&[(TOKEN_CALL, 200, Some("igdb-token.json")), (&game(12), 200, Some("igdb-game-bare-hand.json")), (&game(9), 200, Some("igdb-game-none.json"))]);
        let d = details(&rec, Some(KEY), Game, "12").unwrap();
        assert_eq!((d.synopsis.as_str(), d.release, d.total, &d.cover, d.ratings.len(), d.codes.len()), ("The hero goes back.", Some(Release::Upcoming), None, &None, 0, 0));
        // only the year is known, though the date they give has a day
        assert_eq!((facts_of(&d.extras), d.extras.len()), (vec!["start: 2099".to_string()], 1));
        assert_eq!(details(&rec, Some(KEY), Game, "9").unwrap_err(), GONE);
        assert_eq!(details(&rec, Some(KEY), Game, "9; fields *").unwrap_err(), GONE);
    }

    #[test]
    fn a_lookup_goes_by_the_code_at_steam_and_by_a_title_only_when_one_game_has_it() {
        let by_title = |title: &str| games(&format!("search \"{title}\";"), "", 0);
        let rec = Recorded::new(&[
            (TOKEN_CALL, 200, Some("igdb-token.json")),
            (&at_steam("1145360"), 200, Some("igdb-external-hand.json")),
            (&at_steam("5"), 200, Some("igdb-external-two-hand.json")),
            (&by_title("Same Name"), 200, Some("igdb-search-hand.json")),
            (&by_title("Example Quest 3"), 200, Some("igdb-search-hand.json")),
            (&by_title("example quest"), 200, Some("igdb-search-hand.json")),
            (&game(11), 200, Some("igdb-game-hand.json")),
            (&game(9), 200, Some("igdb-game-none.json")),
        ]);
        let code = |codes: &[(&str, &str)]| lookup(&rec, Some(KEY), Game, &codes.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect::<Vec<_>>()).unwrap().map(|d| d.code);
        for codes in [&[("igdb", "11")][..], &[("title", "Other"), ("steam", "1145360")], &[("title", "example quest")]] {
            assert_eq!(code(codes).as_deref(), Some("11"), "{codes:?}");
        }
        for codes in [&[("steam", "5"), ("title", "Same Name")][..], &[("title", "Example Quest 3")], &[("vndb", "v1")], &[("igdb", "9")]] {
            assert_eq!(code(codes), None, "{codes:?}");
        }
    }

    #[test]
    fn the_lists_of_igdb_are_narrowed_by_theme_score_and_day() {
        let day = "2026-12-22".parse().unwrap();
        let lists = [
            (Wanted::Best, "sort total_rating desc;", " & total_rating_count > 100"),
            (Wanted::Topic("Horror".into()), "sort total_rating_count desc;", " & total_rating_count > 0 & themes = (19)"),
            (Wanted::New(day), "sort hypes desc;", " & hypes > 0 & first_release_date >= 1792713600 & first_release_date < 1797984000"),
            (Wanted::Soon(day), "sort hypes desc;", " & hypes > 0 & first_release_date >= 1797984000"),
        ];
        for (wanted, order, only) in lists {
            let rec = Recorded::new(&[(TOKEN_CALL, 200, Some("igdb-token.json")), (&games(order, &format!("{only} & (themes = null | themes != (42))"), 0), 200, Some("igdb-search-hand.json"))]);
            let (found, _) = listed(&rec, Some(KEY), Game, &wanted, 1, false).unwrap();
            assert_eq!((&found[0].topics, found[0].on.as_deref()), (&vec!["Action".to_string(), "Fantasy".into()], Some("2020-09-17")), "{wanted:?}");
        }
        let alike = format!("POST {API}/games fields {}; where id = 7; limit 1;", FOUND_FIELDS.split(',').map(|f| format!("similar_games.{f}")).collect::<Vec<_>>().join(","));
        let rec = Recorded::new(&[(TOKEN_CALL, 200, Some("igdb-token.json")), (&alike, 200, Some("igdb-similar-hand.json"))]);
        let titles = |adult| listed(&rec, Some(KEY), Game, &Wanted::Like("7".into()), 1, adult).unwrap().0.into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!((titles(false), titles(true).len()), (vec!["Example Quest".to_string()], 2));
        assert!(!gives(Game, &Wanted::Like("7; fields *".into())) && !gives(Game, &Wanted::Topic("Cyberpunk".into())));
    }

    #[test]
    fn the_games_of_a_month_are_those_with_a_day() {
        use crate::sources::dated::{asking, told, Span};
        let only = " & (hypes > 0 | total_rating_count > 0) & first_release_date >= 1801440000 & first_release_date < 1803859200 & (themes = null | themes != (42))";
        let rec = Recorded::new(&[(TOKEN_CALL, 200, Some("igdb-token.json")), (&games("sort hypes desc;", only, 0), 200, Some("igdb-month-hand.json"))]);
        let all = month(&rec, Some(KEY), Game, &asking(Span::month("2027-02-01".parse().unwrap()))).unwrap();
        assert_eq!(told(&all), [("Persona 4 Revival", "work", None, Some("2027-02-18")), ("Only on a Console", "work", None, Some("2027-02-19"))]);
    }
}
