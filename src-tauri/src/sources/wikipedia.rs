//! Wikipedia: what tells of a work when its own Sources say little, no key.
//! Wikidata finds the work by the code another Source gave, and gives the people with their photos and the scores of the critics;
//! the text and the poster come from Wikipedia, in Portuguese first. The boxes of a page tell who made a game or an album, and what its critics said.
//! Wikidata also answers a search of what no other Source without a key has whole: the games of consoles, the board games and the comics.
use std::collections::HashMap;

use chrono::NaiveDate;
use serde_json::Value;

use super::librivox::bare;
use super::order::{empty, CREATOR, TITLE, YEAR};
use super::synopsis::{better, THIN};
use super::text::{crew, encode, exact_first, facts, fold, get_json, minutes, offset, rating, take, year_of};
use super::{volumes, wikitext};
use crate::found::{Details, Extra, Fact, Found, Person, Rating, Volume, PEOPLE_MAX};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

pub const ID: &str = "wikipedia";
const DATA: &str = "https://www.wikidata.org/w/api.php";
/// The first paragraphs are taken until there are this many characters: the next ones tell of awards and money, not of the story.
const ENOUGH: usize = THIN;
/// The sections that present a story. One named Plot tells how it ends.
const TOLD: [&str; 7] = ["premise", "synopsis", "overview", "series overview", "premissa", "premissas", "sinopse"];
/// The sections under those that may stand for them, when they have no text of their own.
const FIRST: [&str; 9] = ["season 1", "series 1", "1ª temporada", "primeira temporada", "premise", "premissa", "setting", "contexto", "ambientação"];
/// A paragraph with one of these words tells what comes later.
const LATER: [&str; 6] = ["season", "temporada", "finale", "the film ends", "the series ends", "no final"];
/// The most items Wikidata names in one call.
const NAMES: usize = 50;
/// The jobs, each with its Wikidata property.
const JOBS: [(&str, &str); 10] = [
    ("Creator", "P170"), ("Author", "P50"), ("Artist", "P110"), ("Director", "P57"), ("Writer", "P58"), ("Producer", "P162"), ("Designer", "P287"), ("Programmer", "P943"), ("Composer", "P86"), ("Cinematographer", "P344"),
];
/// The jobs in the box of a game or of an album, each with its name there.
const BOX_JOBS: [(&str, &str); 7] = [("Director", "director"), ("Writer", "writer"), ("Producer", "producer"), ("Designer", "designer"), ("Programmer", "programmer"), ("Artist", "artist"), ("Composer", "composer")];
/// The facts that name other items: the key, the property, and how many of them fit in a line.
const SAID: [(&str, &str, usize); 8] = [
    ("studio", "P272", 3), ("network", "P449", 2), ("developer", "P178", 3), ("publisher", "P123", 3), ("platforms", "P400", 12), ("label", "P264", 2), ("language", "P364", 2), ("language", "P407", 1),
];
/// How many results a page of a search has: each one also asks for its name and its picture.
const RESULTS: usize = 20;
/// How many items with the name of a comic are looked at.
const NAMESAKES: usize = 5;
/// How many people of one job are asked for, so that the names still fit in one call.
const PER_JOB: usize = 3;

/// Who gave a score, as an item of Wikidata, with how it was worked out: a site has more than one kind of score.
const SCORES: [(&str, &str, &str, u16); 4] = [
    ("rotten_tomatoes", "Q105584", "Q108403393", 100),
    ("metacritic", "Q150248", "Q106515043", 100),
    ("opencritic", "Q21039459", "Q114712322", 100),
    ("imdb", "Q37312", "", 10),
];

/// The Sources whose code finds a work of the type, each with the property Wikidata keeps that code in.
fn properties(t: MediaType) -> &'static [(&'static str, &'static str)] {
    match t {
        MediaType::Movie | MediaType::Series => &[("imdb", "P345")],
        MediaType::Anime => &[("myanimelist", "P4086")],
        MediaType::Manga => &[("myanimelist", "P4087")],
        MediaType::Book => &[("openlibrary", "P648")],
        MediaType::Game => &[("igdb", "P9043"), ("steam", "P1733"), ("vndb", "P3180")],
        MediaType::Music => &[("musicbrainz", "P436"), ("itunes", "P2281")],
        MediaType::Comic => &[("comicvine", "P5905"), ("gcd", "P3589")],
        MediaType::Podcast => &[("itunes", "P5842")],
        MediaType::BoardGame => &[("boardgamegeek", "P2339")],
        MediaType::Audiobook | MediaType::Video => &[],
    }
}

/// What a work of the type is an instance of, for the types it answers a search of. A manga is not among the comics.
fn classes(t: MediaType) -> &'static [&'static str] {
    match t {
        // A film, and the kinds of film that Wikidata does not also call a film: animated, anime, short, documentary, for television.
        MediaType::Movie => &["Q11424", "Q24869", "Q202866", "Q29168811", "Q20650540", "Q24862", "Q93204", "Q506240"],
        MediaType::Game => &["Q7889"],
        MediaType::BoardGame => &["Q131436", "Q142714", "Q1509934"],
        MediaType::Comic => &["Q1004", "Q14406742", "Q725377", "Q3297186"],
        _ => &[],
    }
}

/// What a work is an instance of, for the types that are also found by their name: not every edition has its code there. An audiobook is the book that it reads.
fn named(t: MediaType) -> &'static [&'static str] {
    match t {
        MediaType::Comic => classes(t),
        MediaType::Book | MediaType::Audiobook => &["Q7725634", "Q47461344", "Q8261", "Q571"],
        MediaType::Music => &["Q482994", "Q208569", "Q209939", "Q222910", "Q169930"],
        _ => &[],
    }
}

/// The code as Wikidata writes it: 21 for "anime/21".
fn written(source: &str, code: &str) -> String {
    let code = code.rsplit('/').next().unwrap_or(code);
    if source == "comicvine" { format!("4050-{code}") } else { code.to_string() }
}

/// An answer of theirs. One that is too busy says so in the answer itself, with a status of 200; any other error is of this question alone.
fn ask(f: &dyn Fetch, url: &str) -> Result<Value, NetError> {
    let reply = get_json(f, url)?;
    match reply["error"]["code"].as_str() {
        Some("cirrussearch-too-busy-error" | "ratelimited" | "maxlag" | "readonly") => Err(NetError::Busy),
        _ if reply["error"].is_object() => Err(NetError::Unreadable),
        _ => Ok(reply),
    }
}

/// The Wikidata item with this code, with its name, its pages and what it says. `None`: Wikidata does not know the code.
fn item(f: &dyn Fetch, property: &str, code: &str) -> Result<Option<(String, Value)>, NetError> {
    let found = ask(f, &format!("{DATA}?action=query&list=search&srlimit=1&format=json&srsearch={}", encode(&format!("haswbstatement:{property}={code}"))))?;
    let Some(id) = found["query"]["search"][0]["title"].as_str().map(str::to_string) else { return Ok(None) };
    Ok(entity(f, &id)?.map(|e| (id, e)))
}

/// The item with this id. `None`: there is none.
fn entity(f: &dyn Fetch, id: &str) -> Result<Option<Value>, NetError> {
    let mut reply = ask(f, &format!("{DATA}?action=wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids={}", encode(id)))?;
    let entity = take(&mut take(&mut reply, "entities"), id);
    Ok(Some(entity).filter(|e| e.is_object() && e["missing"].is_null()))
}

/// The title of the item's page in this language.
fn page_in<'a>(entity: &'a Value, lang: &str) -> Option<&'a str> {
    entity["sitelinks"][format!("{lang}wiki")]["title"].as_str()
}

/// A whole page without its marks, and its picture when it stands upright, as a poster or a book does: a logo lies down.
/// The box of a console game may lie down too, and an album or a board game is square: then it is not among the free pictures of Commons, where such a one shows people at play.
fn page(f: &dyn Fetch, t: MediaType, lang: &str, title: &str) -> Result<(String, Option<String>), NetError> {
    let url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&prop=extracts%7Cpageimages&explaintext=1&exsectionformat=wiki&piprop=thumbnail&pithumbsize=500&pilicense=any&redirects=1&format=json&formatversion=2&titles={}",
        encode(title)
    );
    let reply = ask(f, &url)?;
    let page = &reply["query"]["pages"][0];
    let picture = &page["thumbnail"];
    let (tall, wide) = (picture["height"].as_u64().unwrap_or(0), picture["width"].as_u64().unwrap_or(0));
    let boxed = matches!(t, MediaType::Game | MediaType::BoardGame | MediaType::Music) && tall * 3 >= wide * 2;
    let picture = picture["source"].as_str().filter(|url| tall > wide || boxed && !url.contains("/commons/")).map(str::to_string);
    Ok((page["extract"].as_str().unwrap_or_default().to_string(), picture))
}

/// "== Premise ==" as its level and its name.
fn heading(line: &str) -> Option<(usize, String)> {
    let level = line.chars().take_while(|c| *c == '=').count();
    (level >= 2 && line.trim_end().ends_with('=')).then(|| (level, line.trim_matches(|c: char| c == '=' || c.is_whitespace()).to_lowercase()))
}

/// The paragraphs of the section that presents the story, up to the first that tells of a later season or of the end. `None`: there is no such section,
/// or it is too short to say anything, or so long that it tells the whole story.
fn told(extract: &str, t: MediaType) -> Option<String> {
    let lines: Vec<&str> = extract.lines().filter(|l| !l.trim().is_empty()).collect();
    let (mut at, level) = lines.iter().enumerate().find_map(|(i, l)| heading(l).filter(|(_, name)| TOLD.contains(&name.as_str())).map(|(level, _)| (i + 1, level)))?;
    if lines.get(at).and_then(|l| heading(l)).is_some_and(|(under, name)| under > level && FIRST.iter().any(|first| name.starts_with(first))) {
        at += 1;
    }
    let text = lines[at..].iter().map(|l| l.trim()).take_while(|l| heading(l).is_none() && !LATER.iter().any(|w| l.to_lowercase().contains(w))).collect::<Vec<_>>().join("\n");
    let most = if t == MediaType::Series { 1500 } else { 1200 };
    (200..=most).contains(&text.chars().count()).then_some(text)
}

/// Whole paragraphs from the start of the page, before its first section, until there are `ENOUGH` characters.
fn lead(extract: &str) -> String {
    let mut out = String::new();
    // A pronunciation leaves its empty brackets behind, and a word that changes with the country leaves the mark of each.
    let clean = |l: &str| ["(pt-BR)", "(pt-PT)", "(pt-PT?)", " ()"].iter().fold(l.to_string(), |l, mark| l.replace(mark, ""));
    for line in extract.lines().take_while(|l| heading(l).is_none()).map(clean).filter(|l| !l.trim().is_empty()) {
        if out.chars().count() >= ENOUGH {
            break;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line.trim());
    }
    out
}

/// What the item says of a property, without what Wikidata marks as wrong.
fn claims<'a>(entity: &'a Value, property: &str) -> impl Iterator<Item = &'a Value> {
    entity["claims"][property].as_array().into_iter().flatten().filter(|c| c["rank"] != "deprecated")
}

fn value(claim: &Value) -> &Value {
    &claim["mainsnak"]["datavalue"]["value"]
}

fn id_of(v: &Value) -> Option<&str> {
    v["id"].as_str()
}

/// The names of these items, in one call.
fn names(f: &dyn Fetch, ids: &[&str]) -> Result<HashMap<String, String>, NetError> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let reply = ask(f, &format!("{DATA}?action=wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids={}", encode(&ids.join("|"))))?;
    Ok(reply["entities"].as_object().into_iter().flatten().filter_map(|(id, e)| Some((id.clone(), label(e)?))).collect())
}

fn label(entity: &Value) -> Option<String> {
    ["en", "mul", "pt"].iter().find_map(|l| entity["labels"][l]["value"].as_str()).map(str::to_string)
}

/// The photos of these people, from Wikimedia Commons, in one call. A photo is never worth losing the rest: a call that fails gives none.
fn photos(f: &dyn Fetch, ids: &[&str]) -> HashMap<String, String> {
    if ids.is_empty() {
        return HashMap::new();
    }
    let reply = ask(f, &format!("{DATA}?action=query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit={NAMES}&format=json&formatversion=2&titles={}", encode(&ids.join("|")))).unwrap_or_default();
    let pages = reply["query"]["pages"].as_array().into_iter().flatten();
    // What follows the "?" only counts visits.
    pages.filter_map(|p| Some((p["title"].as_str()?.to_string(), p["thumbnail"]["source"].as_str()?.split('?').next()?.to_string()))).collect()
}

/// The cast: who is on screen, or else who gives the voices, those with a known character first. Of a comic or a book, its characters.
fn cast_of(entity: &Value, t: MediaType) -> Vec<(&str, &Value)> {
    let from: &[&str] = if matches!(t, MediaType::Comic | MediaType::Book) { &["P674"] } else { &["P161", "P725"] };
    from.iter()
        .map(|p| {
            let mut all: Vec<(&str, &Value)> = claims(entity, p).filter_map(|c| Some((id_of(value(c))?, &c["qualifiers"]))).collect();
            all.sort_by_key(|(_, q)| !(q["P453"].is_array() || q["P4633"].is_array()));
            all.truncate(PEOPLE_MAX);
            all
        })
        .find(|all| !all.is_empty())
        .unwrap_or_default()
}

/// Whose album it is. In a movie or a series this property names something else.
const ARTIST: (&str, &str) = ("Artist", "P175");

/// What the item says of the people and of what else has a name.
struct Told {
    creator: String,
    people: Vec<Extra>,
    facts: Vec<Fact>,
    genres: Vec<String>,
}

/// Who made it and who is in it, with the character of each when Wikidata has it, and the photos of both; then the facts and the genres, all named in one call.
fn people(f: &dyn Fetch, t: MediaType, entity: &Value) -> Result<Told, NetError> {
    // Who made a board game is often written there as its author, and there it means the same.
    let table = t == MediaType::BoardGame;
    let made: Vec<(&str, &str)> = JOBS.iter().chain((t == MediaType::Music).then_some(&ARTIST)).flat_map(|(job, p)| claims(entity, p).filter_map(|c| id_of(value(c))).take(PER_JOB).map(move |id| (if table && *job == "Author" { "Designer" } else { *job }, id))).collect();
    let cast = cast_of(entity, t);
    let part = |q: &'_ Value| id_of(&q["P453"][0]["datavalue"]["value"]).map(str::to_string);
    let parts: Vec<Option<String>> = cast.iter().map(|(_, q)| part(q)).collect();
    // The voices of a game or of an album have no such facts to give up their place for.
    let said: Vec<(&str, Vec<&str>)> = SAID.iter().filter(|(key, ..)| !table || *key != "developer").map(|(key, p, most)| (*key, claims(entity, p).filter_map(|c| id_of(value(c))).take(*most).collect())).collect();
    let genres: Vec<&str> = claims(entity, "P136").filter_map(|c| id_of(value(c))).take(6).collect();
    let mut ids: Vec<&str> = vec![];
    for id in made.iter().map(|(_, id)| *id).chain(said.iter().flat_map(|(_, ids)| ids.iter().copied())).chain(genres.iter().copied()).chain(cast.iter().map(|(id, _)| *id)).chain(parts.iter().flatten().map(String::as_str)) {
        if !ids.contains(&id) && ids.len() < NAMES {
            ids.push(id);
        }
    }
    let named = names(f, &ids)?;
    ids.retain(|id| made.iter().any(|(_, m)| m == id) || cast.iter().any(|(c, _)| c == id));
    let faces = photos(f, &ids);
    let made: Vec<(&str, &str, Option<String>)> = made.iter().filter_map(|(job, id)| Some((*job, named.get(*id)?.as_str(), faces.get(*id).cloned()))).collect();
    let cast: Vec<Person> = cast
        .iter()
        .zip(&parts)
        .filter_map(|((id, q), part)| {
            let written = q["P4633"][0]["datavalue"]["value"].as_str().map(str::to_string);
            Some(Person { name: named.get(*id)?.clone(), role: written.or_else(|| named.get(part.as_ref()?).cloned()).unwrap_or_default(), photo: faces.get(*id).cloned() })
        })
        .collect();
    let by = |job: &str| made.iter().filter(|(j, ..)| *j == job).map(|(_, name, _)| *name).collect::<Vec<_>>().join(", ");
    let named_by = |ids: &[&str]| ids.iter().filter_map(|id| named.get(*id).cloned()).collect::<Vec<_>>();
    let mut facts: Vec<Fact> = vec![];
    for (key, ids) in &said {
        let value = named_by(ids).join(", ");
        if !value.is_empty() && !facts.iter().any(|f| f.key == *key) {
            facts.push(Fact { key: (*key).to_string(), value });
        }
    }
    let jobs: &[&str] = match t {
        MediaType::Movie => &["Director"],
        MediaType::Book | MediaType::Manga => &["Author"],
        MediaType::Comic => &["Author", "Writer", "Creator"],
        MediaType::BoardGame => &["Designer", "Creator"],
        MediaType::Music => &["Artist"],
        MediaType::Game => &[],
        _ => &["Creator"],
    };
    let developer = facts.iter().find(|f| t == MediaType::Game && f.key == "developer").map(|f| f.value.clone());
    let creator = jobs.iter().map(|job| by(job)).find(|c| !c.is_empty()).or(developer).unwrap_or_default();
    Ok(Told { creator, people: [(!cast.is_empty()).then_some(Extra::Cast(cast)), crew(&made)].into_iter().flatten().collect(), facts, genres: named_by(&genres) })
}

/// The photos of the people these pages are about, by the title that was asked. Only the free ones: the others may only stand in Wikipedia.
fn faces(f: &dyn Fetch, titles: &[&str]) -> HashMap<String, String> {
    if titles.is_empty() {
        return HashMap::new();
    }
    let titles = &titles[..titles.len().min(NAMES)];
    let reply = ask(f, &format!("https://en.wikipedia.org/w/api.php?action=query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit={NAMES}&pilicense=free&redirects=1&format=json&formatversion=2&titles={}", encode(&titles.join("|")))).unwrap_or_default();
    by_title(&reply, titles)
}

/// The picture of each page, by the title that was asked: a page may have moved, and then the answer says from where.
fn by_title(reply: &Value, titles: &[&str]) -> HashMap<String, String> {
    titles.iter().filter_map(|asked| Some(((*asked).to_string(), page_of(reply, asked)?["thumbnail"]["source"].as_str()?.split('?').next()?.to_string()))).collect()
}

/// The page that was asked by this title, which may have moved since.
fn page_of<'a>(reply: &'a Value, asked: &str) -> Option<&'a Value> {
    let query = &reply["query"];
    let moved = |title: &str, list: &str| query[list].as_array().into_iter().flatten().find(|m| m["from"] == title).and_then(|m| m["to"].as_str()).unwrap_or(title).to_string();
    let title = moved(&moved(asked, "normalized"), "redirects");
    query["pages"].as_array()?.iter().find(|p| p["title"] == title.as_str())
}

/// These pages as their editors wrote them, one after the other, in one call.
fn written_in(f: &dyn Fetch, lang: &str, titles: &[String]) -> Result<String, NetError> {
    let titles = &titles[..titles.len().min(NAMES)];
    let reply = ask(f, &format!("https://{lang}.wikipedia.org/w/api.php?action=query&prop=revisions&rvprop=content&rvslots=main&redirects=1&format=json&formatversion=2&titles={}", encode(&titles.join("|"))))?;
    Ok(titles.iter().filter_map(|t| page_of(&reply, t)?["revisions"][0]["slots"]["main"]["content"].as_str()).collect::<Vec<_>>().join("\n"))
}

/// The volumes of a manga in the lists of both languages: the page itself has one, or points to the page of one, which may be made of others.
fn volumes_of(f: &dyn Fetch, entity: &Value) -> Result<Vec<Volume>, NetError> {
    let label = label(entity).unwrap_or_default();
    let names: Vec<&str> = [Some(label.as_str()), page_in(entity, "en"), page_in(entity, "pt")].into_iter().flatten().collect();
    let mut all = vec![];
    for lang in ["pt", "en"] {
        let mut titles: Vec<String> = page_in(entity, lang).map(str::to_string).into_iter().collect();
        for _ in 0..3 {
            if titles.is_empty() {
                break;
            }
            let page = written_in(f, lang, &titles)?;
            let found = volumes::read(&page, &names);
            if !found.is_empty() {
                volumes::join(&mut all, found);
                break;
            }
            titles = volumes::pages(&page);
        }
    }
    Ok(all)
}

/// What the boxes of the page in English tell of a game or of an album, and nowhere else: who made it, with photos, and the scores of its critics.
struct Boxes {
    artist: String,
    crew: Option<Extra>,
    facts: Vec<Fact>,
    ratings: Vec<Rating>,
}

fn boxes(f: &dyn Fetch, t: MediaType, title: &str) -> Result<Boxes, NetError> {
    let page = wikitext::clean(&written_in(f, "en", &[title.to_string()])?);
    let game = t == MediaType::Game;
    let side = wikitext::fields(&page, if game { &["infobox video game"] } else { &["infobox album", "infobox ep", "infobox song"] }).unwrap_or_default();
    let get = |name: &str| side.iter().find(|(k, _)| k == name).map(|(_, v)| wikitext::names(v)).unwrap_or_default();
    let made: Vec<(&str, String, Option<String>)> = BOX_JOBS.iter().flat_map(|(job, name)| get(name).into_iter().take(PER_JOB).map(move |(n, page)| (*job, n, page))).collect();
    let pages: Vec<&str> = made.iter().filter_map(|(.., page)| page.as_deref()).collect();
    let photos = faces(f, &pages);
    let made: Vec<(&str, &str, Option<String>)> = made.iter().map(|(job, name, page)| (*job, name.as_str(), page.as_ref().and_then(|p| photos.get(p).cloned()))).collect();
    let keys: &[&str] = if game { &["developer", "publisher", "platforms"] } else { &["label"] };
    let facts = keys.iter().map(|key| (*key, get(key).into_iter().take(12).map(|(n, _)| n).collect::<Vec<_>>().join(", "))).filter(|(_, v)| !v.is_empty()).map(|(key, value)| Fact { key: key.to_string(), value }).collect();
    let critics = wikitext::fields(&page, if game { &["video game reviews", "vg reviews", "video game multiple console reviews"] } else { &["album ratings", "music ratings"] }).unwrap_or_default();
    let ratings = [("metacritic", "mc"), ("opencritic", "oc")].iter().filter_map(|(origin, site)| Some(rating(origin, wikitext::score(&critics, site)?, 100, None, Some(ID)))).collect();
    let artist = get("artist").into_iter().filter(|_| !game).map(|(n, _)| n).collect::<Vec<_>>().join(", ");
    Ok(Boxes { artist, crew: crew(&made), facts, ratings })
}

/// The number a property counts, such as the players.
fn count(entity: &Value, property: &str) -> Option<u64> {
    claims(entity, property).find_map(|c| value(c)["amount"].as_str()?.trim_start_matches('+').parse().ok()).filter(|n| *n > 0)
}

/// How many can play: "3–4", "1", or "2+" when there is no end.
fn players(entity: &Value) -> Option<String> {
    match (count(entity, "P1872"), count(entity, "P1873")) {
        (Some(a), Some(b)) if a < b => Some(format!("{a}–{b}")),
        (Some(a), None) => Some(format!("{a}+")),
        (a, b) => b.or(a).map(|n| n.to_string()),
    }
}

/// The scores the item keeps, the newest of each site, with the day each is from.
fn scores(entity: &Value) -> Vec<Rating> {
    let qualifier = |c: &Value, p: &str| c["qualifiers"][p][0]["datavalue"]["value"].clone();
    SCORES
        .iter()
        .filter_map(|(origin, site, method, out_of)| {
            let (day, value, votes) = claims(entity, "P444")
                .filter(|c| id_of(&qualifier(c, "P447")) == Some(site) && id_of(&qualifier(c, "P459")).is_none_or(|m| method.is_empty() || m == *method))
                .filter_map(|c| {
                    let text = value(c).as_str()?;
                    let number = if *origin == "rotten_tomatoes" { text.strip_suffix('%')? } else { text.strip_suffix(&format!("/{out_of}"))? };
                    let score = number.trim().parse::<f64>().ok().filter(|n| (0.0..=f64::from(*out_of)).contains(n))?;
                    // "+2025-06-16T00:00:00Z"; a month or a year alone has zeros, and is read as its first day.
                    let day = qualifier(c, "P585")["time"].as_str().and_then(|d| d.get(1..11)?.replace("-00", "-01").parse::<NaiveDate>().ok());
                    let votes = qualifier(c, "P7887")["amount"].as_str().and_then(|n| n.trim_start_matches('+').parse().ok());
                    Some((day, score, votes))
                })
                .max_by_key(|(day, ..)| *day)?;
            Some(Rating { on: day, ..rating(origin, value, *out_of, votes, Some("wikidata")) })
        })
        .collect()
}

/// The scores that the page in English tells of, for what Wikidata lacks. The page of a series has one for each season, so only one said to be overall, or the average of them, counts.
fn told_scores(extract: &str, t: MediaType) -> Vec<Rating> {
    let mine = |s: &&str| if t == MediaType::Series { s.contains("overall") || s.contains("average approval rating") && !s.contains("season") } else { !s.contains("season") && !s.contains("audience") };
    // The number right before the mark.
    let before = |s: &str, mark: &str| {
        let head = &s[..s.find(mark)?];
        let digits = head.bytes().rev().take_while(u8::is_ascii_digit).count();
        head[head.len() - digits..].parse::<f64>().ok().filter(|n| *n <= 100.0)
    };
    let said = |site: &str, marks: &[&str]| extract.split(['\n', '.']).filter(|s| s.contains(site)).filter(mine).find_map(|s| marks.iter().find_map(|m| before(s, m)));
    [("rotten_tomatoes", said("Rotten Tomatoes", &["%"])), ("metacritic", said("Metacritic", &[" out of 100", "/100"]))]
        .into_iter()
        .filter_map(|(origin, value)| Some(rating(origin, value?, 100, None, Some(ID))))
        .collect()
}

/// How long it takes, the first day it came out and how many play it.
fn own_facts(t: MediaType, entity: &Value) -> Option<Extra> {
    // Q7727 is the minute.
    let runtime = claims(entity, "P2047").map(value).find(|v| v["unit"].as_str().is_some_and(|u| u.ends_with("/Q7727"))).and_then(|v| v["amount"].as_str()?.trim_start_matches('+').parse().ok());
    // 11 is a whole date: a year or a month alone is written with zeros. When the first one is such, a later whole one is of a port.
    let first = claims(entity, "P577").map(value).filter(|v| v["precision"] == 11).filter_map(|v| v["time"].as_str()?.strip_prefix('+')?.get(..10)).min().filter(|day| year_of(day) == year(entity));
    let length = if t == MediaType::BoardGame { "playtime" } else { "runtime" };
    let plays = matches!(t, MediaType::Game | MediaType::BoardGame).then(|| players(entity)).flatten();
    facts([(length, minutes(runtime)), ("start", first.map(str::to_string)), ("players", plays)])
}

/// The year it first came out, or began.
fn year(entity: &Value) -> Option<i32> {
    ["P577", "P571", "P580"].iter().find_map(|p| claims(entity, p).filter_map(|c| year_of(value(c)["time"].as_str()?.strip_prefix('+')?)).min())
}

/// The items of these classes with these words in their names, and whether there are more.
fn hits(f: &dyn Fetch, classes: &[&str], text: &str, page: u32) -> Result<(Vec<String>, bool), NetError> {
    // What the person types is only words: a colon would be a command there.
    let words: String = text.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let class = classes.iter().map(|c| format!("P31={c}")).collect::<Vec<_>>().join("|");
    if words.trim().is_empty() || class.is_empty() {
        return Ok((vec![], false));
    }
    let class = format!(" haswbstatement:{class}");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    // They refuse a search of more than 300 characters: the last words of a very long name stay out.
    let mut asked: String = words.chars().take(300 - class.len()).collect();
    if asked.len() < words.len() {
        asked.truncate(asked.rfind(' ').unwrap_or(asked.len()));
    }
    let reply = ask(f, &format!("{DATA}?action=query&list=search&srlimit={RESULTS}&sroffset={}&format=json&srsearch={}", offset(page, RESULTS), encode(&(asked + &class))))?;
    let ids = reply["query"]["search"].as_array().ok_or(NetError::Unreadable)?.iter().filter_map(|h| h["title"].as_str()).map(str::to_string).collect();
    Ok((ids, !reply["continue"].is_null()))
}

/// Who made the work, in a sentence like "2010 film directed by Christopher Nolan" or "2017 video game developed by Nintendo and published by others".
fn maker(said: &str) -> String {
    let who = ["directed by ", "film by ", "developed by ", "designed by ", "created by ", "series by ", "novel by ", "game by "].iter().find_map(|by| said.split_once(by)).map_or("", |(_, who)| who);
    let ends = [" and published", " and released", " for ", ",", ";", "("];
    ends.iter().fold(who, |who, end| who.split(end).next().unwrap_or(who)).trim().trim_end_matches('.').to_string()
}

/// The works of the type with this text in their name, by what Wikidata finds first.
pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (ids, more) = hits(f, classes(t), text, page)?;
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    if ids.is_empty() {
        return Ok((vec![], more));
    }
    let reply = ask(f, &format!("{DATA}?action=wbgetentities&props=labels%7Cdescriptions%7Csitelinks&languages=en%7Cmul%7Cpt&sitefilter=enwiki&format=json&ids={}", encode(&ids.join("|"))))?;
    let entity = |id: &str| &reply["entities"][id];
    let pages: Vec<&str> = ids.iter().filter_map(|id| page_in(entity(id), "en")).collect();
    // A picture is never worth losing the results.
    let pictures = if pages.is_empty() { Value::Null } else { ask(f, &format!("https://en.wikipedia.org/w/api.php?action=query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit={NAMES}&pilicense=any&redirects=1&format=json&formatversion=2&titles={}", encode(&pages.join("|")))).unwrap_or_default() };
    let pictures = by_title(&pictures, &pages);
    let found = ids.iter().filter_map(|id| {
        // "2017 action-adventure video game developed by Nintendo"
        let said = entity(id)["descriptions"]["en"]["value"].as_str().unwrap_or_default();
        let year = said.split(|c: char| !c.is_ascii_digit()).find(|n| n.len() == 4).and_then(year_of).filter(|y| (1850..2100).contains(y));
        Some(Found {
            source: ID.into(),
            code: (*id).to_string(),
            media_type: t,
            title: label(entity(id))?,
            year,
            creator: maker(said),
            thumb: page_in(entity(id), "en").and_then(|p| pictures.get(p).cloned()),
            adult: false,
            // "2001 anime film directed by Hayao Miyazaki"
            anime_like: said.contains("anime"),
            topics: vec![],
            on: None,
        })
    });
    Ok((exact_first(found.collect(), text), more))
}

/// The record of an item that a search found.
pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    if !code.strip_prefix('Q').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err(NetError::Refused);
    }
    record(f, t, code, &entity(f, code)?.ok_or(NetError::Status(404))?)
}

/// By the code of another Source, the first that Wikidata knows. A comic, a book and an album may also be found by their names.
pub fn lookup(f: &dyn Fetch, _key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    for (source, property) in properties(t) {
        let Some((_, code)) = codes.iter().find(|(s, _)| s == source) else { continue };
        if let Some((id, entity)) = item(f, property, &written(source, code))? {
            return record(f, t, &id, &entity).map(Some);
        }
    }
    if named(t).is_empty() { Ok(None) } else { by_name(f, t, codes) }
}

/// The item with this very name and one of these makers. The sites have a code for each edition, and Wikidata keeps only some of them.
fn by_name(f: &dyn Fetch, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let said = |source: &str| codes.iter().find(|(s, _)| s == source).map(|(_, v)| v.as_str()).unwrap_or_default();
    // LibriVox takes the article off its titles.
    let same = |name: &str| fold(if t == MediaType::Audiobook { bare(name) } else { name });
    let title = same(said(TITLE));
    let ours = if t == MediaType::Music { year_of(said(YEAR)) } else { None };
    let names = |all: &str| all.split(", ").flat_map(|n| n.split(" & ")).map(fold).filter(|m| !m.is_empty()).collect::<Vec<_>>();
    let makers = names(said(CREATOR));
    if makers.is_empty() || title.is_empty() {
        return Ok(None);
    }
    let (mut ids, _) = hits(f, named(t), said(TITLE), 1)?;
    ids.truncate(NAMESAKES);
    if ids.is_empty() {
        return Ok(None);
    }
    let reply = ask(f, &format!("{DATA}?action=wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids={}", encode(&ids.join("|"))))?;
    for id in &ids {
        let entity = &reply["entities"][id];
        if !["en", "mul", "pt"].iter().filter_map(|l| entity["labels"][l]["value"].as_str()).any(|name| same(name) == title) {
            continue;
        }
        // Two albums of one artist may have one name.
        if ours.zip(year(entity)).is_some_and(|(ours, theirs)| ours.abs_diff(theirs) > 1) {
            continue;
        }
        let of_book = t == MediaType::Audiobook;
        let mut d = record(f, if of_book { MediaType::Book } else { t }, id, entity)?;
        if !names(&d.creator).iter().any(|m| makers.contains(m)) {
            continue;
        }
        if of_book {
            // When the book came out, by whom and in which language, is not true of who reads it aloud. Of its makers, only the author is.
            d.media_type = t;
            d.year = None;
            d.extras.retain_mut(|(_, e)| {
                if let Extra::Crew(all) = e {
                    all.retain_mut(|p| p.role.split(", ").any(|r| r == "Author") && { p.role = "Author".into(); true });
                }
                e.kind() != "facts"
            });
        }
        return Ok(Some(d));
    }
    Ok(None)
}

/// The page in Portuguese comes first; the one in English is only asked for what that one lacks.
/// The text is the section that presents the story, or else how the page starts. An album has no story, so for one that is as good.
fn record(f: &dyn Fetch, t: MediaType, id: &str, entity: &Value) -> Result<Details, NetError> {
    let mut d = Details { title: label(entity).unwrap_or_default(), year: year(entity), ratings: scores(entity), ..empty(ID, id, t) };
    let judged = !matches!(t, MediaType::Movie | MediaType::Series) || ["rotten_tomatoes", "metacritic"].iter().all(|o| d.ratings.iter().any(|r| r.origin == *o));
    for lang in ["pt", "en"] {
        if judged && !d.lead && d.synopsis.chars().count() >= THIN && d.cover.is_some() {
            break;
        }
        let Some(title) = page_in(entity, lang) else { continue };
        let (text, picture) = page(f, t, lang, title)?;
        if !judged && lang == "en" {
            let more = told_scores(&text, t).into_iter().filter(|r| !d.ratings.iter().any(|have| have.origin == r.origin)).collect::<Vec<_>>();
            d.ratings.extend(more);
        }
        let (section, pt) = (told(&text, t), lang == "pt");
        let (text, is_lead) = section.map_or_else(|| (lead(&text), t != MediaType::Music), |s| (s, false));
        if d.synopsis.is_empty() || d.lead && !is_lead || !is_lead && better((&d.synopsis, d.synopsis_pt), (&text, pt)) {
            d.article = (!text.is_empty()).then(|| format!("https://{lang}.wikipedia.org/wiki/{}", encode(title)));
            d.lead = is_lead && !text.is_empty();
            d.older.push(std::mem::replace(&mut d.synopsis, text));
            d.synopsis_pt = pt;
        }
        d.cover = d.cover.or(picture);
    }
    let told = people(f, t, entity)?;
    let (mut extras, mut known) = (told.people, told.facts);
    (d.creator, d.genres) = (told.creator, told.genres);
    // "Anime film" is a class there, and often no genre.
    if t == MediaType::Movie && claims(entity, "P31").any(|c| id_of(value(c)) == Some("Q20650540")) {
        d.genres.push("Anime".into());
    }
    if let Some(title) = page_in(entity, "en").filter(|_| matches!(t, MediaType::Game | MediaType::Music)) {
        let boxes = boxes(f, t, title)?;
        if d.creator.is_empty() {
            d.creator = boxes.artist;
        }
        // The box has them all, and Wikidata only some.
        if boxes.crew.is_some() {
            extras.retain(|e| e.kind() != "crew");
            extras.extend(boxes.crew);
        }
        known.retain(|k| !boxes.facts.iter().any(|b| b.key == k.key));
        known.extend(boxes.facts);
        let more: Vec<Rating> = boxes.ratings.into_iter().filter(|r| !d.ratings.iter().any(|have| have.origin == r.origin)).collect();
        d.ratings.extend(more);
    }
    if t == MediaType::Manga {
        extras.push(Extra::Volumes(volumes_of(f, entity)?));
    }
    // A series is on the air for years, so its first day is not when it came out.
    if !matches!(t, MediaType::Series | MediaType::Anime | MediaType::Manga | MediaType::Podcast) {
        if let Some(Extra::Facts(own)) = own_facts(t, entity) {
            known.extend(own);
        }
    }
    extras.extend((!known.is_empty()).then_some(Extra::Facts(known)));
    // Comic Vine keeps its volumes under 4050; a team or a character is no comic.
    let code = |p: &str| claims(entity, p).filter_map(|c| value(c).as_str()).find_map(|v| if p == "P5905" { v.strip_prefix("4050-") } else { Some(v) }).map(str::to_string);
    d.codes = if t == MediaType::Anime {
        // Where TMDB has the same work: the anime Sources do not say.
        [("P4983", "tv"), ("P4947", "movie")].iter().find_map(|(p, kind)| Some(("tmdb".to_string(), format!("{kind}/{}", code(p)?)))).into_iter().collect()
    } else if classes(t).is_empty() && t != MediaType::Music {
        vec![]
    } else {
        properties(t).iter().filter_map(|(source, p)| Some((source.to_string(), code(p)?))).collect()
    };
    d.extras = extras.into_iter().map(|e| (ID.to_string(), e)).collect();
    Ok(d)
}

/// The poster of the work with this code.
pub fn picture(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    let Some((source, property)) = properties(t).first() else { return Ok(None) };
    let Some((_, entity)) = item(f, property, &written(source, code))? else { return Ok(None) };
    for lang in ["en", "pt"] {
        if let Some(title) = page_in(&entity, lang) {
            if let (_, Some(url)) = page(f, t, lang, title)? {
                return Ok(Some(url));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::{Anime, BoardGame, Book, Comic, Game, Manga, Movie, Series};
    use serde_json::json;

    const SEARCH: &str = "https://www.wikidata.org/w/api.php?action=query&list=search&srlimit=1&format=json&srsearch=haswbstatement%3A";
    const ITEM: &str = "https://www.wikidata.org/w/api.php?action=wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9001";
    const NAMED: &str = "https://www.wikidata.org/w/api.php?action=wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1%7CQ2%7CQ3%7CQ4";
    const PHOTOS: &str = "https://www.wikidata.org/w/api.php?action=query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit=50&format=json&formatversion=2&titles=Q1%7CQ2%7CQ3";
    const PAGE: &str = ".wikipedia.org/w/api.php?action=query&prop=extracts%7Cpageimages&explaintext=1&exsectionformat=wiki&piprop=thumbnail&pithumbsize=500&pilicense=any&redirects=1&format=json&formatversion=2&titles=";

    fn by(source: &str, code: &str) -> Vec<(String, String)> {
        vec![(source.to_string(), code.to_string())]
    }

    /// The movie of the fixtures, with this answer for its Portuguese page.
    fn movie(pt: &str) -> Recorded {
        Recorded::new(&[
            (&format!("{SEARCH}P345%3Dtt9000001"), 200, Some("wikidata-search-hand.json")),
            (ITEM, 200, Some("wikidata-item-hand.json")),
            (NAMED, 200, Some("wikidata-names-hand.json")),
            (PHOTOS, 200, Some("wikidata-photos-hand.json")),
            (&format!("https://pt{PAGE}A%20Mar%C3%A9"), 200, Some(pt)),
            (&format!("https://en{PAGE}The%20Tide%20%28film%29"), 200, Some("wikipedia-en-hand.json")),
        ])
    }

    #[test]
    fn a_movie_is_found_by_its_imdb_code_and_told_in_portuguese() {
        let d = lookup(&movie("wikipedia-pt-hand.json"), None, Movie, &by("imdb", "tt9000001")).unwrap().unwrap();
        assert_eq!((d.source.as_str(), d.code.as_str(), d.title.as_str(), d.creator.as_str()), ("wikipedia", "Q9001", "The Tide", "Avery Sample"));
        // The first paragraph is short, so the second comes too; the third does not, nor the empty brackets.
        assert!(d.synopsis_pt && d.synopsis.starts_with("A Maré é um filme") && d.synopsis.contains("\nUma faroleira") && !d.synopsis.contains("bilheteria"), "{}", d.synopsis);
        assert_eq!(d.article.as_deref(), Some("https://pt.wikipedia.org/wiki/A%20Mar%C3%A9"));
        assert_eq!(d.cover.as_deref(), Some("https://upload.wikimedia.org/wikipedia/pt/1/10/A_Mare.jpg"));
        let Some((_, Extra::Cast(cast))) = d.extras.iter().find(|(_, e)| e.kind() == "cast") else { panic!("no cast") };
        // One without a name is left out; the character is written, an item of its own, or not known.
        assert_eq!(cast.iter().map(|p| (p.name.as_str(), p.role.as_str())).collect::<Vec<_>>(), [("Casey Mock", "The Keeper"), ("Avery Sample", "Himself")]);
        let Some((_, Extra::Crew(crew))) = d.extras.iter().find(|(_, e)| e.kind() == "crew") else { panic!("no crew") };
        // The photo has the address of the picture, without what counts the visits.
        let photo = Some("https://thumb.wikimedia.org/wikipedia/commons/thumb/1/1a/Avery_Sample.jpg/330px-Avery_Sample.jpg");
        assert_eq!(crew.iter().map(|p| (p.name.as_str(), p.role.as_str(), p.photo.as_deref())).collect::<Vec<_>>(), [("Avery Sample", "Director, Writer", photo)]);
        assert_eq!(cast.iter().map(|p| p.photo.as_deref()).collect::<Vec<_>>(), [None, photo]);
        // The earliest whole date, and minutes only.
        assert_eq!(facts_of(&d.extras), ["runtime: 148 min", "start: 2010-07-08"]);
    }

    #[test]
    fn the_critics_scores_come_with_their_day_and_only_the_newest_of_each_site() {
        let d = lookup(&movie("wikipedia-pt-hand.json"), None, Movie, &by("imdb", "tt9000001")).unwrap().unwrap();
        // Neither the average grade of Rotten Tomatoes, nor the score of the readers of Metacritic, nor one marked as wrong.
        let got: Vec<_> = d.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.votes, r.via.as_deref(), r.on.unwrap().to_string())).collect();
        let via = Some("wikidata");
        assert_eq!(got, [("rotten_tomatoes", "87%", Some(364), via, "2022-11-29".into()), ("metacritic", "74/100", Some(42), via, "2025-06-01".into()), ("imdb", "8.8/10", Some(2_800_000), via, "2026-02-21".into())]);
    }

    #[test]
    fn the_page_tells_the_scores_that_wikidata_lacks() {
        let told = |text: &str, t| told_scores(text, t).into_iter().map(|r| (r.origin, r.shown)).collect::<Vec<_>>();
        let (rt, mc) = ("rotten_tomatoes".to_string(), "metacritic".to_string());
        let film = "It did well.\nThe Tide has an approval rating of 94% on Rotten Tomatoes, based on 50 reviews, and an average rating of 7.9/10. Metacritic gave it a score of 80 out of 100, based on 24 critics.\nThe Tide at Rotten Tomatoes";
        assert_eq!(told(film, Movie), [(rt.clone(), "94%".to_string()), (mc.clone(), "80/100".to_string())]);
        let show = "On Rotten Tomatoes, the first season has an approval rating of 97%. On Rotten Tomatoes, the overall series holds an approval rating of 95%. Metacritic gave the season 83 out of 100.";
        assert_eq!(told(show, Series), [(rt.clone(), "95%".to_string())]);
        assert_eq!(told("On Rotten Tomatoes, the series has an average approval rating of 94%.", Series), [(rt, "94%".to_string())]);
        assert!(told("On Rotten Tomatoes, the second season has an average approval rating of 94%.", Series).is_empty());
        assert!(told("Rotten Tomatoes surveyed 50 reviews and judged 78% to be positive.", Series).is_empty(), "it may be of one season");
        assert!(told("On Rotten Tomatoes % of critics liked it. In 2011, Metacritic put it first. It took 999 out of 100 at Metacritic.", Movie).is_empty());
    }

    #[test]
    fn an_anime_gets_its_voices_its_director_and_the_code_at_tmdb() {
        let rec = Recorded::new(&[
            (&format!("{SEARCH}P4086%3D21"), 200, Some("wikidata-search-hand.json")),
            (ITEM, 200, Some("wikidata-anime-hand.json")),
            (NAMED, 200, Some("wikidata-names-hand.json")),
            (PHOTOS, 200, Some("wikidata-photos-hand.json")),
        ]);
        let d = lookup(&rec, None, Anime, &by("myanimelist", "anime/21")).unwrap().unwrap();
        assert_eq!(d.codes, by("tmdb", "tv/37854"));
        let Some((_, Extra::Cast(cast))) = d.extras.first() else { panic!("no cast") };
        assert_eq!(cast.iter().map(|p| (p.name.as_str(), p.role.as_str())).collect::<Vec<_>>(), [("Casey Mock", "The Keeper")]);
        let Some((_, Extra::Crew(crew))) = d.extras.get(1) else { panic!("no crew") };
        assert_eq!((crew[0].name.as_str(), crew[0].role.as_str()), ("Avery Sample", "Director"));
    }

    const PICTURES: &str = "https://en.wikipedia.org/w/api.php?action=query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit=50&pilicense=";

    #[test]
    fn a_game_gets_who_made_it_and_its_critics_from_the_boxes_of_its_page() {
        let rec = Recorded::new(&[
            (&format!("{SEARCH}P1733%3D2424"), 200, Some("wikidata-search-hand.json")),
            (ITEM, 200, Some("wikidata-game-hand.json")),
            (&NAMED.replace("Q1%7CQ2%7CQ3%7CQ4", "Q1%7CQ2%7CQ4"), 200, Some("wikidata-names-hand.json")),
            (&format!("https://en{PAGE}The%20Tide%20%28video%20game%29"), 200, Some("wikipedia-en-hand.json")),
            ("https://en.wikipedia.org/w/api.php?action=query&prop=revisions&rvprop=content&rvslots=main&redirects=1&format=json&formatversion=2&titles=The%20Tide%20%28video%20game%29", 200, Some("wikipedia-boxes-hand.json")),
            (&format!("{PICTURES}free&redirects=1&format=json&formatversion=2&titles=Avery%20Sample"), 200, Some("wikipedia-pictures-hand.json")),
        ]);
        let d = lookup(&rec, None, Game, &by("steam", "2424")).unwrap().unwrap();
        assert_eq!((d.creator.as_str(), d.year, d.genres.as_slice()), ("Casey Mock", Some(2024), ["The Keeper".to_string()].as_slice()));
        assert_eq!(d.codes, [("igdb".to_string(), "4242".to_string()), ("steam".to_string(), "2424".to_string())]);
        // Of OpenCritic, the average and never how many recommend it.
        assert_eq!(d.ratings.iter().map(|r| (r.origin.as_str(), r.shown.as_str(), r.via.as_deref())).collect::<Vec<_>>(), [("opencritic", "92/100", Some("wikidata")), ("metacritic", "94/100", Some("wikipedia"))]);
        let Some((_, Extra::Crew(crew))) = d.extras.iter().find(|(_, e)| e.kind() == "crew") else { panic!("no crew") };
        let photo = Some("https://thumb.wikimedia.org/wikipedia/commons/thumb/1/1a/Avery_Sample.jpg/330px-Avery_Sample.jpg");
        assert_eq!(crew.iter().map(|p| (p.name.as_str(), p.role.as_str(), p.photo.as_deref())).collect::<Vec<_>>(), [("Avery Sample", "Director", photo), ("Casey Mock", "Director", None), ("Dana Fake", "Producer", None)]);
        assert_eq!(facts_of(&d.extras), ["developer: Low Water", "publisher: Low Water", "platforms: PlayStation 5, Windows", "start: 2024-02-20", "players: 1–4"]);
    }

    #[test]
    fn a_search_answers_the_games_that_no_store_sells_any_more() {
        let rec = Recorded::new(&[
            ("https://www.wikidata.org/w/api.php?action=query&list=search&srlimit=20&sroffset=0&format=json&srsearch=the%20tide%20haswbstatement%3AP31%3DQ7889", 200, Some("wikidata-search-games-hand.json")),
            ("https://www.wikidata.org/w/api.php?action=wbgetentities&props=labels%7Cdescriptions%7Csitelinks&languages=en%7Cmul%7Cpt&sitefilter=enwiki&format=json&ids=Q9001%7CQ9002%7CQ9003", 200, Some("wikidata-games-hand.json")),
            (&format!("{PICTURES}any&redirects=1&format=json&formatversion=2&titles=The%20Tide%20%28video%20game%29"), 200, Some("wikipedia-pictures-hand.json")),
        ]);
        let (found, more) = search(&rec, None, Game, "the:tide", 1, false).unwrap();
        assert!(more);
        let got: Vec<_> = found.iter().map(|f| (f.code.as_str(), f.title.as_str(), f.year, f.creator.as_str(), f.thumb.as_deref())).collect();
        assert_eq!(got, [("Q9001", "The Tide", Some(2024), "Low Water", Some("https://upload.wikimedia.org/wikipedia/en/2/2e/The_Tide.jpg")), ("Q9002", "Tide 64", None, "", None)]);
        // Nothing to look for, or a type it does not answer: no call.
        assert_eq!(search(&Recorded::new(&[]), None, Game, " : ", 1, false).unwrap(), (vec![], false));
        assert_eq!(search(&Recorded::new(&[]), None, Manga, "tide", 1, false).unwrap(), (vec![], false));
        assert_eq!(details(&Recorded::new(&[]), None, Game, "Q1&x").unwrap_err(), NetError::Refused);
    }

    #[test]
    fn a_comic_is_found_by_its_name_and_a_maker_when_its_code_is_not_known() {
        const DATA: &str = "https://www.wikidata.org/w/api.php?action=";
        let rec = Recorded::new(&[
            (&format!("{SEARCH}P3589%3D9001"), 200, Some("wikidata-search-empty-hand.json")),
            (&format!("{DATA}query&list=search&srlimit=20&sroffset=0&format=json&srsearch=A%20Mar%C3%A9%20haswbstatement%3AP31%3DQ1004%7CP31%3DQ14406742%7CP31%3DQ725377%7CP31%3DQ3297186"), 200, Some("wikidata-search-comic-hand.json")),
            (&format!("{DATA}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9004%7CQ9005"), 200, Some("wikidata-comics-hand.json")),
            (&format!("{DATA}wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1%7CQ2%7CQ4"), 200, Some("wikidata-names-hand.json")),
            (&format!("{DATA}query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit=50&format=json&formatversion=2&titles=Q1%7CQ2%7CQ4"), 200, Some("wikidata-photos-hand.json")),
        ]);
        let asked = |who: &str| lookup(&rec, None, Comic, &[by("gcd", "9001"), by(TITLE, "A Maré"), by(CREATOR, who)].concat()).unwrap();
        let d = asked("No One, AVERY Sample").unwrap();
        assert_eq!((d.code.as_str(), d.creator.as_str()), ("Q9005", "Avery Sample"));
        // Its characters stand where the cast does.
        assert_eq!(d.extras.iter().find_map(|(_, e)| if let Extra::Cast(all) = e { Some(all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()) } else { None }), Some(vec!["Casey Mock", "The Keeper"]));
        assert_eq!(d.codes, [("comicvine".to_string(), "7001".to_string())], "its other code there is of a team");
        // The same name by someone else is another comic, and with no maker no one can tell.
        assert_eq!((asked("No One"), asked("")), (None, None));
    }

    #[test]
    fn an_album_of_another_year_is_another_album_and_an_audiobook_has_its_book_s_name_without_the_article() {
        const DATA: &str = "https://www.wikidata.org/w/api.php?action=";
        let (albums, books) = ("P31%3DQ482994%7CP31%3DQ208569%7CP31%3DQ209939%7CP31%3DQ222910%7CP31%3DQ169930", "P31%3DQ7725634%7CP31%3DQ47461344%7CP31%3DQ8261%7CP31%3DQ571");
        let rec = Recorded::new(&[
            (&format!("{DATA}query&list=search&srlimit=20&sroffset=0&format=json&srsearch=The%20Tide%20haswbstatement%3A{albums}"), 200, Some("wikidata-search-comic-hand.json")),
            (&format!("{DATA}query&list=search&srlimit=20&sroffset=0&format=json&srsearch=Tide%20haswbstatement%3A{books}"), 200, Some("wikidata-search-comic-hand.json")),
            (&format!("{DATA}wbgetentities&props=labels%7Csitelinks%7Cclaims&languages=en%7Cmul%7Cpt&sitefilter=enwiki%7Cptwiki&format=json&ids=Q9004%7CQ9005"), 200, Some("wikidata-namesakes-hand.json")),
            (&format!("{DATA}wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids=Q1"), 200, Some("wikidata-names-hand.json")),
            (&format!("{DATA}query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit=50&format=json&formatversion=2&titles=Q1"), 200, Some("wikidata-photos-hand.json")),
        ]);
        let album = |year: &str| lookup(&rec, None, MediaType::Music, &[by(TITLE, "The Tide"), by(CREATOR, "Avery Sample"), by(YEAR, year)].concat()).unwrap().map(|d| d.code);
        assert_eq!([album("1994"), album("2002"), album("1980")], [Some("Q9004".into()), Some("Q9005".into()), None]);
        let book = lookup(&rec, None, MediaType::Audiobook, &[by(TITLE, "Tide"), by(CREATOR, "Avery Sample"), by(YEAR, "2015")].concat()).unwrap().unwrap();
        assert_eq!((book.title.as_str(), book.year), ("The Tide", None));
        let Some((_, Extra::Crew(crew))) = book.extras.iter().find(|(_, e)| e.kind() == "crew") else { panic!("no crew") };
        assert_eq!(crew.iter().map(|p| p.role.as_str()).collect::<Vec<_>>(), ["Author"]);
        // A single comes with no name.
        assert_eq!(lookup(&Recorded::new(&[]), None, MediaType::Music, &[by(TITLE, ""), by(CREATOR, "Avery Sample")].concat()).unwrap(), None);
    }

    #[test]
    fn the_maker_is_only_the_name_in_the_sentence() {
        for (said, who) in [("2017 video game developed by Low Water and published by High Water", "Low Water"), ("game developed by Low Water for the Tide 64", "Low Water"), ("comic series by Avery Sample.", "Avery Sample"), ("1996 video game", ""), ("2010 film directed by Avery Sample", "Avery Sample"), ("1976 film by Avery Sample", "Avery Sample")] {
            assert_eq!(maker(said), who, "{said}");
        }
    }

    #[test]
    fn the_box_of_a_game_may_lie_down_and_the_poster_of_a_movie_may_not() {
        let rec = Recorded::new(&[(&format!("https://en{PAGE}Wide"), 200, Some("wikipedia-wide-hand.json"))]);
        let cover = |t| page(&rec, t, "en", "Wide").unwrap().1.is_some();
        assert_eq!([cover(Game), cover(BoardGame), cover(Movie)], [true, true, false]);
    }

    #[test]
    fn the_author_of_a_board_game_is_its_designer() {
        let entity = json!({ "claims": { "P50": [{ "rank": "normal", "mainsnak": { "datavalue": { "value": { "id": "Q1" } } } }], "P178": [{ "rank": "normal", "mainsnak": { "datavalue": { "value": { "id": "Q1" } } } }] } });
        let one = |head: &str| format!("https://www.wikidata.org/w/api.php?action={head}Q1");
        let rec = Recorded::new(&[
            (&one("wbgetentities&props=labels&languages=en%7Cmul%7Cpt&format=json&ids="), 200, Some("wikidata-names-hand.json")),
            (&one("query&prop=pageimages&piprop=thumbnail&pithumbsize=300&pilimit=50&format=json&formatversion=2&titles="), 200, Some("wikidata-photos-hand.json")),
        ]);
        let told = people(&rec, BoardGame, &entity).unwrap();
        assert!(matches!(&told.people[..], [Extra::Crew(all)] if all[0].role == "Designer"));
        assert_eq!((told.creator.as_str(), told.facts), ("Avery Sample", vec![]));
    }

    #[test]
    fn the_page_in_english_gives_what_the_other_lacks() {
        // Its picture is a logo that lies down.
        let d = lookup(&movie("wikipedia-pt-logo-hand.json"), None, Movie, &by("imdb", "tt9000001")).unwrap().unwrap();
        assert!(d.synopsis_pt && d.lead);
        assert_eq!(d.cover.as_deref(), Some("https://upload.wikimedia.org/wikipedia/en/2/2e/The_Tide.jpg"));
        assert_eq!(picture(&movie("wikipedia-pt-hand.json"), None, Movie, "tt9000001").unwrap().as_deref(), Some("https://upload.wikimedia.org/wikipedia/en/2/2e/The_Tide.jpg"));
    }

    #[test]
    fn a_manga_has_the_days_of_its_volumes_from_the_lists_of_both_languages() {
        let entity = json!({ "labels": { "en": { "value": "The Tide" } }, "sitelinks": { "ptwiki": { "title": "A Maré" }, "enwiki": { "title": "The Tide (manga)" } } });
        let asked = |lang: &str, titles: &str| format!("https://{lang}.wikipedia.org/w/api.php?action=query&prop=revisions&rvprop=content&rvslots=main&redirects=1&format=json&formatversion=2&titles={titles}");
        let rec = Recorded::new(&[
            (&asked("pt", "A%20Mar%C3%A9"), 200, Some("wikipedia-volumes-pt-hand.json")),
            // The page in English points to a list, which is made of two others.
            (&asked("en", "The%20Tide%20%28manga%29"), 200, Some("wikipedia-volumes-en-hand.json")),
            (&asked("en", "List%20of%20The%20Tide%20chapters"), 200, Some("wikipedia-volumes-list-hand.json")),
            (&asked("en", "List%20of%20The%20Tide%20chapters%20%281%29%7CList%20of%20The%20Tide%20chapters%20%282%29"), 200, Some("wikipedia-volumes-lists-hand.json")),
        ]);
        let got: Vec<_> = volumes_of(&rec, &entity).unwrap().into_iter().map(|v| (v.number, v.original.unwrap_or_default(), v.br.unwrap_or_default(), v.en.unwrap_or_default())).collect();
        let row = |n: u32, original: &str, br: &str, en: &str| (n, original.to_string(), br.to_string(), en.to_string());
        assert_eq!(got, [row(1, "2024-03-04", "2025-06-10", "2025-01-07"), row(2, "2024-09-04", "", "2025-07-01"), row(3, "2025-03-04", "", "")]);
    }

    #[test]
    fn a_work_without_the_code_or_that_wikidata_does_not_know_is_none() {
        let rec = Recorded::new(&[(&format!("{SEARCH}P648%3DOL1W"), 200, Some("wikidata-search-empty-hand.json"))]);
        assert_eq!(lookup(&rec, None, Book, &by("openlibrary", "OL1W")).unwrap(), None);
        assert_eq!(lookup(&rec, None, Book, &by("imdb", "tt1")).unwrap(), None);
        assert_eq!(lookup(&rec, None, Game, &by("imdb", "tt1")).unwrap(), None);
        assert_eq!(picture(&rec, None, Book, "OL1W").unwrap(), None);
        // Too busy is not the same as not known.
        let busy = Recorded::new(&[(&format!("{SEARCH}P648%3DOL1W"), 200, Some("wikidata-busy-hand.json"))]);
        assert_eq!(lookup(&busy, None, Book, &by("openlibrary", "OL1W")), Err(NetError::Busy));
        // Nor is a question that they refuse: the others are still answered.
        let refused = Recorded::new(&[(&format!("{SEARCH}P648%3DOL1W"), 200, Some("wikidata-refused-hand.json"))]);
        assert_eq!(lookup(&refused, None, Book, &by("openlibrary", "OL1W")), Err(NetError::Unreadable));
    }

    #[test]
    fn a_very_long_name_is_cut_at_a_word_to_the_length_they_take() {
        let words = ["wave"; 55].join("%20"); // with the class, 299 characters
        let rec = Recorded::new(&[(&format!("https://www.wikidata.org/w/api.php?action=query&list=search&srlimit=20&sroffset=0&format=json&srsearch={words}%20haswbstatement%3AP31%3DQ7889"), 200, Some("wikidata-search-empty-hand.json"))]);
        assert_eq!(search(&rec, None, Game, &"wave ".repeat(80), 1, false).unwrap(), (vec![], false));
    }

    #[test]
    fn the_section_that_presents_the_story_is_taken_and_never_the_one_that_tells_it() {
        let line = "A keeper finds a letter in her own hand, and each low tide brings one more of them. ";
        let page = |body: &str| format!("The Tide is a series.\n\n\n== Cast ==\nCasey Mock\n\n\n{body}\n\n\n== Reception ==\nIt did well.");
        let kept = line.repeat(3).trim().to_string();
        assert_eq!(told(&page(&format!("== Premise ==\n{kept}")), Movie).as_deref(), Some(kept.as_str()));
        assert_eq!(told(&page(&format!("== Overview ==\n\n\n=== Season 1 (2010) ===\n{kept}\n\n\n=== Season 2 ===\nShe leaves.")), MediaType::Series).as_deref(), Some(kept.as_str()));
        assert_eq!(told(&page(&format!("== Overview ==\n{kept}\nIn the second season she leaves.\nThen she returns.")), MediaType::Series).as_deref(), Some(kept.as_str()));
        for none in [format!("== Plot ==\n{kept}"), format!("== Enredo ==\n{kept}"), format!("== Premise ==\n{line}"), format!("== Premise ==\n{}", line.repeat(20)), format!("== Overview ==\n=== Cast ===\n{kept}"), String::new()] {
            assert_eq!(told(&page(&none), Movie), None, "{none}");
        }
        assert_eq!(lead(&page("")), "The Tide is a series.");
    }

    #[test]
    fn a_long_start_is_cut_at_a_paragraph() {
        let long = "x".repeat(ENOUGH);
        assert_eq!(lead(&format!("{long}\nSecond.")), long);
        assert_eq!(lead("One ().\n\n Two. "), "One.\nTwo.");
        assert_eq!(lead(""), "");
        assert_eq!(own_facts(Movie, &json!({})), None);
        let came = |time: &str, precision: u8| json!({ "rank": "normal", "mainsnak": { "datavalue": { "value": { "time": time, "precision": precision } } } });
        assert_eq!(own_facts(Game, &json!({ "claims": { "P577": [came("+1985-00-00T00:00:00Z", 9), came("+1990-10-26T00:00:00Z", 11)] } })), None, "the day is of a port");
    }
}
