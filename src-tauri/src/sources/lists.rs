//! The lists of works that Discover asks for besides the best known ones: what a Source rates best, has on a topic, takes for alike, or says is new.
//! Each Source tells which it `gives`, before any call, and answers one page of it in `listed`.
use chrono::{Datelike, Months, NaiveDate};
use serde::Deserialize;
use serde_json::Value;

use super::{igdb, kitsu, mangadex, musicbrainz, myanimelist, openlibrary, steam, tmdb, tvmaze, SourceError};
use crate::found::Found;
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    /// What most people rate best.
    Best,
    /// The best known works of a stored topic: a Source gets its own word for it, and one it has no word for never leaves.
    Topic(String),
    /// What the Source takes for alike to the work with this code there.
    Like(String),
    /// What came out lately, seen from this day.
    New(NaiveDate),
    /// What is not out yet on this day.
    Soon(NaiveDate),
    /// What just had a new chapter.
    Chapters,
}

/// What the list of a type is narrowed to. Nothing of it: the best known works.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub best: bool,
    pub topic: Option<String>,
    /// Its first year: 1990.
    pub decade: Option<i32>,
}

impl Filter {
    /// What a live Source is asked for, `None` being its best known works. It narrows by one thing at a time, and never by decade: the rest only a Catalog does.
    pub fn wanted(&self) -> Result<Option<Wanted>, SourceError> {
        match (&self.topic, self.best, self.decade) {
            (_, _, Some(_)) | (Some(_), true, _) => Err(SourceError::Said("This list needs a Catalog on this computer. Download one in Settings › Sources.")),
            (Some(topic), ..) => Ok(Some(Wanted::Topic(topic.clone()))),
            (None, true, _) => Ok(Some(Wanted::Best)),
            _ => Ok(None),
        }
    }
}

type Gives = fn(MediaType, &Wanted) -> bool;
/// A page (from 1), and whether adult works count. Answers it, and whether there is another.
pub type Listed = fn(&dyn Fetch, Option<&str>, MediaType, &Wanted, u32, bool) -> Result<(Vec<Found>, bool), NetError>;

static LISTS: [(&str, Gives, Listed); 9] = [
    ("tmdb", tmdb::gives, tmdb::listed),
    ("myanimelist", myanimelist::gives, myanimelist::listed),
    ("kitsu", kitsu::gives, kitsu::listed),
    ("mangadex", mangadex::gives, mangadex::listed),
    ("openlibrary", openlibrary::gives, openlibrary::listed),
    ("igdb", igdb::gives, igdb::listed),
    ("steam", steam::gives, steam::listed),
    ("tvmaze", tvmaze::gives, tvmaze::listed),
    ("musicbrainz", musicbrainz::gives, musicbrainz::listed),
];

/// Who can answer it. `None`: this Source has no such list of the type.
pub fn giving(id: &str, t: MediaType, w: &Wanted) -> Option<Listed> {
    LISTS.iter().find(|l| l.0 == id && l.1(t, w)).map(|l| l.2)
}

/// The word of a Source for a topic.
pub(crate) fn word<T: Copy>(table: &[(&str, T)], topic: &str) -> Option<T> {
    table.iter().find(|w| w.0 == topic).map(|w| w.1)
}

/// The topics that these numbers or words of a Source stand for.
pub(super) fn topics<T: Copy + PartialEq>(table: &[(&str, T)], has: impl Fn(T) -> bool) -> Vec<String> {
    table.iter().filter(|w| has(w.1)).map(|w| w.0.to_string()).collect()
}

/// Whether a code is only a number, as it goes into an address.
pub(super) fn is_number(code: &str) -> bool {
    !code.is_empty() && code.bytes().all(|b| b.is_ascii_digit())
}

/// The season of anime a day is in, with its year.
pub(super) fn season(day: NaiveDate) -> (i32, &'static str) {
    (day.year(), ["winter", "spring", "summer", "fall"][day.month0() as usize / 3])
}

/// The one after it.
pub(super) fn next_season(day: NaiveDate) -> (i32, &'static str) {
    season(day.with_day(1).and_then(|d| d.checked_add_months(Months::new(3))).unwrap_or(day))
}

/// A whole day, `YYYY-MM-DD`; a year or a month alone is none.
pub(super) fn whole_day(v: &Value) -> Option<String> {
    v.as_str().filter(|d| d.len() == 10 && d.parse::<NaiveDate>().is_ok()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::SOURCES;

    #[test]
    fn a_season_has_three_months_and_the_last_one_leads_to_the_next_year() {
        let day = |d: &str| d.parse::<NaiveDate>().unwrap();
        assert_eq!((season(day("2026-12-22")), next_season(day("2026-12-22"))), ((2026, "fall"), (2027, "winter")));
        assert_eq!((season(day("2027-03-31")), next_season(day("2027-01-31"))), ((2027, "winter"), (2027, "spring")));
    }

    #[test]
    fn a_source_only_gives_lists_of_the_types_it_serves_and_of_the_topics_it_has() {
        let day = "2026-12-22".parse().unwrap();
        for (id, gives, _) in LISTS {
            let def = SOURCES.iter().find(|s| s.id == id).unwrap();
            for t in MediaType::ALL {
                for w in [Wanted::Best, Wanted::New(day), Wanted::Soon(day), Wanted::Chapters, Wanted::Topic("Horror".into())] {
                    assert!(!gives(t, &w) || def.types.contains(&t), "{id} {t:?} {w:?}");
                }
                assert!(!gives(t, &Wanted::Topic("My own topic".into())), "{id}: a word of the person never leaves");
                // A code of another kind, or one that is not a code, is not asked with.
                assert!(!gives(t, &Wanted::Like("../account".into())), "{id}");
            }
        }
        assert!(giving("tmdb", MediaType::Anime, &Wanted::Best).is_none(), "TMDB does not tell anime apart");
    }
}
