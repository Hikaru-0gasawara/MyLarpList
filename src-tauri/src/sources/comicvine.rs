//! Comic Vine: comics, with a key. A comic is one of its volumes: a series, or a one-shot or graphic novel, which has one issue.
use std::collections::HashMap;

use chrono::NaiveDate;
use serde_json::Value;

use super::order::empty;
use super::synopsis::{portuguese, tidy};
use super::text::{crew, encode, facts, get_json, optional, plain, year_of, PAGE};
use crate::found::{Details, Episode, Extra, Found, Person, PEOPLE_MAX};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://comicvine.gamespot.com/api";

/// One call. A refused key comes as status 401, or as 200 with a number of its own in the reply. Too many calls come as 420 or as 107.
fn reply(f: &dyn Fetch, key: Option<&str>, path: &str) -> Result<Value, NetError> {
    let url = format!("{API}/{path}&format=json&api_key={}", encode(key.ok_or(NetError::Refused)?));
    let reply = get_json(f, &url).map_err(|e| if e == NetError::Status(420) { NetError::Busy } else { e })?;
    match reply["status_code"].as_u64() {
        Some(1) => Ok(reply),
        Some(100) => Err(NetError::Status(401)),
        Some(101) => Err(NetError::Status(404)),
        Some(107) => Err(NetError::Busy),
        _ => Err(NetError::Unreadable),
    }
}

/// What one call found.
fn ask(f: &dyn Fetch, key: Option<&str>, path: &str) -> Result<Value, NetError> {
    reply(f, key, path).map(|mut reply| reply["results"].take())
}

/// The cheapest call that needs the key: the short list of the kinds of page they have.
pub fn check(f: &dyn Fetch, key: &str) -> Result<(), NetError> {
    ask(f, Some(key), "types/?field_list=id").map(|_| ())
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// Their picture in this size. What has none gets a blank one from them, which is none.
fn picture(image: &Value, size: &str) -> Option<String> {
    image[size].as_str().filter(|u| u.starts_with("https://") && !u.contains("-blank.")).map(str::to_string)
}

pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let reply = reply(f, key, &format!("search/?resources=volume&query={}&page={page}&limit={PAGE}&field_list=id,name,start_year,publisher,image", encode(text)))?;
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    // The site may give fewer in a page than it was asked for: `limit` says how many.
    let more = reply["number_of_total_results"].as_u64().is_some_and(|n| u64::from(page) * reply["limit"].as_u64().unwrap_or(PAGE as u64) < n);
    let found = hits
        .iter()
        .filter_map(|hit| {
            Some(Found {
                source: "comicvine".into(),
                code: hit["id"].as_u64()?.to_string(),
                media_type: t,
                title: self::text(&hit["name"])?,
                year: hit["start_year"].as_str().and_then(year_of),
                // The search does not say who wrote it.
                creator: self::text(&hit["publisher"]["name"]).unwrap_or_default(),
                thumb: picture(&hit["image"], "small_url"),
                adult: false,
                anime_like: false,
                topics: vec![],
                on: None,
            })
        })
        .collect();
    Ok((found, more))
}

/// The first paragraphs, which present the series: what comes after a heading, a list or a table is about its issues and its collected editions.
fn opening(html: &str) -> String {
    let low = html.to_ascii_lowercase(); // same byte offsets as `html`
    let start = ["<p>", "<p "].iter().filter_map(|tag| low.find(tag)).min().unwrap_or(0);
    let end = ["<h1", "<h2", "<h3", "<h4", "<ul", "<ol", "<table"].iter().filter_map(|tag| low[start..].find(tag)).min().map_or(html.len(), |i| start + i);
    let all = plain(&html[start..end]);
    let kept: Vec<&str> = all.lines().take_while(|l| !l.to_lowercase().starts_with("collected edition")).collect();
    tidy(&kept.join("\n"))
}

/// Who made the first issue: the volume names its people without their jobs. A call more.
fn makers(f: &dyn Fetch, key: Option<&str>, volume: &Value) -> Result<Vec<(String, String)>, NetError> {
    let Some(id) = volume["first_issue"]["id"].as_u64() else { return Ok(vec![]) };
    let issue = optional(ask(f, key, &format!("issue/4000-{id}/?field_list=person_credits")))?;
    let jobs = |p: &Value| text(&p["role"]).unwrap_or_default().split(',').map(|job| job.trim().to_lowercase()).collect::<Vec<_>>();
    Ok(list(&issue["person_credits"]).iter().filter_map(|p| Some((text(&p["name"])?, jobs(p)))).flat_map(|(name, jobs)| jobs.into_iter().map(move |job| (job, name.clone()))).collect())
}

/// The characters in the most issues, with their pictures, which take one call more.
fn cast(f: &dyn Fetch, key: Option<&str>, volume: &Value) -> Option<Extra> {
    let issues = |c: &Value| c["count"].as_u64().or_else(|| c["count"].as_str()?.parse().ok()).unwrap_or(0);
    let mut all: Vec<(u64, u64, String)> = list(&volume["characters"]).iter().filter_map(|c| Some((issues(c), c["id"].as_u64()?, text(&c["name"])?))).collect();
    all.sort_by_key(|c| std::cmp::Reverse(c.0));
    all.truncate(PEOPLE_MAX);
    if all.is_empty() {
        return None;
    }
    let ids: Vec<String> = all.iter().map(|c| c.1.to_string()).collect();
    let pictures = ask(f, key, &format!("characters/?filter={}&field_list=id,image", encode(&format!("id:{}", ids.join("|"))))).unwrap_or_default();
    let photo = |id: u64| list(&pictures).iter().find(|c| c["id"].as_u64() == Some(id)).and_then(|c| picture(&c["image"], "small_url"));
    Some(Extra::Cast(all.into_iter().map(|(_, id, name)| Person { name, role: String::new(), photo: photo(id) }).collect()))
}

pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let volume = ask(f, key, &format!("volume/4050-{}/?field_list=name,aliases,deck,description,publisher,start_year,count_of_issues,image,first_issue,issues,characters", encode(code)))?;
    let title = text(&volume["name"]).ok_or(NetError::Unreadable)?;
    // The volume names its issues without their dates.
    // shortcut: only the first 100 issues have a date, ask for the next pages when a long series needs them.
    let dated = optional(ask(f, key, &format!("issues/?filter={}&sort=cover_date:asc&field_list=id,cover_date", encode(&format!("volume:{code}")))))?;
    let dates: HashMap<u64, NaiveDate> = list(&dated).iter().filter_map(|i| Some((i["id"].as_u64()?, i["cover_date"].as_str()?.parse().ok()?))).collect();
    let mut issues: Vec<Episode> = list(&volume["issues"])
        .iter()
        // A special such as "Annual 1" or "1.5" has no place among the numbers.
        .filter_map(|i| {
            let number = i["issue_number"].as_str()?.trim().parse().ok()?;
            Some(Episode { season: 1, number, title: text(&i["name"]).unwrap_or_default(), aired_on: i["id"].as_u64().and_then(|id| dates.get(&id).copied()), airs_at: None, rating: None })
        })
        .collect();
    issues.sort_by_key(|i| i.number);
    issues.dedup_by_key(|i| i.number);
    let made = makers(f, key, &volume)?;
    let mut writers: Vec<&str> = made.iter().filter(|(job, _)| job == "writer").map(|(_, name)| name.as_str()).collect();
    writers.truncate(3);
    let publisher = text(&volume["publisher"]["name"]);
    let year = volume["start_year"].as_str().and_then(year_of);
    // A cover date is a month: they write the first day of it.
    let first = dates.values().min().map(|d| d.format("%Y-%m").to_string()).filter(|d| year_of(d) == year);
    let jobs: Vec<(&str, &str, Option<String>)> = made.iter().map(|(job, name)| (job.as_str(), name.as_str(), None)).collect();
    let extras = [
        cast(f, key, &volume),
        crew(&jobs),
        facts([
            ("publisher", publisher.clone()),
            ("start", first.or(year.map(|y| y.to_string()))),
            ("also_known_as", text(&volume["aliases"]).map(|a| a.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", "))),
        ]),
    ];
    let synopsis = Some(opening(volume["description"].as_str().unwrap_or_default())).filter(|s| !s.is_empty()).or_else(|| text(&volume["deck"]).map(|deck| plain(&deck))).unwrap_or_default();
    Ok(Details {
        title,
        year,
        creator: if writers.is_empty() { publisher.unwrap_or_default() } else { writers.join(", ") },
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: picture(&volume["image"], "super_url"),
        total: volume["count_of_issues"].as_u64().filter(|n| *n > 0).map(|n| n as u32),
        extras: extras.into_iter().flatten().map(|e| ("comicvine".to_string(), e)).collect(),
        episodes: (!issues.is_empty()).then(|| ("comicvine".to_string(), issues)),
        ..empty("comicvine", code, t)
    })
}

/// By its own code.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == "comicvine") else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::Comic;

    const KEY: Option<&str> = Some("example");
    const VOLUME: &str = "volume/4050-7001/?field_list=name,aliases,deck,description,publisher,start_year,count_of_issues,image,first_issue,issues,characters";
    const ISSUES: &str = "issues/?filter=volume%3A7001&sort=cover_date:asc&field_list=id,cover_date";
    const ISSUE: &str = "issue/4000-8001/?field_list=person_credits";
    const CHARACTERS: &str = "characters/?filter=id%3A2%7C3%7C1&field_list=id,image";

    fn url(path: &str) -> String {
        format!("{API}/{path}&format=json&api_key=")
    }

    fn series(rest: u16) -> Result<Details, NetError> {
        let rec = Recorded::new(&[
            (&url(VOLUME), 200, Some("comicvine-volume-hand.json")),
            (&url(ISSUES), rest, Some("comicvine-issues-hand.json")),
            (&url(ISSUE), rest, Some("comicvine-issue-hand.json")),
            (&url(CHARACTERS), rest, Some("comicvine-characters-hand.json")),
        ]);
        details(&rec, KEY, Comic, "7001")
    }

    fn people(d: &Details, kind: &str) -> Vec<(String, String, Option<String>)> {
        let all = d.extras.iter().find_map(|(_, e)| match e {
            Extra::Cast(p) | Extra::Crew(p) if e.kind() == kind => Some(p.clone()),
            _ => None,
        });
        all.into_iter().flatten().map(|p| (p.name, p.role, p.photo)).collect()
    }

    #[test]
    fn comicvine_search_reads_volumes_and_their_publisher() {
        let page = |n: u32| url(&format!("search/?resources=volume&query=lantern%20coast&page={n}&limit=50&field_list=id,name,start_year,publisher,image"));
        let rec = Recorded::new(&[(&page(1), 200, Some("comicvine-search-hand.json")), (&page(2), 200, Some("comicvine-search-hand.json"))]);
        let (found, more) = search(&rec, KEY, Comic, "lantern coast", 1, false).unwrap();
        assert_eq!((found.len(), more), (2, true), "one has no name");
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.creator.as_str()), ("comicvine", "7001", "Lantern Coast", Some(2012), "Example Comics"));
        assert_eq!(f.thumb.as_deref(), Some("https://comicvine.gamespot.com/a/uploads/scale_small/1/7001-coast.jpg"));
        // A blank picture is none.
        assert_eq!((found[1].thumb.as_deref(), found[1].year), (None, None));
        assert!(!search(&rec, KEY, Comic, "lantern coast", 2, false).unwrap().1, "the site gave 10 a page, so 12 are two pages");
    }

    #[test]
    fn a_volume_has_its_story_its_issues_and_its_people() {
        let d = series(200).unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.total), ("Lantern Coast", Some(2012), "Robin Sketch", Some(4)));
        assert_eq!(d.synopsis, "A keeper who lives alone on an island finds a letter in her own hand.\nShe has until the next storm — four nights — to learn who sent it.");
        assert_eq!(d.cover.as_deref(), Some("https://comicvine.gamespot.com/a/uploads/scale_large/1/7001-coast.jpg"));
        assert_eq!(facts_of(&d.extras), ["publisher: Example Comics", "start: 2012-10", "also_known_as: Coast of Lanterns, Costa das Lanternas"]);
        let person = |name: &str, role: &str, photo: Option<&str>| (name.to_string(), role.to_string(), photo.map(str::to_string));
        assert_eq!(people(&d, "crew"), [person("Robin Sketch", "Writer", None), person("Avery Sample", "Penciler, Inker, Cover artist", None), person("Casey Mock", "Editor", None)]);
        // Those in the most issues come first.
        assert_eq!(people(&d, "cast"), [person("Mira Sample", "", Some("https://comicvine.gamespot.com/a/uploads/scale_small/2/2-mira.jpg")), person("The Gull", "", None), person("The Postman", "", None)]);
        let issues: Vec<_> = d.episodes.unwrap().1.into_iter().map(|e| (e.number, e.title, e.aired_on.map(|d| d.to_string()))).collect();
        assert_eq!(issues, [(1, "The Letter".to_string(), Some("2012-10-01".to_string())), (2, String::new(), Some("2012-11-01".to_string())), (3, String::new(), None)]);
    }

    #[test]
    fn the_calls_after_the_first_cost_only_what_they_give() {
        let d = series(404).unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.total), ("Lantern Coast", "Example Comics", Some(4)));
        assert_eq!((people(&d, "crew").len(), people(&d, "cast").len(), d.episodes.unwrap().1.len()), (0, 3, 3));
        assert_eq!(series(500).unwrap_err(), NetError::Status(500), "it may answer later, and half of a work would take the place of the whole one");
    }

    #[test]
    fn a_volume_with_almost_nothing_still_comes_back() {
        let rec = Recorded::new(&[(&url(VOLUME), 200, Some("comicvine-volume-bare-hand.json")), (&url(ISSUES), 404, Some("comicvine-issues-hand.json"))]);
        let d = lookup(&rec, KEY, Comic, &[("title".into(), "Bare Example".into()), ("comicvine".into(), "7001".into())]).unwrap().unwrap();
        assert_eq!((d.synopsis.as_str(), d.year, d.cover, d.total, d.episodes), ("Only a deck.", None, None, Some(1), None));
        assert_eq!(facts_of(&d.extras), ["publisher: Example Comics"]);
        // The title alone finds nothing.
        assert_eq!(lookup(&rec, KEY, Comic, &[("title".into(), "Bare Example".into())]), Ok(None));
    }

    #[test]
    fn a_refused_key_is_status_401_in_both_of_its_ways_and_too_many_calls_are_busy() {
        let types = url("types/?field_list=id");
        let with = |status, file| check(&Recorded::new(&[(&types, status, Some(file))]), "example");
        assert_eq!(with(200, "comicvine-search-hand.json"), Ok(()));
        assert_eq!(with(200, "comicvine-invalid-key-hand.json"), Err(NetError::Status(401)));
        assert_eq!(with(401, "comicvine-invalid-key-hand.json"), Err(NetError::Status(401)));
        assert_eq!(with(420, "comicvine-invalid-key-hand.json"), Err(NetError::Busy));
        assert_eq!(with(200, "not-json-example.html"), Err(NetError::Unreadable));
    }
}
