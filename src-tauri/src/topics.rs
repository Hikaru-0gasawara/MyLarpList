use rusqlite::{params, Transaction};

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
];

/// The stored topics that a Source's genres stand for, in the order received and without repeats.
/// A genre that no stored topic matches is dropped: a Source never makes new topics.
pub fn from_genres(tx: &Transaction, genres: &[String]) -> rusqlite::Result<Vec<String>> {
    let stored = tx.prepare("SELECT name FROM topic ORDER BY id")?.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out: Vec<String> = Vec::new();
    for genre in genres.iter().map(|g| g.trim()) {
        let key = genre.to_lowercase();
        let names: Vec<&str> = ALIASES.iter().find(|(a, _)| *a == key).map_or(vec![genre], |(_, n)| n.to_vec());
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
    Ok(out)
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
        assert_eq!(from_genres(&tx, &g(&["Action & Adventure", "War & Politics", "Historical", "Suspense", "Vampire"])).unwrap(), ["Action", "Adventure", "War", "Politics", "History", "Thriller", "Vampires"]);
    }
}
