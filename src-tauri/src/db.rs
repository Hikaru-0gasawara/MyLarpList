use std::path::Path;

use rusqlite::{Connection, ErrorCode};

use crate::topics::STARTER;

pub const FILE: &str = "mylarplist.db";

const MIGRATIONS: &[&str] = &[include_str!("../migrations/001.sql")];
pub const LATEST: usize = MIGRATIONS.len();

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the database file is damaged: {0}")]
    Damaged(String),
    #[error("the database file comes from a newer version ({found})")]
    Newer { found: usize },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                OpenError::Damaged(e.to_string())
            }
            _ => OpenError::Sql(e),
        }
    }
}

pub fn version(conn: &Connection) -> rusqlite::Result<usize> {
    conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).map(|v| v as usize)
}

pub fn migrate(conn: &mut Connection, to: usize) -> rusqlite::Result<()> {
    for v in version(conn)?..to.min(LATEST) {
        let tx = conn.transaction()?;
        tx.execute_batch(MIGRATIONS[v])?;
        tx.pragma_update(None, "user_version", (v + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn open(data_dir: &Path) -> Result<Connection, OpenError> {
    std::fs::create_dir_all(data_dir)?;
    let mut conn = Connection::open(data_dir.join(FILE))?;
    // Reading the version first leaves a damaged or newer file untouched:
    // switching to WAL would already write to it.
    let found = version(&conn)?;
    if found > LATEST {
        return Err(OpenError::Newer { found });
    }
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut conn, LATEST)?;
    if found == 0 {
        let tx = conn.transaction()?;
        for name in STARTER {
            tx.execute("INSERT INTO topic (name) VALUES (?1)", [name])?;
        }
        tx.commit()?;
    }
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_and_reopens() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(dir.path()).unwrap();
        assert_eq!(version(&conn).unwrap(), LATEST);
        let n: i64 = conn.query_row("SELECT count(*) FROM topic", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, STARTER.len());
        drop(conn);
        let conn = open(dir.path()).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM topic", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, STARTER.len());
    }

    #[test]
    fn damaged_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        std::fs::write(&path, b"not a database").unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Damaged(_))));
        assert_eq!(std::fs::read(&path).unwrap(), b"not a database");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn newer_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 999).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Newer { found: 999 })));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(version(&Connection::open(&path).unwrap()).unwrap(), 999);
    }
}
