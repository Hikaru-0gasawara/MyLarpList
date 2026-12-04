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
