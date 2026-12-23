//! MusicBrainz: albums, no key, with the covers of the Cover Art Archive and the lists of ListenBrainz.
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::dated::{Asking, Out};
use super::lists::{whole_day, Wanted};
use super::order::empty;
use super::text::{credits, encode, facts, get_json, minutes, offset, optional, post_json, rating, sounds, take, year_of, PAGE};
use crate::found::{Details, Episode, Extra, Found};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const ID: &str = "musicbrainz";
const API: &str = "https://musicbrainz.org/ws/2";
const COVERS: &str = "https://coverartarchive.org/release-group";
const LISTENS: &str = "https://api.listenbrainz.org/1";
/// ListenBrainz keeps only this many albums in the list of everyone.
const LISTED: usize = 1000;
/// Hundreds of works share a title, so the well known ones come first: those that came out many times, then albums before singles.
const KNOWN: &str = "releases:[5 TO *]^6 releases:[20 TO *]^6 releases:[50 TO *]^6 primarytype:(album OR ep)^3 status:official^2";
/// What is spoken is not an album here.
const SPOKEN: [&str; 3] = ["Audiobook", "Audio drama", "Interview"];
/// The jobs shown of the crew, in this order, each with the names MusicBrainz gives it.
const JOBS: [(&str, &[&str]); 4] = [("Producer", &["producer"]), ("Composer", &["composer"]), ("Writer", &["writer", "lyricist"]), ("Cover artist", &["design/illustration", "illustration"])];
/// The languages the words of a song may be in, as MusicBrainz writes them and as the screen names them.
/// shortcut: one that is not here is not said, add it when someone misses it.
const SUNG: [(&str, &str); 10] = [("eng", "en"), ("por", "pt"), ("spa", "es"), ("fra", "fr"), ("ita", "it"), ("deu", "de"), ("jpn", "ja"), ("kor", "ko"), ("rus", "ru"), ("zho", "zh")];

/// How many times a busy MusicBrainz is asked: on a bad day it says no to half of the calls, whoever makes them.
const TRIES: usize = 5;

/// One call. MusicBrainz is often too busy for a moment and says so with a 503: it is asked again a second later, when `Gate` lets it, as it asks for.
fn ask(f: &dyn Fetch, url: &str) -> Result<Value, NetError> {
    let mut reply = get_json(f, url);
    for _ in 1..TRIES {
        if !matches!(reply, Err(NetError::Status(503))) {
            break;
        }
        reply = get_json(f, url);
    }
    reply
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// Who signs the album, as on its cover: "Milton Nascimento & Lô Borges".
fn signed(credit: &Value) -> String {
    list(credit).iter().flat_map(|a| [&a["name"], &a["joinphrase"]]).filter_map(Value::as_str).collect()
}

/// "Album", or "Album, Live" for one with a second kind.
fn kinds(group: &Value) -> Vec<&str> {
    std::iter::once(&group["primary-type"]).chain(list(&group["secondary-types"])).filter_map(Value::as_str).collect()
}

/// An average out of 5, with how many gave one.
fn stars(rating: &Value) -> Option<(f64, u32)> {
    let votes = rating["votes-count"].as_u64().filter(|n| *n > 0)?;
    Some((rating["value"].as_f64()?, votes as u32))
}

fn found(t: MediaType, code: &str, title: &str, creator: String, date: &str) -> Found {
    Found { source: ID.into(), code: code.into(), media_type: t, title: title.into(), year: year_of(date), creator, thumb: Some(format!("{COVERS}/{code}/front-250")), adult: false, anime_like: false, topics: vec![], on: None }
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    // Small letters, since AND, OR and NOT are orders to their search, as these marks are.
    let words: String = text.to_lowercase().chars().flat_map(|c| r#"+-&|!(){}[]^"~*?:\/"#.contains(c).then_some('\\').into_iter().chain([c])).collect();
    let from = offset(page, PAGE);
    let reply = ask(f, &format!("{API}/release-group?fmt=json&limit={PAGE}&offset={from}&query={}", encode(&format!("+({words}) {KNOWN}"))))?;
    let groups = reply["release-groups"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["count"].as_u64().is_some_and(|n| ((from + PAGE) as u64) < n);
    let found = groups
        .iter()
        .filter(|g| g["primary-type"] != "Broadcast" && !kinds(g).iter().any(|k| SPOKEN.contains(k)))
        .filter_map(|g| Some(found(t, g["id"].as_str()?, g["title"].as_str()?, signed(&g["artist-credit"]), g["first-release-date"].as_str().unwrap_or_default())))
        .collect();
    Ok((found, more))
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    t == MediaType::Music && matches!(w, Wanted::New(_))
}

/// Every album and EP of the last month that MusicBrainz knows of: thousands, the same for everyone. Whose they are is looked up on this computer, so no name of an artist leaves it.
pub fn listed(f: &dyn Fetch, _key: Option<&str>, t: MediaType, w: &Wanted, _page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let Wanted::New(day) = w else { return Err(NetError::Refused) };
    let all = fresh(f, &format!("release_date={day}&days=30&sort=release_date&past=true&future=false"))?;
    let mut seen = HashSet::new();
    let out = all.iter().rev().filter(|r| !SPOKEN.contains(&second_kind(r))).filter_map(|r| album(r, t)).filter(|a| seen.insert(a.code.clone())).collect();
    Ok((out, false))
}

/// The releases of these days, of every kind.
fn fresh(f: &dyn Fetch, query: &str) -> Result<Vec<Value>, NetError> {
    let mut reply = get_json(f, &format!("{LISTENS}/explore/fresh-releases/?{query}"))?;
    take(&mut take(&mut reply, "payload"), "releases").as_array_mut().map(std::mem::take).ok_or(NetError::Unreadable)
}

fn second_kind(r: &Value) -> &str {
    r["release_group_secondary_type"].as_str().unwrap_or_default()
}

/// An album or an EP among them.
fn album(r: &Value, t: MediaType) -> Option<Found> {
    let code = r["release_group_mbid"].as_str().filter(|_| r["release_group_primary_type"] == "Album" || r["release_group_primary_type"] == "EP")?;
    let on = whole_day(&r["release_date"]);
    Some(Found { on, ..found(t, code, r["release_name"].as_str()?, r["artist_credit_name"].as_str()?.into(), r["release_date"].as_str().unwrap_or_default()) })
}

/// An album is well known when this many people on ListenBrainz listened to who made it.
const LISTENERS: u64 = 5000;
/// "Various Artists", who signs hundreds a month.
const VARIOUS: &str = "89ad4ac3-39f7-470e-963a-56509c546377";

/// The new albums and EPs of a month, those of the best known artists first. The others come too, marked: they are for who has the artist in the list, which is looked up on this computer.
pub fn month(f: &dyn Fetch, _key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let by = |r: &Value| -> Vec<String> { list(&r["artist_mbids"]).iter().filter_map(Value::as_str).filter(|id| *id != VARIOUS).map(str::to_string).collect() };
    // Another edition, a concert or a collection of an album is not a new one.
    let all: Vec<(Vec<String>, Found)> = fresh(f, &format!("release_date={first}&days={}&sort=release_date&past=false&future=true", (last - first).num_days()))?
        .iter()
        .filter(|r| second_kind(r).is_empty())
        .filter_map(|r| Some((by(r), album(r, t).filter(|a| a.on.is_some())?)))
        .collect();
    let mut artists: Vec<&String> = all.iter().flat_map(|(by, _)| by).collect();
    artists.sort_unstable();
    artists.dedup();
    let mut known: HashMap<String, u64> = HashMap::new();
    for some in artists.chunks(500) {
        let reply = post_json(f, &format!("{LISTENS}/popularity/artist"), &json!({ "artist_mbids": some }).to_string())?;
        known.extend(list(&reply).iter().filter_map(|a| Some((a["artist_mbid"].as_str()?.to_string(), a["total_user_count"].as_u64()?))));
    }
    let mut seen = HashSet::new();
    let mut out: Vec<(u64, Found)> = all.into_iter().filter(|(_, a)| seen.insert(a.code.clone())).map(|(by, a)| (by.iter().filter_map(|id| known.get(id)).max().copied().unwrap_or(0), a)).collect();
    out.sort_by_key(|(people, _)| Reverse(*people));
    Ok(out.into_iter().map(|(people, a)| Out { little_known: people < LISTENERS, ..Out::new(a, "work") }).collect())
}

/// The albums everyone on ListenBrainz listened to the most, of all time.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let from = offset(page, PAGE);
    let reply = get_json(f, &format!("{LISTENS}/stats/sitewide/release-groups?range=all_time&count={PAGE}&offset={from}"))?;
    let groups = reply["payload"]["release_groups"].as_array().ok_or(NetError::Unreadable)?;
    let ids: Vec<&str> = groups.iter().filter_map(|g| g["release_group_mbid"].as_str()).collect();
    // The list has neither the years nor the kinds. A second call that fails costs only them.
    let told = if ids.is_empty() { Value::Null } else { get_json(f, &format!("{LISTENS}/metadata/release_group/?release_group_mbids={}", encode(&ids.join(",")))).unwrap_or_default() };
    let found = groups
        .iter()
        .filter_map(|g| {
            let code = g["release_group_mbid"].as_str()?;
            let more = &told[code]["release_group"];
            (more["type"] != "Single").then(|| found(t, code, g["release_group_name"].as_str().unwrap_or_default(), g["artist_name"].as_str().unwrap_or_default().into(), more["date"].as_str().unwrap_or_default()))
        })
        .filter(|f| !f.title.is_empty())
        .collect();
    Ok((found, groups.len() == PAGE && from + PAGE < LISTED))
}

/// The release that tells the tracks: an official one with as many tracks as most of the others have, on the fewest discs, and of those the first that came out.
/// MusicBrainz names only 25 of them, the oldest, which are enough.
fn best(releases: &[Value]) -> Option<&str> {
    let tracks = |r: &Value| list(&r["media"]).iter().filter_map(|m| m["track-count"].as_u64()).sum::<u64>();
    let official = |r: &&Value| r["status"] == "Official";
    let any = !releases.iter().any(|r| official(&r));
    let pool: Vec<&Value> = releases.iter().filter(|r| any || official(r)).collect();
    // "~" comes after every digit: a date that is only a year comes after the whole ones of that year, and none comes last.
    let best = pool.iter().min_by_key(|r| (Reverse(pool.iter().filter(|o| tracks(o) == tracks(r)).count()), list(&r["media"]).len(), format!("{:~<10}", r["date"].as_str().unwrap_or_default())))?;
    best["id"].as_str()
}

/// The language of more than half of the songs: one in English makes no album English.
fn sung(songs: &[&str]) -> Option<&'static str> {
    SUNG.iter().find(|(theirs, _)| songs.iter().filter(|s| *s == theirs).count() * 2 > songs.len()).map(|(_, ours)| *ours)
}

/// Who made the album, those of the most tracks first: from what MusicBrainz ties to the release, to each recording and to the song it is of.
fn people(group: &Value, release: &Value, recordings: &[&Value]) -> Option<Extra> {
    let ties = |v: &'_ Value| -> Vec<(String, String)> { list(&v["relations"]).iter().filter_map(|r| Some((r["type"].as_str()?.to_string(), r["artist"]["name"].as_str()?.to_string()))).collect() };
    let songs = recordings.iter().flat_map(|r| list(&r["relations"])).map(|r| &r["work"]);
    let all: Vec<(String, String)> = std::iter::once(release).chain(recordings.iter().copied()).chain(songs).flat_map(ties).collect();
    let mut made: Vec<(&str, &str)> = list(&group["artist-credit"]).iter().filter_map(|a| Some(("Artist", a["name"].as_str()?))).collect();
    for (role, jobs) in JOBS {
        let mut names: Vec<(&str, usize)> = vec![];
        for (_, name) in all.iter().filter(|(job, _)| jobs.contains(&job.as_str())) {
            match names.iter_mut().find(|(n, _)| n == name) {
                Some((_, times)) => *times += 1,
                None => names.push((name, 1)),
            }
        }
        names.sort_by_key(|(_, times)| Reverse(*times));
        made.extend(names.into_iter().map(|(name, _)| (role, name)));
    }
    credits(made)
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let code = encode(code);
    let group = ask(f, &format!("{API}/release-group/{code}?fmt=json&inc=artist-credits+genres+ratings+releases+media"))?;
    let title = group["title"].as_str().ok_or(NetError::Unreadable)?;
    // The tracks, the label and the people.
    let release = match best(list(&group["releases"])) {
        Some(id) => optional(ask(f, &format!("{API}/release/{}?fmt=json&inc=recordings+labels+ratings+artist-rels+recording-level-rels+work-rels+work-level-rels", encode(id))))?,
        None => Value::Null,
    };
    // Another release may have the cover that this one lacks. Said here, so that an album with none can get it from another Source.
    let covered = release["cover-art-archive"]["front"] == true || !matches!(f.get(&format!("{COVERS}/{code}"), &[]), Err(NetError::Status(404)));
    let tracks: Vec<(u32, &Value)> = list(&release["media"]).iter().flat_map(|m| list(&m["tracks"]).iter().map(|track| (m["position"].as_u64().unwrap_or(1) as u32, track))).collect();
    let recordings: Vec<&Value> = tracks.iter().map(|(_, track)| &track["recording"]).collect();
    // One track with no length, and the whole is not known.
    let long: Option<u64> = tracks.iter().map(|(_, track)| track["length"].as_u64()).sum();
    let songs: Vec<&str> = recordings.iter().flat_map(|r| list(&r["relations"])).filter_map(|r| r["work"]["language"].as_str()).collect();
    let mut labels: Vec<&str> = vec![];
    for name in list(&release["label-info"]).iter().filter_map(|l| l["label"]["name"].as_str()).filter(|n| *n != "[no label]") {
        if !labels.contains(&name) {
            labels.push(name);
        }
    }
    let mut genres: Vec<&Value> = list(&group["genres"]).iter().collect();
    genres.sort_by_key(|g| Reverse(g["count"].as_u64()));
    let date = group["first-release-date"].as_str().filter(|d| !d.is_empty());
    let filled = |s: String| (!s.is_empty()).then_some(s);
    let facts = facts([
        ("format", filled(kinds(&group).join(", "))),
        ("genres", sounds(genres.iter().filter_map(|g| g["name"].as_str()))),
        ("start", date.map(str::to_string)),
        ("label", filled(labels.join(", "))),
        ("runtime", minutes(long.map(|ms| (ms + 30_000) / 60_000))),
        ("language", sung(&songs).map(str::to_string)),
    ]);
    let episodes: Vec<Episode> = tracks
        .iter()
        .filter_map(|(disc, track)| {
            Some(Episode { season: *disc, number: track["position"].as_u64()? as u32, title: track["title"].as_str()?.to_string(), aired_on: None, airs_at: None, rating: stars(&track["recording"]["rating"]).map(|(v, _)| v * 2.0) })
        })
        .collect();
    Ok(Details {
        title: title.to_string(),
        year: date.and_then(year_of),
        creator: signed(&group["artist-credit"]),
        cover: covered.then(|| format!("{COVERS}/{code}/front-500")),
        genres: genres.iter().filter_map(|g| g["name"].as_str()).take(10).map(str::to_string).collect(),
        ratings: stars(&group["rating"]).map(|(v, votes)| rating(ID, v, 5, Some(votes), None)).into_iter().collect(),
        extras: [people(&group, &release, &recordings), facts].into_iter().flatten().map(|e| (ID.to_string(), e)).collect(),
        episodes: (!episodes.is_empty()).then(|| (ID.to_string(), episodes)),
        ..empty(ID, &code, t)
    })
}

/// By its own code, when another Source gave it.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == ID) else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::{Recorded, Reply};
    use crate::works::MediaType::Music;
    use std::sync::Mutex;

    const OK_COMPUTER: &str = "b1392450-e666-3926-a536-22c65f834433";
    const BARE: &str = "00000000-0000-4000-8000-000000000010";

    fn searched(words: &str, from: u32) -> String {
        format!("{API}/release-group?fmt=json&limit=50&offset={from}&query={}", encode(&format!("+({words}) {KNOWN}")))
    }

    fn group(code: &str) -> String {
        format!("{API}/release-group/{code}?fmt=json&inc=artist-credits+genres+ratings+releases+media")
    }

    fn release(id: &str) -> String {
        format!("{API}/release/{id}?fmt=json&inc=recordings+labels+ratings+artist-rels+recording-level-rels+work-rels+work-level-rels")
    }

    fn made(d: &Details) -> Vec<String> {
        d.extras.iter().filter_map(|(_, e)| if let Extra::Crew(c) = e { Some(c) } else { None }).flatten().map(|p| format!("{}: {}", p.name, p.role)).collect()
    }

    #[test]
    fn a_search_reads_the_albums_and_leaves_out_what_is_spoken_or_broadcast() {
        let rec = Recorded::new(&[(&searched("dark side", 0), 200, Some("musicbrainz-search-dark-side.json")), (&searched(r"ac\/dc not \(live\)", 50), 200, Some("musicbrainz-search-dark-side.json"))]);
        let (found, more) = search(&rec, None, Music, "Dark Side", 1, false).unwrap();
        assert_eq!((found.len(), more), (4, true));
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.title.as_str(), f.creator.as_str(), f.year, f.media_type), ("musicbrainz", "The Dark Side of the Moon", "Pink Floyd", Some(1973), Music));
        assert_eq!(f.thumb, Some(format!("https://coverartarchive.org/release-group/{}/front-250", f.code)));
        assert_eq!(found[3].creator, "The Flaming Lips & Stardeath and White Dwarfs with Henry Rollins & Peaches");
        // What their search reads as an order goes as a word.
        assert!(search(&rec, None, Music, "AC/DC NOT (live)", 2, false).is_ok());
    }

    #[test]
    fn an_album_brings_its_tracks_people_label_and_scores() {
        // The official release with as many tracks as most, on one disc, that came out first.
        let rec = Recorded::new(&[(&group(OK_COMPUTER), 200, Some("musicbrainz-group-ok-computer.json")), (&release("1834eae1-741b-3c03-9ca5-0df3decb43ea"), 200, Some("musicbrainz-release-ok-computer.json"))]);
        let d = lookup(&rec, None, Music, &[("title".into(), "x".into()), ("musicbrainz".into(), OK_COMPUTER.into())]).unwrap().unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.year, d.total), ("OK Computer", "Radiohead", Some(1997), None));
        assert_eq!(d.cover, Some(format!("https://coverartarchive.org/release-group/{OK_COMPUTER}/front-500")));
        assert_eq!(d.genres[..3], ["alternative rock", "art rock", "electronic"]);
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].value, d.ratings[0].out_of, d.ratings[0].votes), ("musicbrainz", 4.55, 5, Some(90)));
        assert_eq!(facts_of(&d.extras), ["format: Album", "genres: Alternative rock, art rock, electronic, experimental", "start: 1997-05-21", "label: EMI", "runtime: 16 min", "language: en"]);
        assert_eq!(made(&d)[..2], ["Radiohead: Artist, Producer", "Nigel Godrich: Producer"]);
        assert!(made(&d).contains(&"Thom Yorke: Writer".to_string()) && made(&d).last().unwrap() == "Stanley Donwood: Cover artist");
        let (source, tracks) = d.episodes.unwrap();
        assert_eq!((source.as_str(), tracks.len()), ("musicbrainz", 3));
        assert_eq!((tracks[1].season, tracks[1].number, tracks[1].title.as_str(), tracks[1].rating), (1, 2, "Paranoid Android", Some(8.7)));
    }

    #[test]
    fn what_an_album_lacks_is_left_out_and_a_missing_cover_is_not_promised() {
        let bare = "00000000-0000-4000-8000-000000000011";
        let covers = format!("{COVERS}/{BARE}");
        let rec = Recorded::new(&[(&group(BARE), 200, Some("musicbrainz-group-bare-hand.json")), (&release(bare), 200, Some("musicbrainz-release-bare-hand.json")), (&covers, 404, Some("not-json-example.html"))]);
        let d = details(&rec, None, Music, BARE).unwrap();
        assert_eq!((d.creator.as_str(), d.year, &d.cover), ("One & Two", None, &None));
        assert!(d.ratings.is_empty() && d.genres.is_empty() && facts_of(&d.extras).is_empty(), "one track has no length, so the whole is not known");
        assert_eq!(d.episodes.unwrap().1.iter().map(|e| (e.season, e.number)).collect::<Vec<_>>(), [(1, 1), (1, 2), (2, 1)]);
        // The release is gone: the album comes without its tracks, and the cover is still looked for.
        let rec = Recorded::new(&[(&group(BARE), 200, Some("musicbrainz-group-bare-hand.json")), (&release(bare), 404, Some("not-json-example.html")), (&covers, 200, None)]);
        let d = details(&rec, None, Music, BARE).unwrap();
        assert_eq!((d.title.as_str(), d.cover.is_some(), &d.episodes), ("Bare Example", true, &None));
    }

    #[test]
    fn the_most_listened_albums_get_their_years_and_lose_the_singles() {
        let list = |from: u32| format!("https://api.listenbrainz.org/1/stats/sitewide/release-groups?range=all_time&count=50&offset={from}");
        let ids = [OK_COMPUTER, "1b022e01-4da6-387b-8658-8678046e4cef", "09474d62-17dd-3a4f-98fb-04c65f38a479", "00000000-0000-4000-8000-000000000020"].join("%2C");
        let years = format!("https://api.listenbrainz.org/1/metadata/release_group/?release_group_mbids={ids}");
        let get = |status, file| popular(&Recorded::new(&[(&list(50), 200, Some("musicbrainz-popular.json")), (&years, status, file)]), None, Music, 2, false).unwrap();
        let (found, more) = get(200, Some("musicbrainz-popular-years.json"));
        assert_eq!(found.iter().map(|f| (f.title.as_str(), f.creator.as_str(), f.year)).collect::<Vec<_>>()[..2], [("OK Computer", "Radiohead", Some(1997)), ("Nevermind", "Nirvana", Some(1991))]);
        assert_eq!((found.len(), more), (3, false));
        let (found, _) = get(500, None);
        assert_eq!((found.len(), found[0].year), (4, None));
    }

    /// Too busy until the last try, then an answer.
    struct Busy(Mutex<u32>);
    impl Fetch for Busy {
        fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<Reply, NetError> {
            let mut calls = self.0.lock().unwrap();
            *calls += 1;
            if (*calls as usize) < TRIES { Err(NetError::Status(503)) } else { Ok(Reply { status: 200, body: br#"{"count":0,"release-groups":[]}"#.to_vec() }) }
        }
        fn post_json(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            unreachable!()
        }
    }

    #[test]
    fn a_busy_site_is_asked_again() {
        let busy = Busy(Mutex::new(0));
        assert_eq!(search(&busy, None, Music, "x", 1, false).unwrap(), (vec![], false));
        assert_eq!(*busy.0.lock().unwrap() as usize, TRIES);
        let rec = Recorded::new(&[(&searched("x", 0), 503, Some("not-json-example.html")), (&searched("y", 0), 200, Some("not-json-example.html"))]);
        assert_eq!(search(&rec, None, Music, "x", 1, false).unwrap_err(), NetError::Status(503));
        assert_eq!(search(&rec, None, Music, "y", 1, false).unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn an_album_has_the_language_of_most_of_its_songs() {
        assert_eq!([sung(&["por", "por", "eng"]), sung(&["eng", "por"]), sung(&["isl", "isl", "por"]), sung(&[])], [Some("pt"), None, None, None]);
    }

    #[test]
    fn the_new_albums_are_those_of_the_month_without_singles_the_newest_first() {
        let url = format!("{LISTENS}/explore/fresh-releases/?release_date=2026-12-22&days=30&sort=release_date&past=true&future=false");
        let rec = Recorded::new(&[(&url, 200, Some("musicbrainz-fresh.json"))]);
        let (found, more) = listed(&rec, None, Music, &Wanted::New("2026-12-22".parse().unwrap()), 1, false).unwrap();
        let rows: Vec<_> = found.iter().map(|f| (f.title.as_str(), f.creator.as_str(), f.year, f.on.as_deref())).collect();
        assert_eq!((&rows[..], more), (&[("Déjà Entendu", "1911ATNL", Some(2026), Some("2026-12-02")), ("2026-11-21: Blue Cross Arena, Rochester, NY", "Goose", Some(2026), Some("2026-11-22")), ("Life on Earth", "1911ATNL", Some(2026), Some("2026-11-22"))][..], false));
        assert!(!gives(Music, &Wanted::Best));
    }

    #[test]
    fn the_albums_of_a_month_come_by_how_known_the_artist_is() {
        use crate::sources::dated::{asking, told, Span};
        let fresh = format!("{LISTENS}/explore/fresh-releases/?release_date=2027-01-01&days=30&sort=release_date&past=false&future=true");
        let people = format!(r#"POST {LISTENS}/popularity/artist {{"artist_mbids":["1f43d76f-8edf-44f6-aaf1-b65f05ad9402","6a93afbb-257f-4166-b389-9f2a1e5c5df8"]}}"#);
        let rec = Recorded::new(&[(&fresh, 200, Some("musicbrainz-month.json")), (&people, 200, Some("musicbrainz-listeners.json"))]);
        let all = month(&rec, None, Music, &asking(Span::month("2027-01-01".parse().unwrap()))).unwrap();
        // Neither a single nor a concert.
        assert_eq!(told(&all), [("The Teardrop Throbs", "work", None, Some("2027-01-22")), ("All the King's Men", "work", None, Some("2027-01-22"))]);
        assert!(!all[1].little_known);
    }
}
