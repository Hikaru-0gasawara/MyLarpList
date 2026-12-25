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
    /// The genres as the Source names them, until `topics::known` turns them into the stored topics. Empty: it does not say.
    #[serde(default)]
    pub topics: Vec<String>,
    /// The day it comes out or came out, `YYYY-MM-DD`, from a Source that says it in its lists.
    #[serde(default)]
    pub on: Option<String>,
}

impl Found {
    /// Japanese animation among the series is shown among the anime alone, once a Source of theirs answers. A film is shown in both places.
    pub fn only_anime(&self) -> bool {
        self.anime_like && self.media_type != MediaType::Movie
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    /// Whose rating it is: imdb, rotten_tomatoes (its critics), rotten_tomatoes_audience, metacritic, letterboxd, myanimelist, kitsu, mangadex, mangaupdates, openlibrary, tmdb or tvmaze.
    pub origin: String,
    pub value: f64,
    /// 5, 10 or 100.
    pub out_of: u16,
    /// The original format, like "8.7/10", "96%", "81/100" or "4.2/5".
    pub shown: String,
    pub votes: Option<u32>,
    /// `Some("mdblist")` when it came from there.
    pub via: Option<String>,
    /// The day the score is from, when who gave it keeps an older one. `None`: today.
    #[serde(default)]
    pub on: Option<chrono::NaiveDate>,
    /// Rotten Tomatoes gave it its seal: Certified Fresh by the critics, or Verified Hot by the audience. Never worked out from the percentage.
    #[serde(default)]
    pub certified: bool,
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
    /// The synopses that a better one took the place of: a work that still has one of them word for word gets the better one.
    pub older: Vec<String>,
    /// The page of Wikipedia the synopsis is from: its license asks for the link.
    pub article: Option<String>,
    /// The synopsis is only how a page of Wikipedia starts, not a synopsis: for a work with no other.
    pub lead: bool,
    pub cover: Option<String>,
    pub genres: Vec<String>,
    pub total: Option<u32>,
    /// How many volumes a manga has, or has so far.
    pub volumes: Option<u32>,
    pub release: Option<Release>,
    /// The latest aired episode or available chapter, as the Source wrote it.
    pub latest: Option<String>,
    /// The Source that gave `latest`.
    pub latest_from: Option<String>,
    /// Codes in other Sources, like `("imdb", "tt0903747")`.
    pub codes: Vec<(String, String)>,
    pub ratings: Vec<Rating>,
    /// The sections only shown on the work's page, each with the Source that gave it.
    pub extras: Vec<(String, Extra)>,
    /// The episodes, with the Source that gave them.
    pub episodes: Option<(String, Vec<Episode>)>,
}

/// One episode, for the scores by part. The specials without a number are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub season: u32,
    pub number: u32,
    pub title: String,
    /// The day where it airs.
    pub aired_on: Option<chrono::NaiveDate>,
    /// The exact moment, when the Source tells the hour.
    pub airs_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Out of 10.
    pub rating: Option<f64>,
}

/// One of the cast or of the crew: `role` is the character, or the jobs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    pub role: String,
    /// An `https://` image address, like `Found.thumb`.
    pub photo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferKind {
    Stream,
    Free,
    Rent,
    Buy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub kind: OfferKind,
    pub name: String,
    pub logo: Option<String>,
}

/// Where to watch in one country, a code like "BR".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Watch {
    pub country: String,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trailer {
    pub url: String,
    pub name: String,
}

/// `key` is one of `FACT_KEYS`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Popularity {
    pub rank: Option<u32>,
    pub members: Option<u32>,
}

/// A volume of a manga, with the day it came out in each edition, or will: "2019-03-04", or "2012-02" when only the month is known.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Volume {
    pub number: u32,
    pub original: Option<String>,
    pub br: Option<String>,
    pub pt: Option<String>,
    pub en: Option<String>,
}

/// A section of the work's page. `Watch` holds one entry per country; only the chosen country is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Extra {
    Cast(Vec<Person>),
    Crew(Vec<Person>),
    Watch(Vec<Watch>),
    Trailer(Trailer),
    Facts(Vec<Fact>),
    Popularity(Popularity),
    Volumes(Vec<Volume>),
}

impl Extra {
    /// The `kind` of its `work_extra` row.
    pub fn kind(&self) -> &'static str {
        match self {
            Extra::Cast(_) => "cast",
            Extra::Crew(_) => "crew",
            Extra::Watch(_) => "watch",
            Extra::Trailer(_) => "trailer",
            Extra::Facts(_) => "facts",
            Extra::Popularity(_) => "popularity",
            Extra::Volumes(_) => "volumes",
        }
    }

    /// The `json` of its `work_extra` row: the section without its kind, and for where to watch only `country`.
    /// `None` when there is nothing to show: an empty list, no offers in `country`, or a popularity with no number.
    pub fn row(&self, country: &str) -> Option<String> {
        match self {
            Extra::Cast(people) | Extra::Crew(people) if !people.is_empty() => serde_json::to_string(people),
            Extra::Watch(all) => serde_json::to_string(all.iter().find(|w| w.country == country && !w.offers.is_empty())?),
            Extra::Trailer(t) => serde_json::to_string(t),
            Extra::Facts(facts) if !facts.is_empty() => serde_json::to_string(facts),
            Extra::Volumes(all) if !all.is_empty() => serde_json::to_string(all),
            Extra::Popularity(p) if p.rank.is_some() || p.members.is_some() => serde_json::to_string(p),
            _ => return None,
        }
        .ok()
    }
}

/// How much a cast or a crew tells: each person, and each photo.
pub fn shows(people: &[Person]) -> usize {
    people.len() + people.iter().filter(|p| p.photo.is_some()).count()
}

/// The most of the cast, and of the crew, a Source gives.
pub const PEOPLE_MAX: usize = 20;
/// The keys of the facts a Source may give.
pub const FACT_KEYS: [&str; 21] = [
    "format", "genres", "network", "studio", "developer", "publisher", "platforms", "label", "players", "playtime", "time_to_beat", "schedule", "runtime", "language", "start", "end", "based_on", "age_rating", "also_known_as",
    "airs", "until", // only for the Calendar: see `text::weekly`
];

/// The facts among the sections, as "key: value", for the tests of each Source. Every key must be one of `FACT_KEYS`.
#[cfg(test)]
pub(crate) fn facts_of(extras: &[(String, Extra)]) -> Vec<String> {
    let facts = extras.iter().filter_map(|(_, e)| if let Extra::Facts(f) = e { Some(f) } else { None }).flatten();
    facts.inspect(|f| assert!(FACT_KEYS.contains(&f.key.as_str()), "{} is not one of FACT_KEYS", f.key)).map(|f| format!("{}: {}", f.key, f.value)).collect()
}
