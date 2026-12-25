//! TVmaze: series, no key.
use std::collections::HashSet;

use chrono::{DateTime, Days, NaiveDate, Utc};
use serde_json::Value;

use super::dated::{Asking, Out};
use super::lists::Wanted;
use super::text::{crew, encode, facts, get_json, minutes, plain, rating, schedule, year_of};
use crate::found::{Details, Episode, Extra, Found, Person, Release, PEOPLE_MAX};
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

/// TVmaze answers only its best matches: there is no other page.
pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, _page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let reply = get_json(f, &format!("{API}/search/shows?q={}", encode(text)))?;
    let hits = reply.as_array().ok_or(NetError::Unreadable)?;
    Ok((hits.iter().filter_map(|hit| one(&hit["show"], t)).take(20).collect(), false))
}

fn one(show: &Value, t: MediaType) -> Option<Found> {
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
        topics: show["genres"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
        on: None,
    })
}

/// How many days ahead the premieres of Discover are read, and how many of them at most.
const AHEAD: u64 = 60;
const PREMIERES: usize = 50;

/// The only list it has is of every episode to come.
pub fn gives(t: MediaType, w: &Wanted) -> bool {
    t == MediaType::Series && matches!(w, Wanted::Soon(_))
}

/// The shows whose first season, or next one, starts in the coming weeks: the best known of them, the next to start first.
pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, _page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let Wanted::Soon(day) = w else { return Err(NetError::Refused) };
    let mut soon: Vec<Found> = vec![];
    for found in premieres(f, t, *day + Days::new(1), *day + Days::new(AHEAD))?.into_iter().map(|o| o.found) {
        if soon.len() < PREMIERES && !soon.iter().any(|s| s.code == found.code) {
            soon.push(found);
        }
    }
    soon.sort_by(|a, b| a.on.cmp(&b.on));
    Ok((soon, false))
}

/// What is not a story nor a documentary (the news, a match, a talk show) starts no season worth a day.
const KINDS: [&str; 4] = ["Scripted", "Animation", "Documentary", "Reality"];

/// The seasons that start in these days, the best known shows first.
fn premieres(f: &dyn Fetch, t: MediaType, from: NaiveDate, to: NaiveDate) -> Result<Vec<Out>, NetError> {
    let reply = get_json(f, &format!("{API}/schedule/full"))?;
    let mut all: Vec<(u64, Out)> = vec![];
    for episode in reply.as_array().ok_or(NetError::Unreadable)?.iter().filter(|e| e["number"] == 1) {
        let show = &episode["_embedded"]["show"];
        // What airs all year long has a season for each year: "Season 2027" starts nothing.
        let Some(season) = episode["season"].as_u64().filter(|n| *n < 1900 && KINDS.iter().any(|k| show["type"] == *k)) else { continue };
        let Some(on) = str_at(episode, &["airdate"]).and_then(|d| d.parse::<NaiveDate>().ok()).filter(|d| (from..=to).contains(d)) else { continue };
        if let Some(found) = one(show, t) {
            let found = Found { on: Some(on.to_string()), ..found };
            let new = if season > 1 { Out { part: Some(season.to_string()), ..Out::new(found, "season") } } else { Out::new(found, "work") };
            all.push((show["weight"].as_u64().unwrap_or(0), Out { at: airs_at(episode), ..new }));
        }
    }
    all.sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
    Ok(all.into_iter().map(|(_, o)| o).collect())
}

pub fn ahead(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (from, to) = a.span.days(a.today);
    premieres(f, t, from, to)
}

/// The moment of an episode. Without an hour, as for most of what is streamed, the stamp is a noon that means nothing.
fn airs_at(e: &Value) -> Option<DateTime<Utc>> {
    str_at(e, &["airtime"]).filter(|t| !t.is_empty()).and_then(|_| str_at(e, &["airstamp"])).and_then(|s| s.parse().ok())
}

/// The path and query of a show's details, every part of the work's page included.
pub(crate) fn show_path(code: &str) -> String {
    format!("/shows/{code}?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast")
}

/// The sections of the work's page: the cast, the crew and the facts. One with nothing in it is left out.
fn extras(show: &Value) -> Vec<(String, Extra)> {
    let cast: Vec<Person> = show["_embedded"]["cast"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let name = str_at(c, &["person", "name"]).filter(|n| !n.trim().is_empty())?;
            Some(Person { name: name.to_string(), role: str_at(c, &["character", "name"]).unwrap_or_default().to_string(), photo: str_at(c, &["person", "image", "medium"]).map(str::to_string) })
        })
        .take(PEOPLE_MAX)
        .collect();
    let made: Vec<_> = show["_embedded"]["crew"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((str_at(c, &["type"])?, str_at(c, &["person", "name"])?, str_at(c, &["person", "image", "medium"]).map(str::to_string))))
        .collect();
    let text = |path: &[&str]| str_at(show, path).filter(|s| !s.is_empty()).map(str::to_string);
    let days: Vec<&str> = show["schedule"]["days"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let facts = facts([
        ("format", text(&["type"])),
        ("network", text(&["network", "name"]).or_else(|| text(&["webChannel", "name"]))),
        ("schedule", schedule(&days, str_at(show, &["schedule", "time"]).unwrap_or_default(), None)),
        ("runtime", ["averageRuntime", "runtime"].into_iter().find_map(|k| minutes(show[k].as_u64()))),
        ("language", text(&["language"])),
        ("start", text(&["premiered"])),
        ("end", text(&["ended"]).filter(|_| str_at(show, &["status"]) == Some("Ended"))),
    ]);
    [(!cast.is_empty()).then_some(Extra::Cast(cast)), crew(&made), facts].into_iter().flatten().map(|e| ("tvmaze".to_string(), e)).collect()
}

fn episodes(show: &Value) -> Vec<Episode> {
    let n = |e: &Value, key: &str| e[key].as_u64().and_then(|n| u32::try_from(n).ok());
    show["_embedded"]["episodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            Some(Episode {
                season: n(e, "season")?,
                number: n(e, "number")?,
                title: str_at(e, &["name"]).unwrap_or_default().trim().to_string(),
                aired_on: str_at(e, &["airdate"]).and_then(|d| d.parse().ok()),
                airs_at: airs_at(e),
                rating: e["rating"]["average"].as_f64(),
            })
        })
        .collect()
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let show = get_json(f, &format!("{API}{}", show_path(&encode(code))))?;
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
        older: vec![],
        article: None,
        lead: false,
        cover: str_at(&show, &["image", "original"]).map(str::to_string),
        genres: show["genres"].as_array().map(|g| g.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        total: show["_embedded"]["episodes"].as_array().map(|e| e.len() as u32),
        volumes: None,
        latest_from: latest.as_ref().map(|_| "tvmaze".to_string()),
        release,
        latest,
        codes: str_at(&show, &["externals", "imdb"]).map(|i| ("imdb".to_string(), i.to_string())).into_iter().collect(),
        ratings: show["rating"]["average"].as_f64().map(|v| rating("tvmaze", v, 10, None, None)).into_iter().collect(),
        extras: extras(&show),
        episodes: Some(("tvmaze".to_string(), episodes(&show))),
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

/// The small poster of the show with this `imdb` code. `None`: TVmaze does not know it, or has no picture.
pub fn picture(f: &dyn Fetch, _key: Option<&str>, _t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    match get_json(f, &format!("{API}/lookup/shows?imdb={}", encode(code))) {
        Err(NetError::Status(404)) => Ok(None),
        show => Ok(str_at(&show?, &["image", "medium"]).map(str::to_string)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{facts_of, Fact};
    use crate::net::Recorded;
    use crate::works::MediaType::Series;
    use serde_json::json;

    const SEARCH: &str = "https://api.tvmaze.com/search/shows?q=";
    const SHOW: &str = "https://api.tvmaze.com/shows/";
    const EMBED: &str = "?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast";

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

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
    fn tvmaze_reads_the_cast_the_crew_and_the_facts_of_a_show() {
        let rec = Recorded::new(&[(&format!("{SHOW}169{EMBED}"), 200, Some("tvmaze-show-breaking-bad.json"))]);
        let d = details(&rec, None, Series, "169").unwrap();
        assert!(d.extras.iter().all(|(s, _)| s == "tvmaze"));
        let Some((_, Extra::Cast(cast))) = d.extras.iter().find(|(_, e)| e.kind() == "cast") else { panic!("no cast") };
        // The one with an empty name is left out.
        assert_eq!(
            cast.iter().map(|p| (p.name.as_str(), p.role.as_str(), p.photo.as_deref())).collect::<Vec<_>>(),
            [
                ("Avery Sample", "The Teacher", Some("https://static.tvmaze.com/uploads/images/medium_portrait/0/1001.jpg")),
                ("Casey Mock", "The Partner", None),
                ("Dana Fixture", "The Lawyer", Some("https://static.tvmaze.com/uploads/images/medium_portrait/0/1002.jpg")),
            ]
        );
        let creator = Person { name: "Vince Gilligan".into(), role: "Creator".into(), photo: None };
        assert!(d.extras.contains(&("tvmaze".to_string(), Extra::Crew(vec![creator]))));
        // `averageRuntime` before `runtime`.
        assert_eq!(facts_of(&d.extras), ["format: Scripted", "network: Example Network", "schedule: Sundays at 22:00", "runtime: 47 min", "language: English", "start: 2008-01-20", "end: 2013-09-29"]);
        // Only on the web, an `averageRuntime` of 0 that falls through to `runtime`, and not ended though it says when.
        let web = json!({ "network": null, "webChannel": { "name": "Web Example" }, "averageRuntime": 0, "runtime": 24, "status": "To Be Determined", "ended": "2020-01-01" });
        assert_eq!(facts_of(&extras(&web)), ["network: Web Example", "runtime: 24 min"]);
    }

    #[test]
    fn tvmaze_keeps_the_first_twenty_of_a_longer_cast_after_the_nameless_are_left_out() {
        let people: Vec<Value> = std::iter::once(json!({ "person": { "name": "" } })).chain((1..=21).map(|i| json!({ "person": { "name": format!("Person {i}") } }))).collect();
        let Some((_, Extra::Cast(cast))) = extras(&json!({ "_embedded": { "cast": people } })).into_iter().next() else { panic!("no cast") };
        assert_eq!((cast.len(), cast[0].name.as_str(), cast[19].name.as_str()), (PEOPLE_MAX, "Person 1", "Person 20"));
    }

    #[test]
    fn a_show_without_cast_schedule_or_end_gives_no_empty_sections() {
        let rec = Recorded::new(&[(&format!("{SHOW}9101{EMBED}"), 200, Some("tvmaze-show-running.json"))]);
        let d = details(&rec, None, Series, "9101").unwrap();
        let fact = |key: &str, value: &str| Fact { key: key.into(), value: value.into() };
        assert_eq!(d.extras, [("tvmaze".to_string(), Extra::Facts(vec![fact("format", "Scripted"), fact("language", "English")]))]);
        // With no facts either, no section at all.
        assert!(extras(&json!({ "schedule": { "time": "", "days": [] }, "_embedded": { "cast": [] } })).is_empty());
    }

    #[test]
    fn a_reply_that_is_not_json_is_unreadable() {
        let rec = Recorded::new(&[(&format!("{SEARCH}x"), 200, Some("not-json-example.html")), (&format!("{SHOW}1{EMBED}"), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Series, "x", false).unwrap_err(), NetError::Unreadable);
        assert_eq!(details(&rec, None, Series, "1").unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn episodes_come_with_the_details_and_one_without_a_number_is_left_out() {
        let rec = Recorded::new(&[(&format!("{SHOW}9{EMBED}"), 200, Some("tvmaze-show-episodes-hand.json"))]);
        let (source, list) = details(&rec, None, Series, "9").unwrap().episodes.unwrap();
        assert_eq!(source, "tvmaze");
        assert_eq!(list.iter().map(|e| (e.season, e.number, e.title.as_str(), e.rating)).collect::<Vec<_>>(), [(1, 1, "Low Tide", Some(7.9)), (1, 2, "Brine", None), (2, 1, "Undertow", None)]);
        assert_eq!((list[0].aired_on, list[1].aired_on), ("2024-01-07".parse().ok(), None));
        // At 21:00 in New York it is the next day in UTC; one without an hour keeps only its day.
        assert_eq!((list[0].airs_at, list[2].airs_at), ("2024-01-08T02:00:00Z".parse().ok(), None));
    }

    #[test]
    fn the_premieres_are_the_first_episodes_of_the_coming_weeks_the_next_one_first() {
        let rec = Recorded::new(&[(&format!("{API}/schedule/full"), 200, Some("tvmaze-full.json"))]);
        let soon = |day: &str| listed(&rec, None, Series, &Wanted::Soon(day.parse().unwrap()), 1, false).unwrap().0;
        // The second episode of a premiere, and one of March, are left out.
        let found: Vec<_> = soon("2026-12-22").into_iter().map(|f| (f.title, f.on.unwrap(), f.year)).collect();
        let row = |title: &str, on: &str, year| (title.to_string(), on.to_string(), Some(year));
        assert_eq!(found, [row("Harry Potter", "2026-12-25", 2026), row("The Pitt", "2027-01-07", 2025), row("Neuromancer", "2027-01-22", 2027)]);
        // What starts today is not to come any more.
        assert_eq!(soon("2026-12-25")[0].title, "The Pitt");
        assert_eq!(soon("2026-12-22")[0].topics, ["Fantasy", "Supernatural"]);
        assert!(!gives(Series, &Wanted::Best));
    }

    #[test]
    fn what_is_ahead_are_the_seasons_that_start_with_their_hour_when_there_is_one() {
        use crate::sources::dated::{asking, told, Span};
        let rec = Recorded::new(&[(&format!("{API}/schedule/full"), 200, Some("tvmaze-ahead.json"))]);
        let all = ahead(&rec, None, Series, &asking(Span::Ahead)).unwrap();
        // Neither a talk show, nor a season named after its year, nor a second episode.
        assert_eq!(told(&all), [
            ("Neuromancer", "work", None, Some("2027-01-22")),
            ("The Pitt", "season", Some("3"), Some("2027-01-07")),
            ("Mashle", "season", Some("3"), Some("2027-01-10")),
            ("Waterloo Road", "season", Some("18"), Some("2027-01-12")),
        ]);
        assert_eq!((all[1].at, all[2].at), (None, "2027-01-10T14:30:00Z".parse().ok()));
        assert!(all[2].found.anime_like, "the screen has it among the anime");
        let soon: Vec<String> = listed(&rec, None, Series, &Wanted::Soon("2026-12-23".parse().unwrap()), 1, false).unwrap().0.into_iter().map(|f| f.title).collect();
        assert_eq!(soon, ["The Pitt", "Mashle", "Waterloo Road", "Neuromancer"]);
    }
}
