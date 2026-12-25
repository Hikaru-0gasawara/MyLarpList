//! Opens the files the person chose and tells which service each one is from, by what is in it: names get changed.
use std::io::{Cursor, Read};
use std::path::PathBuf;

use chrono::NaiveDate;
use serde_json::Value;

use super::csv::Table;
use super::{books, games, mal, podcasts, screen, ImportError, Told};
use crate::sources::xml;

/// A file, and all that comes out of it. The size that a zip says of its files is not believed: what comes out is counted.
const FILE_LIMIT: u64 = 64 << 20;
const OUT_LIMIT: u64 = 256 << 20;
const FILES_IN_ZIP: usize = 5000;

/// Everything the files tell, one entry for each work. One that cannot be read stops the import: half of a history looks like all of it.
pub fn files(paths: &[PathBuf], today: NaiveDate) -> Result<Told, ImportError> {
    let mut told = Told::default();
    // The files of Trakt that are in no zip: together they are one export, and each may be only a page.
    let mut trakt = vec![];
    for path in paths {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let io = |e| ImportError::Io(name.clone(), e);
        let bytes = limited(std::fs::File::open(path).map_err(io)?, FILE_LIMIT).map_err(io)?.ok_or_else(|| ImportError::TooBig(name.clone()))?;
        let before = trakt.len();
        let one = file(&name, bytes, &mut trakt)?;
        if trakt.len() == before {
            told.add(some(name, one)?);
        }
    }
    if let Some((stem, _)) = trakt.first() {
        told.add(some(format!("{stem}.json"), screen::trakt(trakt))?);
    }
    told.settle(today);
    Ok(told)
}

fn some(name: String, told: Told) -> Result<Told, ImportError> {
    if told.entries.is_empty() && told.left.is_empty() { Err(ImportError::Empty(name)) } else { Ok(told) }
}

/// None: there is more than this.
fn limited(from: impl Read, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    from.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

/// What one file tells. One of Trakt goes to `trakt`, to be read with the others.
fn file(name: &str, bytes: Vec<u8>, trakt: &mut Vec<(String, Value)>) -> Result<Told, ImportError> {
    if bytes.starts_with(b"PK\x03\x04") {
        return zip(name, bytes);
    }
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let out = limited(flate2::read::GzDecoder::new(&bytes[..]), OUT_LIMIT).map_err(|_| ImportError::Damaged(name.to_owned()))?;
        return plain(name, &out.ok_or_else(|| ImportError::TooBig(name.to_owned()))?, trakt);
    }
    plain(name, &bytes, trakt)
}

fn zip(name: &str, bytes: Vec<u8>) -> Result<Told, ImportError> {
    let bad = || ImportError::Damaged(name.to_owned());
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    if archive.len() > FILES_IN_ZIP {
        return Err(ImportError::TooBig(name.to_owned()));
    }
    let (mut told, mut trakt, mut room, mut known) = (Told::default(), vec![], OUT_LIMIT, false);
    for i in 0..archive.len() {
        let inside = archive.by_index(i).map_err(|_| bad())?;
        let path = inside.name().map_err(|_| bad())?.replace('\\', "/");
        let (stem, ending) = path.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(s, e)| (s.to_owned(), e.to_lowercase())).unwrap_or_default();
        // Only what is wanted is opened. The rest says who the person is, or is what they deleted.
        let private = path.split('/').any(|p| ["deleted", "orphaned", "__MACOSX"].contains(&p)) || ["profile", "comments"].contains(&stem.as_str());
        let of_trakt = ending == "json" && screen::trakt_wants(&stem);
        let wanted = ["csv", "xml", "opml", "gz"].contains(&ending.as_str()) || of_trakt || ending == "json" && stem.to_lowercase().starts_with("simkl");
        if private || !wanted {
            continue;
        }
        let bytes = limited(inside, room).map_err(|_| bad())?.ok_or_else(|| ImportError::TooBig(name.to_owned()))?;
        room -= bytes.len() as u64;
        if of_trakt {
            trakt.push((stem, serde_json::from_slice(&bytes).map_err(|_| bad())?));
            continue;
        }
        // A zip may also hold tables that are of no use here.
        match file(&path, bytes, &mut trakt) {
            Ok(one) => {
                known = true;
                told.add(one);
            }
            Err(ImportError::Unknown(_)) => {}
            Err(ImportError::TooBig(_)) => return Err(ImportError::TooBig(name.to_owned())),
            Err(_) => return Err(bad()),
        }
    }
    if !trakt.is_empty() {
        told.add(screen::trakt(trakt));
    } else if !known {
        return Err(ImportError::Unknown(name.to_owned()));
    }
    Ok(told)
}

/// The text of a file. One saved again by a spreadsheet may be in the old encoding of Windows: then most of its letters are no UTF-8.
fn text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let read = String::from_utf8_lossy(bytes);
    let lost = read.matches('\u{fffd}').count();
    let good = read.chars().filter(|c| !c.is_ascii()).count() - lost;
    if lost > good { xml::old(bytes) } else { read.into_owned() }
}

fn plain(name: &str, bytes: &[u8], trakt: &mut Vec<(String, Value)>) -> Result<Told, ImportError> {
    let unknown = || ImportError::Unknown(name.to_owned());
    if bytes.contains(&0) {
        return Err(unknown());
    }
    let text = text(bytes);
    let start: String = text.chars().take(4096).collect();
    let xml = start.contains("<myanimelist") || start.contains("<opml");
    if xml {
        // No list has these. They can name other files, or grow without end.
        if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
            return Err(ImportError::Damaged(name.to_owned()));
        }
        return if start.contains("<myanimelist") { mal::read(name, &text) } else { podcasts::read(name, &text) };
    }
    if start.trim_start().starts_with(['{', '[']) {
        let v: Value = serde_json::from_str(&text).map_err(|_| ImportError::Damaged(name.to_owned()))?;
        if ["movies", "shows", "anime"].iter().any(|k| v[k].is_array()) {
            return Ok(screen::simkl(&v));
        }
        // One file out of the zip of Trakt.
        let stem = name.rsplit('/').next().unwrap_or(name).trim_end_matches(".json");
        if !v.is_array() || !screen::trakt_wants(stem) {
            return Err(unknown());
        }
        trakt.push((stem.to_owned(), v));
        return Ok(Told::default());
    }
    let t = Table::read(&text).ok_or_else(|| ImportError::TooBig(name.to_owned()))?;
    let is = |names: &[&str]| t.has(names);
    Ok(if is(&["objectid", "collid"]) {
        games::boardgamegeek(&t)
    } else if is(&["title", "hardcover book id"]) {
        books::hardcover(&t)
    } else if is(&["title", "exclusive shelf"]) {
        books::goodreads(&t)
    } else if is(&["title", "read status", "star rating"]) {
        books::storygraph(&t)
    } else if is(&["title", "retired notes", "playthrough"]) {
        games::howlongtobeat(&t)
    } else if is(&["const", "title type"]) {
        screen::imdb(name, &t)
    } else if is(&["name", "letterboxd uri"]) || screen::is_letterboxd_list(&t) {
        screen::letterboxd(name, &t)
    } else {
        return Err(unknown());
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::works::Status;

    fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = zip::ZipWriter::new(Cursor::new(vec![]));
        for (name, text) in files {
            out.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(text.as_bytes()).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    fn read(files_: &[(&str, &[u8])]) -> Result<Told, ImportError> {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = files_.iter().map(|(name, bytes)| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }).collect();
        files(&paths, "2026-12-23".parse().unwrap())
    }

    const MAL: &str = "<?xml version=\"1.0\"?><myanimelist><anime><series_animedb_id>9</series_animedb_id><series_title>Tide</series_title><my_status>Completed</my_status></anime></myanimelist>";

    #[test]
    fn a_zip_is_read_by_what_it_holds() {
        let letterboxd = zipped(&[
            ("letterboxd-x/profile.csv", "Date Joined,Username,Email Address\n2020-01-01,x,x@example.com\n"),
            ("letterboxd-x/watched.csv", "Date,Name,Year,Letterboxd URI\n2024-01-05,Heat,1995,u\n"),
            ("letterboxd-x/deleted/diary.csv", "Date,Name,Year,Letterboxd URI,Rating,Rewatch,Tags,Watched Date\n2024-01-05,Gone,1995,u,,,,2024-01-05\n"),
            ("letterboxd-x/other.csv", "a,b\n1,2\n"),
        ]);
        let told = read(&[("anything.bin", &letterboxd)]).unwrap();
        assert_eq!((told.services.as_slice(), told.entries.len(), told.entries[0].title.as_str()), (&["letterboxd"][..], 1, "Heat"));
        let trakt = zipped(&[
            ("trakt/user-settings.json", "not even json"),
            ("trakt/watched-history.json", r#"[{"id":1,"watched_at":"2024-02-10T12:00:00.000Z","type":"movie","movie":{"title":"Heat","year":1995,"ids":{"imdb":"tt0113277"}}}]"#),
        ]);
        let both = read(&[("t.zip", &trakt), ("l.zip", &letterboxd)]).unwrap();
        assert_eq!((both.services.as_slice(), both.entries.len(), both.entries[0].passes.len()), (&["trakt", "letterboxd"][..], 1, 1), "one film, told by two services");
        assert!(matches!(read(&[("x.zip", &zipped(&[("readme.txt", "hi")]))]), Err(ImportError::Unknown(_))));
        assert!(matches!(read(&[("x.zip", &trakt[..trakt.len() / 2])]), Err(ImportError::Damaged(_))));
    }

    #[test]
    fn each_format_is_known_by_its_content() {
        let mut gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        gz.write_all(MAL.as_bytes()).unwrap();
        let one = |bytes: &[u8]| read(&[("export (1)", bytes)]).map(|t| (t.services[0], t.entries.len()));
        assert_eq!(one(&gz.finish().unwrap()).unwrap(), ("myanimelist", 1));
        assert_eq!(one(MAL.as_bytes()).unwrap(), ("myanimelist", 1));
        assert_eq!(one(b"\xef\xbb\xbfTitle,Author,Exclusive Shelf\r\nTide,Ana,read\r\n").unwrap(), ("goodreads", 1));
        assert_eq!(one(b"Title,Read Status,Star Rating\nTide,read,4\n").unwrap(), ("storygraph", 1));
        assert_eq!(one(b"Title,Hardcover Book ID,Status\nTide,1,Read\n").unwrap(), ("hardcover", 1));
        assert_eq!(one(b"objectname,objectid,collid\nTide,1,1\n").unwrap(), ("boardgamegeek", 1));
        assert_eq!(one(br#"{"movies":[{"status":"completed","movie":{"title":"Heat","year":1995,"ids":{}}}]}"#).unwrap(), ("simkl", 1));
        assert_eq!(one(b"<opml><body><outline text='Tide' xmlUrl='https://x.example/f'/></body></opml>").unwrap(), ("opml", 1));
    }

    #[test]
    fn what_is_no_list_says_why() {
        let one = |bytes: &[u8]| read(&[("x.csv", bytes)]).unwrap_err().to_string();
        assert!(one(b"a,b\n1,2\n").contains("not a file this app can import"));
        assert!(one(b"\x89PNG\0\0").contains("not a file this app can import"));
        assert!(one(b"Title,Exclusive Shelf\n").contains("no works"));
        assert!(one(b"{\"movies\": [").contains("damaged"));
        assert!(one(b"<!DOCTYPE x [<!ENTITY a \"b\">]><myanimelist><anime/></myanimelist>").contains("damaged"));
        assert!(read(&[("gone", b"")]).unwrap_err().to_string().contains("not a file"));
    }

    #[test]
    fn the_pages_of_trakt_are_one_export_out_of_the_zip_too() {
        let seen = |id: u32, number: u32| format!(r#"[{{"id":{id},"watched_at":"2024-02-0{number}T12:00:00.000Z","type":"episode","episode":{{"season":1,"number":{number}}},"show":{{"title":"Tide","year":2022,"ids":{{"trakt":7}},"aired_episodes":2}}}}]"#);
        let (one, two) = (seen(1, 1), seen(2, 2));
        let list = br#"[{"name":"Top","ids":{"trakt":4,"slug":"top"}}]"#;
        let told = read(&[("watched-history-1.json", one.as_bytes()), ("lists-lists.json", list), ("watched-history-2.json", two.as_bytes())]).unwrap();
        assert_eq!((told.entries.len(), told.entries[0].status, told.entries[0].done), (1, Some(Status::Finished), 2), "the two halves of a show");
        assert!(matches!(read(&[("lists-lists.json", list)]), Err(ImportError::Empty(name)) if name == "lists-lists.json"));
    }

    #[test]
    fn a_text_in_an_old_encoding_is_read_once() {
        let told = read(&[("p.opml", b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><opml><body><outline text=\"N\xe3o\" xmlUrl=\"https://x.example/f\"/></body></opml>")]).unwrap();
        assert_eq!(told.entries[0].title, "N\u{e3}o");
    }

    #[test]
    fn a_table_saved_by_an_old_spreadsheet_keeps_its_letters() {
        let told = read(&[("g.csv", b"Title;Author;Exclusive Shelf;Date Read\nO cora\xe7\xe3o;Jo\xe3o;read;14/03/2024\n")]).unwrap();
        let e = &told.entries[0];
        assert_eq!((e.title.as_str(), e.creator.as_str(), e.status, e.passes[0].finished), ("O coração", "João", Some(Status::Finished), "2024-03-14".parse().ok()));
    }
}
