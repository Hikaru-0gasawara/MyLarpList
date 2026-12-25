//! Time Spent: how long each time through a work took. What the person wrote wins, then the length a Source gives, and only then an Estimate.
use std::collections::HashMap;
use std::iter::Sum;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::settings::Settings;
use crate::works::{Error, MediaType};

/// More than this in one time is a mistake of a Source: over a year.
pub const MOST: u32 = 600_000;

/// Minutes known, and minutes guessed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    pub minutes: u32,
    pub estimated: u32,
}

impl Sum for Spent {
    fn sum<I: Iterator<Item = Spent>>(all: I) -> Spent {
        all.fold(Spent::default(), |a, b| Spent { minutes: a.minutes.saturating_add(b.minutes), estimated: a.estimated.saturating_add(b.estimated) })
    }
}

/// What the Sources say of how long a work is, in minutes. Of what has episodes, `runtime` is one of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lengths {
    pub runtime: Option<u32>,
    #[serde(skip)]
    pub playtime: Option<u32>,
    #[serde(skip)]
    pub to_beat: Option<u32>,
}

impl Lengths {
    /// Takes a fact in, as the Sources write it: "117 min", "60–90 min", "About 22 hours".
    pub fn take(&mut self, key: &str, value: &str) {
        let mean = |v: &str| {
            let v = v.strip_suffix(" min")?;
            let (low, high) = v.split_once('–').unwrap_or((v, v));
            Some(low.parse::<u32>().ok()?.checked_add(high.parse().ok()?)? / 2)
        };
        match key {
            "runtime" => self.runtime = mean(value),
            "playtime" => self.playtime = mean(value),
            "time_to_beat" => self.to_beat = value.strip_prefix("About ").and_then(|v| v.split_once(' ')?.0.parse::<u32>().ok()?.checked_mul(60)),
            _ => {}
        }
    }
}

/// The lengths of every work that a Source told one of.
pub fn lengths(conn: &Connection) -> Result<HashMap<i64, Lengths>, Error> {
    let mut all: HashMap<i64, Lengths> = HashMap::new();
    let mut stmt = conn.prepare("SELECT e.work_id, f.value ->> 'key', f.value ->> 'value' FROM work_extra e, json_each(e.json) f WHERE e.kind = 'facts' AND f.value ->> 'key' IN ('runtime', 'playtime', 'time_to_beat')")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (id, key, value) = row?;
        all.entry(id).or_default().take(&key, &value);
    }
    Ok(all)
}

/// A work, as far as its time goes.
pub struct Clocked<'a> {
    pub media_type: MediaType,
    pub total: Option<u32>,
    pub lengths: Lengths,
    pub settings: &'a Settings,
}

impl Clocked<'_> {
    /// How much a time that is over went through. One that came with no number went through all of it.
    pub fn whole(&self, done: u32) -> u32 {
        if done > 0 { done } else { self.total.unwrap_or(0) }
    }

    /// A time that is over.
    pub fn over(&self, done: u32, typed: Option<u32>) -> Spent {
        let guess = |minutes: Option<u32>| Spent { minutes: 0, estimated: minutes.filter(|m| *m <= MOST).unwrap_or(0) };
        match self.media_type {
            _ if typed.is_some() => self.part(0, typed),
            // It is seen whole, whatever minute was marked last.
            MediaType::Movie | MediaType::Video | MediaType::Music => match self.lengths.runtime.filter(|m| *m <= MOST) {
                Some(minutes) => Spent { minutes, estimated: 0 },
                None => self.part(self.whole(done), None),
            },
            MediaType::Audiobook if self.whole(done) == 0 => self.part(self.lengths.runtime.unwrap_or(0), None),
            MediaType::BoardGame => guess(self.lengths.playtime),
            MediaType::Game if done == 0 => guess(self.lengths.to_beat),
            _ => self.part(self.whole(done), None),
        }
    }

    /// So many of what the type counts, of a time that is not over.
    pub fn part(&self, done: u32, typed: Option<u32>) -> Spent {
        if let Some(minutes) = typed {
            return Spent { minutes, estimated: 0 };
        }
        let known = |each: u32| Spent { minutes: done.checked_mul(each).filter(|m| *m <= MOST).unwrap_or(0), estimated: 0 };
        let guess = |of: u16, per: u16| Spent { minutes: 0, estimated: u32::try_from(u64::from(done) * u64::from(of) / u64::from(per)).ok().filter(|m| *m <= MOST).unwrap_or(0) };
        let s = self.settings;
        match self.media_type {
            MediaType::Movie | MediaType::Video | MediaType::Music | MediaType::Audiobook => known(1),
            MediaType::Series | MediaType::Anime | MediaType::Podcast => known(self.lengths.runtime.unwrap_or(0)),
            // The person wrote these hours, so there is no mistake to look for in them.
            MediaType::Game => Spent { minutes: done.saturating_mul(60), estimated: 0 },
            MediaType::Book => guess(s.words_per_page, s.words_per_minute),
            MediaType::Manga => guess(s.chapter_minutes, 1),
            MediaType::Comic => guess(s.issue_minutes, 1),
            MediaType::BoardGame => Spent::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use MediaType::*;

    fn of(media_type: MediaType, total: Option<u32>, facts: &[(&str, &str)], ask: impl Fn(&Clocked) -> Spent) -> (u32, u32) {
        let mut lengths = Lengths::default();
        facts.iter().for_each(|(key, value)| lengths.take(key, value));
        let s = ask(&Clocked { media_type, total, lengths, settings: &Settings::default() });
        (s.minutes, s.estimated)
    }

    #[test]
    fn what_no_source_times_is_estimated() {
        assert_eq!(of(Book, None, &[], |c| c.over(320, None)), (0, 352));
        assert_eq!(of(Book, Some(320), &[], |c| c.over(0, None)), (0, 352), "finished with no number is all of it");
        assert_eq!(of(Book, None, &[], |c| c.over(0, None)), (0, 0), "no size, no time");
        assert_eq!(of(Manga, None, &[], |c| c.part(120, None)), (0, 720));
        assert_eq!(of(Comic, None, &[], |c| c.part(10, None)), (0, 120));
        assert_eq!(of(BoardGame, None, &[("playtime", "60–90 min")], |c| c.over(0, None)), (0, 75));
        assert_eq!(of(BoardGame, None, &[("playtime", "45 min")], |c| c.over(0, None)), (0, 45));
        assert_eq!(of(Game, None, &[("time_to_beat", "About 22 hours")], |c| c.over(0, None)), (0, 1320));
        assert_eq!(of(Game, None, &[("time_to_beat", "About 1 hour")], |c| c.over(0, None)), (0, 60));
        assert_eq!(of(Game, None, &[("time_to_beat", "About 22 hours")], |c| c.part(0, None)), (0, 0), "one that goes on took no such time yet");
    }

    #[test]
    fn the_real_time_wins() {
        assert_eq!(of(Book, Some(320), &[], |c| c.over(320, Some(500))), (500, 0));
        assert_eq!(of(Movie, Some(117), &[("runtime", "117 min")], |c| c.over(117, Some(140))), (140, 0));
        assert_eq!(of(Movie, None, &[("runtime", "117 min")], |c| c.over(95, None)), (117, 0));
        assert_eq!(of(Movie, None, &[], |c| c.over(95, None)), (95, 0));
        assert_eq!(of(Game, None, &[("time_to_beat", "About 22 hours")], |c| c.over(30, None)), (1800, 0));
        assert_eq!(of(Game, None, &[], |c| c.over(12_000, None)), (720_000, 0));
        assert_eq!(of(Series, Some(20), &[("runtime", "50 min")], |c| c.over(10, None)), (500, 0), "a new season is not one that was seen");
        assert_eq!(of(Audiobook, None, &[("runtime", "600 min")], |c| c.over(0, None)), (600, 0));
        assert_eq!(of(Series, Some(100_000), &[("runtime", "50 min")], |c| c.over(0, None)), (0, 0), "a mistake of a Source");
    }
}
