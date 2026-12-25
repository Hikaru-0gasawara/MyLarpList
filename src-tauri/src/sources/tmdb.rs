//! TMDB: movies and series, with the person's key.
use std::collections::HashSet;

use chrono::{Days, NaiveDate};
use serde_json::Value;

use super::dated::{Asking, Out};
use super::lists::{is_number, topics, whole_day, word, Wanted};
use super::order::empty;
use super::synopsis::better;
use super::text::{crew, encode, facts, get_json_with, minutes, rating, year_of, youtube};
use crate::found::{Details, Extra, Found, Offer, OfferKind, Person, Release, Trailer, Watch, PEOPLE_MAX};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

pub const API: &str = "https://api.themoviedb.org/3";

/// A v3 key is 32 hex digits and goes in the address as `api_key`; a v4 token goes in the Bearer header.
pub fn tmdb_auth(key: &str) -> (Option<(String, String)>, Vec<(String, String)>) {
    if key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
        (Some(("api_key".into(), key.into())), vec![])
    } else {
        (None, vec![("Authorization".into(), format!("Bearer {key}"))])
    }
}

fn kind(t: MediaType) -> &'static str {
    if t == MediaType::Movie { "movie" } else { "tv" }
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v[key].as_str().filter(|s| !s.is_empty())
}

fn get(f: &dyn Fetch, key: Option<&str>, path_and_query: &str) -> Result<Value, NetError> {
    let (param, headers) = tmdb_auth(key.ok_or(NetError::Refused)?);
    let mut url = format!("{API}/{path_and_query}");
    if let Some((n, v)) = param {
        url.push_str(&format!("{}{n}={}", if url.contains('?') { '&' } else { '?' }, encode(&v)));
    }
    let headers: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    get_json_with(f, &url, &headers)
}

/// The image at `v[key]`, a path like "/a.jpg", in `size`.
fn image(v: &Value, key: &str, size: &str) -> Option<String> {
    str_at(v, key).map(|p| format!("https://image.tmdb.org/t/p/{size}{p}"))
}

/// The items of an array; anything else has none.
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The path and query of a work's details, every part of the work's page included.
pub(crate) fn details_path(kind: &str, id: &str) -> String {
    format!("{kind}/{id}?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US")
}

pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    found_in(&get(f, key, &format!("search/{}?query={}&include_adult={adult}&language=en-US&page={page}", kind(t), encode(text)))?, t, page, adult)
}

/// The works most looked at now, best known first.
pub fn popular(f: &dyn Fetch, key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let (found, more) = found_in(&get(f, key, &format!("{}/popular?language=en-US&page={page}", kind(t)))?, t, page, adult)?;
    // TMDB counts more pages than it gives: it refuses every one after the 500th.
    Ok((found, more && page < 500))
}

/// The numbers of its genres. One of a series may stand for two topics.
const MOVIE_GENRES: [(&str, u64); 17] = [
    ("Action", 28), ("Adventure", 12), ("Comedy", 35), ("Crime", 80), ("Documentary", 99), ("Drama", 18), ("Family", 10751), ("Fantasy", 14), ("History", 36),
    ("Horror", 27), ("Music", 10402), ("Mystery", 9648), ("Romance", 10749), ("Sci-fi", 878), ("Thriller", 53), ("War", 10752), ("Western", 37),
];
const TV_GENRES: [(&str, u64); 13] = [
    ("Action", 10759), ("Adventure", 10759), ("Comedy", 35), ("Crime", 80), ("Documentary", 99), ("Drama", 18), ("Family", 10751), ("Mystery", 9648),
    ("Sci-fi", 10765), ("Fantasy", 10765), ("War", 10768), ("Politics", 10768), ("Western", 37),
];

fn genres(t: MediaType) -> &'static [(&'static str, u64)] {
    if t == MediaType::Movie { &MOVIE_GENRES } else { &TV_GENRES }
}

/// The address of a list, up to its page.
fn path(t: MediaType, w: &Wanted) -> Option<String> {
    if !matches!(t, MediaType::Movie | MediaType::Series) {
        return None;
    }
    let (k, movie) = (kind(t), t == MediaType::Movie);
    let best_known = |only: String| format!("discover/{k}?sort_by=popularity.desc&{only}&");
    Some(match w {
        Wanted::Best => format!("{k}/top_rated?"),
        Wanted::Topic(topic) => best_known(format!("vote_count.gte=50&with_genres={}", word(genres(t), topic)?)),
        Wanted::Like(code) => format!("{k}/{}/recommendations?", code.strip_prefix(k)?.strip_prefix('/').filter(|id| is_number(id))?),
        Wanted::New(_) => if movie { "movie/now_playing?" } else { "tv/on_the_air?" }.to_string(),
        Wanted::Soon(day) => best_known(format!("{}.gte={}", if movie { "primary_release_date" } else { "first_air_date" }, *day + Days::new(1))),
        Wanted::Chapters => return None,
    })
}

pub fn gives(t: MediaType, w: &Wanted) -> bool {
    path(t, w).is_some()
}

pub fn listed(f: &dyn Fetch, key: Option<&str>, t: MediaType, w: &Wanted, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let path = path(t, w).ok_or(NetError::Refused)?;
    let (found, more) = found_in(&get(f, key, &format!("{path}language=en-US&page={page}"))?, t, page, adult)?;
    Ok((found, more && page < 500))
}

/// The movies that come to the theaters of the country in this month, and those that come to theaters for the first time, abroad; or the series that start in it. The most looked at first.
pub fn month(f: &dyn Fetch, key: Option<&str>, t: MediaType, a: &Asking) -> Result<Vec<Out>, NetError> {
    let (first, last) = a.span.days(a.today);
    let between = |date: &str| format!("{date}.gte={first}&{date}.lte={last}");
    let lists = if t == MediaType::Movie {
        // 3 and 2 are the theaters, everywhere or in a few cities.
        const THEATERS: &str = "with_release_type=3%7C2";
        vec![("work", format!("region={}&{}&{THEATERS}", encode(a.country), between("release_date"))), ("abroad", format!("{}&{THEATERS}", between("primary_release_date")))]
    } else {
        vec![("work", between("first_air_date"))]
    };
    let mut out: Vec<Out> = vec![];
    for (kind, only) in lists {
        for page in 1..=2 {
            let reply = get(f, key, &format!("discover/{}?sort_by=popularity.desc&{only}&language=en-US&page={page}", self::kind(t)))?;
            let (found, more) = found_in(&reply, t, page, a.adult)?;
            let original = |code: &str| list(&reply["results"]).iter().find(|h| code.strip_prefix("movie/") == Some(&h["id"].to_string())).and_then(|h| str_at(h, "original_title")).map(str::to_owned);
            // A film of which only the year is known is often written as of its first day.
            let real = |f: &Found| f.on.as_ref().is_some_and(|on| kind != "abroad" || !on.ends_with("-01-01"));
            for f in found.into_iter().filter(real) {
                if !out.iter().any(|o| o.found.code == f.code) {
                    out.push(Out { original: original(&f.code), ..Out::new(f, kind) });
                }
            }
            if !more {
                break;
            }
        }
    }
    Ok(out)
}

/// The works of a reply to `search`, `popular` or `listed`, and whether there is another page.
fn found_in(reply: &Value, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let k = kind(t);
    let hits = reply["results"].as_array().ok_or(NetError::Unreadable)?;
    let more = reply["total_pages"].as_u64().is_some_and(|n| n > page.into());
    let found = hits
        .iter()
        .filter_map(|h| {
            let (title, date) = if k == "movie" { ("title", "release_date") } else { ("name", "first_air_date") };
            // `include_adult=false` is only a request: the reply is filtered here too.
            (adult || h["adult"] != true).then_some(())?;
            Some(Found {
                source: "tmdb".into(),
                code: format!("{k}/{}", h["id"].as_u64()?),
                media_type: t,
                title: str_at(h, title)?.to_string(),
                year: str_at(h, date).and_then(year_of),
                creator: String::new(),
                thumb: image(h, "poster_path", "w185"),
                adult: h["adult"] == true,
                anime_like: h["original_language"] == "ja" && h["genre_ids"].as_array().is_some_and(|g| g.iter().any(|x| x == 16)),
                topics: topics(genres(t), |id| list(&h["genre_ids"]).iter().any(|g| *g == id)),
                on: whole_day(&h[date]),
            })
        })
        .take(20)
        .collect();
    Ok((found, more))
}

/// Episodes of the seasons before the last aired one, plus its episode number. Season 0 (specials) never counts.
fn aired_episodes(d: &Value) -> Option<String> {
    let (season, episode) = (d["last_episode_to_air"]["season_number"].as_u64().filter(|s| *s >= 1)?, d["last_episode_to_air"]["episode_number"].as_u64()?);
    let before: u64 = d["seasons"].as_array()?.iter().filter(|s| s["season_number"].as_u64().is_some_and(|n| n >= 1 && n < season)).filter_map(|s| s["episode_count"].as_u64()).sum();
    Some((before + episode).to_string())
}

/// The offers of one country, by kind in the order Stream, Free, Rent, Buy, then by `display_priority`; a name once per kind.
fn offers(country: &Value) -> Vec<Offer> {
    let kinds = [(OfferKind::Stream, &["flatrate"][..]), (OfferKind::Free, &["free", "ads"]), (OfferKind::Rent, &["rent"]), (OfferKind::Buy, &["buy"])];
    let mut out = vec![];
    for (kind, lists) in kinds {
        let mut all: Vec<&Value> = lists.iter().flat_map(|l| list(&country[*l])).collect();
        all.sort_by_key(|o| o["display_priority"].as_u64().unwrap_or(u64::MAX));
        let mut seen = HashSet::new();
        for o in all {
            let Some(name) = str_at(o, "provider_name").filter(|n| seen.insert(*n)) else { continue };
            out.push(Offer { kind: kind.clone(), name: name.to_string(), logo: image(o, "logo_path", "w92") });
        }
    }
    out
}

/// The sections of the work's page: the cast, the crew, where to watch in each country, the trailer and the facts. One with nothing in it is left out.
fn extras(d: &Value, movie: bool) -> Vec<(String, Extra)> {
    let mut people: Vec<&Value> = list(&d["credits"]["cast"]).iter().collect();
    people.sort_by_key(|p| p["order"].as_u64().unwrap_or(u64::MAX));
    let cast: Vec<Person> = people
        .into_iter()
        .filter_map(|p| Some(Person { name: str_at(p, "name")?.to_string(), role: p["character"].as_str().unwrap_or_default().to_string(), photo: image(p, "profile_path", "w185") }))
        .take(PEOPLE_MAX)
        .collect();
    // The creators of a series stand apart from its crew in the reply.
    let creators = list(&d["created_by"]).iter().map(|p| ("Creator", p));
    let jobs = list(&d["credits"]["crew"]).iter().map(|p| (p["job"].as_str().unwrap_or_default(), p));
    let made: Vec<_> = creators.chain(jobs).filter_map(|(job, p)| Some((job, str_at(p, "name")?, image(p, "profile_path", "w185")))).collect();
    let watch: Vec<Watch> = d["watch/providers"]["results"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(country, c)| Watch { country: country.clone(), offers: offers(c) })
        .filter(|w| !w.offers.is_empty())
        .collect();
    // Official ones first; the sort keeps the reply's order otherwise.
    let mut videos: Vec<&Value> = list(&d["videos"]["results"]).iter().filter(|v| v["site"] == "YouTube" && v["type"] == "Trailer").collect();
    videos.sort_by_key(|v| v["official"] != true);
    let trailer = videos.into_iter().find_map(|v| Some(Trailer { url: youtube(v["key"].as_str()?)?, name: v["name"].as_str().unwrap_or_default().to_string() }));
    let text = |key: &str| str_at(d, key).map(str::to_string);
    let pairs = if movie {
        let studios: Vec<&str> = list(&d["production_companies"]).iter().filter_map(|c| str_at(c, "name")).take(2).collect();
        vec![("runtime", minutes(d["runtime"].as_u64())), ("language", text("original_language")), ("studio", Some(studios.join(", ")).filter(|s| !s.is_empty())), ("start", text("release_date"))]
    } else {
        let ended = matches!(str_at(d, "status"), Some("Ended" | "Canceled"));
        vec![
            ("format", text("type")),
            ("network", list(&d["networks"]).iter().find_map(|n| str_at(n, "name")).map(str::to_string)),
            ("runtime", minutes(list(&d["episode_run_time"]).first().and_then(Value::as_u64))),
            ("language", text("original_language")),
            ("start", text("first_air_date")),
            ("end", text("last_air_date").filter(|_| ended)),
        ]
    };
    [(!cast.is_empty()).then_some(Extra::Cast(cast)), crew(&made), (!watch.is_empty()).then_some(Extra::Watch(watch)), trailer.map(Extra::Trailer), facts(pairs)]
        .into_iter()
        .flatten()
        .map(|e| ("tmdb".to_string(), e))
        .collect()
}

pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let k = kind(t);
    let id = code.rsplit('/').next().unwrap_or(code);
    let d = get(f, key, &details_path(k, &encode(id)))?;
    if !d.is_object() {
        return Err(NetError::Unreadable);
    }
    let (title, original, date) = if k == "movie" { ("title", "original_title", "release_date") } else { ("name", "original_name", "first_air_date") };
    let pt = d["translations"]["translations"]
        .as_array()
        .and_then(|l| l.iter().find(|x| x["iso_639_1"] == "pt" && x["iso_3166_1"] == "BR"))
        .and_then(|x| str_at(&x["data"], "overview"));
    let texts = [str_at(&d, "overview"), pt].map(|s| s.unwrap_or_default().trim().to_string());
    let synopsis_pt = better((&texts[0], false), (&texts[1], true));
    let [en, pt] = texts;
    let (synopsis, other) = if synopsis_pt { (pt, en) } else { (en, pt) };
    let names = |list: &Value, only_directors: bool| -> Vec<String> {
        list.as_array()
            .map(|l| l.iter().filter(|p| !only_directors || p["job"] == "Director").filter_map(|p| str_at(p, "name").map(str::to_string)).collect())
            .unwrap_or_default()
    };
    let creators = if k == "movie" { names(&d["credits"]["crew"], true) } else { names(&d["created_by"], false) };
    let imdb = str_at(&d["external_ids"], "imdb_id").or_else(|| str_at(&d, "imdb_id"));
    let votes = d["vote_count"].as_u64().unwrap_or(0);
    let status = str_at(&d, "status");
    let (release, latest) = if k == "movie" {
        let release = status.map(|s| if matches!(s, "Released" | "Canceled") { Release::Ended } else { Release::Upcoming });
        (release, None)
    } else {
        let last = &d["last_episode_to_air"];
        let release = match status {
            Some("Returning Series") => Some(Release::Running),
            Some("Ended" | "Canceled") => Some(Release::Ended),
            Some("Planned" | "In Production" | "Pilot") if last.is_object() => Some(Release::Running),
            Some("Planned" | "In Production" | "Pilot") => Some(Release::Upcoming),
            _ => None,
        };
        (release, aired_episodes(&d))
    };
    Ok(Details {
        source: "tmdb".into(),
        code: code.to_string(),
        media_type: t,
        title: str_at(&d, title).unwrap_or_default().to_string(),
        original_title: str_at(&d, original).map(str::to_string),
        year: str_at(&d, date).and_then(year_of),
        creator: creators.join(", "),
        synopsis,
        synopsis_pt,
        older: vec![other],
        article: None,
        lead: false,
        cover: image(&d, "poster_path", "w500"),
        genres: d["genres"].as_array().map(|g| g.iter().filter_map(|x| str_at(x, "name").map(str::to_string)).collect()).unwrap_or_default(),
        total: if k == "tv" { d["number_of_episodes"].as_u64().filter(|n| *n > 0).map(|n| n as u32) } else { None },
        volumes: None,
        latest_from: latest.as_ref().map(|_| "tmdb".to_string()),
        release,
        latest,
        codes: imdb.map(|i| ("imdb".to_string(), i.to_string())).into_iter().collect(),
        ratings: d["vote_average"].as_f64().filter(|_| votes > 0).map(|v| rating("tmdb", v, 10, Some(votes as u32), None)).into_iter().collect(),
        extras: extras(&d, k == "movie"),
        episodes: None,
    })
}

/// One page of the works of `kind` ("movie" or "tv") changed from `from` to `to` (14 days at most): their codes and how many pages there are.
pub fn changes(f: &dyn Fetch, key: Option<&str>, kind: &str, from: NaiveDate, to: NaiveDate, page: u32) -> Result<(HashSet<String>, u32), NetError> {
    let reply = get(f, key, &format!("{}/changes?start_date={from}&end_date={to}&page={page}", encode(kind)))?;
    let (results, pages) = (reply["results"].as_array().ok_or(NetError::Unreadable)?, reply["total_pages"].as_u64().ok_or(NetError::Unreadable)?);
    Ok((results.iter().filter_map(|r| r["id"].as_u64()).map(|id| format!("{kind}/{id}")).collect(), pages.min(u32::MAX.into()) as u32))
}

/// What TMDB adds to an anime, by the code there that another Source gave. There the seasons are one series, so its dates, counts and score are not taken.
fn anime(f: &dyn Fetch, key: Option<&str>, code: &str) -> Result<Details, NetError> {
    let d = details(f, key, if code.starts_with("movie/") { MediaType::Movie } else { MediaType::Series }, code)?;
    let extras = d.extras.into_iter().filter(|(_, e)| !matches!(e, Extra::Facts(_))).collect();
    Ok(Details { synopsis: d.synopsis, synopsis_pt: d.synopsis_pt, older: d.older, cover: d.cover, extras, ..empty("tmdb", code, MediaType::Anime) })
}

/// By the `imdb` code: the first match of the type, read again with `details`. An anime goes by the code of TMDB itself.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    if t == MediaType::Anime {
        return codes.iter().find(|(s, _)| s == "tmdb").map(|(_, code)| anime(f, key, code)).transpose();
    }
    let Some((_, imdb)) = codes.iter().find(|(s, _)| s == "imdb") else { return Ok(None) };
    let k = kind(t);
    let reply = get(f, key, &format!("find/{}?external_source=imdb_id", encode(imdb)))?;
    let list = if k == "movie" { "movie_results" } else { "tv_results" };
    match reply[list].as_array().and_then(|l| l.first()).and_then(|h| h["id"].as_u64()) {
        Some(id) => details(f, key, t, &format!("{k}/{id}")).map(Some),
        None => Ok(None),
    }
}

/// The small poster of the work with this `imdb` code, in one call.
pub fn picture(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Option<String>, NetError> {
    let reply = get(f, key, &format!("find/{}?external_source=imdb_id", encode(code)))?;
    let list = if kind(t) == "movie" { "movie_results" } else { "tv_results" };
    Ok(image(&reply[list][0], "poster_path", "w185"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::OfferKind::{Buy, Free, Rent, Stream};
    use crate::found::{facts_of, Fact};
    use crate::net::{Recorded, Reply};
    use crate::works::MediaType::{Movie, Series};
    use serde_json::json;
    use std::sync::Mutex;

    const V3: &str = "0123456789abcdef0123456789abcdef";
    const V4: &str = "eyJ.test-token.not-real";

    fn rec_search_movie() -> Recorded {
        Recorded::new(&[(&format!("{API}/search/movie?query=matrix&include_adult=false&language=en-US&page=1&api_key="), 200, Some("tmdb-search-movie.json"))])
    }

    /// Remembers the address and headers of every GET.
    struct Spy(Recorded, Mutex<Vec<(String, Vec<(String, String)>)>>);
    impl Fetch for Spy {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
            self.1.lock().unwrap().push((url.to_string(), headers.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()));
            self.0.get(url, headers)
        }
        fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError> {
            self.0.post_json(url, headers, body)
        }
    }

    /// The works of the first page.
    fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError> {
        super::search(f, key, t, text, 1, adult).map(|(found, _)| found)
    }

    #[test]
    fn tmdb_uses_a_v3_key_in_the_address_and_a_v4_token_in_a_header() {
        assert_eq!(tmdb_auth(V3), (Some(("api_key".to_string(), V3.to_string())), vec![]));
        assert_eq!(tmdb_auth(V4), (None, vec![("Authorization".to_string(), format!("Bearer {V4}"))]));
        let spy = Spy(rec_search_movie(), Mutex::new(vec![]));
        search(&spy, Some(V3), Movie, "matrix", false).unwrap();
        let spy4 = Spy(Recorded::new(&[(&format!("{API}/search/movie?query=matrix&include_adult=false&language=en-US&page=1"), 200, Some("tmdb-search-movie.json"))]), Mutex::new(vec![]));
        search(&spy4, Some(V4), Movie, "matrix", false).unwrap();
        let (url, headers) = spy.1.lock().unwrap()[0].clone();
        assert!(url.ends_with(&format!("&api_key={V3}")) && headers.is_empty());
        let (url, headers) = spy4.1.lock().unwrap()[0].clone();
        assert!(!url.contains("api_key") && headers == vec![("Authorization".to_string(), format!("Bearer {V4}"))]);
    }

    #[test]
    fn tmdb_marks_japanese_animation_as_anime_like() {
        let found = search(&rec_search_movie(), Some(V3), Movie, "matrix", false).unwrap();
        assert_eq!(found.len(), 2, "the adult result is hidden");
        let m = &found[0];
        assert_eq!((m.code.as_str(), m.title.as_str(), m.year, m.anime_like, m.adult), ("movie/603", "The Matrix", Some(1999), false, false));
        assert_eq!(m.thumb.as_deref(), Some("https://image.tmdb.org/t/p/w185/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg"));
        assert!(found[1].anime_like && found[1].year == Some(2001));
    }

    #[test]
    fn an_anime_gets_its_people_from_tmdb_and_nothing_of_the_whole_series() {
        let rec = Recorded::new(&[(&format!("{API}/{}&api_key=", details_path("movie", "603")), 200, Some("tmdb-movie-details.json"))]);
        let codes = [("tmdb".to_string(), "movie/603".to_string())];
        let d = lookup(&rec, Some(V3), MediaType::Anime, &codes).unwrap().unwrap();
        assert_eq!((d.media_type, d.total, d.year, d.ratings.len(), d.codes.len()), (MediaType::Anime, None, None, 0, 0));
        assert_eq!(d.extras.iter().map(|(_, e)| e.kind()).collect::<Vec<_>>(), ["cast", "crew", "watch", "trailer"]);
        assert_eq!(lookup(&rec, Some(V3), MediaType::Anime, &[("imdb".into(), "tt1".into())]).unwrap(), None);
    }

    #[test]
    fn tmdb_shows_adult_results_only_when_asked() {
        let rec = Recorded::new(&[(&format!("{API}/search/movie?query=matrix&include_adult=true&language=en-US&page=1&api_key="), 200, Some("tmdb-search-movie.json"))]);
        let found = search(&rec, Some(V3), Movie, "matrix", true).unwrap();
        assert_eq!(found.len(), 3);
        assert!(found[2].adult && found[2].year.is_none() && found[2].thumb.is_none());
    }

    #[test]
    fn tmdb_popular_reads_movies_and_series_as_a_search_does() {
        let rec = Recorded::new(&[
            (&format!("{API}/movie/popular?language=en-US&page=1&api_key="), 200, Some("tmdb-search-movie.json")),
            (&format!("{API}/tv/popular?language=en-US&page=1&api_key="), 200, Some("tmdb-search-tv.json")),
        ]);
        let popular = |t, adult| super::popular(&rec, Some(V3), t, 1, adult).unwrap().0;
        assert_eq!(popular(Movie, false), search(&rec_search_movie(), Some(V3), Movie, "matrix", false).unwrap());
        assert_eq!(popular(Movie, true).len(), 3, "adult works only when asked");
        assert_eq!(popular(Series, false).iter().map(|f| (f.code.as_str(), f.year)).collect::<Vec<_>>(), [("tv/1396", Some(2008))]);
    }

    #[test]
    fn tmdb_popular_stops_at_the_last_page_tmdb_gives() {
        // The reply counts 40,000 pages.
        let more = |page: u32| popular(&Recorded::new(&[(&format!("{API}/movie/popular?language=en-US&page={page}&api_key="), 200, Some("popular-more-hand.json"))]), Some(V3), Movie, page, false).unwrap().1;
        assert_eq!([more(1), more(499), more(500)], [true, true, false]);
    }

    #[test]
    fn a_v4_token_never_appears_in_what_tmdb_returns() {
        let rec = Recorded::new(&[
            (&format!("{API}/search/movie?query=matrix&include_adult=true&language=en-US&page=1"), 200, Some("tmdb-search-movie.json")),
            (&format!("{API}/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US"), 200, Some("tmdb-movie-details.json")),
            (&format!("{API}/movie/1?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US"), 500, None),
        ]);
        let token = "v4-secret-token-not-hex";
        let all = serde_json::to_string(&(search(&rec, Some(token), Movie, "matrix", true).unwrap(), details(&rec, Some(token), Movie, "movie/603").unwrap())).unwrap();
        assert!(!all.contains(token) && !all.contains("Bearer"));
        let e = details(&rec, Some(token), Movie, "movie/1").unwrap_err();
        assert!(!e.to_string().contains(token) && !format!("{e:?}").contains(token));
    }

    #[test]
    fn tmdb_details_prefer_the_portuguese_synopsis_when_there_is_one() {
        let rec = Recorded::new(&[
            (&format!("{API}/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key="), 200, Some("tmdb-movie-details.json")),
            (&format!("{API}/tv/1396?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key="), 200, Some("tmdb-tv-details.json")),
        ]);
        let m = details(&rec, Some(V3), Movie, "movie/603").unwrap();
        assert_eq!((m.synopsis.as_str(), m.synopsis_pt), ("Um hacker descobre a verdade sobre a realidade.", true));
        assert_eq!((m.creator.as_str(), m.total, m.year), ("Lana Wachowski, Lilly Wachowski", None, Some(1999)));
        assert_eq!(m.codes, vec![("imdb".to_string(), "tt0133093".to_string())]);
        assert_eq!(m.cover.as_deref(), Some("https://image.tmdb.org/t/p/w500/f89U3ADr1oiB1s9GkdPOEpXUk5H.jpg"));
        assert_eq!((m.ratings[0].origin.as_str(), m.ratings[0].shown.as_str(), m.ratings[0].votes), ("tmdb", "8.2/10", Some(25000)));
        // An empty Portuguese overview falls back to English; no votes, no rating.
        let s = details(&rec, Some(V3), Series, "tv/1396").unwrap();
        assert_eq!((s.synopsis.as_str(), s.synopsis_pt, s.creator.as_str(), s.total), ("A teacher turns to crime.", false, "Vince Gilligan", Some(62)));
        assert!(s.ratings.is_empty());
    }

    #[test]
    fn tmdb_tv_reads_the_status_and_sums_aired_episodes() {
        let q = "?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
        let rec = Recorded::new(&[
            (&format!("{API}/tv/1396{q}"), 200, Some("tmdb-tv-details.json")),
            (&format!("{API}/tv/9201{q}"), 200, Some("tmdb-tv-returning.json")),
            (&format!("{API}/tv/9202{q}"), 200, Some("tmdb-tv-planned.json")),
            (&format!("{API}/tv/9203{q}"), 200, Some("tmdb-tv-in-production-aired.json")),
            (&format!("{API}/tv/9204{q}"), 200, Some("tmdb-tv-canceled.json")),
        ]);
        let read = |id: &str| details(&rec, Some(V3), Series, &format!("tv/{id}")).unwrap();
        // Season 0 (9 specials) never counts: 7 + 13 + 13 + 13 + 16.
        let ended = read("1396");
        assert_eq!((ended.release, ended.latest.as_deref(), ended.latest_from.as_deref()), (Some(Release::Ended), Some("62"), Some("tmdb")));
        // Season 1 has 10 episodes, then 3 of season 2.
        let running = read("9201");
        assert_eq!((running.release, running.latest.as_deref()), (Some(Release::Running), Some("13")));
        let planned = read("9202");
        assert_eq!((planned.release, planned.latest, planned.latest_from), (Some(Release::Upcoming), None, None));
        assert_eq!((read("9203").release, read("9203").latest.as_deref()), (Some(Release::Running), Some("1")));
        assert_eq!((read("9204").release, read("9204").latest.as_deref()), (Some(Release::Ended), Some("4")));
    }

    #[test]
    fn tmdb_tv_leaves_odd_replies_empty_instead_of_guessing() {
        let q = "?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
        let rec = Recorded::new(&[
            (&format!("{API}/tv/9205{q}"), 200, Some("tmdb-tv-season-gap.json")),
            (&format!("{API}/tv/9206{q}"), 200, Some("tmdb-tv-special-last.json")),
            (&format!("{API}/tv/9207{q}"), 200, Some("tmdb-tv-pilot.json")),
            (&format!("{API}/tv/9208{q}"), 200, Some("tmdb-tv-in-production.json")),
            (&format!("{API}/tv/9209{q}"), 200, Some("tmdb-tv-unknown-status.json")),
        ]);
        let read = |id: &str| details(&rec, Some(V3), Series, &format!("tv/{id}")).unwrap();
        // Season 2 has no entry, so only season 1 (5) and the 2 of season 3 count.
        assert_eq!(read("9205").latest.as_deref(), Some("7"));
        // A special as the last episode gives no count at all.
        let special = read("9206");
        assert_eq!((special.release, special.latest, special.latest_from), (Some(Release::Running), None, None));
        for id in ["9207", "9208"] {
            let d = read(id);
            assert_eq!((d.release, d.latest), (Some(Release::Upcoming), None), "{id}");
        }
        let unknown = read("9209");
        assert_eq!((unknown.release, unknown.latest.as_deref()), (None, Some("1")));
    }

    #[test]
    fn tmdb_movie_reads_released_as_ended_and_the_rest_as_upcoming() {
        let q = "?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
        let rec = Recorded::new(&[
            (&format!("{API}/movie/603{q}"), 200, Some("tmdb-movie-details.json")),
            (&format!("{API}/movie/9301{q}"), 200, Some("tmdb-movie-planned.json")),
            (&format!("{API}/movie/9302{q}"), 200, Some("tmdb-movie-canceled.json")),
        ]);
        let read = |id: &str| details(&rec, Some(V3), Movie, &format!("movie/{id}")).unwrap();
        assert_eq!(read("603").release, Some(Release::Ended));
        assert_eq!(read("9301").release, Some(Release::Upcoming));
        assert_eq!(read("9302").release, Some(Release::Ended));
        assert_eq!((read("603").latest, read("603").latest_from), (None, None));
    }

    #[test]
    fn tmdb_lookup_finds_a_series_by_imdb_code() {
        let rec = Recorded::new(&[
            (&format!("{API}/find/tt0903747?external_source=imdb_id&api_key="), 200, Some("tmdb-find-tv.json")),
            (&format!("{API}/tv/1396?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key="), 200, Some("tmdb-tv-details.json")),
        ]);
        let d = lookup(&rec, Some(V3), Series, &[("imdb".into(), "tt0903747".into())]).unwrap().unwrap();
        assert_eq!((d.code.as_str(), d.title.as_str()), ("tv/1396", "Breaking Bad"));
        // As a movie the find has no match; with no imdb code there is nothing to ask.
        assert!(lookup(&rec, Some(V3), Movie, &[("imdb".into(), "tt0903747".into())]).unwrap().is_none());
        assert!(lookup(&rec, Some(V3), Series, &[]).unwrap().is_none());
    }

    #[test]
    fn tmdb_movie_reads_cast_crew_watch_trailer_and_facts() {
        let rec = Recorded::new(&[(&format!("{API}/movie/603?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key="), 200, Some("tmdb-movie-details.json"))]);
        let m = details(&rec, Some(V3), Movie, "movie/603").unwrap();
        assert!(m.extras.iter().all(|(s, _)| s == "tmdb"));
        let section = |kind: &str| m.extras.iter().find(|(_, e)| e.kind() == kind).map(|(_, e)| e.clone());
        // Out of `order` in the reply.
        let Some(Extra::Cast(cast)) = section("cast") else { panic!("no cast") };
        assert_eq!(cast.len(), 14);
        assert_eq!((cast[0].name.as_str(), cast[0].role.as_str(), cast[0].photo.as_deref()), ("Bruno Sample", "The Hacker", Some("https://image.tmdb.org/t/p/w185/bruno.jpg")));
        assert_eq!(cast[11].name, "Leo Mock");
        assert_eq!(cast.iter().find(|p| p.name == "Elisa Nophoto").unwrap().photo, None);
        // The two directors, then the producer between them.
        let person = |name: &str, role: &str| Person { name: name.into(), role: role.into(), photo: None };
        assert_eq!(section("crew"), Some(Extra::Crew(vec![person("Lana Wachowski", "Director"), person("Lilly Wachowski", "Director"), person("Joel Silver", "Producer")])));
        // By kind, then by `display_priority`; the same name in `free` and `ads` is one offer.
        let Some(Extra::Watch(watch)) = section("watch") else { panic!("no watch") };
        let br = watch.iter().find(|w| w.country == "BR").unwrap();
        assert_eq!(br.offers.iter().map(|o| o.kind.clone()).collect::<Vec<_>>(), [Stream, Stream, Free, Rent, Buy]);
        assert_eq!(br.offers.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Stream One", "Stream Two", "Free With Ads", "Rent Store", "Rent Store"]);
        assert_eq!(br.offers[0].logo.as_deref(), Some("https://image.tmdb.org/t/p/w92/streamone.jpg"));
        let us = watch.iter().find(|w| w.country == "US").unwrap();
        assert_eq!(us.offers.iter().map(|o| (o.kind.clone(), o.name.as_str())).collect::<Vec<_>>(), [(Stream, "US Stream"), (Free, "US Free")]);
        // Not the Vimeo one, the teaser or the unofficial one listed before it.
        assert_eq!(section("trailer"), Some(Extra::Trailer(Trailer { url: youtube("OfficialT_1").unwrap(), name: "Official Trailer".into() })));
        assert_eq!(facts_of(&m.extras), ["runtime: 117 min", "language: en", "studio: Example Pictures, Sample Studios", "start: 1999-03-30"]);
    }

    #[test]
    fn tmdb_crew_comes_by_job_with_each_person_once_and_the_creators_of_a_series_first() {
        let reply = json!({
            "created_by": [{ "name": "Ana Creator", "profile_path": "/ana.jpg" }],
            "credits": { "crew": [
                { "job": "Production Design", "name": "Davi Sets" },
                { "job": "Executive Producer", "name": "Ana Creator" },
                { "job": "Story", "name": "Bruno Both" },
                { "job": "Original Music Composer", "name": "Carla Score", "profile_path": "/carla.jpg" },
                { "job": "Screenplay", "name": "Bruno Both", "profile_path": "/bruno.jpg" },
                { "job": "Director of Photography", "name": "Elisa Light" },
                { "job": "Director", "name": "Bruno Both" },
                { "job": "Director", "name": "" }
            ] }
        });
        let Some((source, Extra::Crew(crew))) = extras(&reply, false).into_iter().next() else { panic!("no crew") };
        assert_eq!(source, "tmdb");
        let photo = |file: &str| format!("https://image.tmdb.org/t/p/w185/{file}");
        assert_eq!(
            crew.iter().map(|p| (p.name.as_str(), p.role.as_str(), p.photo.clone())).collect::<Vec<_>>(),
            [
                ("Ana Creator", "Creator", Some(photo("ana.jpg"))),
                ("Bruno Both", "Director, Writer", Some(photo("bruno.jpg"))),
                ("Carla Score", "Composer", Some(photo("carla.jpg"))),
                ("Elisa Light", "Cinematographer", None),
                ("Davi Sets", "Production designer", None),
            ]
        );
    }

    #[test]
    fn tmdb_keeps_the_first_twenty_of_a_longer_cast_by_their_order() {
        let cast: Vec<Value> = (0..25).rev().map(|i| json!({ "name": format!("Person {i}"), "order": i })).collect();
        let Some((_, Extra::Cast(cast))) = extras(&json!({ "credits": { "cast": cast } }), true).into_iter().next() else { panic!("no cast") };
        assert_eq!((cast.len(), cast[0].name.as_str(), cast[19].name.as_str()), (PEOPLE_MAX, "Person 0", "Person 19"));
    }

    #[test]
    fn tmdb_tv_reads_network_runtime_and_end_only_when_it_ended() {
        let q = "?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key=";
        let rec = Recorded::new(&[
            (&format!("{API}/tv/1396{q}"), 200, Some("tmdb-tv-details.json")),
            (&format!("{API}/tv/9203{q}"), 200, Some("tmdb-tv-in-production-aired.json")),
            (&format!("{API}/tv/9204{q}"), 200, Some("tmdb-tv-canceled.json")),
        ]);
        let facts = |id: &str| facts_of(&details(&rec, Some(V3), Series, &format!("tv/{id}")).unwrap().extras);
        assert_eq!(facts("1396"), ["format: Scripted", "network: Example Channel", "runtime: 47 min", "language: en", "start: 2008-01-20", "end: 2013-09-29"]);
        // Still in production: the day of its last episode is not an end.
        assert_eq!(facts("9203"), ["start: 2008-01-20"]);
        assert_eq!(facts("9204"), ["start: 2008-01-20", "end: 2008-02-10"]);
    }

    #[test]
    fn a_reply_without_the_new_parts_gives_no_sections() {
        let rec = Recorded::new(&[(&format!("{API}/tv/9201?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US&api_key="), 200, Some("tmdb-tv-returning.json"))]);
        let d = details(&rec, Some(V3), Series, "tv/9201").unwrap();
        // No cast, no where to watch, no trailer: only its creator and the fact its first air date gives.
        let creator = Person { name: "Vince Gilligan".into(), role: "Creator".into(), photo: None };
        assert_eq!(d.extras, [("tmdb".to_string(), Extra::Crew(vec![creator])), ("tmdb".to_string(), Extra::Facts(vec![Fact { key: "start".into(), value: "2008-01-20".into() }]))]);
    }

    #[test]
    fn the_lists_of_tmdb_have_their_own_addresses_and_say_topics_and_the_day_out() {
        let day = "2026-12-22".parse().unwrap();
        let address = |path: &str| format!("{API}/{path}language=en-US&page=1&api_key=");
        let lists = [
            (Movie, Wanted::Best, "movie/top_rated?"),
            (Series, Wanted::Best, "tv/top_rated?"),
            (Movie, Wanted::Topic("Sci-fi".into()), "discover/movie?sort_by=popularity.desc&vote_count.gte=50&with_genres=878&"),
            (Series, Wanted::Topic("Sci-fi".into()), "discover/tv?sort_by=popularity.desc&vote_count.gte=50&with_genres=10765&"),
            (Movie, Wanted::Like("movie/27205".into()), "movie/27205/recommendations?"),
            (Movie, Wanted::New(day), "movie/now_playing?"),
            (Series, Wanted::New(day), "tv/on_the_air?"),
            (Movie, Wanted::Soon(day), "discover/movie?sort_by=popularity.desc&primary_release_date.gte=2026-12-23&"),
            (Series, Wanted::Soon(day), "discover/tv?sort_by=popularity.desc&first_air_date.gte=2026-12-23&"),
        ];
        for (t, wanted, path) in lists {
            let rec = Recorded::new(&[(&address(path), 200, Some("tmdb-search-movie.json"))]);
            assert!(gives(t, &wanted) && listed(&rec, Some(V3), t, &wanted, 1, false).is_ok(), "{wanted:?}");
        }
        let rec = Recorded::new(&[(&address("movie/top_rated?"), 200, Some("tmdb-search-movie.json"))]);
        let (found, _) = listed(&rec, Some(V3), Movie, &Wanted::Best, 1, true).unwrap();
        assert_eq!((&found[0].topics, found[0].on.as_deref()), (&vec!["Action".to_string(), "Sci-fi".into()], Some("1999-03-30")));
        assert_eq!((found[2].topics.len(), &found[2].on), (0, &None), "no date is no day");
        // A code of the other kind, or not of a work, is never put in an address.
        assert!(!gives(Movie, &Wanted::Like("tv/1399".into())) && !gives(Movie, &Wanted::Like("movie/1/../2".into())) && !gives(Series, &Wanted::Topic("Romance".into())));
    }

    #[test]
    fn a_movie_has_the_day_of_the_country_or_else_the_first_one_abroad() {
        use crate::sources::dated::{asking, told, Span};
        let of = |only: &str| format!("{API}/discover/{only}&language=en-US&page=1&api_key=");
        let here = of("movie?sort_by=popularity.desc&region=BR&release_date.gte=2027-01-01&release_date.lte=2027-01-31&with_release_type=3%7C2");
        let abroad = of("movie?sort_by=popularity.desc&primary_release_date.gte=2027-01-01&primary_release_date.lte=2027-01-31&with_release_type=3%7C2");
        let series = of("tv?sort_by=popularity.desc&first_air_date.gte=2027-01-01&first_air_date.lte=2027-01-31");
        let rec = Recorded::new(&[(&here, 200, Some("tmdb-month-here-hand.json")), (&abroad, 200, Some("tmdb-month-abroad-hand.json")), (&series, 200, Some("tmdb-month-series-hand.json"))]);
        let january = asking(Span::month("2027-01-01".parse().unwrap()));
        // The one of the first of January is a movie whose day nobody knows.
        assert_eq!(told(&month(&rec, Some(V3), Movie, &january).unwrap()), [("Here in January", "work", None, Some("2027-01-14")), ("Not Here Yet", "abroad", None, Some("2027-01-22"))]);
        assert_eq!(told(&month(&rec, Some(V3), Series, &january).unwrap()), [("Neuromancer", "work", None, Some("2027-01-22"))]);
        assert_eq!(month(&rec, Some(V3), Movie, &january).unwrap()[0].original.as_deref(), Some("Aqui em Janeiro"));
    }
}
