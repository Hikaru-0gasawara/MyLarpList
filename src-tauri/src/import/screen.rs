//! What people watch: Letterboxd, IMDb, Trakt and Simkl.
use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde_json::Value;

use super::csv::Table;
use super::{add_up, local_day, name, score, stand, words, Entry, Pass, Scored, Told};
use crate::sources::text::plain;
use crate::works::MediaType::{self, Anime, Game, Movie, Podcast, Series};
use crate::works::Status;

fn year(text: &str) -> Option<i32> {
    text.trim().parse().ok().filter(|y| *y > 0)
}

// ---------- Letterboxd

/// The list of a file of Letterboxd that is a list: "Date,Name,Tags,URL,Description" before the films.
pub fn is_letterboxd_list(t: &Table) -> bool {
    t.from("Position").is_some_and(|films| films.has(&["name", "year", "url"])) && t.from("Date").is_some_and(|l| l.has(&["name", "description"]))
}

/// One table of Letterboxd. `file`: its path in the zip, or its own name; watched, watchlist and likes have the same columns.
pub fn letterboxd(file: &str, t: &Table) -> Told {
    let mut told = Told::from("letterboxd");
    let file = file.to_lowercase();
    if is_letterboxd_list(t) {
        letterboxd_list(t, &mut told);
        return told;
    }
    // The folder has the name of the person, which may be anything.
    let own = file.rsplit('/').next().unwrap_or(&file);
    let (planned, liked) = (own.contains("watchlist"), own.starts_with("films") || file.split('/').any(|folder| folder == "likes"));
    let (diary, reviews) = (t.has(&["watched date"]) && !t.has(&["review"]), t.has(&["review"]));
    // The first time of a film in the diary may be marked as one more: it was seen before the diary.
    let mut first: HashMap<(String, String), (NaiveDate, bool)> = HashMap::new();
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let mut e = Entry { year: year(get("year")), ..Entry::new(Movie, get("name")) };
        if e.title.is_empty() {
            continue;
        }
        let day = told.day(get("date"));
        e.status = (!liked).then_some(if planned { Status::Planned } else { Status::Finished });
        e.score = score(get("rating"), 5.0);
        if diary || reviews {
            let seen = told.day(get("watched date"));
            e.passes.extend(seen.map(|d| Pass { finished: Some(d), started: None }));
            words(get("tags")).for_each(|w| e.tag(w));
            if reviews {
                e.review = plain(get("review"));
                e.reviewed_on = day.filter(|_| !e.review.is_empty());
            }
            if let (true, Some(d)) = (diary, seen) {
                let key = (name(&e.title), get("year").to_owned());
                let again = get("rewatch").eq_ignore_ascii_case("yes");
                let before = first.entry(key).or_insert((d, again));
                *before = (*before).min((d, again));
            }
        } else if t.has(&["rating"]) {
            e.scored_on = day;
        } else {
            // The day it was marked, which is not the day it was seen.
            e.added_on = day;
        }
        if liked {
            e.lists.push(("Liked films".into(), told.entries.len() as u32));
        }
        told.entries.push(e);
    }
    for e in &mut told.entries {
        let key = (name(&e.title), e.year.map(|y| y.to_string()).unwrap_or_default());
        if let (true, Some((d, true))) = (diary, first.get(&key)) {
            if e.passes.first().is_some_and(|p| p.finished == Some(*d)) {
                e.passes.insert(0, Pass::default());
            }
        }
    }
    // Each row of a diary is a time of its own.
    if diary {
        told.entries = add_up(told.entries);
    }
    told
}

fn letterboxd_list(t: &Table, told: &mut Told) {
    let (Some(about), Some(films)) = (t.from("Date"), t.from("Position")) else { return };
    let Some(list) = about.rows.first().map(|r| about.cell(r, "name").to_owned()).filter(|n| !n.is_empty()) else { return };
    let says = about.rows.first().map(|r| plain(about.cell(r, "description"))).unwrap_or_default();
    told.about.push((list.clone(), says));
    for (i, row) in films.rows.iter().enumerate() {
        let mut e = Entry { year: year(films.cell(row, "year")), ..Entry::new(Movie, films.cell(row, "name")) };
        if !e.title.is_empty() {
            e.lists.push((list.clone(), i as u32));
            told.entries.push(e);
        }
    }
}

// ---------- IMDb

/// What the site calls a work, in the languages it was seen in: the words follow the account. None: the app has no type for it. An episode is of a series that the file does not name.
fn imdb_type(said: &str) -> Result<MediaType, &'static str> {
    let word: String = said.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    match word.as_str() {
        "movie" | "tvmovie" | "tvspecial" | "tvshort" | "short" | "video" | "filme" | "filmeparatelevisão" | "filmeparatv" | "curta" | "curtametragem" | "vídeo" | "especialdetv" | "película" | "películadetv" | "corto"
        | "cortometraje" | "film" | "téléfilm" | "courtmétrage" | "vidéo" => Ok(Movie),
        "tvseries" | "tvminiseries" | "sériedetv" | "minissériedetelevisão" | "minissériedetv" | "seriedetv" | "miniseriedetv" | "sérietv" | "sérietélévisée" | "minisérie" | "minisérietv" => Ok(Series),
        "videogame" | "videojuego" | "jeuvidéo" | "jogoeletrônico" => Ok(Game),
        "podcastseries" => Ok(Podcast),
        "tvepisode" | "episódiodetv" | "episodiodetv" | "épisodetv" | "épisodedesérietv" => Err("It is one episode, and the file does not say of which series."),
        _ => Err("IMDb gives it a type this app does not know."),
    }
}

/// The ratings, or a list: the watchlist, the check-ins or one the person made, which only the name of the file tells.
pub fn imdb(file: &str, t: &Table) -> Told {
    let mut told = Told::from("imdb");
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file).trim_end_matches(".csv").trim().to_owned();
    let list = t.has(&["position"]);
    let low: String = file.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let (planned, seen) = (list && low.contains("watchlist"), list && low.contains("checkins"));
    // The exports page names the files by an id, which is no name of a list.
    let nameless = list && !planned && !seen && is_id(&file);
    if nameless {
        told.leave(&file, "This file does not have the name of its list. Rename it to that name and import it again to have the Collection.");
    }
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let code = get("const");
        let title = get("title");
        if !code.starts_with("tt") {
            if code.starts_with("nm") {
                told.leave(if title.is_empty() { code } else { title }, "It is a person in a list, and this app keeps whole works.");
            }
            continue;
        }
        let kind = match imdb_type(get("title type")) {
            Ok(kind) => kind,
            Err(why) => {
                told.leave(title, why);
                continue;
            }
        };
        let mut e = Entry { year: year(get("year")), ..Entry::new(kind, title) };
        e.code("imdb", code);
        if !get("original title").is_empty() && name(get("original title")) != name(title) {
            e.also.push(get("original title").to_owned());
        }
        e.score = score(get("your rating"), 10.0);
        e.scored_on = if e.score.is_some() { told.day(get("date rated")) } else { None };
        // Who rated it has seen it. When, no one says: the day of the rating is another one.
        e.status = if e.score.is_some() || seen { Some(Status::Finished) } else { planned.then_some(Status::Planned) };
        let created = if list { told.day(get("created")) } else { None };
        if seen {
            e.passes.extend(created.map(|d| Pass { finished: Some(d), started: None }));
        } else {
            e.added_on = created;
            if list && !planned && !nameless {
                e.lists.push((file.clone(), told.entries.len() as u32));
            }
        }
        told.entries.push(e);
    }
    if seen {
        told.entries = add_up(told.entries);
    }
    told
}

/// "0a1b2c3d-1111-4222-8333-444455556666", or a number.
fn is_id(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_digit()) || name.len() == 36 && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

// ---------- Trakt

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_owned()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// A film or a show of Trakt or Simkl, with its codes.
fn coded(t: MediaType, v: &Value) -> Entry {
    let mut e = Entry { year: v["year"].as_i64().and_then(|y| y.try_into().ok()), ..Entry::new(t, v["title"].as_str().unwrap_or_default()) };
    if t != Anime {
        // Of an anime they are the codes of the whole series there, and each season is a work here.
        if let Some(id) = text(&v["ids"]["tmdb"]) {
            e.code("tmdb", format!("{}/{id}", if t == Movie { "movie" } else { "tv" }));
        }
        if let Some(id) = text(&v["ids"]["imdb"]).filter(|id| id.starts_with("tt")) {
            e.code("imdb", id);
        }
    }
    e
}

/// The film or the show of a row of Trakt.
fn row(v: &Value) -> Option<Entry> {
    match (v["movie"].is_object(), v["show"].is_object()) {
        (true, _) => Some(coded(Movie, &v["movie"])),
        (_, true) => Some(coded(Series, &v["show"])),
        _ => None,
    }
}

/// The name of a file of the zip without its page: "ratings-movies-2" is "ratings-movies". A list keeps its own name, which may end in digits.
fn part(file: &str) -> (&str, u32) {
    match file.rsplit_once('-').and_then(|(base, n)| Some((base, n.parse().ok()?))) {
        Some(split) if !file.starts_with("lists-list-") => split,
        _ => (file, 0),
    }
}

/// Whether a file of the zip is read. The settings, the profile and who follows whom are never opened.
pub fn trakt_wants(file: &str) -> bool {
    let (base, _) = part(file);
    base.starts_with("lists-list-") || ["watched-history", "watched-movies", "watched-shows", "ratings-movies", "ratings-shows", "ratings-episodes", "lists-watchlist", "lists-favorites", "lists-lists", "comments-movies", "comments-shows", "_errors"].contains(&base)
}

/// The times each episode was seen, on what days. `None` for one with no day.
type Views = BTreeMap<(u32, u32), Vec<Option<NaiveDate>>>;

/// The files of the zip, by their names without the folder and the ending.
pub fn trakt(mut files: Vec<(String, Value)>) -> Told {
    let mut told = Told::from("trakt");
    files.sort_by(|a, b| part(&a.0).cmp(&part(&b.0)));
    let rows = |base: &str| -> Vec<&Value> { files.iter().filter(|(n, _)| part(n).0 == base).flat_map(|(_, v)| v.as_array().into_iter().flatten()).collect() };
    if files.iter().any(|(n, _)| n == "_errors") {
        told.leave("Trakt", "Trakt says that a part of this export failed. Export it again to have it all.");
    }

    let mut ids = std::collections::HashSet::new();
    let mut films: Vec<Entry> = vec![];
    // By the number of the show at Trakt: the show, how many episodes came out, and the ones seen.
    let mut shows: BTreeMap<String, (Entry, u32, Views)> = BTreeMap::new();
    for v in rows("watched-history") {
        // The pages may overlap.
        if v["id"].as_u64().is_some_and(|id| !ids.insert(id)) {
            continue;
        }
        let on = v["watched_at"].as_str().and_then(local_day);
        let Some(mut e) = row(v) else { continue };
        if e.media_type == Movie {
            e.status = Some(Status::Finished);
            e.passes.push(Pass { finished: on, started: None });
            films.push(e);
        } else if let Some((season, number)) = v["episode"]["season"].as_u64().zip(v["episode"]["number"].as_u64()) {
            let out = v["show"]["aired_episodes"].as_u64().unwrap_or(0) as u32;
            let key = text(&v["show"]["ids"]["trakt"]).unwrap_or_else(|| e.title.clone());
            shows.entry(key).or_insert_with(|| (e, out, Views::new())).2.entry((season as u32, number as u32)).or_default().push(on);
        }
    }
    // Two times of one film with no day are two times: only the rows of the history say so, and the join of the entries would count one.
    films = add_up(films);
    let history = !films.is_empty() || !shows.is_empty();
    told.entries.extend(films);
    told.entries.extend(shows.into_values().map(|(e, out, views)| watched(e, out, views)));
    if !history {
        for v in rows("watched-movies").into_iter().chain(rows("watched-shows")) {
            let Some(mut e) = row(v) else { continue };
            let on = v["last_watched_at"].as_str().and_then(local_day);
            if e.media_type == Movie {
                e.status = Some(Status::Finished);
                e.passes = vec![Pass::default(); (v["plays"].as_u64().unwrap_or(1).clamp(1, 1000) - 1) as usize];
                e.passes.push(Pass { finished: on, started: None });
            } else {
                e.status = Some(Status::InProgress);
            }
            told.entries.push(e);
        }
    }
    for v in rows("ratings-movies").into_iter().chain(rows("ratings-shows")) {
        let Some(mut e) = row(v) else { continue };
        e.score = v["rating"].as_f64().and_then(|n| score(&n.to_string(), 10.0));
        e.scored_on = v["rated_at"].as_str().and_then(local_day);
        // A show that is only rated may still be going on: its history says it.
        e.status = Some(if e.media_type == Movie { Status::Finished } else { Status::InProgress });
        told.entries.push(e);
    }
    for v in rows("ratings-episodes") {
        let Some(mut e) = row(v) else { continue };
        let at = v["episode"]["season"].as_u64().zip(v["episode"]["number"].as_u64());
        let Some(((season, number), score)) = at.zip(v["rating"].as_f64().and_then(|n| score(&n.to_string(), 10.0))) else { continue };
        e.status = Some(Status::InProgress);
        e.episodes.push(Scored { season: season as u32, number: number as u32, score });
        told.entries.push(e);
    }
    for v in rows("comments-movies").into_iter().chain(rows("comments-shows")) {
        // An answer to someone else is no review.
        let (Some(mut e), true) = (row(v), v["comment"]["parent_id"].as_u64().unwrap_or(0) == 0) else { continue };
        e.review = plain(v["comment"]["comment"].as_str().unwrap_or_default());
        e.reviewed_on = v["comment"]["created_at"].as_str().and_then(local_day);
        told.entries.push(e);
    }
    let mut add = |rows: Vec<&Value>, list: Option<&str>| {
        for (i, v) in rows.into_iter().enumerate() {
            if !matches!(v["type"].as_str(), Some("movie" | "show")) {
                let (title, what) = if v["person"].is_object() { (&v["person"]["name"], "a person") } else { (&v["show"]["title"], "a season or an episode") };
                told.leave(title.as_str().unwrap_or("Trakt"), format!("It is {what} in a list, and this app keeps whole works."));
                continue;
            }
            let Some(mut e) = row(v) else { continue };
            match list {
                Some(list) => e.lists.push((list.to_owned(), v["rank"].as_u64().map_or(i as u32, |r| r as u32))),
                None => (e.status, e.added_on) = (Some(Status::Planned), v["listed_at"].as_str().and_then(local_day)),
            }
            told.entries.push(e);
        }
    };
    add(rows("lists-watchlist"), None);
    add(rows("lists-favorites"), Some("Favorites"));
    let mut about = vec![];
    for l in rows("lists-lists") {
        let (Some(title), Some(id)) = (text(&l["name"]), text(&l["ids"]["trakt"])) else { continue };
        let slug = text(&l["ids"]["slug"]).unwrap_or_default();
        let own = format!("lists-list-{id}-");
        // The pages of the list, in order: what follows its slug is the number of the page.
        let mut pages: Vec<(u32, &Value)> = files.iter().filter_map(|(n, v)| Some((n.strip_prefix(&own)?, v))).map(|(rest, v)| (rest.strip_prefix(&slug).and_then(|p| p.strip_prefix('-')?.parse().ok()).unwrap_or(0), v)).collect();
        pages.sort_by_key(|(page, _)| *page);
        add(pages.into_iter().flat_map(|(_, v)| v.as_array().into_iter().flatten()).collect(), Some(&title));
        about.push((title, plain(l["description"].as_str().unwrap_or_default())));
    }
    told.about = about;
    told
}

/// A show out of the episodes seen. Whole when every one that came out was, and then as many times as the one seen the least. The specials do not count.
fn watched(mut e: Entry, out: u32, mut views: Views) -> Entry {
    views.retain(|(season, _), _| *season > 0);
    e.done = views.len() as u32;
    let mut days: Vec<&mut Vec<Option<NaiveDate>>> = views.values_mut().collect();
    days.iter_mut().for_each(|d| d.sort_unstable());
    let times = days.iter().map(|d| d.len()).min().unwrap_or(0);
    if out > 0 && e.done >= out {
        e.status = Some(Status::Finished);
        e.total = Some(e.done);
        for time in 0..times {
            let on: Vec<Option<NaiveDate>> = days.iter().map(|d| d[time]).collect();
            // One episode with no day does not hide when the others were seen.
            e.passes.push(Pass { started: on.iter().flatten().min().copied(), finished: on.iter().flatten().max().copied() });
        }
    } else {
        e.status = Some(Status::InProgress);
        e.begun = days.iter().flat_map(|d| d.iter().flatten()).min().copied();
        // How many there are is only known of what came out until the export.
    }
    e
}

// ---------- Simkl

pub fn simkl(v: &Value) -> Told {
    let mut told = Told::from("simkl");
    for (part, kind) in [("movies", Movie), ("shows", Series), ("anime", Anime)] {
        for v in v[part].as_array().into_iter().flatten() {
            let of = if v["movie"].is_object() { &v["movie"] } else { &v["show"] };
            let mut e = coded(kind, of);
            if kind == Anime {
                if let Some(id) = text(&of["ids"]["mal"]) {
                    e.code("myanimelist", format!("anime/{id}"));
                }
            }
            if e.title.is_empty() {
                continue;
            }
            let day = |key: &str| v[key].as_str().and_then(local_day);
            let last = day("last_watched_at");
            e.added_on = day("added_to_watchlist_at");
            (e.score, e.scored_on) = (v["user_rating"].as_f64().and_then(|n| score(&n.to_string(), 10.0)), day("user_rated_at"));
            e.review = v["memo"]["text"].as_str().map(plain).unwrap_or_default();
            let seen: Vec<Option<NaiveDate>> = v["seasons"].as_array().into_iter().flatten().filter(|s| s["number"].as_u64() != Some(0)).flat_map(|s| s["episodes"].as_array().into_iter().flatten()).map(|x| x["watched_at"].as_str().and_then(local_day)).collect();
            let first = seen.iter().flatten().min().copied();
            let count = |key: &str| v[key].as_u64().and_then(|n| u32::try_from(n).ok());
            if kind != Movie {
                e.done = count("watched_episodes_count").unwrap_or(0).max(seen.len() as u32);
                e.total = count("total_episodes_count");
            }
            let said = v["status"].as_str().unwrap_or_default();
            stand(&mut e, if said == "notinteresting" { "dropped" } else { said });
            match e.status {
                Some(Status::Finished) => e.passes.push(Pass { started: first, finished: last }),
                Some(Status::InProgress) => e.begun = first,
                Some(Status::Dropped) => (e.begun, e.dropped_on) = (first, last),
                _ => {}
            }
            told.entries.push(e);
        }
    }
    // A film seen again is one more entry, with no day in common: each is a time of its own.
    told.entries = add_up(told.entries);
    told
}

#[cfg(test)]
mod tests {
    use super::super::tests::{day, on};
    use super::*;
    use serde_json::json;

    fn table(text: &str) -> Table {
        Table::read(text).unwrap()
    }

    fn one<'a>(told: &'a Told, title: &str) -> &'a Entry {
        let all: Vec<&Entry> = told.entries.iter().filter(|e| e.title == title).collect();
        assert_eq!(all.len(), 1, "{title}");
        all[0]
    }

    /// The files of one export, read together.
    fn all(files: &[(&str, &str)]) -> Told {
        let mut told = Told::default();
        files.iter().for_each(|(name, text)| told.add(letterboxd(name, &table(text))));
        told.settle(day("2026-12-23"));
        told
    }

    #[test]
    fn letterboxd_joins_its_files_by_title_and_year() {
        let told = all(&[
            ("watched.csv", "Date,Name,Year,Letterboxd URI\r\n2024-01-05,Heat,1995,https://boxd.it/aaa1\r\n2024-01-05,\"Tea, Late\",1996,https://boxd.it/aaa2\r\n2024-01-05,Heat,1986,https://boxd.it/aaa3\r\n"),
            ("ratings.csv", "Date,Name,Year,Letterboxd URI,Rating\r\n2024-02-10,Heat,1995,https://boxd.it/aaa1,4.5\r\n"),
            ("diary.csv", "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date\r\n2024-02-10,Heat,1995,https://boxd.it/eee1,3,,,2024-02-09\r\n2024-06-01,Heat,1995,https://boxd.it/eee2,5,Yes,\"cinema, noir\",2024-06-01\r\n"),
            ("reviews.csv", "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Review,Tags,Watched Date\r\n2024-06-01,Heat,1995,https://boxd.it/eee2,5,Yes,\"Better, again.\r\n\r\nThe <i>diner</i> &amp; the end.\",\"cinema, noir\",2024-06-01\r\n2024-07-01,\"Tea, Late\",1996,https://boxd.it/eee9,,,No day here.,,\r\n"),
            ("watchlist.csv", "Date,Name,Year,Letterboxd URI\r\n2024-03-01,Tide,2025,https://boxd.it/aaa4\r\n"),
            ("likes/films.csv", "Date,Name,Year,Letterboxd URI\r\n2024-03-01,Heat,1995,https://boxd.it/aaa1\r\n"),
        ]);
        assert_eq!(told.entries.len(), 4);
        let heat = told.entries.iter().find(|e| e.year == Some(1995)).unwrap();
        assert_eq!(heat.passes, [on("2024-02-09"), on("2024-06-01")], "the day it was marked is no time");
        assert_eq!((heat.score, heat.scored_on, heat.status), (Some(90), Some(day("2024-02-10")), Some(Status::Finished)), "the rating of now wins over the ones of the diary");
        assert_eq!((heat.review.as_str(), heat.tags.join("|").as_str(), heat.added_on), ("Better, again.\n\nThe diner & the end.", "cinema|noir", Some(day("2024-01-05"))));
        assert_eq!(heat.lists, [("Liked films".to_owned(), 0)]);
        let tea = one(&told, "Tea, Late");
        assert_eq!((tea.passes.as_slice(), tea.review.as_str()), (&[Pass::default()][..], "No day here."), "a review with no day tells of no time");
        assert_eq!((one(&told, "Tide").status, one(&told, "Tide").passes.len()), (Some(Status::Planned), 0));
    }

    #[test]
    fn letterboxd_the_name_of_the_person_in_the_folder_says_nothing() {
        let films = "Date,Name,Year,Letterboxd URI\n2024-01-05,Heat,1995,u\n";
        let read = |file: &str| letterboxd(file, &table(films)).entries.remove(0);
        let seen = read("letterboxd-watchlistfilms-2024/watched.csv");
        assert_eq!((seen.status, seen.lists.len()), (Some(Status::Finished), 0));
        assert_eq!(read("letterboxd-x/watchlist.csv").status, Some(Status::Planned));
        assert_eq!((read("letterboxd-x/likes/films.csv").lists.len(), read("films.csv").lists.len()), (1, 1));
    }

    #[test]
    fn letterboxd_a_first_time_marked_as_again_had_one_before() {
        let told = all(&[("diary.csv", "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date\n2024-06-01,Heat,1995,u,,Yes,,2024-06-01\n2024-02-10,Heat,1995,u,,Yes,,2024-02-09\n")]);
        assert_eq!(told.entries[0].passes, [Pass::default(), on("2024-02-09"), on("2024-06-01")]);
    }

    #[test]
    fn letterboxd_a_list_has_its_name_inside() {
        let text = "Letterboxd list export v7\r\nDate,Name,Tags,URL,Description\r\n2024-03-01,Sunday films,,https://boxd.it/lll1,Slow <b>ones</b>\r\n\r\nPosition,Name,Year,URL,Description\r\n1,Heat,1995,https://boxd.it/aaa1,\r\n2,Amélie,2001,https://boxd.it/aaa3,with Ana\r\n";
        let told = letterboxd("lists/other-name.csv", &table(text));
        assert_eq!(told.about, [("Sunday films".to_owned(), "Slow ones".to_owned())]);
        assert_eq!((told.entries.len(), told.entries[1].lists.as_slice(), told.entries[1].status), (2, &[("Sunday films".to_owned(), 1)][..], None));
    }

    const RATINGS: &str = "Const,Your Rating,Date Rated,Title,Original Title,URL,Title Type,IMDb Rating,Runtime (mins),Year,Genres,Num Votes,Release Date,Directors\n";
    const LIST: &str = "Position,Const,Created,Modified,Description,Title,Original Title,URL,Title Type,IMDb Rating,Runtime (mins),Year,Genres,Num Votes,Release Date,Directors,Your Rating,Date Rated\n";

    #[test]
    fn imdb_ratings_are_works_seen_with_no_day() {
        let told = imdb(
            "0a1b2c3d.csv",
            &table(&format!("{RATINGS}tt0000001,9,2024-05-11,\"Maré Alta\",\"High Tide\",\"https://www.imdb.com/title/tt0000009\",Filme,8.7,136,1999,\"Drama\",21,1999-03-31,\"Ana Prado\"\ntt0000002,10,2024-06-02,Tide,Tide,u,TV Mini Series,9.5,45,2008,Crime,23,2008,\ntt0000003,10,2024-06-03,Tide: Ebb,Tide: Ebb,u,TV Episode,10,47,2013,Crime,25,2013-09-15,X\ntt0000004,7,2024-06-03,Odd,Odd,u,Hologramm,10,47,2013,Crime,25,2013-09-15,X\ntt0000005,8,2024-06-03,Ship,Ship,u,Video Game,,,2013,,,,\n")),
        );
        assert_eq!(told.entries.iter().map(|e| (e.media_type, e.codes[0].1.as_str())).collect::<Vec<_>>(), [(Movie, "tt0000001"), (Series, "tt0000002"), (Game, "tt0000005")], "the code is never the one of the address");
        let high = &told.entries[0];
        assert_eq!((high.score, high.scored_on, high.status, high.passes.len(), high.also.join("").as_str()), (Some(90), Some(day("2024-05-11")), Some(Status::Finished), 0, "High Tide"));
        assert_eq!(told.left.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Tide: Ebb", "Odd"]);
    }

    #[test]
    fn imdb_tells_its_lists_apart_by_the_name_of_the_file() {
        let rows = format!("{LIST}1,tt0000001,2024-01-02,2024-01-02,,Dune,Dune,u,Movie,8,155,2021,Drama,9,2021-10-22,D,8,2024-02-01\n2,nm0000001,2024-01-02,2024-01-02,,A person,,u,,,,,,,,,,\n3,tt0000002,2024-01-03,2024-01-03,\"with Ana, soon\",Reactor,Reactor,u,TV Mini Series,9.3,60,2019,Drama,96,2019-05-06,,,\n");
        let read = |name: &str| imdb(name, &table(&rows)).entries;
        let planned = read("C:\\Downloads\\WATCHLIST (1).csv");
        assert_eq!(planned.iter().map(|e| (e.status, e.score)).collect::<Vec<_>>(), [(Some(Status::Finished), Some(80)), (Some(Status::Planned), None)]);
        assert!(planned.iter().all(|e| e.lists.is_empty()));
        assert_eq!(read("checkins.csv")[1].passes, [on("2024-01-03")]);
        let mine = read("Cold rooms.csv");
        assert_eq!((mine[1].status, mine[1].lists.as_slice()), (None, &[("Cold rooms".to_owned(), 1)][..]));
        let to_see = read("Movies to check out.csv");
        assert_eq!((to_see[1].status, to_see[1].passes.len(), to_see[1].lists.len()), (None, 0, 1), "not the check-ins");
        assert_eq!(read("Your Check-Ins.csv")[1].status, Some(Status::Finished));
        let nameless = imdb("0a1b2c3d-1111-4222-8333-444455556666.csv", &table(&rows));
        assert!(nameless.entries.iter().all(|e| e.lists.is_empty()));
        assert!(nameless.left[0].why.contains("Rename it"));
        assert_eq!((nameless.left.len(), nameless.left[1].title.as_str()), (2, "A person"));
    }

    fn heat() -> Value {
        json!({"title": "Heat", "year": 1995, "ids": {"trakt": 1, "slug": "heat-1995", "imdb": "tt0113277", "tmdb": 949}})
    }

    fn show(aired: u32) -> Value {
        json!({"title": "Tide", "year": 2022, "ids": {"trakt": 7, "slug": "tide", "tvdb": 3, "imdb": "tt0000007", "tmdb": 95}, "aired_episodes": aired})
    }

    fn seen(id: u32, season: u32, number: u32, at: &str, aired: u32) -> Value {
        json!({"id": id, "watched_at": at, "action": "watch", "type": "episode", "episode": {"season": season, "number": number}, "show": show(aired)})
    }

    #[test]
    fn trakt_counts_the_times_from_the_history() {
        let film = |id: u32, at: &str| json!({"id": id, "watched_at": at, "action": "watch", "type": "movie", "movie": heat()});
        let told = trakt(vec![
            ("watched-history-2".into(), json!([film(3, "1970-01-01T00:00:00.000Z"), film(1, "2024-02-10T12:00:00.000Z")])),
            ("watched-history".into(), json!([film(1, "2024-02-10T12:00:00.000Z"), film(2, "2025-03-01T12:00:00.000Z"), film(4, "1970-01-01T00:00:00.000Z")])),
            ("watched-movies".into(), json!([{"plays": 9, "movie": heat()}])),
            ("ratings-movies".into(), json!([{"rated_at": "2024-02-10T12:35:00.000Z", "rating": 9, "type": "movie", "movie": heat()}])),
            ("comments-movies".into(), json!([{"type": "movie", "movie": heat(), "comment": {"comment": "Long.", "parent_id": 0, "created_at": "2024-02-11T12:00:00.000Z"}}, {"type": "movie", "movie": heat(), "comment": {"comment": "No, you.", "parent_id": 5}}])),
        ]);
        let mut told = told;
        told.settle(day("2026-12-23"));
        let e = one(&told, "Heat");
        assert_eq!(e.passes, [Pass::default(), Pass::default(), on("2024-02-10"), on("2025-03-01")]);
        assert_eq!((e.score, e.review.as_str(), e.codes.len()), (Some(90), "Long.", 2));
    }

    #[test]
    fn trakt_a_show_is_finished_when_all_that_came_out_was_seen() {
        let days = ["2024-01-01T12:00:00.000Z", "2024-01-03T12:00:00.000Z", "2025-01-01T12:00:00.000Z", "2025-01-09T12:00:00.000Z"];
        let rows = |aired| json!([seen(1, 1, 1, days[0], aired), seen(2, 1, 2, days[1], aired), seen(3, 1, 1, days[2], aired), seen(4, 1, 2, days[3], aired), seen(5, 0, 1, days[3], aired), seen(6, 1, 1, days[3], aired)]);
        let whole = trakt(vec![("watched-history".into(), rows(2))]);
        let e = one(&whole, "Tide");
        let span = |a: &str, b: &str| Pass { started: Some(day(a)), finished: Some(day(b)) };
        assert_eq!((e.status, e.done, e.total), (Some(Status::Finished), 2, Some(2)));
        assert_eq!(e.passes, [span("2024-01-01", "2024-01-03"), span("2025-01-01", "2025-01-09")]);
        let part = trakt(vec![("watched-history".into(), rows(10))]);
        let e = one(&part, "Tide");
        assert_eq!((e.status, e.done, e.total, e.begun, e.passes.len()), (Some(Status::InProgress), 2, None, Some(day("2024-01-01")), 0));
    }

    #[test]
    fn trakt_lists_are_joined_by_their_number() {
        let item = |rank: u32, v: Value| json!({"rank": rank, "listed_at": "2024-09-12T12:00:00.000Z", "type": if v["aired_episodes"].is_null() { "movie" } else { "show" }, "movie": if v["aired_episodes"].is_null() { v.clone() } else { Value::Null }, "show": v});
        let told = trakt(vec![
            ("lists-lists".into(), json!([{"name": "Top 10", "description": "Mine", "ids": {"trakt": 42, "slug": "top-10"}}, {"name": "Other", "ids": {"trakt": 4, "slug": "other"}}])),
            ("lists-list-42-top-10-2".into(), json!([item(2, show(3))])),
            ("lists-list-42-top-10".into(), json!([item(1, heat()), {"type": "person", "person": {"name": "Ana Prado"}}, {"type": "season", "season": {"number": 2}, "show": show(3)}])),
            ("lists-watchlist".into(), json!([item(1, show(3))])),
            ("ratings-episodes".into(), json!([{"rating": 8, "type": "episode", "episode": {"season": 1, "number": 4}, "show": show(3)}])),
        ]);
        assert_eq!(told.about, [("Top 10".to_owned(), "Mine".to_owned()), ("Other".to_owned(), String::new())]);
        assert_eq!(told.left.iter().map(|l| (l.title.as_str(), l.why.contains("a season"))).collect::<Vec<_>>(), [("Ana Prado", false), ("Tide", true)]);
        let listed: Vec<_> = told.entries.iter().filter(|e| !e.lists.is_empty()).map(|e| (e.title.as_str(), e.lists[0].clone())).collect();
        assert_eq!(listed, [("Heat", ("Top 10".to_owned(), 1)), ("Tide", ("Top 10".to_owned(), 2))]);
        let mut told = told;
        told.settle(day("2026-12-23"));
        let tide = one(&told, "Tide");
        assert_eq!((tide.status, tide.added_on, tide.episodes.as_slice()), (Some(Status::InProgress), Some(day("2024-09-12")), &[Scored { season: 1, number: 4, score: 80 }][..]));
        assert!(trakt_wants("lists-list-42-top-10") && trakt_wants("ratings-movies-2") && !trakt_wants("user-settings") && !trakt_wants("network-friends-1"));
    }

    #[test]
    fn simkl_reads_its_three_kinds() {
        let told = simkl(&json!({
            "movies": [
                {"status": "completed", "added_to_watchlist_at": "2024-01-02T12:00:00Z", "last_watched_at": "1970-01-01T00:00:01Z", "user_rating": 9, "user_rated_at": null, "is_rewatch": false, "movie": {"title": "Heat", "year": 1995, "ids": {"simkl": 1, "imdb": "tt0113277", "tmdb": "949"}}},
                {"status": "completed", "last_watched_at": "2024-05-02T12:00:00Z", "is_rewatch": true, "movie": {"title": "Heat", "year": 1995, "ids": {"simkl": 1, "imdb": "tt0113277", "tmdb": "949"}}}],
            "shows": [{"status": "watching", "user_rating": null, "watched_episodes_count": 2, "total_episodes_count": 9, "show": {"title": "Tide", "year": 2022, "ids": {"tmdb": "95"}}, "seasons": [{"number": 0, "episodes": [{"number": 1, "watched_at": "2020-02-04T12:00:00Z"}]}, {"number": 1, "episodes": [{"number": 1, "watched_at": "2024-02-04T12:00:00Z"}, {"number": 2, "watched_at": "2024-02-05T12:00:00Z"}]}]}],
            "anime": [{"status": "hold", "anime_type": "tv", "show": {"title": "Lantern", "year": 1998, "ids": {"mal": "900001", "imdb": "tt0000008"}}}]
        }));
        let heat = one(&told, "Heat");
        assert_eq!((heat.passes.as_slice(), heat.score), (&[Pass::default(), on("2024-05-02")][..], Some(90)));
        let tide = one(&told, "Tide");
        assert_eq!((tide.status, tide.done, tide.total, tide.begun), (Some(Status::InProgress), 2, Some(9), Some(day("2024-02-04"))));
        let lantern = one(&told, "Lantern");
        assert_eq!((lantern.media_type, lantern.codes.as_slice(), lantern.tags.as_slice()), (Anime, &[("myanimelist".to_owned(), "anime/900001".to_owned())][..], &["On hold".to_owned()][..]));
    }
}
