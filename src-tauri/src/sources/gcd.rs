//! Grand Comics Database: comics, no key. It allows 30 calls an hour, so a search is one call and a record at most three.
use chrono::NaiveDate;
use serde_json::Value;

use super::order::empty;
use super::synopsis::portuguese;
use super::text::{capital, crew, encode, facts, get_json, optional, year_of, PAGE};
use crate::found::{Details, Episode, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://www.comics.org/api/v2";
/// What stands where a name should, when no one is known or a machine did it.
const NO_ONE: [&str; 4] = ["typeset", "none", "various", "unknown"];

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The exact titles come first, then those that start with the text.
pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let ask = |by: &str| get_json(f, &format!("{API}/series/?{by}={}&page={page}&page_size={PAGE}&format=json", encode(text)));
    // Their documentation warns that the search by rank may fail on their side: the plain one has the same series, from A to Z.
    let reply = ask("search").or_else(|e| if matches!(e, NetError::Status(500..)) { ask("name") } else { Err(e) })?;
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    let found = hits
        .iter()
        .filter_map(|hit| {
            Some(Found {
                source: "gcd".into(),
                code: hit["id"].as_u64()?.to_string(),
                media_type: t,
                title: self::text(&hit["name"])?,
                year: hit["year_began"].as_i64().map(|y| y as i32),
                // The search does not say who wrote it, and the publisher tells the many editions of one title apart.
                creator: self::text(&hit["publisher"]["name"]).unwrap_or_default(),
                // A picture would take one call for each series.
                thumb: None,
                adult: false,
                anime_like: false,
                topics: vec![],
                on: None,
            })
        })
        .collect();
    Ok((found, reply["next"].is_string()))
}

/// The text outside its brackets: "Dave Gibbons (signed)" is "Dave Gibbons".
fn bare(text: &str) -> String {
    let mut depth = 0usize;
    let kept = text.chars().filter(|c| {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => return depth == 0,
        }
        false
    });
    kept.collect::<String>().trim().to_string()
}

/// A name of a credit, when there is one: "?" is someone they do not know, and "Ana ?" is not sure.
fn name(credit: &str) -> Option<String> {
    let name = bare(credit).trim_end_matches('?').trim().to_string();
    (!name.is_empty() && !NO_ONE.contains(&name.to_lowercase().as_str())).then_some(name)
}

fn day(date: &Value) -> Option<NaiveDate> {
    date.as_str()?.parse().ok()
}

/// When an issue came out, a date like "1986-09-00" when only its month is known.
fn issue_date(issue: &Value, field: &str) -> Option<NaiveDate> {
    day(&issue[field]).or_else(|| format!("{}-01", issue[field].as_str()?.strip_suffix("-00")?).parse().ok())
}

/// Season and number: the volume counts only where the site shows it, as in "v2#3". What has no whole number, such as an annual or a second printing, has none.
fn place(issue: &Value) -> Option<(u32, u32)> {
    let number = issue["number"].as_str()?.trim().parse().ok()?;
    let volume = issue["volume"].as_str().filter(|_| issue["descriptor"].as_str().is_some_and(|d| d.contains('#'))).and_then(|v| v.trim().parse().ok());
    Some((volume.unwrap_or(1), number))
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let code_in = encode(code);
    let series = get_json(f, &format!("{API}/series/{code_in}/?format=json"))?;
    let title = text(&series["name"]).ok_or(NetError::Unreadable)?;
    let ids = list(&series["active_issue_ids"]);
    // The issues without their other covers. One that is alone comes whole with the next call.
    // shortcut: only the first 200 issues, ask for the next pages once the site allows more calls an hour.
    let many = if ids.len() > 1 { optional(get_json(f, &format!("{API}/issues/?series={code_in}&variant_of=false&page_size=200&format=json")))? } else { Value::Null };
    let first = many["results"][0]["id"].as_u64().or_else(|| ids.first()?.as_u64());
    let issue = first.map_or(Ok(Value::Null), |id| optional(get_json(f, &format!("{API}/issues/{id}/?format=json"))))?;
    let issues = if ids.len() == 1 && issue.is_object() { std::slice::from_ref(&issue) } else { list(&many["results"]) };
    let whole = !issues.is_empty() && many["next"].is_null();

    // The day on sale, or the date on the cover of every issue when that day is not known for all.
    let field = if issues.iter().all(|i| day(&i["on_sale_date"]).is_some()) { "on_sale_date" } else { "key_date" };
    let piece = |i: &Value, (season, number)| Episode { season, number, title: text(&i["title"]).unwrap_or_default(), aired_on: issue_date(i, field), airs_at: None, rating: None };
    let mut pieces: Vec<Episode> = issues.iter().filter_map(|i| Some(piece(i, place(i)?))).collect();
    pieces.sort_by_key(|p| (p.season, p.number));
    pieces.dedup_by_key(|p| (p.season, p.number));
    let count = series["issue_count"].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    if let (true, Some(1), Some(only)) = (pieces.is_empty(), count, issues.first()) {
        // A one-shot has no number.
        pieces.push(piece(only, (1, 1)));
    }

    // Who made the first issue, and who is in it.
    let stories = |kind: &str| list(&issue["stories"]).iter().filter(|s| s["type"]["name"] == kind).collect::<Vec<_>>();
    let (comics, covers) = (stories("comic story"), stories("cover"));
    let credits = |of: &Value, field: &str, job: &'static str| list(&of[field]).iter().filter_map(|c| Some((job, name(c.as_str()?)?))).collect::<Vec<_>>();
    let mut made: Vec<(&str, String)> = vec![];
    for job in ["script", "pencils", "inks", "colors", "letters", "editing"] {
        made.extend(comics.iter().flat_map(|s| credits(s, job, job)));
    }
    made.extend(covers.iter().flat_map(|s| [credits(s, "pencils", "cover"), credits(s, "inks", "cover")].concat()));
    made.extend(credits(&issue, "editing_credits", "editing"));
    let mut writers: Vec<&str> = vec![];
    for (_, who) in made.iter().filter(|(job, _)| *job == "script") {
        if writers.len() < 3 && !writers.contains(&who.as_str()) {
            writers.push(who);
        }
    }
    let mut genres: Vec<String> = vec![];
    for genre in comics.iter().filter_map(|s| s["genre"].as_str()).flat_map(|g| g.split(';')).map(|g| capital(g.trim())) {
        if !genre.is_empty() && !genres.contains(&genre) {
            genres.push(genre);
        }
    }

    let years = [&series["year_began"], &series["year_ended"]].map(|y| y.as_i64().map(|y| y as i32));
    // The date of an issue says more than the year of the series, when both agree.
    let when = |i: Option<&Value>, year: Option<i32>| {
        let date = i.and_then(|i| i[field].as_str()).map(|d| d.trim_end_matches("-00")).filter(|d| year_of(d) == year);
        year.map(|y| date.map_or(y.to_string(), str::to_string))
    };
    let publisher = text(&series["publisher"]["name"]);
    let jobs: Vec<(&str, &str, Option<String>)> = made.iter().map(|(job, name)| (*job, name.as_str(), None)).collect();
    let extras = [
        // The characters are not read: the site keeps the main ones elsewhere, and what is left here is only who no one knows.
        crew(&jobs),
        facts([
            ("format", text(&series["publishing_format"]).map(|s| capital(&s))),
            ("publisher", publisher.clone()),
            ("language", text(&series["language"])),
            ("start", when(issues.first(), years[0])),
            ("end", when(issues.last().filter(|_| whole), years[1]).filter(|_| count != Some(1))),
        ]),
    ];
    // The notes of a series are about its editions, and the synopsis of an issue is the work's only when that is the whole work.
    let synopsis = match (&comics[..], count) {
        ([story], Some(1)) => text(&story["synopsis"]).unwrap_or_default(),
        _ => String::new(),
    };
    Ok(Details {
        title,
        year: years[0],
        creator: if writers.is_empty() { publisher.unwrap_or_default() } else { writers.join(", ") },
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: text(&issue["cover_url"]).or_else(|| text(&issues.first()?["cover_url"])).filter(|u| u.starts_with("https://")),
        genres,
        // Their count has the second printings too.
        total: Some(pieces.len() as u32).filter(|n| whole && *n > 0).or(count),
        // With no last year it may still be running, or no one wrote it down.
        release: years[1].map(|_| Release::Ended),
        extras: extras.into_iter().flatten().map(|e| ("gcd".to_string(), e)).collect(),
        episodes: (!pieces.is_empty()).then(|| ("gcd".to_string(), pieces)),
        ..empty("gcd", code, t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::{facts_of, Extra};
    use crate::net::Recorded;
    use crate::works::MediaType::Comic;

    const API: &str = "https://www.comics.org/api/v2";

    fn people(d: &Details, kind: &str) -> Vec<String> {
        let all = d.extras.iter().find_map(|(_, e)| match e {
            Extra::Cast(p) | Extra::Crew(p) if e.kind() == kind => Some(p),
            _ => None,
        });
        all.into_iter().flatten().map(|p| if p.role.is_empty() { p.name.clone() } else { format!("{}: {}", p.name, p.role) }).collect()
    }

    #[test]
    fn gcd_search_reads_series_with_their_publisher_and_says_when_there_are_more() {
        let rec = Recorded::new(&[(&format!("{API}/series/?search=watchmen&page=1&page_size=50&format=json"), 200, Some("gcd-search-watchmen.json"))]);
        let (found, more) = search(&rec, None, Comic, "watchmen", 1, false).unwrap();
        assert_eq!((found.len(), more), (3, true));
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.title.as_str(), f.year, f.creator.as_str(), f.thumb.as_deref()), ("gcd", "3172", "Watchmen", Some(1986), "DC", None));
    }

    #[test]
    fn a_search_by_rank_that_fails_there_is_asked_again_by_name() {
        let url = |by: &str| format!("{API}/series/?{by}=x&page=1&page_size=50&format=json");
        let rec = Recorded::new(&[(&url("search"), 500, Some("gcd-search-watchmen.json")), (&url("name"), 200, Some("gcd-search-watchmen.json"))]);
        assert_eq!(search(&rec, None, Comic, "x", 1, false).unwrap().0.len(), 3);
        let rec = Recorded::new(&[(&url("search"), 404, Some("gcd-search-watchmen.json"))]);
        assert_eq!(search(&rec, None, Comic, "x", 1, false).unwrap_err(), NetError::Status(404));
    }

    #[test]
    fn a_series_has_its_issues_and_the_people_of_the_first_one() {
        let rec = Recorded::new(&[
            (&format!("{API}/series/3172/?format=json"), 200, Some("gcd-series-watchmen.json")),
            (&format!("{API}/issues/?series=3172&variant_of=false&page_size=200&format=json"), 200, Some("gcd-issues-watchmen.json")),
            (&format!("{API}/issues/41815/?format=json"), 200, Some("gcd-issue-watchmen.json")),
        ]);
        let d = details(&rec, None, Comic, "3172").unwrap();
        // The second printing of the first issue is not one more.
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.total, d.release), ("Watchmen", Some(1986), "Alan Moore", Some(12), Some(Release::Ended)));
        assert_eq!(d.cover.as_deref(), Some("https://files1.comics.org/img/gcd/covers_by_id/17/w400/17183.jpg"));
        assert_eq!((d.genres.join(", ").as_str(), d.synopsis.as_str()), ("Superhero", ""));
        assert_eq!(facts_of(&d.extras), ["format: Limited series", "publisher: DC", "language: en", "start: 1986-05-13", "end: 1987-07-28"]);
        assert_eq!(people(&d, "crew"), ["Alan Moore: Writer", "Dave Gibbons: Penciler, Inker, Letterer, Cover artist", "John Higgins: Colorist", "Len Wein: Editor", "Richard Bruning: Editor", "Dick Giordano: Editor"]);
        let (from, issues) = d.episodes.unwrap();
        assert_eq!((from.as_str(), issues.len(), issues[11].number, issues[11].aired_on.map(|d| d.to_string()).as_deref()), ("gcd", 12, 12, Some("1987-07-28")));
    }

    #[test]
    fn a_one_shot_takes_two_calls_and_the_synopsis_of_its_story() {
        let rec = Recorded::new(&[(&format!("{API}/series/9001/?format=json"), 200, Some("gcd-series-one-hand.json")), (&format!("{API}/issues/9101/?format=json"), 200, Some("gcd-issue-one-hand.json"))]);
        let d = details(&rec, None, Comic, "9001").unwrap();
        assert!(d.synopsis.starts_with("Uma faroleira") && d.synopsis_pt);
        // No one knows who wrote it, so the publisher stands there.
        assert_eq!((d.creator.as_str(), d.total, d.cover.as_deref()), ("Editora Exemplo", Some(1), None));
        assert_eq!(d.genres, ["Drama", "Aventura"]);
        assert_eq!(people(&d, "crew"), ["Ana Exemplo: Penciler"]);
        assert_eq!(facts_of(&d.extras), ["format: Edição única", "publisher: Editora Exemplo", "language: pt", "start: 2019-11"]);
        assert_eq!(d.episodes.unwrap().1.iter().map(|e| (e.season, e.number, e.aired_on)).collect::<Vec<_>>(), [(1, 1, NaiveDate::from_ymd_opt(2019, 11, 1))]);
    }

    #[test]
    fn a_volume_that_counts_from_one_again_is_a_season_and_an_issue_that_is_gone_costs_only_the_people() {
        let rec = Recorded::new(&[
            (&format!("{API}/series/9002/?format=json"), 200, Some("gcd-series-volumes-hand.json")),
            (&format!("{API}/issues/?series=9002&variant_of=false&page_size=200&format=json"), 200, Some("gcd-issues-volumes-hand.json")),
            (&format!("{API}/issues/1/?format=json"), 404, Some("gcd-issue-one-hand.json")),
        ]);
        let d = details(&rec, None, Comic, "9002").unwrap();
        let issues: Vec<_> = d.episodes.unwrap().1.into_iter().map(|e| (e.season, e.number, e.title, e.aired_on)).collect();
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
        // Not every issue has its day on sale, so all have the date of the cover, and one with only a year has none.
        assert_eq!(issues, [(1, 1, "The First Tale".to_string(), day(1970, 6, 1)), (1, 2, String::new(), None), (2, 1, String::new(), day(1971, 1, 15))]);
        assert_eq!((d.total, d.release, d.creator.as_str(), d.cover), (Some(3), None, "Example Press", None));
        assert_eq!(facts_of(&d.extras), ["publisher: Example Press", "language: en", "start: 1970-06"]);
    }

    #[test]
    fn a_reply_with_no_series_is_unreadable() {
        let rec = Recorded::new(&[(&format!("{API}/series/5/?format=json"), 200, Some("gcd-search-watchmen.json"))]);
        assert_eq!(details(&rec, None, Comic, "5").unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn a_record_that_stops_in_the_middle_is_a_failure_and_never_half_of_one() {
        let issues = format!("{API}/issues/?series=3172&variant_of=false&page_size=200&format=json");
        let series = (&*format!("{API}/series/3172/?format=json"), 200, Some("gcd-series-watchmen.json"));
        for (list, issue) in [(429, 200), (200, 503)] {
            let rec = Recorded::new(&[series, (&issues, list, Some("gcd-issues-watchmen.json")), (&format!("{API}/issues/41815/?format=json"), issue, Some("gcd-issue-watchmen.json"))]);
            assert!(details(&rec, None, Comic, "3172").unwrap_err().passes());
        }
    }
}
