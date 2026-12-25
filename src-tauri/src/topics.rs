use rusqlite::{params, Connection, Transaction};

use crate::found::Found;

pub const STARTER: &[&str] = &[
    "Action", "Adventure", "Comedy", "Drama", "Fantasy", "Horror", "Mystery", "Romance", "Sci-fi",
    "Thriller", "Crime", "History", "War", "Western", "Musical", "Documentary", "Family", "Sports",
    "Slice of life", "Supernatural", "Psychological", "Dark comedy", "Dark fantasy", "Satire",
    "Body horror", "Cosmic horror", "Gothic", "Dystopia", "Post-apocalyptic", "Cyberpunk", "Space",
    "Time travel", "Alternate history", "Artificial intelligence", "Superheroes", "Martial arts",
    "Samurai", "Vikings", "Pirates", "Magic", "Mythology", "Vampires", "Zombies", "Ghosts",
    "Monsters", "Detective", "Heist", "Spies", "Serial killer", "Politics", "Society", "Philosophy",
    "Religion", "Survival", "Revenge", "Grief", "Friendship", "Coming of age", "School", "Work",
    "Music", "Food", "Biography", "True crime",
];

/// Replaces a work's topics with `names`, in order. Blank names and case-insensitive
/// repeats are dropped, and a name that already exists keeps the stored spelling.
pub fn set_for_work(tx: &Transaction, work_id: i64, names: &[String]) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM work_topic WHERE work_id = ?1", [work_id])?;
    let mut seen: Vec<String> = Vec::new();
    for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        let key = name.to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        // SQLite NOCASE folds ASCII only, so compare with Rust's lowercase instead.
        let existing = tx
            .prepare("SELECT id, name FROM topic")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .find(|(_, n)| n.to_lowercase() == key);
        let id = match existing {
            Some((id, _)) => id,
            None => {
                tx.execute("INSERT INTO topic (name) VALUES (?1)", [name])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "INSERT INTO work_topic (work_id, topic_id, position) VALUES (?1, ?2, ?3)",
            params![work_id, id, seen.len() as i64],
        )?;
        seen.push(key);
    }
    Ok(())
}

/// Other spellings of a starter topic, lowercase. One genre may mean two topics.
const ALIASES: &[(&str, &[&str])] = &[
    ("science fiction", &["Sci-fi"]),
    ("science-fiction", &["Sci-fi"]),
    ("sci-fi", &["Sci-fi"]),
    ("action & adventure", &["Action", "Adventure"]),
    ("war & politics", &["War", "Politics"]),
    ("sci-fi & fantasy", &["Sci-fi", "Fantasy"]),
    ("historical", &["History"]),
    ("suspense", &["Thriller"]),
    ("vampire", &["Vampires"]),
    ("super power", &["Superheroes"]),
    ("superhero", &["Superheroes"]),
    ("gourmet", &["Food"]),
    ("slice of life", &["Slice of life"]),
    ("dystopian", &["Dystopia"]),
    ("political", &["Politics"]),
    ("satirical", &["Satire"]),
    ("biographical", &["Biography"]),
    ("romantic", &["Romance"]),
    ("coming-of-age", &["Coming of age"]),
    ("sport", &["Sports"]),
    ("warfare", &["War"]),
    ("school life", &["School"]),
    ("working life", &["Work"]),
    ("cooking", &["Food"]),
    ("zombie", &["Zombies"]),
    ("ghost", &["Ghosts"]),
    ("pirate", &["Pirates"]),
    ("demons", &["Monsters"]),
    ("post apocalypse", &["Post-apocalyptic"]),
];

/// How a genre of Wikidata may end: "dystopian fiction", "superhero film".
const KINDS: &[&str] = &[" fiction", " film", " novel", " literature", " story", " comics", " anime and manga", " television series", " video game", " game"];

/// The stored topics that a Source's genres stand for, in the order received and without repeats.
/// A genre that no stored topic matches is dropped: a Source never makes new topics.
pub fn from_genres(tx: &Transaction, genres: &[String]) -> rusqlite::Result<Vec<String>> {
    Ok(matching(&stored(tx)?, genres))
}

/// Turns the genres of each result into the stored topics.
pub fn known<'a>(conn: &Connection, all: impl Iterator<Item = &'a mut Found>) -> rusqlite::Result<()> {
    let stored = stored(conn)?;
    for f in all.filter(|f| !f.topics.is_empty()) {
        f.topics = matching(&stored, &f.topics);
    }
    Ok(())
}

fn stored(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT name FROM topic ORDER BY id")?.query_map([], |r| r.get::<_, String>(0))?.collect()
}

fn matching(stored: &[String], genres: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for genre in genres.iter().map(|g| g.trim()) {
        let key = genre.to_lowercase();
        let alias = |key: &str| ALIASES.iter().find(|(a, _)| *a == key).map(|(_, n)| n.to_vec());
        let bare = KINDS.iter().find_map(|kind| key.strip_suffix(kind));
        // A topic of the person may have the whole name: "Visual novel".
        let whole = stored.iter().any(|s| s.to_lowercase() == key).then(|| vec![genre]);
        let names: Vec<&str> = whole.or_else(|| alias(&key)).or_else(|| bare.map(|bare| alias(bare).unwrap_or(vec![bare]))).unwrap_or(vec![genre]);
        for name in names {
            // SQLite NOCASE folds ASCII only, so compare with Rust's lowercase.
            let name = name.to_lowercase();
            if let Some(s) = stored.iter().find(|s| s.to_lowercase() == name) {
                if !out.contains(s) {
                    out.push(s.clone());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genres_become_known_topics_and_unknown_ones_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(dir.path()).unwrap();
        let tx = conn.transaction().unwrap();
        let g = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(from_genres(&tx, &g(&["Science Fiction", "Mecha", "action"])).unwrap(), ["Sci-fi", "Action"]);
        assert_eq!(from_genres(&tx, &g(&["Sci-Fi & Fantasy", "Slice of Life", "Fantasy", "Gourmet", "Super Power"])).unwrap(), ["Sci-fi", "Fantasy", "Slice of life", "Food", "Superheroes"]);
        tx.execute("INSERT INTO topic (name) VALUES ('Ação')", []).unwrap();
        assert_eq!(from_genres(&tx, &g(&["AÇÃO"])).unwrap(), ["Ação"]);
        assert_eq!(from_genres(&tx, &g(&["social science fiction", "political fiction", "science fiction", "dystopian fiction", "horror film"])).unwrap(), ["Politics", "Sci-fi", "Dystopia", "Horror"]);
        tx.execute("INSERT INTO topic (name) VALUES ('Visual novel')", []).unwrap();
        assert_eq!(from_genres(&tx, &g(&["Visual Novel"])).unwrap(), ["Visual novel"]);
        assert_eq!(from_genres(&tx, &g(&["Action & Adventure", "War & Politics", "Historical", "Suspense", "Vampire"])).unwrap(), ["Action", "Adventure", "War", "Politics", "History", "Thriller", "Vampires"]);
    }
}
