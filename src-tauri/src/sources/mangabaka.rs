//! MangaBaka: manga, no key. It asks for its name and a link wherever its data shows.
//! It repeats the scores of AniList, MyAnimeList and others, but says that it cannot pass those on: they stay out.
use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::dated::{Asking, Out};
use super::lists::whole_day;
use super::order::empty;
use super::synopsis::{portuguese, tidy};
use super::text::{crew, encode, exact_first, facts, fold, get_json, plain, pretty, rating, take, year_of, PAGE};
use super::wikitext::cut;
use crate::found::{Details, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.mangabaka.org/v1";

fn names(v: &Value) -> Vec<&str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).collect()
}

/// The first title that is `right`, of those they hold in many languages.
fn title_in<'a>(s: &'a Value, right: impl Fn(&Value) -> bool) -> Option<&'a str> {
    s["titles"].as_array()?.iter().find(|t| right(t)).and_then(|t| t["title"].as_str())
}

/// The title of the English edition, or else the one they show, which is most often romanized, or else the native one: where they have no romanized title they show a notice.
fn title(s: &Value) -> Option<&str> {
    let official = |t: &Value| t["language"] == "en" && t["is_primary"] == true && t["traits"].as_array().is_some_and(|all| all.iter().any(|x| x == "official"));
    let native = |t: &Value| t["traits"].as_array().is_some_and(|all| all.iter().any(|x| x == "native"));
    title_in(s, official).or_else(|| s["title"].as_str()).filter(|t| !t.trim().is_empty() && !t.starts_with("unknown title")).or_else(|| title_in(s, native)).filter(|t| !t.trim().is_empty())
}

/// The cover, only in a width they make: any other is refused.
fn cover(s: &Value, width: u32) -> Option<String> {
    let made = s["cover"]["url_template"].as_str().filter(|u| u.starts_with("https://"))?;
    Some(made.replace("{width}", &width.to_string()).replace("{format}", "jpg"))
}

fn adult(s: &Value) -> bool {
    matches!(s["content_rating"].as_str(), Some("erotica" | "pornographic"))
}

/// The story alone. Their notes and credits are written in a way `tidy` does not know, and a line may be only a link to the original.
fn story(text: &str) -> String {
    // Its marks: "*One Piece*", "\\[Tezuka\\]", "[color=blue]…[/color]".
    let text = plain(&cut(&text.replace("\\[", "[").replace("\\]", "]").replace("[/color]", ""), "[color=", "]")).replace(['*', '\\'], "");
    let not_story = |line: &str| {
        let line = line.trim_start().to_lowercase();
        ["source:", "note:", "notes:", "[original ", "[official "].iter().any(|w| line.starts_with(w))
    };
    tidy(&text.lines().take_while(|l| !not_story(l)).collect::<Vec<_>>().join("\n"))
}

/// A date of `published`, only its year when they guessed the rest.
fn date(s: &Value, which: &str) -> Option<String> {
    let day = s["published"][format!("{which}_date")].as_str()?;
    let known = if s["published"][format!("{which}_date_is_estimated")] == true { day.get(..4)? } else { day };
    Some(known.to_string())
}

/// MangaUpdates writes its codes in base 36 in its addresses, and as numbers everywhere else.
fn base36(mut n: u64) -> String {
    let mut out = vec![];
    while n > 0 {
        out.extend(char::from_digit((n % 36) as u32, 36));
        n /= 36;
    }
    out.iter().rev().collect()
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adults: bool) -> Result<(Vec<Found>, bool), NetError> {
    let reply = get_json(f, &format!("{API}/series/search?q={}&limit={PAGE}&page={page}&type_not=novel{}", encode(text), clean(adults)))?;
    let hits = reply["data"].as_array().ok_or(NetError::Unreadable)?;
    let found = hits.iter().filter_map(|s| one(s, t, adults)).collect();
    Ok((exact_first(found, text), reply["pagination"]["next"].is_string()))
}

fn clean(adults: bool) -> &'static str {
    if adults { "" } else { "&not_content_rating=erotica&not_content_rating=pornographic" }
}

fn one(s: &Value, t: MediaType, adults: bool) -> Option<Found> {
    (adults || !adult(s)).then_some(())?;
    Some(Found {
        source: "mangabaka".into(),
        code: s["id"].as_u64()?.to_string(),
        media_type: t,
        title: title(s)?.to_string(),
        year: s["year"].as_i64().map(|y| y as i32),
        creator: names(&s["authors"]).join(", "),
        thumb: cover(s, 240),
        adult: adult(s),
        anime_like: false,
        topics: vec![],
        on: None,
    })
}

/// The manga that began in a season, the best known first: two hundred of Japan, and a hundred of the webtoons of Korea and China, which would bury them.
pub fn season(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let mut out = vec![];
    for (types, pages) in [("type=manga", 2), ("type=manhwa&type=manhua", 1)] {
        for page in 1..=pages {
            let reply = get_json(f, &format!("{API}/series/search?published_start_date_lower={first}&published_start_date_upper={last}&{types}{}&sort_by=popularity_asc&limit=100&page={page}", clean(a.adult)))?;
            for s in reply["data"].as_array().ok_or(NetError::Unreadable)? {
                // A story of one chapter began and ended on the same day: it follows no season.
                if s["published"]["start_date"] == s["published"]["end_date"] {
                    continue;
                }
                let on = date(s, "start").filter(|d| d.len() == 10);
                out.extend(one(s, t, a.adult).map(|found| Out::new(Found { on, ..found }, s["type"].as_str().unwrap_or("manga"))));
            }
            if !reply["pagination"]["next"].is_string() {
                break;
            }
        }
    }
    Ok(out)
}

/// How far ahead the volumes are read, and in how many pages at most: about two hundred and thirty come out a month.
const AHEAD: u32 = 60;
const PAGES: u32 = 12;

/// The volumes of the English editions that come out in the next weeks, those of the best known series first. Nobody without a key has the ones of Japan by their day.
pub fn ahead(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let mut volumes = vec![];
    for page in 1..=PAGES {
        let mut reply = get_json(f, &format!("{API}/works/upcoming?days={AHEAD}&limit=50&page={page}"))?;
        let more = reply["pagination"]["next"].is_string();
        volumes.extend(take(&mut reply, "data").as_array_mut().map(std::mem::take).ok_or(NetError::Unreadable)?);
        if !more {
            break;
        }
    }
    // A volume does not say what its series is: a novel, or an adult one.
    let mut ids: Vec<u64> = volumes.iter().filter_map(|v| v["series_id"].as_u64()).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut series = HashMap::new();
    for some in ids.chunks(50) {
        let asked: Vec<String> = some.iter().map(|id| format!("id={id}")).collect();
        let mut reply = get_json(f, &format!("{API}/series/batch?{}", asked.join("&")))?;
        for s in take(&mut reply, "data").as_array_mut().map(std::mem::take).ok_or(NetError::Unreadable)? {
            series.extend(s["id"].as_u64().map(|id| (id, s)));
        }
    }
    let (mut out, mut seen) = (vec![], HashSet::new());
    for v in &volumes {
        let Some((id, s)) = v["series_id"].as_u64().and_then(|id| Some((id, series.get(&id)?))).filter(|(_, s)| s["type"] != "novel") else { continue };
        // On paper and to read on a screen are one volume. Another edition counts its own: the sixth omnibus is no sixth volume.
        let edition = v["collections"][0]["edition"]["name"].as_str().filter(|e| *e != "Standard Edition");
        let number = v["sequence_string"].as_str().filter(|n| *n != "0");
        let part = match (number, edition) {
            (Some(n), Some(e)) => Some(format!("{n} ({e})")),
            (n, e) => n.or(e).map(str::to_string),
        };
        let (Some(day), Some(found)) = (whole_day(&v["release_date"]), one(s, t, a.adult)) else { continue };
        if v["count_type"] == "main" && seen.insert((id, part.clone())) {
            let place = s["popularity"]["global"]["current"].as_u64().unwrap_or(u64::MAX);
            out.push((place, Out { part, ..Out::new(Found { on: Some(day), ..found }, "volume") }));
        }
    }
    out.sort_by_key(|(place, _)| *place);
    Ok(out.into_iter().map(|(_, o)| o).collect())
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let get = |id: &str| get_json(f, &format!("{API}/series/{}", encode(id)));
    let mut reply = get(code)?;
    // Two entries of one work become one, and the old code only says which.
    if let Some(id) = reply["data"]["merged_with"].as_u64() {
        reply = get(&id.to_string())?;
    }
    read(&reply["data"], t).map(|d| Details { code: code.to_string(), ..d })
}

fn read(s: &Value, t: MediaType) -> Result<Details, NetError> {
    let (Some(id), Some(title)) = (s["id"].as_u64(), title(s)) else { return Err(NetError::Unreadable) };
    let count = |key: &str| s[key].as_str().and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 0);
    let release = match s["status"].as_str() {
        Some("releasing" | "hiatus") => Some(Release::Running),
        Some("completed" | "cancelled") => Some(Release::Ended),
        Some("upcoming") => Some(Release::Upcoming),
        _ => None,
    };
    let ended = release == Some(Release::Ended);
    let (authors, artists) = (names(&s["authors"]), names(&s["artists"]));
    let made: Vec<_> = authors.iter().map(|n| ("Author", *n, None)).chain(artists.iter().map(|n| ("Artist", *n, None))).collect();
    let mut others: Vec<&str> = vec![];
    for other in [title_in(s, |t| t["language"] == "pt-br").or_else(|| title_in(s, |t| t["language"] == "pt")), s["romanized_title"].as_str()].into_iter().flatten() {
        if others.iter().chain([&title]).all(|have| fold(have) != fold(other)) {
            others.push(other);
        }
    }
    let first: Vec<&str> = s["publishers"].as_array().into_iter().flatten().filter(|p| p["type"] == "Original").filter_map(|p| p["name"].as_str()).collect();
    let text = |v: &Value| v.as_str().map(str::to_string);
    let facts = facts([
        ("format", s["type"].as_str().filter(|k| *k != "other").map(pretty)),
        ("publisher", Some(first.join(", ")).filter(|p| !p.is_empty())),
        ("language", text(&s["original_language"])),
        ("start", date(s, "start")),
        ("end", date(s, "end").filter(|_| ended)),
        ("also_known_as", Some(others.join("; ")).filter(|o| !o.is_empty())),
    ]);
    let ids = &s["source"];
    let manga = |key: &str| ids[key]["id"].as_u64().map(|n| format!("manga/{n}"));
    let updates = ids["manga_updates"]["id"].as_str().and_then(|id| u64::from_str_radix(id, 36).ok()).map(|n| n.to_string());
    let codes = [("myanimelist", manga("my_anime_list")), ("kitsu", manga("kitsu")), ("mangaupdates", updates)];
    let synopsis = story(s["description"].as_str().unwrap_or_default());
    let latest = count("total_chapters");
    Ok(Details {
        title: title.to_string(),
        original_title: text(&s["native_title"]),
        year: s["year"].as_i64().map(|y| y as i32).or_else(|| date(s, "start").as_deref().and_then(year_of)),
        creator: authors.join(", "),
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: cover(s, 720),
        genres: names(&s["genres"]).into_iter().map(|g| pretty(&g.replace('_', " "))).collect(),
        // The count of a running work is how many there are so far.
        total: latest.filter(|_| ended),
        volumes: count("final_volume"),
        release,
        latest: latest.map(|n| n.to_string()),
        latest_from: latest.map(|_| "mangabaka".to_string()),
        codes: codes.into_iter().filter_map(|(source, code)| Some((source.to_string(), code?))).collect(),
        ratings: s["rating"].as_f64().filter(|v| *v > 0.0).map(|v| rating("mangabaka", v, 100, None, None)).into_iter().collect(),
        extras: [crew(&made), facts].into_iter().flatten().map(|e| ("mangabaka".to_string(), e)).collect(),
        ..empty("mangabaka", &id.to_string(), t)
    })
}

/// By its own code, or by the code of another Source: it holds those of MyAnimeList, Kitsu and MangaUpdates.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let code = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.as_str());
    if let Some(own) = code("mangabaka") {
        return details(f, key, t, own).map(Some);
    }
    let manga = |source: &str, site: &str| code(source)?.strip_prefix("manga/").map(|id| format!("{site}/{}", encode(id)));
    let updates = || code("mangaupdates")?.parse().ok().map(|n| format!("manga-updates/{}", base36(n)));
    for path in [manga("myanimelist", "my-anime-list"), manga("kitsu", "kitsu"), updates()].into_iter().flatten() {
        let reply = match get_json(f, &format!("{API}/source/{path}")) {
            Err(NetError::Status(404)) => continue,
            reply => reply?,
        };
        let of_it: Vec<&Value> = reply["data"]["series"].as_array().ok_or(NetError::Unreadable)?.iter().filter(|s| s["state"] == "active" && s["type"] != "novel").collect();
        // Two entries for one code do not say which is the work.
        return match of_it[..] {
            [one] => read(one, t).map(Some),
            _ => Ok(None),
        };
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{facts_of, Person};
    use crate::net::Recorded;
    use crate::works::MediaType::Manga;

    const COVER: &str = "https://cdn.mangabaka.org/plain/w";

    fn pairs(codes: &[(&str, &str)]) -> Vec<(String, String)> {
        codes.iter().map(|(s, c)| (s.to_string(), c.to_string())).collect()
    }

    #[test]
    fn a_search_asks_for_no_novels_and_gives_adult_works_only_when_asked() {
        let url = "https://api.mangabaka.org/v1/series/search?q=one%20piece&limit=50&page=1&type_not=novel";
        let rec = Recorded::new(&[(&format!("{url}&not_content_rating=erotica&not_content_rating=pornographic"), 200, Some("mangabaka-search-hand.json")), (url, 200, Some("mangabaka-search-hand.json"))]);
        let (found, more) = search(&rec, None, Manga, "one piece", 1, false).unwrap();
        assert_eq!(found.iter().map(|f| (f.code.as_str(), f.title.as_str(), f.year, f.creator.as_str(), f.adult)).collect::<Vec<_>>(), [("377", "ONE PIECE", Some(1997), "Eiichirou Oda", false)]);
        assert!(more && found[0].thumb.as_deref().is_some_and(|u| u.starts_with(&format!("{COVER}240/")) && u.ends_with(".jpg")), "{:?}", found[0].thumb);
        let all = search(&rec, None, Manga, "one piece", 1, true).unwrap().0;
        assert_eq!(all.iter().map(|f| f.adult).collect::<Vec<_>>(), [false, true]);
    }

    #[test]
    fn a_whole_record_has_its_own_score_and_none_of_another_site() {
        let rec = Recorded::new(&[("https://api.mangabaka.org/v1/series/4024", 200, Some("mangabaka-series-attack-on-titan.json"))]);
        let d = details(&rec, None, Manga, "4024").unwrap();
        assert_eq!((d.title.as_str(), d.original_title.as_deref(), d.year, d.creator.as_str()), ("ATTACK ON TITAN", Some("進撃の巨人"), Some(2009), "Hajime Isayama"));
        assert_eq!(d.synopsis, "A boy who lives behind a high wall promises to see the sea.\n\nOne morning the wall is gone.");
        assert_eq!((d.release, d.total, d.volumes, d.latest.as_deref(), d.latest_from.as_deref()), (Some(Release::Ended), Some(141), Some(34), Some("141"), Some("mangabaka")));
        assert_eq!(d.ratings, [rating("mangabaka", 84.8984714285714, 100, None, None)], "not the ones of AniList or MyAnimeList");
        assert_eq!(d.codes, pairs(&[("myanimelist", "manga/23390"), ("kitsu", "manga/14916"), ("mangaupdates", "23393951235")]));
        assert_eq!(d.genres.last().map(String::as_str), Some("Suspense"));
        assert!(d.genres.contains(&"Award winning".to_string()));
        assert!(d.cover.as_deref().is_some_and(|u| u.starts_with(&format!("{COVER}720/"))));
        // The first day is a guess of theirs, so only its year is said.
        assert_eq!(facts_of(&d.extras), ["format: Manga", "publisher: Kodansha", "language: ja", "start: 2009", "end: 2021-04-09", "also_known_as: Ataque dos Titãs; Shingeki no Kyojin"]);
        assert_eq!(d.extras[0].1, crate::found::Extra::Crew(vec![Person { name: "Hajime Isayama".into(), role: "Author, Artist".into(), photo: None }]));
    }

    #[test]
    fn a_code_that_became_part_of_another_still_opens_the_work() {
        let at = |id: u32| format!("https://api.mangabaka.org/v1/series/{id}");
        let rec = Recorded::new(&[(&at(5), 200, Some("mangabaka-merged-hand.json")), (&at(4024), 200, Some("mangabaka-series-attack-on-titan.json"))]);
        let d = details(&rec, None, Manga, "5").unwrap();
        assert_eq!((d.code.as_str(), d.title.as_str()), ("5", "ATTACK ON TITAN"), "the list goes on with the code it has");
    }

    #[test]
    fn the_code_of_another_source_finds_the_work_and_a_running_one_has_no_total() {
        let at = |path: &str| format!("https://api.mangabaka.org/v1/source/{path}");
        let rec = Recorded::new(&[
            (&at("my-anime-list/13"), 200, Some("mangabaka-source-one-piece.json")),
            (&at("kitsu/38"), 200, Some("mangabaka-source-one-piece.json")),
            (&at("manga-updates/pb8uwds"), 200, Some("mangabaka-source-one-piece.json")),
            (&at("my-anime-list/1"), 404, None),
        ]);
        let find = |codes: &[(&str, &str)]| lookup(&rec, None, Manga, &pairs(codes)).unwrap();
        let d = find(&[("title", "One Piece"), ("mangaupdates", "55099564912"), ("myanimelist", "manga/13")]).unwrap();
        assert_eq!((d.code.as_str(), d.release, d.total, d.latest.as_deref(), d.volumes), ("377", Some(Release::Running), None, Some("1202"), Some(116)));
        assert!(!facts_of(&d.extras).iter().any(|f| f.starts_with("end")));
        assert_eq!(find(&[("kitsu", "manga/38")]), Some(d.clone()));
        assert_eq!(find(&[("mangaupdates", "55099564912")]), Some(d));
        assert_eq!(find(&[("title", "One Piece")]), None, "a title alone is not enough");
        assert_eq!(find(&[("myanimelist", "anime/21")]), None);
    }

    #[test]
    fn a_code_it_does_not_know_is_no_failure_and_a_reply_without_a_work_is() {
        let rec = Recorded::new(&[("https://api.mangabaka.org/v1/source/my-anime-list/1", 404, Some("mangabaka-none.json")), ("https://api.mangabaka.org/v1/series/9", 200, Some("mangabaka-none.json"))]);
        assert_eq!(lookup(&rec, None, Manga, &pairs(&[("myanimelist", "manga/1")])), Ok(None));
        assert_eq!(details(&rec, None, Manga, "9").unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn a_text_has_no_marks_and_a_notice_is_no_title() {
        assert_eq!(story("By the team of *One Piece*, \\[Tezuka\\] and [color=blue]*others*[/color].\n*Source: a site*"), "By the team of One Piece, [Tezuka] and others.");
        let native = serde_json::json!({ "title": "unknown title (please report on Discord)", "titles": [{ "language": "ko", "traits": ["official"], "title": "K" }, { "language": "ja", "traits": ["native"], "title": "J" }] });
        assert_eq!(title(&native), Some("J"));
        assert_eq!(title(&serde_json::json!({ "title": "unknown title (please report on Discord)" })), None);
    }

    #[test]
    fn a_code_it_does_not_know_does_not_hide_the_next_one() {
        let at = |path: &str| format!("https://api.mangabaka.org/v1/source/{path}");
        let rec = Recorded::new(&[(&at("my-anime-list/1"), 404, Some("mangabaka-none.json")), (&at("kitsu/38"), 200, Some("mangabaka-source-one-piece.json"))]);
        assert_eq!(lookup(&rec, None, Manga, &pairs(&[("myanimelist", "manga/1"), ("kitsu", "manga/38")])).unwrap().map(|d| d.code).as_deref(), Some("377"));
    }

    #[test]
    fn the_volumes_ahead_are_of_manga_each_once_the_best_known_first() {
        use crate::sources::dated::{asking, told, Span};
        let batch = format!("{API}/series/batch?id=83&id=512&id=2199&id=57790&id=61722&id=69738&id=104397");
        let rec = Recorded::new(&[(&format!("{API}/works/upcoming?days=60&limit=50&page=1"), 200, Some("mangabaka-upcoming.json")), (&batch, 200, Some("mangabaka-batch.json"))]);
        let all = ahead(&rec, None, Manga, &asking(Span::Ahead)).unwrap();
        // No novel, no adult one, and one row for what comes on paper and to read on a screen.
        assert_eq!(told(&all), [
            ("Blue Lock", "volume", Some("6 (Omnibus Edition)"), Some("2026-12-29")),
            ("Rent-A-Girlfriend", "volume", Some("40"), Some("2026-12-29")),
            ("Dungeon People", "volume", Some("7"), Some("2026-12-29")),
            ("Kirio Fan Club", "volume", Some("5"), Some("2026-12-29")),
            ("In Such a Small World", "volume", Some("Complete Edition"), Some("2026-12-29")),
        ]);
        let adults = ahead(&rec, None, Manga, &Asking { adult: true, ..asking(Span::Ahead) }).unwrap();
        assert!(adults.len() == 6 && adults.iter().any(|o| o.found.adult));
    }

    #[test]
    fn the_manga_of_a_season_began_in_it_and_have_more_than_one_chapter() {
        use crate::sources::dated::{asking, told, Span};
        let of = |types: &str| format!("{API}/series/search?published_start_date_lower=2026-10-01&published_start_date_upper=2026-12-31&{types}&not_content_rating=erotica&not_content_rating=pornographic&sort_by=popularity_asc&limit=100&page=1");
        let rec = Recorded::new(&[(&of("type=manga"), 200, Some("mangabaka-season-manga.json")), (&of("type=manhwa&type=manhua"), 200, Some("mangabaka-season-webtoons.json"))]);
        let all = season(&rec, None, Manga, &asking(Span::season("2026-12-23".parse().unwrap()))).unwrap();
        assert_eq!((all.len(), told(&all)[0]), (3, ("Can't Stop Thinking About Your Hair", "manga", None, Some("2026-10-05"))));
        assert_eq!(told(&all)[2], ("Hogamdoro Skill Boksa!", "manhwa", None, Some("2026-10-02")));
    }
}
