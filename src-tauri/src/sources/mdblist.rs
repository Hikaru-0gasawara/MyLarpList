//! MDBList: ratings of movies and series by IMDb code, with the person's key. Only `lookup`.
use super::text::{encode, get_json, rating};
use crate::found::Details;
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://api.mdblist.com";

/// (name in the reply, our origin, out of)
/// `tomatoes` is what the critics gave there, and `popcorn` what the audience did.
const SOURCES: [(&str, &str, u16); 5] = [("imdb", "imdb", 10), ("tomatoes", "rotten_tomatoes", 100), ("popcorn", "rotten_tomatoes_audience", 100), ("metacritic", "metacritic", 100), ("letterboxd", "letterboxd", 5)];

pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let key = key.ok_or(NetError::Refused)?;
    let Some((_, imdb)) = codes.iter().find(|(s, _)| s == "imdb") else { return Ok(None) };
    let kind = if t == MediaType::Movie { "movie" } else { "show" };
    let reply = get_json(f, &format!("{API}/imdb/{kind}/{}?apikey={}", encode(imdb), encode(key)))?;
    let list = reply["ratings"].as_array().ok_or(NetError::Unreadable)?;
    let ratings = SOURCES
        .iter()
        .filter_map(|&(name, origin, out_of)| {
            let r = list.iter().find(|r| r["source"] == name)?;
            let value = r["value"].as_f64().filter(|v| *v > 0.0)?;
            Some(rating(origin, value, out_of, r["votes"].as_u64().filter(|v| *v > 0).map(|v| v as u32), Some("mdblist")))
        })
        .collect();
    Ok(Some(Details {
        source: "mdblist".into(),
        // No catalog of its own: a blank code is never stored, and the IMDb code is already known.
        code: String::new(),
        media_type: t,
        title: String::new(),
        original_title: None,
        year: None,
        creator: String::new(),
        synopsis: String::new(),
        synopsis_pt: false,
        older: vec![],
        article: None,
        lead: false,
        cover: None,
        genres: vec![],
        total: None,
        volumes: None,
        release: None, latest: None, latest_from: None,
        codes: vec![],
        ratings,
        extras: vec![],
        episodes: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;

    #[test]
    fn mdblist_ratings_keep_each_original_format_and_say_via_mdblist() {
        let rec = Recorded::new(&[(&format!("{API}/imdb/movie/tt0133093?apikey="), 200, Some("mdblist-imdb-movie.json"))]);
        let d = lookup(&rec, Some("mdb-test-key"), MediaType::Movie, &[("imdb".into(), "tt0133093".into())]).unwrap().unwrap();
        let got: Vec<_> = d.ratings.iter().map(|r| (r.origin.as_str(), r.out_of, r.shown.as_str(), r.via.as_deref())).collect();
        assert_eq!(
            got,
            vec![("imdb", 10, "8.7/10", Some("mdblist")), ("rotten_tomatoes", 100, "83%", Some("mdblist")), ("rotten_tomatoes_audience", 100, "85%", Some("mdblist")), ("metacritic", 100, "73/100", Some("mdblist")), ("letterboxd", 5, "4.1/5", Some("mdblist"))]
        );
        assert_eq!(d.ratings[0].votes, Some(2100000));
        assert!(d.title.is_empty() && d.synopsis.is_empty());
        let none = Recorded::new(&[]);
        assert!(lookup(&none, Some("k"), MediaType::Movie, &[]).unwrap().is_none());
    }
}
