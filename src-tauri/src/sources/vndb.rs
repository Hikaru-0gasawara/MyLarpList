//! VNDB: visual novels, no key.
use serde_json::{json, Value};

use super::dated::{Asking, Out};
use super::lists::whole_day;
use super::order::empty;
use super::synopsis::tidy;
use super::text::{about, crew, facts, optional, post_json, rating, year_of, PAGE};
use crate::found::{Details, Extra, Found, Person, Release, PEOPLE_MAX};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.vndb.org/kana";
const FOUND_FIELDS: &str = "title,titles{lang,title,latin,official},released,developers.name,image{thumbnail,sexual,violence}";
const FIELDS: &str = "title,titles{lang,title,latin,official,main},aliases,olang,devstatus,released,platforms,image{url,sexual,violence},length_minutes,description,rating,votecount,\
tags{name,rating,spoiler,lie},developers.name,staff{eid,role,name},va{staff.name,character{id,name,image{url,sexual,violence}}}";
/// The names of the platforms, by the codes they have there. The ones for a player of films, or for no one in particular, are left out.
const PLATFORMS: [(&str, &str); 42] = [
    ("win", "Windows"), ("lin", "Linux"), ("mac", "macOS"), ("web", "Web"), ("ios", "iOS"), ("and", "Android"), ("dos", "DOS"), ("swi", "Nintendo Switch"), ("sw2", "Nintendo Switch 2"), ("wii", "Wii"), ("wiu", "Wii U"),
    ("nds", "Nintendo DS"), ("n3d", "Nintendo 3DS"), ("gba", "Game Boy Advance"), ("gbc", "Game Boy Color"), ("nes", "Famicom"), ("sfc", "Super Famicom"), ("ps1", "PlayStation"), ("ps2", "PlayStation 2"), ("ps3", "PlayStation 3"),
    ("ps4", "PlayStation 4"), ("ps5", "PlayStation 5"), ("psp", "PSP"), ("psv", "PlayStation Vita"), ("xb1", "Xbox"), ("xb3", "Xbox 360"), ("xbo", "Xbox One"), ("xxs", "Xbox Series X|S"), ("drc", "Dreamcast"), ("sat", "Sega Saturn"),
    ("smd", "Mega Drive"), ("scd", "Mega-CD"), ("tdo", "3DO"), ("pce", "PC Engine"), ("pcf", "PC-FX"), ("p88", "PC-88"), ("p98", "PC-98"), ("fm7", "FM-7"), ("fmt", "FM Towns"), ("msx", "MSX"), ("x1s", "Sharp X1"), ("x68", "Sharp X68000"),
];
/// It has thousands of tags and no genres: these are the genres among the tags, and "Hard Science Fiction" is one of them too.
const GENRES: [&str; 15] = ["Action", "Adventure", "Comedy", "Crime", "Drama", "Fantasy", "Historical", "Horror", "Mystery", "Romance", "Science Fiction", "Slice of Life", "Supernatural", "Suspense", "Thriller"];

/// One question. The answer has no more than what `query` names.
fn ask(f: &dyn Fetch, about: &str, query: Value) -> Result<Value, NetError> {
    let reply = post_json(f, &format!("{API}/{about}"), &query.to_string())?;
    if reply["results"].is_array() { Ok(reply) } else { Err(NetError::Unreadable) }
}

fn rows(reply: &Value) -> &[Value] {
    reply["results"].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The novels with no erotic release, or with a whole one that is clean: a patch does not make it so.
fn clean() -> Value {
    json!(["or", ["release", "!=", ["has_ero", "=", 1]], ["release", "=", ["and", ["has_ero", "!=", 1], ["patch", "!=", 1], ["rtype", "=", "complete"]]]])
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let named = json!(["search", "=", text]);
    let filters = if adult { named } else { json!(["and", named, clean()]) };
    found_in(&ask(f, "vn", json!({ "filters": filters, "fields": FOUND_FIELDS, "sort": "searchrank", "results": PAGE, "page": page }))?, t, adult)
}

/// The novels with the most votes, best known first.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let filters = if adult { json!([]) } else { clean() };
    found_in(&ask(f, "vn", json!({ "filters": filters, "fields": FOUND_FIELDS, "sort": "votecount", "reverse": true, "results": PAGE, "page": page }))?, t, adult)
}

/// The novels that come out in this month for the first time, the ones with most votes first. One with none is known to nobody yet.
pub fn month(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let mut filters = vec![json!("and"), json!(["released", ">=", first.to_string()]), json!(["released", "<=", last.to_string()]), json!(["votecount", ">=", 1])];
    if !a.adult {
        filters.push(clean());
    }
    let (found, _) = found_in(&ask(f, "vn", json!({ "filters": filters, "fields": FOUND_FIELDS, "sort": "votecount", "reverse": true, "results": PAGE }))?, t, a.adult)?;
    Ok(found.into_iter().filter(|n| n.on.is_some()).map(|n| Out::new(n, "work")).collect())
}

/// The novels of a reply to `search` or `popular`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let found = rows(reply)
        .iter()
        .filter_map(|vn| {
            Some(Found {
                source: "vndb".into(),
                code: vn["id"].as_str()?.to_string(),
                media_type: t,
                title: title_of(vn)?,
                year: vn["released"].as_str().and_then(year_of),
                creator: names(&vn["developers"]),
                thumb: vn["image"]["thumbnail"].as_str().filter(|_| adult || !explicit(&vn["image"])).map(str::to_string),
                adult: explicit(&vn["image"]),
                anime_like: false,
                topics: vec![],
                on: whole_day(&vn["released"]),
            })
        })
        .collect();
    Ok((found, reply["more"] == true))
}

/// The small pictures of the novels with these codes, up to 100 in one call, but for the explicit ones.
pub fn pictures(f: &dyn Fetch, _t: MediaType, codes: &[String]) -> Result<Vec<(String, String)>, NetError> {
    let filters: Vec<Value> = std::iter::once(json!("or")).chain(codes.iter().map(|c| json!(["id", "=", c]))).collect();
    let reply = ask(f, "vn", json!({ "filters": filters, "fields": "image{thumbnail,sexual,violence}", "results": 100 }))?;
    Ok(rows(&reply).iter().filter(|vn| !explicit(&vn["image"])).filter_map(|vn| Some((vn["id"].as_str()?.to_string(), vn["image"]["thumbnail"].as_str()?.to_string()))).collect())
}

/// The people who flagged the picture found it explicit, from 0 to 2.
fn explicit(image: &Value) -> bool {
    ["sexual", "violence"].iter().any(|k| image[*k].as_f64().is_some_and(|v| v > 1.0))
}

fn safe(image: &Value) -> Option<String> {
    image["url"].as_str().filter(|_| !explicit(image)).map(str::to_string)
}

/// The official English title when there is one, else the main one in the Latin alphabet.
fn title_of(vn: &Value) -> Option<String> {
    let english = vn["titles"].as_array().into_iter().flatten().find(|t| t["lang"] == "en" && t["official"] == true).and_then(|t| t["title"].as_str());
    english.or_else(|| vn["title"].as_str()).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn names(all: &Value) -> String {
    all.as_array().into_iter().flatten().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", ")
}

/// The text without its codes like `[b]`, without what it hides as a spoiler, and without the line in brackets that says where it came from.
fn story(text: &str) -> String {
    let lower = text.to_ascii_lowercase(); // same byte offsets as `text`
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let small = &lower[text.len() - rest.len()..];
        let code = small.find(']').map(|end| (&small[1..end], end + 1));
        match code {
            Some(("spoiler", end)) => rest = small.find("[/spoiler]").map_or("", |close| &rest[(close + "[/spoiler]".len()).max(end)..]),
            Some((c, end)) if c.starts_with("url=") || matches!(c.trim_start_matches('/'), "url" | "b" | "i" | "u" | "s" | "raw" | "quote" | "code") => rest = &rest[end..],
            _ => {
                out.push('[');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    let lines: Vec<&str> = out.lines().filter(|l| !(l.trim().starts_with('[') && l.trim().ends_with(']'))).collect();
    tidy(&lines.join("\n"))
}

/// The characters of the novel `id`, the main ones first, each under who gives them their voice. One whose being there is a spoiler is left out.
fn cast(vn: &Value, characters: &[Value], id: &str) -> Vec<Person> {
    let voices = vn["va"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut all: Vec<(usize, &Value)> = characters
        .iter()
        .filter_map(|c| {
            let here: Vec<&Value> = c["vns"].as_array()?.iter().filter(|v| v["id"] == id).collect();
            here.iter().all(|v| v["spoiler"] == 0).then_some(())?;
            let rank = |v: &&Value| ["main", "primary", "side"].iter().position(|r| v["role"] == *r).unwrap_or(3);
            Some((here.iter().map(rank).min()?, c))
        })
        .collect();
    all.sort_by_key(|(rank, _)| *rank);
    if characters.is_empty() {
        // No one says which character is a spoiler, so only who gives the voices is told.
        let mut out: Vec<Person> = vec![];
        for name in voices.iter().filter_map(|v| v["staff"]["name"].as_str()) {
            if out.len() < PEOPLE_MAX && !out.iter().any(|p| p.name == name) {
                out.push(Person { name: name.to_string(), role: String::new(), photo: None });
            }
        }
        return out;
    }
    all.into_iter()
        .filter_map(|(_, c)| {
            let part = c["name"].as_str()?.to_string();
            let voice = voices.iter().find(|v| v["character"]["id"] == c["id"]).and_then(|v| v["staff"]["name"].as_str());
            let (name, role) = voice.map_or((part.clone(), String::new()), |v| (v.to_string(), part.clone()));
            Some(Person { name, role, photo: safe(&c["image"]) })
        })
        .take(PEOPLE_MAX)
        .collect()
}

/// The one novel these filters find, whole. Two more calls give the characters and the releases.
fn record(f: &dyn Fetch, t: MediaType, filters: Value) -> Result<Option<Details>, NetError> {
    let reply = ask(f, "vn", json!({ "filters": filters, "fields": FIELDS, "results": 2 }))?;
    let [vn] = rows(&reply) else { return Ok(None) };
    let id = vn["id"].as_str().ok_or(NetError::Unreadable)?;
    let of_it = json!(["vn", "=", ["id", "=", id]]);
    let characters = optional(ask(f, "character", json!({ "filters": of_it, "fields": "name,image{url,sexual,violence},vns{id,role,spoiler}", "results": 100 })))?;
    let releases = optional(ask(f, "release", json!({ "filters": ["and", of_it, ["official", "=", 1], ["patch", "!=", 1]], "fields": "minage,vns{id,rtype},producers{name,publisher},extlinks{name,id}", "sort": "released", "results": 100 })))?;
    // Not a trial, nor a part of it.
    let whole: Vec<&Value> = rows(&releases).iter().filter(|r| r["vns"].as_array().is_some_and(|all| all.iter().any(|v| v["id"] == id && v["rtype"] == "complete"))).collect();
    // A release with more than one novel is not this one at Steam.
    let steam = whole.iter().filter(|r| r["vns"].as_array().is_some_and(|all| all.len() == 1)).flat_map(|r| r["extlinks"].as_array().into_iter().flatten()).find(|l| l["name"] == "steam").map(|l| match &l["id"] {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    });
    let publisher = whole.iter().map(|r| r["producers"].as_array().into_iter().flatten().filter(|p| p["publisher"] == true).filter_map(|p| p["name"].as_str()).collect::<Vec<_>>().join(", ")).find(|p| !p.is_empty());
    let title = title_of(vn).ok_or(NetError::Unreadable)?;
    let creator = names(&vn["developers"]);
    let main = vn["titles"].as_array().into_iter().flatten().find(|t| t["main"] == true);
    let released = vn["released"].as_str().filter(|d| year_of(d).is_some());
    let mut others: Vec<&str> = vec![];
    for other in main.and_then(|m| m["latin"].as_str()).into_iter().chain(vn["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str)) {
        if other != title && !others.contains(&other) {
            others.push(other);
        }
    }
    let made: Vec<(&str, &str, Option<String>)> = vn["staff"]
        .as_array()
        .into_iter()
        .flatten()
        // The others worked on an edition of it, such as a translation.
        .filter(|s| s["eid"].is_null())
        .filter_map(|s| {
            let job = match s["role"].as_str()? {
                "director" => "Director",
                "scenario" => "Writer",
                "art" => "Artist",
                "chardesign" => "Character Designer",
                "music" => "Composer",
                _ => return None,
            };
            Some((job, s["name"].as_str()?, None))
        })
        .collect();
    let mut tags: Vec<(f64, &str)> = vn["tags"]
        .as_array()
        .into_iter()
        .flatten()
        // From 0 to 3: how much of it the novel has.
        .filter(|g| g["spoiler"] == 0 && g["lie"] == false)
        .filter_map(|g| Some((g["rating"].as_f64().filter(|r| *r >= 1.5)?, g["name"].as_str()?)))
        .collect();
    tags.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut genres: Vec<String> = vec![];
    for genre in tags.iter().filter_map(|(_, tag)| GENRES.iter().find(|g| tag.strip_suffix(**g).is_some_and(|rest| rest.is_empty() || rest.ends_with(' ')))) {
        if !genres.iter().any(|g| g == genre) {
            genres.push(genre.to_string());
        }
    }
    let votes = vn["votecount"].as_u64().filter(|n| *n > 0).map(|n| n as u32);
    let sections = [
        Some(Extra::Cast(cast(vn, rows(&characters), id))).filter(|c| c.row("").is_some()),
        crew(&made),
        facts([
            ("format", Some("Visual novel".to_string())),
            ("developer", Some(creator.clone()).filter(|c| !c.is_empty())),
            ("publisher", publisher),
            ("platforms", Some(vn["platforms"].as_array().into_iter().flatten().filter_map(|p| PLATFORMS.iter().find(|(code, _)| p == code)).map(|(_, name)| *name).collect::<Vec<_>>().join(", ")).filter(|p| !p.is_empty())),
            // "zh-Hans" is the Chinese language, in one of its scripts.
            ("language", vn["olang"].as_str().and_then(|l| l.split("-Han").next()).map(str::to_string)),
            ("time_to_beat", vn["length_minutes"].as_u64().filter(|m| *m > 0).map(|m| about(m.saturating_add(30) / 60))),
            ("start", released.map(str::to_string)),
            ("age_rating", whole.iter().find_map(|r| r["minage"].as_u64()).map(|age| if age == 0 { "All ages".to_string() } else { format!("{age}+") })),
            ("also_known_as", Some(others.join("; ")).filter(|s| !s.is_empty())),
        ]),
    ];
    Ok(Some(Details {
        original_title: main.and_then(|m| m["title"].as_str()).map(str::to_string),
        title,
        year: released.and_then(year_of),
        creator,
        synopsis: story(vn["description"].as_str().unwrap_or_default()),
        cover: safe(&vn["image"]),
        genres,
        // 1 is still in development: one that comes out in parts is already there.
        release: Some(match (vn["devstatus"].as_u64(), released) {
            (Some(1), Some(day)) if *day <= *chrono::Utc::now().date_naive().to_string() => Release::Running,
            (Some(1), _) => Release::Upcoming,
            _ => Release::Ended,
        }),
        codes: steam.map(|code| ("steam".to_string(), code)).into_iter().collect(),
        ratings: votes.and(vn["rating"].as_f64()).map(|v| rating("vndb", v / 10.0, 10, votes, None)).into_iter().collect(),
        extras: sections.into_iter().flatten().map(|e| ("vndb".to_string(), e)).collect(),
        ..empty("vndb", id, t)
    }))
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    record(f, t, json!(["id", "=", code]))?.ok_or(NetError::Said("VNDB does not have this visual novel any more."))
}

/// By its own code, or by the code at Steam of one of its releases. Never by the title: most games are not here.
pub fn lookup(f: &dyn Fetch, _key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let code = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, code)| code.as_str());
    match (code("vndb"), code("steam")) {
        (Some(own), _) => record(f, t, json!(["id", "=", own])),
        (_, Some(steam)) => record(f, t, json!(["release", "=", ["extlink", "=", ["steam", steam]]])),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::Game;

    const CLEAN: &str = r#"["or",["release","!=",["has_ero","=",1]],["release","=",["and",["has_ero","!=",1],["patch","!=",1],["rtype","=","complete"]]]]"#;

    fn found(filters: &str, rest: &str) -> String {
        format!(r#"POST {API}/vn {{"fields":"{FOUND_FIELDS}","filters":{filters},{rest}}}"#)
    }

    fn vn(filters: &str) -> String {
        format!(r#"POST {API}/vn {{"fields":"{FIELDS}","filters":{filters},"results":2}}"#)
    }

    fn characters(id: &str) -> String {
        format!(r#"POST {API}/character {{"fields":"name,image{{url,sexual,violence}},vns{{id,role,spoiler}}","filters":["vn","=",["id","=","{id}"]],"results":100}}"#)
    }

    fn releases(id: &str) -> String {
        format!(r#"POST {API}/release {{"fields":"minage,vns{{id,rtype}},producers{{name,publisher}},extlinks{{name,id}}","filters":["and",["vn","=",["id","=","{id}"]],["official","=",1],["patch","!=",1]],"results":100,"sort":"released"}}"#)
    }

    #[test]
    fn a_search_gives_the_english_titles_and_hides_the_explicit_unless_asked() {
        let rest = r#""page":2,"results":50,"sort":"searchrank""#;
        let rec = Recorded::new(&[
            (&found(&format!(r#"["and",["search","=","a \"b\""],{CLEAN}]"#), rest), 200, Some("vndb-search-ever17.json")),
            (&found(r#"["search","=","a \"b\""]"#, rest), 200, Some("vndb-search-ever17.json")),
        ]);
        let (all, more) = search(&rec, None, Game, "a \"b\"", 2, false).unwrap();
        assert_eq!((all[1].code.as_str(), all[1].title.as_str(), all[1].year, all[1].creator.as_str()), ("v17", "Ever17 -out of infinity-", Some(2002), "KID, SDR Project"));
        assert_eq!((all[1].thumb.as_deref(), more), (Some("https://t.vndb.org/cv.t/12/79412.jpg"), true));
        assert_eq!((all[2].title.as_str(), all[2].year, &all[2].thumb, &all[3].thumb), ("Example Night", None, &None, &None));
        let (all, _) = search(&rec, None, Game, "a \"b\"", 2, true).unwrap();
        assert!(all[2].adult && all[2].thumb.is_some());
    }

    #[test]
    fn many_pictures_come_in_one_call_without_the_explicit_ones() {
        let asked = format!(r#"POST {API}/vn {{"fields":"image{{thumbnail,sexual,violence}}","filters":["or",["id","=","v17"],["id","=","v2"]],"results":100}}"#);
        let all = pictures(&Recorded::new(&[(&asked, 200, Some("vndb-search-ever17.json"))]), Game, &["v17".into(), "v2".into()]).unwrap();
        assert!(all.contains(&("v17".into(), "https://t.vndb.org/cv.t/12/79412.jpg".into())));
        assert_eq!(all.len(), 2, "one is explicit, and one has no picture");
    }

    #[test]
    fn the_popular_ones_have_the_most_votes() {
        let rec = Recorded::new(&[(&found(CLEAN, r#""page":1,"results":50,"reverse":true,"sort":"votecount""#), 200, Some("vndb-search-ever17.json"))]);
        assert_eq!(popular(&rec, None, Game, 1, false).unwrap().0.len(), 4);
    }

    #[test]
    fn a_novel_comes_whole() {
        let rec = Recorded::new(&[(&vn(r#"["id","=","v17"]"#), 200, Some("vndb-vn-ever17.json")), (&characters("v17"), 200, Some("vndb-characters-ever17-hand.json")), (&releases("v17"), 200, Some("vndb-releases-ever17-hand.json"))]);
        let d = details(&rec, None, Game, "v17").unwrap();
        assert_eq!((d.title.as_str(), d.original_title.as_deref(), d.year, d.creator.as_str(), d.release), ("Ever17 -out of infinity-", Some("Ever17 -the out of infinity-"), Some(2002), "KID, SDR Project", Some(Release::Ended)));
        assert_eq!(d.synopsis, "Seven people are trapped in an underwater park.\nThey have 119 hours [five days] to get out.");
        assert_eq!((d.cover.as_deref(), d.total), (Some("https://t.vndb.org/cv/12/79412.jpg"), None));
        // a tag that is a spoiler, or that it has little of, is no genre
        assert_eq!(d.genres, ["Mystery", "Drama", "Romance", "Science Fiction"]);
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].value, d.ratings[0].out_of, d.ratings[0].votes), ("vndb", 8.45, 10, Some(8894)));
        // the code of a trial, and of a collection, is not its own
        assert_eq!(d.codes, [("steam".to_string(), "3".to_string())]);
        assert_eq!(facts_of(&d.extras), ["format: Visual novel", "developer: KID, SDR Project", "publisher: KID", "platforms: Windows, PlayStation 2, PSP", "language: ja", "time_to_beat: About 33 hours", "start: 2002-08-29", "age_rating: 15+", "also_known_as: Ever 17; Ebaa Sebuntiin"]);
        let [(_, Extra::Cast(cast)), (_, Extra::Crew(crew)), _] = &d.extras[..] else { panic!("{:?}", d.extras) };
        // the main ones first, no spoiler, and no explicit picture
        let people: Vec<_> = cast.iter().map(|p| (p.name.as_str(), p.role.as_str(), p.photo.is_some())).collect();
        assert_eq!(people, [("Shounen", "", true), ("Hoshi Souichirou", "Kuranari Takeshi", true), ("Shitaya Noriko", "Tanaka Yubiseiharukana", true), ("Example Guest", "", false)]);
        let people: Vec<_> = crew.iter().map(|p| (p.name.as_str(), p.role.as_str())).collect();
        assert_eq!(people, [("Nakazawa Takumi", "Director, Writer"), ("Uchikoshi Koutarou", "Writer"), ("Abo Takeshi", "Composer")]);
    }

    #[test]
    fn a_novel_with_little_known_keeps_what_there_is_when_the_other_calls_fail() {
        let rec = Recorded::new(&[(&vn(r#"["id","=","v2"]"#), 200, Some("vndb-vn-hand.json")), (&characters("v2"), 404, Some("vndb-none.json")), (&releases("v2"), 404, Some("vndb-none.json"))]);
        let d = details(&rec, None, Game, "v2").unwrap();
        // the explicit picture is no cover
        assert_eq!((d.title.as_str(), &d.cover, d.year, d.total, d.ratings.len(), d.release), ("Example Night", &None, Some(2099), None, 0, Some(Release::Upcoming)));
        assert_eq!(facts_of(&d.extras), ["format: Visual novel", "language: zh", "start: 2099-05"]);
        // No one said whether the character is a spoiler, so only the voice is named.
        assert_eq!(d.extras[0].1, Extra::Cast(vec![Person { name: "Casey Mock".into(), role: String::new(), photo: None }]));
        // One that may answer later is a failure: a Sync would write half of the work.
        let rec = Recorded::new(&[(&vn(r#"["id","=","v2"]"#), 200, Some("vndb-vn-hand.json")), (&characters("v2"), 500, Some("vndb-none.json"))]);
        assert_eq!(details(&rec, None, Game, "v2").unwrap_err(), NetError::Status(500));
        assert_eq!(story("Seven are trapped. [Spoiler]The boy is dead.[/SPOILER] They have [B]five[/b] days."), "Seven are trapped.  They have five days.");
    }

    #[test]
    fn a_lookup_needs_a_code_and_never_goes_by_the_title() {
        let steam = |code: &str| vn(&format!(r#"["release","=",["extlink","=",["steam","{code}"]]]"#));
        let rec = Recorded::new(&[
            (&steam("3"), 200, Some("vndb-vn-ever17.json")),
            (&steam("9"), 200, Some("vndb-none.json")),
            (&characters("v17"), 200, Some("vndb-characters-ever17-hand.json")),
            (&releases("v17"), 200, Some("vndb-releases-ever17-hand.json")),
            (&vn(r#"["id","=","v9"]"#), 200, Some("vndb-none.json")),
        ]);
        let code = |source: &str, code: &str| lookup(&rec, None, Game, &[("title".into(), "Ever17".into()), (source.into(), code.into())]).unwrap().map(|d| d.code);
        assert_eq!((code("steam", "3").as_deref(), code("steam", "9"), code("igdb", "3")), (Some("v17"), None, None));
        assert_eq!(details(&rec, None, Game, "v9").unwrap_err(), NetError::Said("VNDB does not have this visual novel any more."));
    }

    #[test]
    fn the_novels_of_a_month_are_those_somebody_voted_for() {
        use crate::sources::dated::{asking, told, Span};
        let filters = format!(r#"["and",["released",">=","2027-01-01"],["released","<=","2027-01-31"],["votecount",">=",1],{CLEAN}]"#);
        let rec = Recorded::new(&[(&found(&filters, r#""results":50,"reverse":true,"sort":"votecount""#), 200, Some("vndb-month.json"))]);
        let all = month(&rec, None, Game, &asking(Span::month("2027-01-01".parse().unwrap()))).unwrap();
        assert_eq!(told(&all), [("Online Obsession", "work", None, Some("2027-01-05")), ("Cyber Paranoia", "work", None, Some("2027-01-07"))]);
    }
}
