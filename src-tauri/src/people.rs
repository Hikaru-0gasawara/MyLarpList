//! Who made the works of the list, and who is in them, by name: the Sources write the same person under a code of their own, or under none.
//! shortcut: two people of the same name are one here; tell them apart by code once every Source gives one.
use std::cmp::Reverse;
use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::found::Person;
use crate::sources::text::fold;
use crate::works::{Error, MediaType, WorkCard};

/// How many of each job the statistics get.
/// shortcut: the best scored are looked for among these, which have the most works; ask for the two orders apart if someone past them is missed.
const MOST: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Director,
    Writer,
    Cast,
    Musician,
    Artist,
    Composer,
    Developer,
    Designer,
    Narrator,
}

/// Someone of these works. `source` is whose photo it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Talent {
    pub job: Job,
    pub name: String,
    pub source: Option<String>,
    pub photo: Option<String>,
    pub works: Vec<i64>,
}

/// A work that a person is in, and what they do there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Credit {
    pub id: i64,
    pub role: String,
    /// The role is a character's name, not a job.
    pub cast: bool,
}

/// The jobs of a role as `text::crew` writes it: "Author, Artist". The artist of an album is who plays it.
fn jobs(role: &str, t: MediaType) -> impl Iterator<Item = Job> + '_ {
    role.split(", ").filter_map(move |one| {
        Some(match one {
            "Director" => Job::Director,
            "Writer" | "Author" | "Creator" => Job::Writer,
            "Artist" if t == MediaType::Music => Job::Musician,
            "Artist" | "Penciler" => Job::Artist,
            "Composer" => Job::Composer,
            "Designer" => Job::Designer,
            "Narrator" => Job::Narrator,
            _ => return None,
        })
    })
}

/// What the makers in the line under the title do, for a work whose crew no Source gave.
fn maker(t: MediaType) -> Option<Job> {
    use MediaType::*;
    Some(match t {
        Movie => Job::Director,
        Series | Manga | Book | Comic | Audiobook => Job::Writer,
        Music => Job::Musician,
        Game => Job::Developer,
        BoardGame => Job::Designer,
        Anime | Podcast | Video => return None, // a studio, a network or a channel
    })
}

/// The people of these works, each job on its own, those with more works first and then those of the best scores.
pub fn of(conn: &Connection, works: &[&WorkCard]) -> Result<Vec<Talent>, Error> {
    let mut read = conn.prepare("SELECT kind, source, json FROM work_extra WHERE work_id = ?1 AND kind IN ('cast', 'crew')")?;
    let mut publisher = conn.prepare("SELECT 1 FROM work_extra e, json_each(e.json) f WHERE e.work_id = ?1 AND e.kind = 'facts' AND f.value ->> 'key' = 'publisher' AND f.value ->> 'value' = ?2")?;
    let mut all: HashMap<(Job, String), Talent> = HashMap::new();
    for w in works {
        let mut add = |job: Job, name: &str, source: Option<&str>, photo: Option<&String>| {
            let name = name.trim();
            if name.is_empty() {
                return;
            }
            let one = all.entry((job, fold(name))).or_insert_with(|| Talent { job, name: name.to_owned(), source: None, photo: None, works: vec![] });
            if !one.works.contains(&w.id) {
                one.works.push(w.id);
            }
            if let (None, Some(photo)) = (&one.photo, photo) {
                (one.photo, one.source) = (Some(photo.clone()), source.map(str::to_owned));
            }
        };
        let mut told = false;
        for row in read.query_map([w.id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (kind, source, json) = row?;
            for p in serde_json::from_str::<Vec<Person>>(&json).unwrap_or_default() {
                if kind == "crew" {
                    for job in jobs(&p.role, w.media_type) {
                        told |= maker(w.media_type) == Some(job);
                        add(job, &p.name, Some(&source), p.photo.as_ref());
                    }
                } else if matches!(w.media_type, MediaType::Movie | MediaType::Series | MediaType::Anime) {
                    // What is read or played has characters here, and no people.
                    add(Job::Cast, &p.name, Some(&source), p.photo.as_ref());
                }
            }
        }
        if let Some(job) = maker(w.media_type).filter(|_| !told) {
            // The name of a company or of a band may have a comma: "Example Co., Ltd.", "Earth, Wind & Fire".
            let names: Vec<&str> = if matches!(job, Job::Developer | Job::Musician) { vec![w.creator.as_str()] } else { w.creator.split(", ").collect() };
            // A comic whose writer no Source knows has its publisher there.
            if job != Job::Writer || !publisher.exists(params![w.id, w.creator])? {
                names.into_iter().for_each(|name| add(job, name, None, None));
            }
        }
    }
    let score: HashMap<i64, u8> = works.iter().filter_map(|w| Some((w.id, w.score?))).collect();
    let mean = |t: &Talent| {
        let scores: Vec<u32> = t.works.iter().filter_map(|id| score.get(id)).map(|s| *s as u32).collect();
        if scores.is_empty() { 0 } else { scores.iter().sum::<u32>() * 100 / scores.len() as u32 }
    };
    let mut all: Vec<Talent> = all.into_values().collect();
    all.sort_by_cached_key(|t| (t.job, Reverse(t.works.len()), Reverse(mean(t)), fold(&t.name)));
    let mut seen = HashMap::new();
    all.retain(|t| {
        let n: &mut usize = seen.entry(t.job).or_default();
        *n += 1;
        *n <= MOST
    });
    Ok(all)
}

/// The works of the list that this person is in, and those whose line under the title names them.
pub fn works_of(conn: &Connection, name: &str) -> Result<Vec<Credit>, Error> {
    let wanted = fold(name.trim());
    let mut out: Vec<Credit> = vec![];
    if wanted.is_empty() {
        return Ok(out);
    }
    let mut read = conn.prepare("SELECT work_id, kind, json FROM work_extra WHERE kind IN ('cast', 'crew') ORDER BY work_id, kind DESC")?;
    for row in read.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (id, kind, json) = row?;
        let people = serde_json::from_str::<Vec<Person>>(&json).unwrap_or_default();
        let Some(p) = people.into_iter().find(|p| fold(p.name.trim()) == wanted) else { continue };
        if out.last().is_none_or(|last| last.id != id) {
            out.push(Credit { id, role: p.role, cast: kind == "cast" });
        }
    }
    let mut read = conn.prepare("SELECT id, creator FROM work WHERE creator <> ''")?;
    for row in read.query_map(params![], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, creator) = row?;
        if !out.iter().any(|c| c.id == id) && (fold(creator.trim()) == wanted || creator.split(", ").any(|one| fold(one.trim()) == wanted)) {
            out.push(Credit { id, role: String::new(), cast: false });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::{self, NewWork, Status};

    fn work(c: &mut Connection, t: MediaType, title: &str, creator: &str, score: Option<u8>) -> i64 {
        let new = NewWork { media_type: t, title: title.into(), year: None, creator: creator.into(), synopsis: String::new(), topics: vec![], status: Status::Planned, finished_on: None, finished_now: false };
        let id = works::create(c, &new, "2026-12-05T12:00:00".parse().unwrap()).unwrap();
        c.execute("UPDATE work SET score = ?2 WHERE id = ?1", params![id, score]).unwrap();
        id
    }

    fn people(c: &Connection, id: i64, kind: &str, all: &[(&str, &str, Option<&str>)]) {
        let all: Vec<Person> = all.iter().map(|(name, role, photo)| Person { name: (*name).into(), role: (*role).into(), photo: photo.map(str::to_owned) }).collect();
        c.execute("INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, ?2, 'tmdb', ?3, '2026-12-01')", params![id, kind, serde_json::to_string(&all).unwrap()]).unwrap();
    }

    #[test]
    fn each_job_has_its_people_with_more_works_and_better_scores_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = crate::db::open(dir.path()).unwrap();
        let a = work(&mut c, MediaType::Movie, "A", "Avery Sample", Some(60));
        let b = work(&mut c, MediaType::Movie, "B", "Avery Sample, Casey Mock", Some(90));
        let m = work(&mut c, MediaType::Manga, "M", "Dana Fake", None);
        let g = work(&mut c, MediaType::Game, "G", "Low Water Co., Ltd.", None);
        let band = work(&mut c, MediaType::Music, "Album", "Salt, Wind & Low", None);
        work(&mut c, MediaType::Music, "By hand", "Salt, Wind & Low", None);
        let comic = work(&mut c, MediaType::Comic, "Comic", "Example Comics", None);
        c.execute(r#"INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'facts', 'gcd', '[{"key":"publisher","value":"Example Comics"}]', '2026-12-01')"#, [comic]).unwrap();
        people(&c, band, "crew", &[("Salt, Wind & Low", "Artist", Some("https://image.tmdb.org/s.jpg"))]);
        people(&c, a, "crew", &[("Avery Sample", "Director, Writer", None), ("Sam Extra", "Producer", None)]);
        people(&c, a, "cast", &[("Robin Low", "The Keeper", None), ("Kim Test", "", None)]);
        people(&c, b, "cast", &[("Kim Test", "", Some("https://image.tmdb.org/k.jpg")), ("Jo High", "", None)]);
        people(&c, m, "cast", &[("The Keeper", "", None)]);
        let cards = works::list(&c).unwrap();
        let all = of(&c, &cards.iter().collect::<Vec<_>>()).unwrap();
        let got: Vec<_> = all.iter().map(|t| (t.job, t.name.as_str(), t.works.len())).collect();
        assert_eq!(
            got,
            [(Job::Director, "Avery Sample", 2), (Job::Director, "Casey Mock", 1), (Job::Writer, "Avery Sample", 1), (Job::Writer, "Dana Fake", 1), (Job::Cast, "Kim Test", 2), (Job::Cast, "Jo High", 1), (Job::Cast, "Robin Low", 1), (Job::Musician, "Salt, Wind & Low", 2), (Job::Developer, "Low Water Co., Ltd.", 1)]
        );
        assert_eq!((all[4].source.as_deref(), all[4].photo.as_deref()), (Some("tmdb"), Some("https://image.tmdb.org/k.jpg")));
        assert_eq!(all[7].photo.as_deref(), Some("https://image.tmdb.org/s.jpg"));
        // The page of a person: whatever the case, with what they do in each.
        let of = |name: &str| works_of(&c, name).unwrap().into_iter().map(|x| (x.id, x.role, x.cast)).collect::<Vec<_>>();
        assert_eq!(of("avery sample"), [(a, "Director, Writer".into(), false), (b, String::new(), false)]);
        assert_eq!(of("Robin Low"), [(a, "The Keeper".into(), true)]);
        assert_eq!(of("Low Water Co., Ltd."), [(g, String::new(), false)]);
        assert!(of("Nobody").is_empty() && of(" ").is_empty());
    }
}
