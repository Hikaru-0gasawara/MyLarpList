//! Apple: albums, podcasts and audiobooks, no key. The synopsis of a podcast, and all its episodes, come from its own feed.
use chrono::{DateTime, Utc};
use serde_json::Value;

use super::order::empty;
use super::synopsis::{portuguese, tidy};
use super::text::{credits, encode, exact_first, facts, get_json, minutes, offset, plain, pretty, sounds, year_of, PAGE};
use super::xml::{self, Node};
use crate::found::{Details, Episode, Extra, Found, Release};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const ID: &str = "itunes";
const API: &str = "https://itunes.apple.com";
const CHARTS: &str = "https://rss.marketingtools.apple.com/api/v2";
/// A search gives no more than this, and has no pages: a further one is asked for with all before it.
const MOST: usize = 200;
/// Near here Apple stops counting the episodes of most podcasts.
const UNCOUNTED: usize = 2000;

/// An episode before it has a number: when it came out, and its title.
type Said = (Option<DateTime<Utc>>, String);

/// The store that is asked. The Brazilian one has the albums and the podcasts of the whole world, but no audiobooks: the American one has those, in Portuguese too.
fn store(t: MediaType) -> (&'static str, &'static str) {
    match t {
        MediaType::Music => ("music&entity=album", "country=BR&lang=en_us"),
        MediaType::Podcast => ("podcast", "country=BR&lang=en_us"),
        _ => ("audiobook", "country=US"),
    }
}

/// The square picture in this size: Apple gives the address of the small one, which ends in its size and kind, and makes any other.
fn picture(v: &Value, size: u32) -> Option<String> {
    let (picture, _) = v["artworkUrl100"].as_str().filter(|u| u.starts_with("https://"))?.split_once("/100x100bb.")?;
    Some(format!("{picture}/{size}x{size}bb.jpg"))
}

/// "Dune (Unabridged)" as its title, and which edition it is. The same for "Tide - EP", an album.
fn edition(name: &str) -> (&str, Option<&'static str>) {
    if let Some(found) = ["Single", "EP"].into_iter().find_map(|e| Some((name.strip_suffix(e)?.strip_suffix(" - ")?, Some(e)))) {
        return found;
    }
    ["Unabridged", "Abridged"].into_iter().find_map(|e| Some((name.strip_suffix(')')?.strip_suffix(e)?.strip_suffix(" (")?, Some(e)))).unwrap_or((name, None))
}

/// "A, B (translator) & C": who wrote an audiobook and who translated it. A name with only a comma, such as "Martin Luther King, Jr.", is one name.
fn makers(names: &str) -> Vec<(&'static str, &str)> {
    let several = names.contains(" & ") || names.contains("translator");
    let each = names.split(" & ").flat_map(|part| part.splitn(if several { usize::MAX } else { 1 }, ", "));
    each.map(|name| match name.strip_suffix("(translator)").or_else(|| name.strip_suffix("- translator")) {
        Some(name) => ("Translator", name.trim()),
        None => ("Author", name.trim()),
    })
    .collect()
}

fn creator(t: MediaType, names: &str) -> String {
    if t != MediaType::Audiobook {
        return names.to_string();
    }
    makers(names).into_iter().filter(|(role, _)| *role == "Author").map(|(_, name)| name).collect::<Vec<_>>().join(", ")
}

fn found(t: MediaType, code: String, name: &str, by: &Value) -> Found {
    // The date of a podcast is the one of its last episode.
    let year = by["releaseDate"].as_str().filter(|_| t != MediaType::Podcast).and_then(year_of);
    Found { source: ID.into(), code, media_type: t, title: edition(name).0.to_string(), year, creator: creator(t, by["artistName"].as_str().unwrap_or_default()), thumb: picture(by, 300), adult: false, anime_like: false, topics: vec![], on: None }
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (media, store) = store(t);
    let (from, to) = (offset(page, PAGE), offset(page, PAGE) + PAGE);
    if to > MOST {
        return Ok((vec![], false));
    }
    let reply = get_json(f, &format!("{API}/search?media={media}&term={}&limit={to}&{store}", encode(text)))?;
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    let all = hits.iter().filter_map(|r| Some(found(t, r["collectionId"].as_u64()?.to_string(), r["collectionName"].as_str()?, r)));
    Ok((exact_first(all.skip(from).take(PAGE).collect(), text), hits.len() >= to && to < MOST))
}

/// The podcasts of a search, each with the address of its feed. That address is only compared by who asks.
pub fn with_feeds(f: &dyn Fetch, title: &str) -> Result<Vec<(String, Found)>, NetError> {
    let (media, store) = store(MediaType::Podcast);
    let reply = get_json(f, &format!("{API}/search?media={media}&term={}&limit={PAGE}&{store}", encode(title)))?;
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    let one = |r: &Value| Some((r["feedUrl"].as_str().unwrap_or_default().to_string(), found(MediaType::Podcast, r["collectionId"].as_u64()?.to_string(), r["collectionName"].as_str()?, r)));
    Ok(hits.iter().filter_map(one).collect())
}

/// What is listened to the most now, at Apple: the albums and the podcasts in Brazil, the audiobooks in the United States.
pub fn popular(f: &dyn Fetch, _key: Option<&str>, t: MediaType, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let list = match t {
        MediaType::Music => "br/music/most-played/100/albums.json",
        MediaType::Podcast => "br/podcasts/top/100/podcasts.json",
        _ => "us/audio-books/top/100/audio-books.json",
    };
    let reply = get_json(f, &format!("{CHARTS}/{list}"))?;
    let hits = reply["feed"]["results"].as_array().ok_or(NetError::Unreadable)?;
    let from = offset(page, PAGE);
    let all = hits.iter().filter_map(|r| Some(found(t, r["id"].as_str()?.to_string(), r["name"].as_str()?, r)));
    Ok((all.skip(from).take(PAGE).collect(), hits.len() > from + PAGE))
}

/// The feed of a podcast.
fn channel(f: &dyn Fetch, show: &Value) -> Result<Node, NetError> {
    let url = show["feedUrl"].as_str().ok_or(NetError::Unreadable)?.replacen("http://", "https://", 1);
    xml::parse(&f.get(&url, &[])?.body)?.children.into_iter().find(|c| c.name == "channel").ok_or(NetError::Unreadable)
}

/// How many episodes there are, from a list of `told` and the count of Apple. None when no one knows: the numbers would move at each sync.
/// A list that stops at a round number, or far before Apple does, has only the newest ones; any other has them all, and Apple is up to three late. At a round number it may still be one late.
fn how_many(told: usize, counted: usize) -> Option<usize> {
    let all = counted <= told + if told.is_multiple_of(50) { 1 } else { 3 };
    Some(if all { told } else { counted }).filter(|n| all || *n < UNCOUNTED)
}

/// The episodes from the oldest to the newest, the newest being number `total`.
/// shortcut: an episode taken away moves the number of those after it, follow the numbers of the feed once most feeds have them.
fn numbered(mut list: Vec<Said>, total: usize) -> Vec<Episode> {
    // Everyone tells the newest first. One with no date stays beside the one before it.
    list.reverse();
    let mut last = None;
    let mut list: Vec<_> = list
        .into_iter()
        .map(|(out, title)| {
            last = out.or(last);
            (last, out, title)
        })
        .collect();
    list.sort_by_key(|(at, ..)| *at);
    let before = total.saturating_sub(list.len());
    list.into_iter().enumerate().map(|(i, (_, out, title))| Episode { season: 1, number: (before + i + 1) as u32, title, aired_on: out.map(|d| d.date_naive()), airs_at: None, rating: None }).collect()
}

/// "01:02:03", "62:03" or "3723", as the feeds write how long an episode is.
fn seconds(text: &str) -> Option<u32> {
    text.trim().split(':').try_fold(0u32, |sum, part| sum.checked_mul(60)?.checked_add(part.parse().ok()?)).filter(|s| *s > 0)
}

/// How many minutes an episode of the feed has, on average.
fn usual(feed: &Node) -> Option<u64> {
    let long: Vec<u64> = feed.all("item").filter_map(|i| seconds(i.text_of("itunes:duration")?)).map(u64::from).collect();
    (!long.is_empty()).then(|| (long.iter().sum::<u64>() / long.len() as u64 + 30) / 60)
}

fn podcast(f: &dyn Fetch, code: &str, reply: &Value) -> Option<Details> {
    let results = reply["results"].as_array()?;
    let show = results.iter().find(|r| r["kind"] == "podcast")?;
    let of_apple: Vec<Said> = results
        .iter()
        .filter(|r| r["kind"] == "podcast-episode")
        .filter_map(|r| Some((r["releaseDate"].as_str().and_then(|d| d.parse().ok()), r["trackName"].as_str()?.to_string())))
        .collect();
    let feed = channel(f, show);
    // It did not answer now: the few episodes Apple has would take the place of all the older ones, so none are told.
    let away = feed.as_ref().is_err_and(NetError::passes);
    // One that is gone, or cannot be read, costs only what it tells.
    let feed = feed.unwrap_or_default();
    let of_feed: Vec<Said> = feed
        .all("item")
        .filter_map(|i| Some((i.text_of("pubDate").and_then(|d| DateTime::parse_from_rfc2822(d).ok()).map(|d| d.to_utc()), plain(i.text_of("title")?))))
        .collect();
    let counted = show["trackCount"].as_u64().unwrap_or(0) as usize;
    let list = if of_feed.len() >= of_apple.len() { of_feed } else { of_apple };
    let total = how_many(list.len(), counted).filter(|n| *n > 0 && !(away && list.len() < counted));
    let episodes = total.map(|n| numbered(list, n)).unwrap_or_default();
    let day = |e: Option<&Episode>| e.and_then(|e| e.aired_on).map(|d| d.to_string());
    let ended = feed.text_of("itunes:complete").is_some_and(|c| c.eq_ignore_ascii_case("yes"));
    // The first one counts as the start only when nothing is before it.
    let start = day(episodes.first().filter(|e| e.number == 1));
    let facts = facts([
        ("format", feed.text_of("itunes:type").map(pretty)),
        ("start", start.clone()),
        ("end", day(episodes.last()).filter(|_| ended)),
        ("runtime", minutes(usual(&feed))),
        ("language", feed.text_of("language").map(str::to_lowercase)),
        ("age_rating", show["contentAdvisoryRating"].as_str().map(str::to_string)),
    ]);
    // A person with no role is a host, by the rules of the feeds.
    let hosts = credits(feed.all("podcast:person").filter(|p| p.attr("role").is_none_or(|r| r.eq_ignore_ascii_case("host"))).map(|p| ("Host", p.text.as_str())));
    let synopsis = tidy(&plain(feed.text_of("description").or_else(|| feed.text_of("itunes:summary")).unwrap_or_default()));
    Some(Details {
        title: show["collectionName"].as_str()?.to_string(),
        year: start.as_deref().and_then(year_of),
        creator: show["artistName"].as_str().unwrap_or_default().to_string(),
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: picture(show, 600),
        genres: show["genres"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|g| *g != "Podcasts").map(str::to_string).collect(),
        total: total.map(|n| n as u32),
        release: ended.then_some(Release::Ended),
        latest: total.map(|n| n.to_string()),
        latest_from: total.map(|_| ID.to_string()),
        extras: from_here([hosts, facts]),
        episodes: (!episodes.is_empty()).then(|| (ID.to_string(), episodes)),
        ..empty(ID, code, MediaType::Podcast)
    })
}

/// "℗ 1997 XL Recordings Ltd" as the name of the label, which may start with a number: "℗ 1988 4AD Ltd".
fn label(copyright: &str) -> Option<String> {
    let name = copyright.trim_start_matches(|c: char| !c.is_alphanumeric());
    let name = name.split_once(' ').filter(|(year, _)| year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())).map_or(name, |(_, name)| name);
    let name = [" under ", ", a division of ", ", distributed by "].iter().fold(name, |name, end| name.split(end).next().unwrap_or(name)).trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn album(code: &str, reply: &Value) -> Option<Details> {
    let results = reply["results"].as_array()?;
    let album = results.iter().find(|r| r["wrapperType"] == "collection")?;
    let (title, format) = edition(album["collectionName"].as_str()?);
    let tracks: Vec<&Value> = results.iter().filter(|r| r["kind"] == "song").collect();
    let counted = album["trackCount"].as_u64().unwrap_or(0) as usize;
    // One track with no length, or one that the store does not sell, and the whole is not known.
    let long: Option<u64> = tracks.iter().map(|r| r["trackTimeMillis"].as_u64()).sum::<Option<u64>>().filter(|_| !tracks.is_empty() && tracks.len() >= counted);
    let date = album["releaseDate"].as_str().and_then(|d| d.get(..10));
    let facts = facts([
        ("format", Some(format.unwrap_or("Album").to_string())),
        ("genres", sounds(album["primaryGenreName"].as_str().into_iter())),
        ("start", date.map(str::to_string)),
        ("label", album["copyright"].as_str().and_then(label)),
        ("runtime", minutes(long.map(|ms| (ms + 30_000) / 60_000))),
    ]);
    let episodes: Vec<Episode> = tracks
        .iter()
        .filter_map(|r| Some(Episode { season: r["discNumber"].as_u64()? as u32, number: r["trackNumber"].as_u64()? as u32, title: r["trackName"].as_str()?.to_string(), aired_on: None, airs_at: None, rating: None }))
        .collect();
    let artist = album["artistName"].as_str().unwrap_or_default();
    Some(Details {
        title: title.to_string(),
        year: date.and_then(year_of),
        creator: artist.to_string(),
        cover: picture(album, 600),
        genres: album["primaryGenreName"].as_str().map(str::to_string).into_iter().collect(),
        extras: from_here([credits([("Artist", artist)]), facts]),
        episodes: (!episodes.is_empty()).then(|| (ID.to_string(), episodes)),
        ..empty(ID, code, MediaType::Music)
    })
}

/// Apple says neither who reads an audiobook nor how long it is.
fn audiobook(code: &str, reply: &Value) -> Option<Details> {
    let book = reply["results"].as_array()?.iter().find(|r| r["wrapperType"] == "audiobook")?;
    let (title, edition) = edition(book["collectionName"].as_str()?);
    let names = book["artistName"].as_str().unwrap_or_default();
    let date = book["releaseDate"].as_str().and_then(|d| d.get(..10));
    let synopsis = tidy(&plain(book["description"].as_str().unwrap_or_default()));
    Some(Details {
        title: title.to_string(),
        year: date.and_then(year_of),
        creator: creator(MediaType::Audiobook, names),
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: picture(book, 600),
        genres: book["primaryGenreName"].as_str().map(str::to_string).into_iter().collect(),
        extras: from_here([credits(makers(names)), facts([("format", edition.map(str::to_string)), ("start", date.map(str::to_string))])]),
        ..empty(ID, code, MediaType::Audiobook)
    })
}

fn from_here(extras: [Option<Extra>; 2]) -> Vec<(String, Extra)> {
    extras.into_iter().flatten().map(|e| (ID.to_string(), e)).collect()
}

pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let parts = match t {
        MediaType::Music => "&entity=song&limit=200",
        MediaType::Podcast => "&entity=podcastEpisode&limit=200",
        _ => "",
    };
    let reply = get_json(f, &format!("{API}/lookup?id={}{parts}&{}", encode(code), store(t).1))?;
    if !reply["results"].is_array() {
        return Err(NetError::Unreadable);
    }
    let read = match t {
        MediaType::Music => album(code, &reply),
        MediaType::Podcast => podcast(f, code, &reply),
        _ => audiobook(code, &reply),
    };
    // A record with no title is one that Apple no longer has.
    Ok(read.unwrap_or_else(|| empty(ID, code, t)))
}

/// The small pictures of the works with these codes, up to 200 in one call.
pub fn pictures(f: &dyn Fetch, t: MediaType, codes: &[String]) -> Result<Vec<(String, String)>, NetError> {
    let reply = get_json(f, &format!("{API}/lookup?id={}&{}", codes.iter().map(|c| encode(c)).collect::<Vec<_>>().join(","), store(t).1))?;
    let all = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    Ok(all.iter().filter_map(|v| Some((v["collectionId"].as_i64()?.to_string(), picture(v, 300)?))).collect())
}

/// By its own code, when another Source gave it.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == ID) else { return Ok(None) };
    details(f, key, t, code).map(|d| Some(d).filter(|d| !d.title.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    use crate::found::facts_of;
    use crate::net::Recorded;
    use crate::works::MediaType::{Audiobook, Music, Podcast};

    const SHOW: &str = "https://itunes.apple.com/lookup?id=381816509&entity=podcastEpisode&limit=200&country=BR&lang=en_us";
    const FEED: &str = "https://feeds.megaphone.fm/JNPD6227286900";

    fn made(d: &Details) -> Vec<String> {
        d.extras.iter().filter_map(|(_, e)| if let Extra::Crew(c) = e { Some(c) } else { None }).flatten().map(|p| format!("{}: {}", p.name, p.role)).collect()
    }

    #[test]
    fn many_pictures_come_in_one_call() {
        let rec = Recorded::new(&[("https://itunes.apple.com/lookup?id=381816509,7&country=BR&lang=en_us", 200, Some("itunes-search-podcast.json"))]);
        let all = pictures(&rec, Podcast, &["381816509".into(), "7".into()]).unwrap();
        assert_eq!(all.len(), 3);
        assert!(all.iter().any(|(code, url)| code == "381816509" && url.ends_with("/300x300bb.jpg")));
    }

    #[test]
    fn a_search_reads_podcasts_and_audiobooks_each_from_its_store() {
        let rec = Recorded::new(&[
            ("https://itunes.apple.com/search?media=podcast&term=nerdcast&limit=50&country=BR&lang=en_us", 200, Some("itunes-search-podcast.json")),
            ("https://itunes.apple.com/search?media=audiobook&term=dom%20casmurro&limit=50&country=US", 200, Some("itunes-search-audiobook.json")),
        ]);
        let (found, more) = search(&rec, None, Podcast, "nerdcast", 1, false).unwrap();
        assert_eq!((found.len(), more), (3, false));
        assert_eq!((found[0].source.as_str(), found[0].code.as_str(), found[0].title.as_str(), found[0].creator.as_str(), found[0].year), ("itunes", "381816509", "NerdCast", "Jovem Nerd", None));
        assert!(found[0].thumb.as_deref().unwrap().ends_with("/300x300bb.jpg"));
        let (found, _) = search(&rec, None, Audiobook, "dom casmurro", 1, false).unwrap();
        assert_eq!((found[1].title.as_str(), found[1].creator.as_str(), found[1].year), ("Dom Casmurro", "Machado de Assis", Some(2023)));
        assert_eq!((found[2].title.as_str(), found[2].creator.as_str()), ("Quincas Borba: A Novel", "Machado de Assis"));
        // Apple gives no more than 200.
        assert_eq!(search(&rec, None, Podcast, "nerdcast", 5, false).unwrap(), (vec![], false));
    }

    #[test]
    fn an_album_brings_its_tracks_its_label_and_its_length() {
        let rec = Recorded::new(&[
            ("https://itunes.apple.com/search?media=music&entity=album&term=the%20tide&limit=50&country=BR&lang=en_us", 200, Some("itunes-search-album-hand.json")),
            ("https://itunes.apple.com/lookup?id=71&entity=song&limit=200&country=BR&lang=en_us", 200, Some("itunes-album-hand.json")),
            ("https://itunes.apple.com/lookup?id=72&entity=song&limit=200&country=BR&lang=en_us", 200, Some("itunes-search-album-hand.json")),
        ]);
        let (found, _) = search(&rec, None, Music, "the tide", 1, false).unwrap();
        assert_eq!(found.iter().map(|f| (f.code.as_str(), f.title.as_str(), f.creator.as_str(), f.year)).collect::<Vec<_>>(), [("71", "The Tide", "One & Two", Some(1997)), ("72", "The Tide Returns", "Three", Some(2021))]);
        let d = lookup(&rec, None, Music, &[("itunes".into(), "71".into())]).unwrap().unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.year, d.total, d.genres), ("The Tide", "One & Two", Some(1997), None, vec!["Alternative".to_string()]));
        assert_eq!(facts_of(&d.extras), ["format: Album", "genres: Alternative", "start: 1997-05-21", "label: Low Water Ltd", "runtime: 9 min"]);
        assert_eq!(d.episodes.unwrap().1.iter().map(|e| (e.season, e.number, e.title.as_str())).collect::<Vec<_>>(), [(1, 1, "Ebb"), (2, 1, "Flow")]);
        assert_eq!(["℗ 1988 4AD Ltd", "℗ 2020 88rising", "Low Water", "℗ 1988"].map(|c| label(c).unwrap_or_default()), ["4AD Ltd", "88rising", "Low Water", "1988"]);
        // One with no tracks in the store keeps the rest.
        let d = details(&rec, None, Music, "72").unwrap();
        assert_eq!((d.title.as_str(), facts_of(&d.extras), d.episodes), ("The Tide Returns", vec!["format: EP".to_string(), "genres: Dance".into(), "start: 2021-08-20".into(), "label: Example Records".into()], None));
    }

    #[test]
    fn a_podcast_brings_its_episodes_and_what_its_feed_tells() {
        let rec = Recorded::new(&[(SHOW, 200, Some("itunes-podcast.json")), (FEED, 200, Some("itunes-feed-hand.xml"))]);
        let d = lookup(&rec, None, Podcast, &[("itunes".into(), "381816509".into())]).unwrap().unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.year, d.total, d.latest.as_deref(), d.release), ("NerdCast", "Jovem Nerd", Some(2006), Some(4), Some("4"), None));
        assert_eq!((d.synopsis.as_str(), d.synopsis_pt), ("Uma conversa inventada para os testes, com piadas e uma pauta que não existe.", true));
        assert_eq!(d.genres, ["Comedy", "Society & Culture"]);
        assert!(d.cover.as_deref().unwrap().starts_with("https://is1-ssl.mzstatic.com/") && d.cover.as_deref().unwrap().ends_with("/600x600bb.jpg"));
        // 1:30:00, 45:00 and 3,600 seconds; the first one tells nothing.
        assert_eq!(facts_of(&d.extras), ["format: Episodic", "start: 2006-04-02", "runtime: 65 min", "language: pt-br", "age_rating: Clean"]);
        assert_eq!(made(&d), ["First Host: Host", "Second Host: Host"]);
        // Two of one day keep the order of their hours.
        let episodes: Vec<_> = d.episodes.unwrap().1.into_iter().map(|e| (e.number, e.title, e.aired_on.unwrap().to_string())).collect();
        assert_eq!(episodes[0], (1, "NerdCast 1".into(), "2006-04-02".into()));
        assert_eq!(episodes[2], (3, "NerdCast Empreendedor 96 - A Arte, Satisfação & Riscos de Criar Estampas!".into(), "2026-12-18".into()));
    }

    #[test]
    fn a_length_of_an_episode_is_read_in_the_ways_the_feeds_write_it() {
        assert_eq!(["01:02:03", "62:03", "3723", " 90 "].map(seconds), [Some(3723), Some(3723), Some(3723), Some(90)]);
        assert_eq!(["", "0", "00:00:00", "an hour", "1:x"].map(seconds), [None; 5]);
    }

    #[test]
    fn a_feed_that_is_gone_costs_only_what_it_tells_and_one_that_did_not_answer_tells_of_no_episode() {
        for (status, file) in [(404, Some("not-json-example.html")), (200, Some("not-json-example.html"))] {
            let d = details(&Recorded::new(&[(SHOW, 200, Some("itunes-podcast.json")), (FEED, status, file)]), None, Podcast, "381816509").unwrap();
            assert_eq!((d.title.as_str(), d.synopsis.as_str(), d.year, d.total), ("NerdCast", "", None, Some(7)));
            // The newest ones, with the numbers they have among all.
            assert_eq!(d.episodes.unwrap().1.iter().map(|e| e.number).collect::<Vec<_>>(), [5, 6, 7]);
        }
        // The three of Apple would take the place of all seven.
        let d = details(&Recorded::new(&[(SHOW, 200, Some("itunes-podcast.json")), (FEED, 500, None)]), None, Podcast, "381816509").unwrap();
        assert_eq!((d.title.as_str(), d.total, d.latest, d.episodes), ("NerdCast", None, None, None));
    }

    #[test]
    fn a_feed_that_keeps_only_the_newest_does_not_start_again_from_one() {
        assert_eq!([how_many(1000, 1011), how_many(1909, 1910), how_many(2561, 2001)], [Some(1011), Some(1909), Some(2561)]);
        assert_eq!(how_many(100, 2000), None, "Apple stops counting near 2000");
        assert_eq!([how_many(1899, 1900), how_many(1900, 1901), how_many(1901, 1902)], [Some(1899), Some(1900), Some(1901)], "the numbers stay");
        let said = |n: usize| vec![(None, String::new()); n];
        assert_eq!((numbered(said(1000), 1011)[0].number, numbered(said(1909), 1909)[0].number), (12, 1));
    }

    #[test]
    fn an_audiobook_tells_its_author_from_its_translators() {
        let url = |id: &str| format!("https://itunes.apple.com/lookup?id={id}&country=US");
        let rec = Recorded::new(&[(&url("1755177210"), 200, Some("itunes-audiobook.json")), (&url("1"), 200, Some("itunes-none.json")), (&url("2"), 200, Some("not-json-example.html"))]);
        let d = details(&rec, None, Audiobook, "1755177210").unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.year, d.total, d.synopsis_pt), ("Quincas Borba: A Novel", "Machado de Assis", Some(2024), None, false));
        assert_eq!(d.synopsis, "An invented text. A quiet man inherits a dog and a fortune.\n\nNobody told him which one is worth more & why.");
        assert_eq!(made(&d), ["Machado de Assis: Author", "Margaret Jull Costa: Translator", "Robin Patterson: Translator"]);
        assert_eq!(facts_of(&d.extras), ["format: Unabridged", "start: 2024-07-09"]);
        assert_eq!(makers("Martin Luther King, Jr."), [("Author", "Martin Luther King, Jr.")]);
        // One that Apple no longer has: no title, and nothing to fill a gap with.
        assert_eq!(details(&rec, None, Audiobook, "1").unwrap().title, "");
        assert_eq!(lookup(&rec, None, Audiobook, &[("itunes".into(), "1".into())]).unwrap(), None);
        assert_eq!(details(&rec, None, Audiobook, "2").unwrap_err(), NetError::Unreadable);
    }

    #[test]
    fn the_charts_give_what_is_listened_to_the_most() {
        let rec = Recorded::new(&[
            ("https://rss.marketingtools.apple.com/api/v2/br/podcasts/top/100/podcasts.json", 200, Some("itunes-popular-podcasts.json")),
            ("https://rss.marketingtools.apple.com/api/v2/us/audio-books/top/100/audio-books.json", 200, Some("itunes-popular-audiobooks.json")),
        ]);
        let (found, more) = popular(&rec, None, Podcast, 1, false).unwrap();
        assert_eq!((found[0].code.as_str(), found[0].title.as_str(), found[0].creator.as_str(), found.len(), more), ("1498261768", "Não Inviabilize", "Déia Freitas", 3, false));
        let (found, _) = popular(&rec, None, Audiobook, 1, false).unwrap();
        assert_eq!((found[0].title.as_str(), found[0].year), ("Dungeon Crawler Carl: Dungeon Crawler Carl, Book 1", Some(2026)));
        assert!(found[0].thumb.as_deref().unwrap().ends_with("/300x300bb.jpg"));
        assert!(popular(&rec, None, Audiobook, 2, false).unwrap().0.is_empty());
    }

    #[test]
    fn episodes_with_no_date_or_the_same_one_keep_the_order_of_the_feed() {
        let day = |d: u32| Some(Utc.with_ymd_and_hms(2026, 1, d, 0, 0, 0).unwrap());
        let order = |dates: [Option<DateTime<Utc>>; 3]| numbered(dates.into_iter().zip(["C", "B", "A"]).map(|(out, title)| (out, title.to_string())).collect(), 3).into_iter().map(|e| e.title).collect::<String>();
        for dates in [[day(3), day(2), day(1)], [None; 3], [day(1); 3], [None, day(2), day(1)], [day(3), None, day(1)]] {
            assert_eq!(order(dates), "ABC", "{dates:?}");
        }
    }
}
