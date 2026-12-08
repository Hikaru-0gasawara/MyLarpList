//! What a Source answers: a search hit (`Found`), the whole record (`Details`) and one External Rating.
use serde::{Deserialize, Serialize};

use crate::works::MediaType;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub source: String,
    pub code: String,
    pub media_type: MediaType,
    pub title: String,
    pub year: Option<i32>,
    pub creator: String,
    /// An `https://` image address: Rust downloads it, the screen never does.
    pub thumb: Option<String>,
    pub adult: bool,
    /// Japanese animation that came from a film or a series.
    pub anime_like: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    /// Whose rating it is: imdb, rotten_tomatoes, metacritic, letterboxd, myanimelist, kitsu, mangadex, mangaupdates, openlibrary, tmdb or tvmaze.
    pub origin: String,
    pub value: f64,
    /// 5, 10 or 100.
    pub out_of: u16,
    /// The original format, like "8.7/10", "96%", "81/100" or "4.2/5".
    pub shown: String,
    pub votes: Option<u32>,
    /// `Some("mdblist")` when it came from there.
    pub via: Option<String>,
}

/// Where a work is in its release: not out yet, still coming out, or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Release {
    Upcoming,
    Running,
    Ended,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub source: String,
    pub code: String,
    pub media_type: MediaType,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub creator: String,
    pub synopsis: String,
    pub synopsis_pt: bool,
    pub cover: Option<String>,
    pub genres: Vec<String>,
    pub total: Option<u32>,
    pub release: Option<Release>,
    /// The latest aired episode or available chapter, as the Source wrote it.
    pub latest: Option<String>,
    /// The Source that gave `latest`.
    pub latest_from: Option<String>,
    /// Codes in other Sources, like `("imdb", "tt0903747")`.
    pub codes: Vec<(String, String)>,
    pub ratings: Vec<Rating>,
}
