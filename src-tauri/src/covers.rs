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
fn extension(bytes: &[u8]) -> Option<&'static str> {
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
    let ext = extension(&bytes).ok_or(CoverError::NotAnImage)?;
    let dir = data_dir.join("covers");
    std::fs::create_dir_all(&dir)?;
    let mut millis = now.and_utc().timestamp_millis();
    loop {
        let name = format!("own-{work_id}-{millis}.{ext}");
        match std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(&name)) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(dir.join(&name));
                    return Err(e.into());
                }
                return Ok(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => millis += 1, // never overwrite
            Err(e) => return Err(e.into()),
        }
    }
}

/// After a restore a work can name any text as its cover, so only our own names are ever deleted.
pub fn remove(data_dir: &Path, name: &str) {
    if is_cover_name(name) {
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
