//! YouTube: one video, by its link, no key.
use super::order::empty;
use super::text::{encode, get_json, youtube};
use crate::found::{Details, Extra, Found, Trailer};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const ID: &str = "youtube";
/// What it answers when a video cannot be shown: 400 for no such video, 401 for one that other sites may not show, 403 for a private one, 404 for one taken away.
const CLOSED: &str = "YouTube tells nothing of that video: it may be private, deleted, or not allowed on other sites.";

/// The picture in one of the two sizes that every video has.
fn picture(code: &str, size: &str) -> Option<String> {
    Some(format!("https://i.ytimg.com/vi/{code}/{size}.jpg"))
}

/// The code of the video in a link to it, in any of the shapes YouTube gives, or alone.
fn code_in(text: &str) -> Option<&str> {
    let text = text.trim();
    let link = text.trim_start_matches("https://").trim_start_matches("http://");
    let code = match link.split_once('/') {
        None => text,
        Some(("youtu.be", path)) => path,
        Some(("youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com", path)) => match path.strip_prefix("watch?") {
            Some(query) => query.split(['&', '#']).find_map(|p| p.strip_prefix("v="))?,
            None => ["shorts/", "live/", "embed/"].iter().find_map(|kind| path.strip_prefix(kind))?,
        },
        Some(_) => return None,
    };
    let code = code.split(['?', '&', '#', '/']).next()?;
    youtube(code).map(|_| code)
}

/// The title of the video and its channel.
fn ask(f: &dyn Fetch, code: &str) -> Result<(String, String), NetError> {
    let link = youtube(code).ok_or(NetError::Said(CLOSED))?;
    let reply = get_json(f, &format!("https://www.youtube.com/oembed?url={}&format=json", encode(&link))).map_err(|e| match e {
        NetError::Status(400 | 401 | 403 | 404) => NetError::Said(CLOSED),
        e => e,
    })?;
    Ok((reply["title"].as_str().ok_or(NetError::Unreadable)?.to_string(), reply["author_name"].as_str().unwrap_or_default().to_string()))
}

pub fn search(f: &dyn Fetch, _key: Option<&str>, t: MediaType, text: &str, page: u32, _adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    if page > 1 {
        return Ok((vec![], false));
    }
    let code = code_in(text).ok_or(NetError::Said("Paste the link of a YouTube video."))?;
    let (title, creator) = ask(f, code)?;
    Ok((vec![Found { source: ID.into(), code: code.into(), media_type: t, title, year: None, creator, thumb: picture(code, "mqdefault"), adult: false, anime_like: false, topics: vec![], on: None }], false))
}

/// Without a key YouTube says neither the day nor the length of a video, nor what it is about.
pub fn details(f: &dyn Fetch, _key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let (title, creator) = ask(f, code)?;
    let watch = youtube(code).map(|url| (ID.to_string(), Extra::Trailer(Trailer { url, name: title.clone() })));
    // The larger pictures are missing from many videos.
    Ok(Details { title, creator, cover: picture(code, "hqdefault"), extras: watch.into_iter().collect(), ..empty(ID, code, t) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;
    use crate::works::MediaType::Video;

    const ZOO: &str = "https://www.youtube.com/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DjNQXAC9IVRw&format=json";

    #[test]
    fn every_shape_of_a_link_gives_the_code_and_nothing_else_does() {
        for link in [
            "https://www.youtube.com/watch?v=jNQXAC9IVRw",
            " https://www.youtube.com/watch?app=desktop&v=jNQXAC9IVRw&t=5s#x ",
            "http://m.youtube.com/watch?v=jNQXAC9IVRw&list=PL0",
            "youtube.com/watch?v=jNQXAC9IVRw",
            "https://youtu.be/jNQXAC9IVRw?si=abc",
            "https://youtube.com/shorts/jNQXAC9IVRw?feature=share",
            "https://www.youtube.com/live/jNQXAC9IVRw/",
            "https://music.youtube.com/watch?v=jNQXAC9IVRw",
            "jNQXAC9IVRw",
        ] {
            assert_eq!(code_in(link), Some("jNQXAC9IVRw"), "{link}");
        }
        for other in ["", "me at the zoo", "https://vimeo.com/watch?v=jNQXAC9IVRw", "https://youtube.com.evil.test/watch?v=jNQXAC9IVRw", "https://www.youtube.com/watch?list=PL0", "https://www.youtube.com/@jawed", "https://youtu.be/short"] {
            assert_eq!(code_in(other), None, "{other}");
        }
    }

    #[test]
    fn a_link_answers_its_one_video() {
        let rec = Recorded::new(&[(ZOO, 200, Some("youtube-video.json"))]);
        let (found, more) = search(&rec, None, Video, "https://youtu.be/jNQXAC9IVRw", 1, false).unwrap();
        assert_eq!((found.len(), more), (1, false));
        assert_eq!((found[0].code.as_str(), found[0].title.as_str(), found[0].creator.as_str()), ("jNQXAC9IVRw", "Me at the zoo", "jawed"));
        let d = details(&rec, None, Video, "jNQXAC9IVRw").unwrap();
        assert_eq!((d.title.as_str(), d.creator.as_str(), d.cover.as_deref()), ("Me at the zoo", "jawed", Some("https://i.ytimg.com/vi/jNQXAC9IVRw/hqdefault.jpg")));
        assert_eq!(d.extras, [("youtube".to_string(), Extra::Trailer(Trailer { url: "https://www.youtube.com/watch?v=jNQXAC9IVRw".into(), name: "Me at the zoo".into() }))]);
    }

    #[test]
    fn words_and_a_closed_video_are_said_in_a_sentence() {
        let rec = Recorded::new(&[(ZOO, 401, Some("youtube-video.json"))]);
        assert_eq!(search(&rec, None, Video, "me at the zoo", 1, false).unwrap_err(), NetError::Said("Paste the link of a YouTube video."));
        assert_eq!(search(&rec, None, Video, "jNQXAC9IVRw", 1, false).unwrap_err(), NetError::Said(CLOSED));
        assert_eq!(search(&rec, None, Video, "jNQXAC9IVRw", 2, false).unwrap(), (vec![], false));
    }
}
