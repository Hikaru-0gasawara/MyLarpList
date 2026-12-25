//! What comes out in a stretch of time, whether or not it is in the list: the games of a month, the anime of a season.
//! `giving` says which Source answers which stretch of a type; each answers it whole, the best known first.
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use super::{igdb, kitsu, mangabaka, musicbrainz, myanimelist, steam, tmdb, tvmaze, vndb};
use crate::found::Found;
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

/// What is asked for in one go, and kept in one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    /// By its first day.
    Month(NaiveDate),
    /// By its first day too: the seasons of anime are the quarters of the year.
    Season(NaiveDate),
    /// From today on: a Source that only looks ahead gives it all at once.
    Ahead,
}

impl Span {
    pub fn month(day: NaiveDate) -> Span {
        Span::Month(day.with_day(1).unwrap_or(day))
    }

    pub fn season(day: NaiveDate) -> Span {
        Span::Season(NaiveDate::from_ymd_opt(day.year(), day.month0() / 3 * 3 + 1, 1).unwrap_or(day))
    }

    /// The first day and the last one. What is ahead has no last one.
    pub fn days(self, today: NaiveDate) -> (NaiveDate, NaiveDate) {
        let to = |first: NaiveDate, months| (first, first.checked_add_months(Months::new(months)).map_or(first, |d| d - Days::new(1)));
        match self {
            Span::Month(first) => to(first, 1),
            Span::Season(first) => to(first, 3),
            Span::Ahead => (today, NaiveDate::MAX),
        }
    }

    /// Its name in a file name.
    pub fn key(self) -> String {
        match self {
            Span::Month(first) => format!("month-{}", first.format("%Y-%m")),
            Span::Season(first) => format!("season-{}-{}", first.year(), super::lists::season(first).1),
            Span::Ahead => "ahead".into(),
        }
    }
}

/// Everything a Source needs to know besides the type.
pub struct Asking<'a> {
    pub span: Span,
    pub today: NaiveDate,
    /// Two capital letters: a movie comes out on another day in each country.
    pub country: &'a str,
    pub adult: bool,
}

/// One thing that comes out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Out {
    /// The work, with the day in `on`. Without a day it is only in the list of a season.
    #[serde(flatten)]
    pub found: Found,
    /// "work"; "early" (early access); "abroad" (its first day in theaters anywhere, as none is known here); "season" and "volume", with their number in `part`.
    /// In the list of a season, the format as its Source has it, in small letters ("tv", "manhwa"), or "continuing".
    pub kind: String,
    #[serde(default)]
    pub part: Option<String>,
    /// The very moment, when it is known.
    #[serde(default)]
    pub at: Option<DateTime<Utc>>,
    /// Of an anime with an episode a week, as in its facts (see `text::weekly`).
    #[serde(default)]
    pub airs: Option<String>,
    #[serde(default)]
    pub until: Option<String>,
    /// Few people know it: only for those who have who made it, or the work itself, in the list.
    #[serde(default)]
    pub little_known: bool,
    /// Its title where it is from, of a movie: a cinema may only know it by that one.
    #[serde(default)]
    pub original: Option<String>,
}

impl Out {
    pub fn new(found: Found, kind: &str) -> Out {
        Out { found, kind: kind.into(), part: None, at: None, airs: None, until: None, little_known: false, original: None }
    }
}

pub type Dated = fn(&dyn Fetch, Option<&str>, MediaType, &Asking) -> Result<Vec<Out>, NetError>;

/// Who can answer it. `None`: this Source does not know what comes out then.
pub fn giving(id: &str, t: MediaType, span: Span) -> Option<Dated> {
    let dated: Dated = match (id, t, span) {
        ("steam", MediaType::Game, Span::Month(_)) => steam::month,
        ("igdb", MediaType::Game, Span::Month(_)) => igdb::month,
        ("vndb", MediaType::Game, Span::Month(_)) => vndb::month,
        ("tmdb", MediaType::Movie | MediaType::Series, Span::Month(_)) => tmdb::month,
        ("tvmaze", MediaType::Series, Span::Ahead) => tvmaze::ahead,
        ("kitsu", MediaType::Anime, Span::Season(_)) => kitsu::season,
        ("myanimelist", MediaType::Anime, Span::Season(_)) => myanimelist::season,
        ("mangabaka", MediaType::Manga, Span::Season(_)) => mangabaka::season,
        ("mangabaka", MediaType::Manga, Span::Ahead) => mangabaka::ahead,
        ("musicbrainz", MediaType::Music, Span::Month(_)) => musicbrainz::month,
        _ => return None,
    };
    Some(dated)
}

/// What has to be known to say what comes out from one day to the other.
pub fn spans(t: MediaType, from: NaiveDate, to: NaiveDate) -> Vec<Span> {
    let every = |from: NaiveDate, step: u32, span: fn(NaiveDate) -> Span| -> Vec<Span> {
        let mut all: Vec<Span> = (0..).map_while(|n| from.checked_add_months(Months::new(n * step))).map(span).take_while(|s| s.days(from).0 <= to).collect();
        all.dedup();
        all
    };
    match t {
        MediaType::Movie | MediaType::Game | MediaType::Music => every(from.with_day(1).unwrap_or(from), 1, Span::month),
        MediaType::Series => [vec![Span::Ahead], every(from.with_day(1).unwrap_or(from), 1, Span::month)].concat(),
        MediaType::Manga => vec![Span::Ahead],
        // The season before still has episodes in this one.
        MediaType::Anime => {
            let Span::Season(first) = Span::season(from) else { return vec![] };
            let before = first.checked_sub_months(Months::new(3)).unwrap_or(first);
            (0..).map_while(|n| before.checked_add_months(Months::new(n * 3))).take_while(|d| *d <= to).map(Span::Season).collect()
        }
        _ => vec![],
    }
}

/// Of these days, seen from two days before Christmas in 2026, for the tests of the Sources.
#[cfg(test)]
pub fn asking(span: Span) -> Asking<'static> {
    Asking { span, today: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(), country: "BR", adult: false }
}

/// What a test compares: the title, the kind, its part and the day.
#[cfg(test)]
pub fn told(all: &[Out]) -> Vec<(&str, &str, Option<&str>, Option<&str>)> {
    all.iter().map(|o| (o.found.title.as_str(), o.kind.as_str(), o.part.as_deref(), o.found.on.as_deref())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::SOURCES;

    fn day(d: &str) -> NaiveDate {
        d.parse().unwrap()
    }

    #[test]
    fn a_month_on_the_screen_asks_for_the_months_or_the_seasons_it_touches() {
        let keys = |t, from, to| spans(t, day(from), day(to)).into_iter().map(Span::key).collect::<Vec<_>>();
        assert_eq!(keys(MediaType::Game, "2026-12-27", "2027-02-06"), ["month-2026-12", "month-2027-01", "month-2027-02"]);
        assert_eq!(keys(MediaType::Game, "2027-01-31", "2027-01-31"), ["month-2027-01"]);
        assert_eq!(keys(MediaType::Series, "2027-01-03", "2027-01-23"), ["ahead", "month-2027-01"]);
        assert_eq!(keys(MediaType::Anime, "2026-11-29", "2027-01-02"), ["season-2026-summer", "season-2026-fall", "season-2027-winter"]);
        assert_eq!(keys(MediaType::Anime, "2026-12-06", "2026-12-20"), ["season-2026-summer", "season-2026-fall"]);
        assert_eq!(keys(MediaType::Manga, "2026-12-06", "2026-12-20"), ["ahead"]);
        assert!(keys(MediaType::Book, "2026-12-06", "2026-12-20").is_empty());
    }

    #[test]
    fn a_span_has_its_first_and_last_day() {
        assert_eq!(Span::month(day("2028-02-10")).days(day("2026-12-23")), (day("2028-02-01"), day("2028-02-29")));
        assert_eq!(Span::season(day("2026-12-23")).days(day("2026-12-23")), (day("2026-10-01"), day("2026-12-31")));
    }

    #[test]
    fn a_source_only_answers_for_the_types_it_serves() {
        for def in SOURCES {
            for t in MediaType::ALL {
                for span in [Span::Ahead, Span::month(day("2026-12-23")), Span::season(day("2026-12-23"))] {
                    assert!(giving(def.id, t, span).is_none() || def.types.contains(&t), "{} {t:?}", def.id);
                }
            }
        }
    }
}
