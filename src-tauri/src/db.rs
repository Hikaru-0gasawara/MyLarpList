use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction};

use crate::backup::{self, BackupError};
use crate::topics::STARTER;

pub const FILE: &str = "mylarplist.db";

pub(crate) const MIGRATIONS: &[&str] = &[include_str!("../migrations/001.sql")];
pub const LATEST: usize = MIGRATIONS.len();

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("The list file is damaged. Details: {0}.")]
    Damaged(String),
    #[error("The list file was saved by a newer version of MyLarpList (data version {found}). Update MyLarpList to open it.")]
    Newer { found: usize },
    #[error("A copy could not be saved before updating the list, so nothing was changed. {0}")]
    Backup(#[from] BackupError),
    #[error("The list file or its folder could not be used. Details: {0}.")]
    Io(#[from] std::io::Error),
    #[error("The list could not be opened. Details: {0}.")]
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

fn apply(tx: &Transaction, from: usize, to: usize, migrations: &[&str]) -> rusqlite::Result<()> {
    for v in from..to.min(migrations.len()) {
        tx.execute_batch(migrations[v])?;
        tx.pragma_update(None, "user_version", (v + 1) as i64)?;
    }
    Ok(())
}

/// Does not insert the starter topics: restoring a backup uses this.
pub fn migrate(conn: &mut Connection, to: usize) -> rusqlite::Result<()> {
    migrate_with(conn, to, MIGRATIONS)
}

fn migrate_with(conn: &mut Connection, to: usize, migrations: &[&str]) -> rusqlite::Result<()> {
    for v in version(conn)?..to.min(migrations.len()) {
        let tx = conn.transaction()?;
        apply(&tx, v, v + 1, migrations)?;
        tx.commit()?;
    }
    Ok(())
}

/// Looks at an existing file without any chance of writing to it.
/// A read-only connection never checkpoints a -wal into the main file.
fn inspect(path: &Path, latest: usize) -> Result<usize, OpenError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let found = version(&conn)?;
    if found > latest {
        return Err(OpenError::Newer { found });
    }
    let report: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if report != "ok" {
        return Err(OpenError::Damaged(report));
    }
    Ok(found)
}

pub fn open(data_dir: &Path) -> Result<Connection, OpenError> {
    open_with(data_dir, MIGRATIONS)
}

pub(crate) fn open_with(data_dir: &Path, migrations: &[&str]) -> Result<Connection, OpenError> {
    let latest = migrations.len();
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join(FILE);
    let found = if path.exists() { inspect(&path, latest)? } else { 0 };
    let mut conn = Connection::open(&path)?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    if found == 0 {
        // One transaction, so a crash cannot leave a new file without its starter topics.
        let tx = conn.transaction()?;
        apply(&tx, 0, latest, migrations)?;
        for name in STARTER {
            tx.execute("INSERT INTO topic (name) VALUES (?1)", [name])?;
        }
        tx.commit()?;
    } else {
        if found < latest {
            // If the copy cannot be written, the update does not happen.
            let base = format!("before-update-v{found}-{}", chrono::Local::now().format("%Y-%m-%d"));
            backup::write_zip(&conn, data_dir, &backup::unused_name(&data_dir.join("backups"), &base))?;
        }
        migrate_with(&mut conn, latest, migrations)?;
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

    fn copy_dir(from: &Path, to: &Path) {
        for f in std::fs::read_dir(from).unwrap() {
            let f = f.unwrap();
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }

    #[test]
    fn newer_wal_file_is_kept() {
        let live = tempfile::tempdir().unwrap();
        let conn = open(live.path()).unwrap();
        conn.execute("INSERT INTO topic (name) VALUES ('Extra')", []).unwrap();
        conn.pragma_update(None, "user_version", 999).unwrap();
        // Copy while open: the version bump still lives only in the -wal.
        let dir = tempfile::tempdir().unwrap();
        copy_dir(live.path(), dir.path());
        drop(conn);
        let path = dir.path().join(FILE);
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Newer { found: 999 })));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn corrupt_content_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(dir.path()).unwrap();
        for i in 0..2000 {
            conn.execute("INSERT INTO topic (name) VALUES (?1)", [format!("Topic number {i} with some padding text")]).unwrap();
        }
        drop(conn);
        let path = dir.path().join(FILE);
        let mut bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 8 * 4096);
        let mid = bytes.len() / 2;
        bytes[mid..mid + 4096].fill(0xFF);
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(open(dir.path()), Err(OpenError::Damaged(_))));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn good_file_with_pending_wal_opens() {
        let live = tempfile::tempdir().unwrap();
        let conn = open(live.path()).unwrap();
        conn.execute("INSERT INTO topic (name) VALUES ('Last write')", []).unwrap();
        let dir = tempfile::tempdir().unwrap();
        copy_dir(live.path(), dir.path());
        let copy = open(dir.path()).unwrap();
        let n: i64 = copy.query_row("SELECT count(*) FROM topic WHERE name = 'Last write'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        let errors = [
            OpenError::Damaged("file is not a database".into()),
            OpenError::Newer { found: 9 },
            OpenError::Backup(BackupError::NotABackup),
            OpenError::Io(std::io::Error::other("disk full")),
            OpenError::Sql(rusqlite::Error::QueryReturnedNoRows),
        ];
        for e in &errors {
            whole_sentence(e);
        }
        // the inner sentence is kept whole, with its reason and no doubled period
        let t = OpenError::Backup(BackupError::FolderMissing("C:/x".into())).to_string();
        assert!(t.ends_with("The backup folder C:/x does not exist. Choose another folder."), "{t}");
        assert!(!t.contains(".."), "{t}");
    }
}
