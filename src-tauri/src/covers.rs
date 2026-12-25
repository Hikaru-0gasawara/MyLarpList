use std::io::{Read, Write};
use std::path::Path;

use chrono::NaiveDateTime;

use crate::backup::is_cover_name;

const MAX_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum CoverError {
    #[error("That file is not a PNG, JPEG or WebP image. Choose another file.")]
    NotAnImage,
    #[error("That image is larger than 10 MB. Choose a smaller one.")]
    TooBig,
    #[error("The cover could not be read or saved. Details: {0}.")]
    Io(#[from] std::io::Error),
}

/// The type comes from the first bytes, never from the file name.
pub(crate) fn extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xFF\xD8\xFF") {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Copies an image into `<data_dir>/covers` as `own-<work id>-<milliseconds>.<ext>` and returns the name.
pub fn import(data_dir: &Path, work_id: i64, source: &Path, now: NaiveDateTime) -> Result<String, CoverError> {
    let file = std::fs::File::open(source)?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(CoverError::TooBig);
    }
    let mut bytes = Vec::new();
    // The file may grow after the size check, so the read itself is capped too.
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(CoverError::TooBig);
    }
    save_own(data_dir, work_id, &bytes, now)
}

/// The same for a picture that is already read. 0 for the work: of a Folder.
pub fn save_own(data_dir: &Path, work_id: i64, bytes: &[u8], now: NaiveDateTime) -> Result<String, CoverError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(CoverError::TooBig);
    }
    let ext = extension(bytes).ok_or(CoverError::NotAnImage)?;
    Ok(write_new(data_dir, "own", work_id, bytes, ext, now)?)
}

/// A photo of a Note, or of a Canvas with 0 for the work, as `own-<work id>-0-<milliseconds>.<ext>`: the shape of an own cover, so it goes into the backups.
pub fn save_photo(data_dir: &Path, work_id: i64, bytes: &[u8], now: NaiveDateTime) -> Result<String, CoverError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(CoverError::TooBig);
    }
    let ext = extension(bytes).ok_or(CoverError::NotAnImage)?;
    Ok(write_new(data_dir, &format!("own-{work_id}"), 0, bytes, ext, now)?)
}

/// Whether a file of `covers` is the photo of a Note or of a Canvas.
pub fn is_photo(name: &str) -> bool {
    is_cover_name(name) && name.split('-').count() == 4 && name.split('-').nth(2) == Some("0")
}

/// A cover a Source gave, as `src-<work id>-<milliseconds>.<ext>`. Never goes into a backup or an export.
pub fn save_source_cover(data_dir: &Path, work_id: i64, bytes: &[u8], ext: &str, now: NaiveDateTime) -> std::io::Result<String> {
    write_new(data_dir, "src", work_id, bytes, ext, now)
}

fn write_new(data_dir: &Path, prefix: &str, work_id: i64, bytes: &[u8], ext: &str, now: NaiveDateTime) -> std::io::Result<String> {
    let dir = data_dir.join("covers");
    std::fs::create_dir_all(&dir)?;
    let mut millis = now.and_utc().timestamp_millis();
    loop {
        let name = format!("{prefix}-{work_id}-{millis}.{ext}");
        match std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(&name)) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(dir.join(&name));
                    return Err(e);
                }
                return Ok(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => millis += 1, // never overwrite
            Err(e) => return Err(e),
        }
    }
}

fn thumb_stem(url: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A search thumbnail in `<data>/search`, named by a hash of its address. Returns the name.
pub fn save_thumb(data_dir: &Path, url: &str, bytes: &[u8], ext: &str) -> std::io::Result<String> {
    let name = format!("{}.{ext}", thumb_stem(url));
    let dir = data_dir.join("search");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(&name), bytes)?;
    Ok(name)
}

/// The name of the thumbnail already saved for an address, if any.
pub fn find_thumb(data_dir: &Path, url: &str) -> Option<String> {
    let stem = thumb_stem(url);
    ["png", "jpg", "webp"].iter().map(|ext| format!("{stem}.{ext}")).find(|name| data_dir.join("search").join(name).is_file())
}

/// Thumbnails live only until the next start.
pub fn clear_thumbs(data_dir: &Path) {
    let dir = data_dir.join("search");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
}

/// After a restore a work can name any text as its cover, so only our own names are ever deleted: `own-…` and `src-…`.
pub fn remove(data_dir: &Path, name: &str) {
    let source_cover = name.strip_prefix("src-").is_some_and(|rest| is_cover_name(&format!("own-{rest}")));
    if is_cover_name(name) || source_cover {
        let _ = std::fs::remove_file(data_dir.join("covers").join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap().and_hms_opt(10, 30, 0).unwrap()
    }

    fn cover_files(dir: &Path) -> Vec<String> {
        match std::fs::read_dir(dir.join("covers")) {
            Ok(r) => r.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(),
            Err(_) => vec![],
        }
    }

    #[test]
    fn accepts_by_content() {
        let data = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        let samples: [(&[u8], &str); 3] = [
            (b"\x89PNG\r\n\x1a\n....", "png"),
            (b"\xFF\xD8\xFF\xE0....", "jpg"),
            (b"RIFF\x10\x00\x00\x00WEBPVP8 ", "webp"),
        ];
        for (i, (bytes, ext)) in samples.iter().enumerate() {
            // the extension on disk lies on purpose
            let path = src.path().join(format!("picture{i}.dat"));
            std::fs::write(&path, bytes).unwrap();
            let name = import(data.path(), 7, &path, now()).unwrap();
            let millis = now().and_utc().timestamp_millis();
            assert_eq!(name, format!("own-7-{millis}.{ext}"));
            assert!(is_cover_name(&name));
            assert_eq!(std::fs::read(data.path().join("covers").join(&name)).unwrap(), *bytes);
        }
    }

    #[test]
    fn same_millisecond_never_overwrites() {
        let data = tempfile::tempdir().unwrap();
        let src = data.path().join("a.png");
        std::fs::write(&src, b"\x89PNG\r\n\x1a\nA").unwrap();
        let first = import(data.path(), 1, &src, now()).unwrap();
        let second = import(data.path(), 1, &src, now()).unwrap();
        assert_ne!(first, second);
        assert_eq!(cover_files(data.path()).len(), 2);
    }

    #[test]
    fn refuses_disguised_file() {
        let data = tempfile::tempdir().unwrap();
        let path = data.path().join("cover.jpg");
        std::fs::write(&path, b"MZ\x90\x00 not an image").unwrap();
        assert!(matches!(import(data.path(), 1, &path, now()), Err(CoverError::NotAnImage)));
        assert!(cover_files(data.path()).is_empty());
        let short = data.path().join("short.png");
        std::fs::write(&short, b"RIFF").unwrap();
        assert!(matches!(import(data.path(), 1, &short, now()), Err(CoverError::NotAnImage)));
    }

    #[test]
    fn refuses_big_file() {
        let data = tempfile::tempdir().unwrap();
        let path = data.path().join("big.png");
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.resize(10 * 1024 * 1024, 0);
        std::fs::write(&path, &bytes).unwrap();
        assert!(import(data.path(), 1, &path, now()).is_ok()); // exactly 10 MB is fine
        bytes.push(0);
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(import(data.path(), 1, &path, now()), Err(CoverError::TooBig)));
        assert_eq!(cover_files(data.path()).len(), 1);
    }

    #[test]
    fn missing_source_is_an_io_error() {
        let data = tempfile::tempdir().unwrap();
        let r = import(data.path(), 1, &data.path().join("nope.png"), now());
        assert!(matches!(r, Err(CoverError::Io(_))));
    }

    #[test]
    fn remove_only_own() {
        let data = tempfile::tempdir().unwrap();
        std::fs::write(data.path().join("mylarplist.db"), b"db").unwrap();
        std::fs::create_dir(data.path().join("covers")).unwrap();
        std::fs::write(data.path().join("covers").join("keep.png"), b"x").unwrap();
        std::fs::write(data.path().join("covers").join("own-1-2.png"), b"x").unwrap();
        for name in ["../mylarplist.db", "keep.png", "own-1-2.png/../../mylarplist.db", "", "own-1-2.png"] {
            remove(data.path(), name);
        }
        assert!(data.path().join("mylarplist.db").exists());
        assert!(data.path().join("covers").join("keep.png").exists());
        assert!(!data.path().join("covers").join("own-1-2.png").exists());
    }

    #[test]
    fn source_covers_never_go_into_a_backup_or_an_export() {
        assert!(!is_cover_name("src-1-2.png"));
        let data = tempfile::tempdir().unwrap();
        let conn = crate::db::open(data.path()).unwrap();
        let name = save_source_cover(data.path(), 1, b"\x89PNG\r\n\x1a\nA", "png", now()).unwrap();
        assert_eq!(name, format!("src-1-{}.png", now().and_utc().timestamp_millis()));
        assert_ne!(save_source_cover(data.path(), 1, b"\x89PNG\r\n\x1a\nB", "png", now()).unwrap(), name, "same millisecond never overwrites");
        assert_eq!(cover_files(data.path()).len(), 2);
        std::fs::write(data.path().join("covers").join("own-1-1.png"), b"x").unwrap();
        let zip = data.path().join("copy.zip");
        crate::backup::write_zip(&conn, data.path(), &zip).unwrap();
        let archive = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let names: Vec<_> = archive.file_names().map(|n| n.unwrap().into_owned()).collect();
        assert!(names.iter().any(|n| n == "covers/own-1-1.png"), "{names:?}");
        assert!(!names.iter().any(|n| n.contains("src-")), "{names:?}");
    }

    #[test]
    fn remove_deletes_source_covers_too_but_only_their_shape() {
        let data = tempfile::tempdir().unwrap();
        let name = save_source_cover(data.path(), 4, b"x", "jpg", now()).unwrap();
        for bad in ["src-4-x.jpg", "src-../mylarplist.db", "src-4-1.png/../../x"] {
            remove(data.path(), bad);
        }
        assert!(data.path().join("covers").join(&name).exists());
        remove(data.path(), &name);
        assert!(!data.path().join("covers").join(&name).exists());
    }

    #[test]
    fn thumbs_are_cleared_at_start() {
        let data = tempfile::tempdir().unwrap();
        let a = save_thumb(data.path(), "https://image.tmdb.org/a.jpg", b"1", "jpg").unwrap();
        let b = save_thumb(data.path(), "https://image.tmdb.org/b.jpg", b"2", "jpg").unwrap();
        assert_ne!(a, b);
        assert!(a.len() == 20 && a.ends_with(".jpg"), "{a}");
        assert_eq!(a, save_thumb(data.path(), "https://image.tmdb.org/a.jpg", b"1", "jpg").unwrap());
        assert!(data.path().join("search").join(&a).exists());
        clear_thumbs(data.path());
        assert!(!data.path().join("search").join(&a).exists());
        assert!(data.path().join("search").is_dir());
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        for e in [CoverError::NotAnImage, CoverError::TooBig, CoverError::Io(std::io::Error::other("disk full"))] {
            whole_sentence(&e);
        }
    }
}
