//! Audiobookshelf gives no file: what was listened to is read from the server of the person, with the address and the key they type. Both are used once and kept nowhere.
use std::collections::BTreeMap;

use chrono::{DateTime, Local, NaiveDate};
use serde_json::{json, Value};

use super::podcasts::feed_key;
use super::{isbn, Entry, Pass, Told};
use crate::net::{at_home, Fetch, NetError};
use crate::works::{MediaType, Status};

/// How many items one call asks for.
const SOME: usize = 100;

/// The address of the server out of what was typed, which may be one copied from the browser.
fn base(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let full = match typed.split_once("://") {
        Some(_) => typed.to_owned(),
        None => {
            let home = at_home(&format!("http://{typed}"));
            format!("{}://{typed}", if home { "http" } else { "https" })
        }
    };
    let uri: ureq::http::Uri = full.parse().ok()?;
    let (scheme, site) = (uri.scheme_str()?, uri.authority()?.as_str());
    if !matches!(scheme, "http" | "https") || site.contains('@') {
        return None;
    }
    let mut path = uri.path();
    for page in ["/login", "/library", "/item", "/config", "/account"] {
        path = path.find(page).map_or(path, |at| &path[..at]);
    }
    Some(format!("{scheme}://{site}{}", path.trim_end_matches('/')))
}

/// What a failure means here.
fn said(e: NetError) -> NetError {
    match e {
        NetError::Status(401 | 403) => NetError::Said("The server did not accept that key. Make another in Audiobookshelf, under Settings, API Keys."),
        NetError::Status(300..=399) => NetError::Said("The server sends that address somewhere else. Open it in the browser and use the address where it ends."),
        NetError::Status(404) | NetError::Unreadable => NetError::Said("There is no Audiobookshelf at that address."),
        NetError::NoAnswer => NetError::Said("The server did not answer. Check the address, and that this computer is on the same network."),
        e => e,
    }
}

pub fn read(f: &dyn Fetch, address: &str, key: &str) -> Result<Told, NetError> {
    let base = base(address).ok_or(NetError::Said("That is not the address of a server. It looks like http://192.168.0.10:13378."))?;
    let key = key.trim();
    if key.is_empty() {
        return Err(NetError::Said("Type the key of the server."));
    }
    let ask = |path: &str, body: Option<&str>| {
        let reply = f.own(&format!("{base}/api/{path}"), key, body)?;
        serde_json::from_slice::<Value>(&reply.body).map_err(|_| NetError::Unreadable)
    };
    let me = ask("me", None).map_err(said)?;
    let mut told = Told::from("audiobookshelf");
    let mut heard: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for row in me["mediaProgress"].as_array().ok_or(NetError::Unreadable).map_err(said)? {
        if let Some(id) = row["libraryItemId"].as_str() {
            heard.entry(id).or_default().push(row);
        }
    }
    let items = |ids: &[&str]| ask("items/batch/get", Some(&json!({ "libraryItemIds": ids }).to_string())).map(|mut r| r["libraryItems"].take());
    let ids: Vec<&str> = heard.keys().copied().collect();
    let mut found = 0;
    for some in ids.chunks(SOME) {
        let all = match items(some) {
            // One item that the key may not open closes the whole answer.
            Err(NetError::Status(403)) => {
                let mut all = vec![];
                for id in some {
                    match items(&[*id]) {
                        Ok(one) => all.extend(one.as_array().cloned().unwrap_or_default()),
                        Err(NetError::Status(403)) => {}
                        Err(e) => return Err(said(e)),
                    }
                }
                all
            }
            other => other.map_err(said)?.as_array().cloned().unwrap_or_default(),
        };
        for item in &all {
            let Some(rows) = item["id"].as_str().and_then(|id| heard.get(id)) else { continue };
            found += 1;
            let title = item["media"]["metadata"]["title"].as_str().unwrap_or_default();
            match entry(item, title, rows) {
                Some(e) => told.entries.push(e),
                None => told.leave(title, "You had not started it."),
            }
        }
    }
    if ids.len() > found {
        told.leave(&format!("Items of the server: {}", ids.len() - found), "They are no longer there, or your key may not open them.");
    }
    Ok(told)
}

/// The day of a moment in milliseconds.
fn day(v: &Value) -> Option<NaiveDate> {
    let at = DateTime::from_timestamp_millis(v.as_i64()?)?;
    (at.timestamp() > 31_536_000).then(|| at.with_timezone(&Local).date_naive())
}

/// None: nothing of it was heard or read.
fn entry(item: &Value, title: &str, rows: &[&Value]) -> Option<Entry> {
    let (media, meta) = (&item["media"], &item["media"]["metadata"]);
    let words = |v: &Value| v.as_str().unwrap_or_default().trim().to_owned();
    let over = |r: &Value| r["isFinished"] == true;
    let part = |r: &Value| [&r["progress"], &r["ebookProgress"]].iter().filter_map(|p| p.as_f64()).fold(0.0, f64::max).min(1.0);
    if !rows.iter().any(|r| over(r) || part(r) > 0.0) {
        return None;
    }
    if item["mediaType"] == "podcast" {
        let mut e = Entry::new(MediaType::Podcast, title);
        e.creator = words(&meta["author"]);
        e.feed = meta["feedUrl"].as_str().map(feed_key);
        // The app that filled it wrote a number or a text.
        let id = meta["itunesId"].as_u64().map_or_else(|| words(&meta["itunesId"]), |n| n.to_string());
        if id.bytes().all(|b| b.is_ascii_digit()) {
            e.code("itunes", id);
        }
        // The server only has the episodes it downloaded, so the end of the show is not known.
        e.status = Some(Status::InProgress);
        e.begun = rows.iter().filter_map(|r| day(&r["startedAt"])).min();
        e.done = rows.iter().filter(|r| over(r)).count() as u32;
        return Some(e);
    }
    let minutes = media["duration"].as_f64().filter(|d| *d > 0.0).map(|d| (d / 60.0).round().max(1.0) as u32);
    let mut e = Entry::new(if minutes.is_some() { MediaType::Audiobook } else { MediaType::Book }, title);
    e.creator = words(&meta["authorName"]);
    e.year = words(&meta["publishedYear"]).get(..4).and_then(|y| y.parse().ok());
    e.isbn.extend(isbn(&words(&meta["isbn"])));
    e.total = minutes;
    let row = rows.iter().find(|r| over(r)).or(rows.first())?;
    // The server writes the start when it writes the row: of a book marked as finished by hand, that is the same moment.
    let (started, finished) = (day(&row["startedAt"]), day(&row["finishedAt"]));
    if over(row) {
        e.status = Some(Status::Finished);
        e.passes = vec![Pass { started: started.filter(|s| finished.is_some_and(|f| *s < f)), finished }];
    } else {
        e.status = Some(Status::InProgress);
        e.begun = started;
        e.done = minutes.map_or(0, |m| (f64::from(m) * part(row)) as u32);
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;

    #[test]
    fn an_address_is_read_as_typed_or_as_copied() {
        for (typed, is) in [
            ("192.168.0.10:13378", "http://192.168.0.10:13378"),
            (" http://nas.local:13378/audiobookshelf/ ", "http://nas.local:13378/audiobookshelf"),
            ("https://books.example.com/audiobookshelf/library/lib-1?x=1", "https://books.example.com/audiobookshelf"),
            ("books.example.com", "https://books.example.com"),
        ] {
            assert_eq!(base(typed).as_deref(), Some(is), "{typed}");
        }
        for bad in ["", "ftp://nas", "http://me:word@nas/", "a b"] {
            assert_eq!(base(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_was_heard_becomes_works() {
        let ask = r#"POST http://nas:13378/api/items/batch/get {"libraryItemIds":["li-1","li-2","li-3","li-4","li-5"]}"#;
        let rec = Recorded::new(&[("http://nas:13378/api/me", 200, Some("import-abs-me-hand.json")), (ask, 200, Some("import-abs-items-hand.json"))]);
        let told = read(&rec, "http://nas:13378", " key ").unwrap();
        let [tide, salt, show] = &told.entries[..] else { panic!("{:?}", told.entries) };
        assert_eq!((tide.media_type, tide.status, tide.total, tide.year, tide.creator.as_str()), (MediaType::Audiobook, Some(Status::Finished), Some(600), Some(2019), "Ana Prado"));
        assert_eq!((tide.passes[0].finished.is_some(), tide.passes[0].started, tide.isbn.as_slice()), (true, None, &["9780261103573".to_owned()][..]), "a start at the click of the end is none");
        assert_eq!((salt.media_type, salt.status, salt.done, salt.total, salt.begun.is_some()), (MediaType::Audiobook, Some(Status::InProgress), 42, Some(100), true));
        assert_eq!((show.media_type, show.done, show.codes[0].1.as_str(), show.feed.as_deref()), (MediaType::Podcast, 2, "502", Some("feeds.example/harbor")));
        assert_eq!(told.left.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Only Opened", "Items of the server: 1"]);
    }

    #[test]
    fn a_failure_says_what_to_do() {
        let with = |status, file| read(&Recorded::new(&[("http://nas/api/me", status, file)]), "nas", "key").unwrap_err().to_string();
        assert!(with(401, Some("not-json-example.html")).contains("did not accept that key"));
        assert!(with(302, Some("not-json-example.html")).contains("somewhere else"));
        assert!(with(200, Some("not-json-example.html")).contains("no Audiobookshelf"));
        assert!(with(200, None).contains("did not answer"));
        let open = read(&Recorded::new(&[]), "http://books.example.com", "key").unwrap_err().to_string();
        assert!(open.contains("https"), "{open}");
    }
}
