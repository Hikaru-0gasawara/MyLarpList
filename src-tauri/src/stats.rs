//! Statistics: every number of the page, counted in memory from one read of each table
//! (the works with their topics, the passes and the events).
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::people::{self, Talent};
use crate::works::{self, date, to_text, Error, MediaType, Status, WorkCard};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    ThisYear,
    #[serde(rename = "last_12")]
    Last12,
    All,
    Year(i32),
}

#[derive(Debug, Clone, Serialize)]
pub struct Numbers {
    pub finished: u32,
    pub finished_before: Option<u32>,
    pub average: Option<f32>,
    pub average_before: Option<f32>,
    pub active_days: u32,
    pub streak: u32,
    pub best_streak: u32,
    /// 0 is Sunday.
    pub busiest_weekday: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Highlight {
    pub work: WorkCard,
    pub on: Option<NaiveDate>,
    pub times: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Highlights {
    pub first: Option<Highlight>,
    pub last: Option<Highlight>,
    pub highest: Option<Highlight>,
    pub lowest: Option<Highlight>,
    pub year_ago: Option<Highlight>,
    pub most_times: Option<Highlight>,
}

/// A month, or a year when there are more than 24 months. `works` are (id, title, score) of each finish.
#[derive(Debug, Clone, Serialize)]
pub struct Bucket {
    pub start: NaiveDate,
    pub works: Vec<(i64, String, Option<u8>)>,
    pub last_year: u32,
}

/// A group of scores. The name of a type is its spelling in the database ("board_game").
#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub name: String,
    pub scores: Vec<u8>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Groups {
    pub topics: Vec<Group>,
    pub creators: Vec<Group>,
    pub types: Vec<Group>,
    pub decades: Vec<Decade>,
}

/// The works of a decade, by the year of the work: 1990 is the 1990s.
#[derive(Debug, Clone, Serialize)]
pub struct Decade {
    pub decade: i32,
    pub scores: Vec<u8>,
}

/// A scored work on the day its score counts.
#[derive(Debug, Clone, Serialize)]
pub struct Dot {
    pub id: i64,
    pub title: String,
    pub score: u8,
    pub on: NaiveDate,
}

/// A work with something done in the stretch: the finishes, the days with progress or a finish, and how many minutes were spent on it, when a Source told its length: its finishes, and how far a time that is not over went.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    pub id: i64,
    pub times: u32,
    pub days: u32,
    pub minutes: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pile {
    pub planned: u32,
    pub in_progress: u32,
    pub finished: u32,
    pub dropped: u32,
    pub months_to_clear: Option<f32>,
    pub drop_rate: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    /// Newest first.
    pub years: Vec<i32>,
    pub finished_by_type: Vec<(MediaType, u32)>,
    pub numbers: Numbers,
    pub highlights: Highlights,
    pub days: Vec<(NaiveDate, u32)>,
    pub months: Vec<Bucket>,
    pub by_year: bool,
    /// Weekday (Sunday is 0) by hour.
    pub when: [[u32; 24]; 7],
    /// How many works got each score, from 0 to 100.
    pub scores: Vec<u32>,
    /// Each scored work with a day, oldest first.
    pub timeline: Vec<Dot>,
    pub groups: Groups,
    /// The works with something done, those with more days first.
    pub seen: Vec<Seen>,
    /// The people of those works.
    pub people: Vec<Talent>,
    pub pile: Pile,
}

/// A range of days; an open end is no limit. Undated things belong only to a range with no limit at all.
#[derive(Clone, Copy)]
struct Span {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

impl Span {
    fn has(self, d: NaiveDate) -> bool {
        self.from.is_none_or(|f| d >= f) && self.to.is_none_or(|t| d <= t)
    }

    fn has_or_undated(self, d: Option<NaiveDate>) -> bool {
        d.map_or(self.from.is_none() && self.to.is_none(), |d| self.has(d))
    }
}

fn back_a_year(d: NaiveDate) -> NaiveDate {
    d.with_year(d.year() - 1).or_else(|| d.pred_opt()?.with_year(d.year() - 1)).unwrap_or(d)
}

fn span(period: Period, today: NaiveDate) -> Span {
    let ymd = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
    match period {
        Period::ThisYear => Span { from: ymd(today.year(), 1, 1), to: Some(today) },
        Period::Last12 => Span { from: Some(today - Duration::days(365)), to: Some(today) },
        Period::Year(y) => Span { from: ymd(y, 1, 1), to: ymd(y, 12, 31) },
        Period::All => Span { from: None, to: None },
    }
}

/// One finished pass. A work marked finished with no date has one with no day.
struct Fin {
    w: usize,
    on: Option<NaiveDate>,
    done: u32,
}

fn hour(at: Option<String>) -> Option<usize> {
    at?.get(..2)?.parse().ok().filter(|h| *h < 24)
}

fn mean(scores: impl Iterator<Item = u8>) -> Option<f32> {
    let (sum, n) = scores.fold((0u32, 0u32), |(s, n), x| (s + x as u32, n + 1));
    (n > 0).then(|| sum as f32 / n as f32)
}

fn groups(rows: &BTreeMap<String, Vec<u8>>, least: usize) -> Vec<Group> {
    rows.iter().filter(|(_, s)| s.len() >= least).map(|(name, scores)| Group { name: name.clone(), scores: scores.clone() }).collect()
}

/// How long a work is from its start to its end, in minutes. `runtime`: "117 min", which of what has episodes is one of them.
fn length(w: &WorkCard, runtime: Option<&str>) -> Option<u32> {
    let one = runtime.and_then(|r| r.strip_suffix(" min")?.parse::<u32>().ok());
    let all = match w.media_type {
        MediaType::Movie | MediaType::Video | MediaType::Music => one?,
        MediaType::Series | MediaType::Anime | MediaType::Podcast => one?.checked_mul(w.total?)?,
        MediaType::Audiobook => w.total.or(one)?,
        MediaType::Game | MediaType::Manga | MediaType::Book | MediaType::Comic | MediaType::BoardGame => return None,
    };
    (1..=600_000).contains(&all).then_some(all) // more than a year is a mistake of a Source
}

/// How many minutes one of what the type counts takes.
fn each(w: &WorkCard, runtime: Option<&str>) -> Option<u32> {
    match w.media_type {
        MediaType::Movie | MediaType::Video | MediaType::Music | MediaType::Audiobook => Some(1),
        MediaType::Series | MediaType::Anime | MediaType::Podcast => runtime.and_then(|r| r.strip_suffix(" min")?.parse().ok()),
        MediaType::Game => Some(60),
        MediaType::Manga | MediaType::Book | MediaType::Comic | MediaType::BoardGame => None,
    }
}

/// "117 min" of each work, from the facts of its Source.
fn runtimes(conn: &Connection) -> Result<HashMap<i64, String>, Error> {
    let mut stmt = conn.prepare("SELECT e.work_id, f.value ->> 'value' FROM work_extra e, json_each(e.json) f WHERE e.kind = 'facts' AND f.value ->> 'key' = 'runtime'")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn compute(conn: &Connection, types: &[MediaType], period: Period, today: NaiveDate) -> Result<Stats, Error> {
    let cards: Vec<WorkCard> = works::list(conn)?.into_iter().filter(|c| types.contains(&c.media_type)).collect();
    let index: HashMap<i64, usize> = cards.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    let now = span(period, today);

    // Passes: the finishes, and the time of each one that was marked on the day.
    let mut fins: Vec<Fin> = vec![];
    let mut at_hand: Vec<(NaiveDate, usize)> = vec![]; // (day, hour) of a finish pressed in the app
    let mut newest_undated = vec![false; cards.len()];
    let mut started: Vec<Option<NaiveDate>> = vec![None; cards.len()]; // the newest pass
    let mut stmt = conn.prepare("SELECT work_id, finished_on, finished_time, done, started_on FROM pass ORDER BY id")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, date(r.get(1)?)?, r.get::<_, Option<String>>(2)?, r.get(3)?, date(r.get(4)?)?)))? {
        let (id, on, time, done, start) = row?;
        let Some(&w) = index.get(&id) else { continue };
        newest_undated[w] = on.is_none();
        started[w] = start;
        if let Some(on) = on {
            fins.push(Fin { w, on: Some(on), done });
            if let Some(h) = hour(time) {
                at_hand.push((on, h));
            }
        }
    }
    for (w, card) in cards.iter().enumerate() {
        if card.status == Status::Finished && newest_undated[w] {
            fins.push(Fin { w, on: None, done: card.done });
        }
    }
    fins.sort_by_key(|f| (f.on, f.w));

    // Events: the days of progress, and the last day of a drop and of a score.
    let mut progress: Vec<(NaiveDate, usize)> = vec![];
    let mut marks: Vec<Vec<(NaiveDate, u32)>> = vec![vec![]; cards.len()]; // how far each day of progress went
    let mut dropped_on: Vec<Option<NaiveDate>> = vec![None; cards.len()];
    let mut scored_on: Vec<Option<NaiveDate>> = vec![None; cards.len()];
    let mut when = [[0u32; 24]; 7];
    let mut stmt = conn.prepare("SELECT work_id, kind, on_date, at_time, done FROM event")?;
    let events = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, date(r.get(2)?)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<u32>>(4)?)))?;
    for row in events {
        let (id, kind, on, at, done) = row?;
        let (Some(&w), Some(on)) = (index.get(&id), on) else { continue };
        match kind.as_str() {
            "progress" => {
                progress.push((on, w));
                marks[w].extend(done.map(|done| (on, done)));
                if now.has(on) {
                    if let Some(h) = hour(at) {
                        when[on.weekday().num_days_from_sunday() as usize][h] += 1;
                    }
                }
            }
            "dropped" => dropped_on[w] = dropped_on[w].max(Some(on)),
            "scored" => scored_on[w] = scored_on[w].max(Some(on)),
            _ => {}
        }
    }
    for &(on, h) in at_hand.iter().filter(|(on, _)| now.has(*on)) {
        when[on.weekday().num_days_from_sunday() as usize][h] += 1;
    }

    // A score counts on the day the work was finished or dropped, and without them on the day of the last score.
    let mut finished_last: Vec<Option<NaiveDate>> = vec![None; cards.len()];
    for f in &fins {
        finished_last[f.w] = finished_last[f.w].max(f.on);
    }
    let scored_in = |s: Span| -> Vec<(usize, u8, Option<NaiveDate>)> {
        (0..cards.len())
            .filter_map(|w| {
                let on = finished_last[w].max(dropped_on[w]).or(scored_on[w]);
                cards[w].score.filter(|_| s.has_or_undated(on)).map(|score| (w, score, on))
            })
            .collect()
    };
    let rows = scored_in(now);

    // The same stretch a year before, when it is not "all time".
    let before = (period != Period::All).then(|| Span { from: now.from.map(back_a_year), to: now.to.map(back_a_year) });
    let finished_before = before.and_then(|b| Some(fins.iter().filter(|f| f.on.is_some() && b.has_or_undated(f.on)).count() as u32).filter(|n| *n > 0));
    let average_before = before.and_then(|b| mean(scored_in(b).into_iter().map(|r| r.1)));

    // Days with something done: progress, or a finish.
    let mut active: BTreeMap<NaiveDate, Vec<usize>> = BTreeMap::new();
    for &(on, w) in &progress {
        active.entry(on).or_default().push(w);
    }
    for f in &fins {
        if let Some(on) = f.on {
            active.entry(on).or_default().push(f.w);
        }
    }
    let mut run = 0;
    let mut best_streak = 0;
    let mut last: Option<NaiveDate> = None;
    for &on in active.keys().filter(|d| now.has(**d)) {
        run = if last.is_some_and(|l| l + Duration::days(1) == on) { run + 1 } else { 1 };
        best_streak = best_streak.max(run);
        last = Some(on);
    }
    let mut streak = 0;
    let mut day = if active.contains_key(&today) { today } else { today - Duration::days(1) };
    while active.contains_key(&day) {
        streak += 1;
        day -= Duration::days(1);
    }
    let mut weekdays = [0u32; 7];
    let mut active_days = 0;
    for &on in active.keys().filter(|d| now.has(**d)) {
        active_days += 1;
        weekdays[on.weekday().num_days_from_sunday() as usize] += 1;
    }
    // The first of the busiest: Sunday wins a tie.
    let busiest_weekday = (active_days > 0).then(|| (0..7).max_by_key(|d| (weekdays[*d], Reverse(*d))).unwrap() as u8);

    // The grid shows the last 365 days when the stretch has no end.
    let grid = if period == Period::All { span(Period::Last12, today) } else { now };
    let days = active
        .iter()
        .filter(|(d, _)| grid.has(**d))
        .map(|(d, ws)| (*d, ws.iter().collect::<BTreeSet<_>>().len() as u32))
        .collect();

    // Finishes in the stretch.
    let dated: Vec<(NaiveDate, usize)> = fins.iter().filter_map(|f| f.on.filter(|d| now.has(*d)).map(|d| (d, f.w))).collect();
    let finished = fins.iter().filter(|f| now.has_or_undated(f.on)).count() as u32;
    let mut by_type: Vec<(MediaType, u32)> = MediaType::ALL
        .iter()
        .map(|m| (*m, fins.iter().filter(|f| cards[f.w].media_type == *m && now.has_or_undated(f.on)).count() as u32))
        .filter(|(_, n)| *n > 0)
        .collect();
    by_type.sort_by_key(|(_, n)| Reverse(*n));

    // Months, or years when they are more than 24. A month of the stretch is cut by it: the ends count only their days.
    let all_dated: Vec<NaiveDate> = fins.iter().filter_map(|f| f.on).collect();
    let (lo, hi) = (now.from.or(all_dated.iter().min().copied()), now.to.or(all_dated.iter().max().copied()));
    let month_no = |d: NaiveDate| d.year() * 12 + d.month0() as i32;
    let n_months = lo.zip(hi).map_or(0, |(l, h)| (month_no(h) - month_no(l) + 1).max(0));
    let by_year = n_months > 24;
    let mut per_month: HashMap<(i32, u32), u32> = HashMap::new();
    let mut per_year: HashMap<i32, u32> = HashMap::new();
    for d in &all_dated {
        *per_month.entry((d.year(), d.month())).or_default() += 1;
        *per_year.entry(d.year()).or_default() += 1;
    }
    let mut months: Vec<Bucket> = vec![];
    if let Some((l, h)) = lo.zip(hi).filter(|_| n_months > 0) {
        let starts: Vec<NaiveDate> = if by_year {
            (l.year()..=h.year()).filter_map(|y| NaiveDate::from_ymd_opt(y, 1, 1)).collect()
        } else {
            (month_no(l)..=month_no(h)).filter_map(|m| NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1)).collect()
        };
        months = starts
            .into_iter()
            .map(|start| {
                let last_year = if by_year { per_year.get(&(start.year() - 1)) } else { per_month.get(&(start.year() - 1, start.month())) };
                Bucket { start, works: vec![], last_year: last_year.copied().unwrap_or(0) }
            })
            .collect();
        for &(d, w) in &dated {
            let i = if by_year { d.year() - l.year() } else { month_no(d) - month_no(l) };
            if let Some(b) = months.get_mut(i as usize) {
                b.works.push((cards[w].id, cards[w].title.clone(), cards[w].score));
            }
        }
    }

    let mut scores = vec![0u32; 101];
    let (mut topics, mut creators, mut kinds, mut decades) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for &(w, score, _) in &rows {
        let c = &cards[w];
        scores[score as usize] += 1;
        for topic in &c.topics {
            topics.entry(topic.clone()).or_insert_with(Vec::new).push(score);
        }
        if !c.creator.trim().is_empty() {
            creators.entry(c.creator.trim().to_owned()).or_insert_with(Vec::new).push(score);
        }
        kinds.entry(to_text(&c.media_type)).or_insert_with(Vec::new).push(score);
        if let Some(y) = c.year {
            decades.entry(y.div_euclid(10) * 10).or_insert_with(Vec::new).push(score);
        }
    }
    let groups = Groups { topics: groups(&topics, 3), creators: groups(&creators, 2), types: groups(&kinds, 1), decades: decades.into_iter().map(|(decade, scores)| Decade { decade, scores }).collect() };

    let mut timeline: Vec<Dot> = rows.iter().filter_map(|&(w, score, on)| Some(Dot { id: cards[w].id, title: cards[w].title.clone(), score, on: on? })).collect();
    timeline.sort_by_key(|x| (x.on, x.id));

    // Highlights.
    let card = |w: usize, on: Option<NaiveDate>, times: Option<u32>| Highlight { work: cards[w].clone(), on, times };
    let mut times: HashMap<usize, (u32, Option<NaiveDate>)> = HashMap::new();
    for f in fins.iter().filter(|f| now.has_or_undated(f.on)) {
        let e = times.entry(f.w).or_default();
        *e = (e.0 + 1, e.1.max(f.on));
    }
    // What was done in the stretch. A finish with no day is of "all time" only.
    let mut days_of: HashMap<usize, u32> = HashMap::new();
    for ws in active.iter().filter(|(d, _)| now.has(**d)).map(|(_, ws)| ws.iter().collect::<BTreeSet<_>>()) {
        ws.into_iter().for_each(|w| *days_of.entry(*w).or_default() += 1);
    }
    let runtimes = runtimes(conn)?;
    // How far a time that is not over went in the stretch.
    // shortcut: what was done of a work before the year it was finished counts in the year of the finish; split it by the marks if a year must be exact.
    let going = |w: usize| {
        if !newest_undated[w] || !matches!(cards[w].status, Status::InProgress | Status::Dropped) {
            return 0;
        }
        if now.from.is_none() && now.to.is_none() {
            return cards[w].done;
        }
        let mine = || marks[w].iter().filter(|(on, _)| started[w].is_none_or(|s| *on >= s));
        let inside = || mine().filter(|(on, _)| now.has(*on));
        let before = mine().filter(|(on, _)| now.from.is_some_and(|from| *on < from)).max();
        // One that began before and was never marked then, as one that was imported: its first mark is where it stood.
        // shortcut: with no day of its start all of it counts at its first mark, as of one added today; have the import keep where a work stood if that must be exact.
        let stood = before.or_else(|| inside().min().filter(|_| started[w].is_some_and(|s| now.from.is_some_and(|from| s < from)))).map_or(0, |(_, done)| *done);
        // A time that began again on the day the last one ended has the mark of both.
        inside().max().map_or(0, |(_, done)| *done).min(cards[w].done).saturating_sub(stood)
    };
    let mut seen: Vec<Seen> = (0..cards.len())
        .filter(|w| days_of.contains_key(w) || times.contains_key(w) || going(*w) > 0)
        .map(|w| {
            let n = times.get(&w).map_or(0, |t| t.0);
            let runtime = runtimes.get(&cards[w].id).map(String::as_str);
            // Without a length, as every game, it is what the person wrote of each time.
            let written = || fins.iter().filter(|f| f.w == w && now.has_or_undated(f.on)).try_fold(0u32, |sum, f| sum.checked_add(f.done.checked_mul(each(&cards[w], None)?)?));
            let over = length(&cards[w], runtime).map_or_else(written, |all| all.checked_mul(n));
            let left = each(&cards[w], runtime).and_then(|one| one.checked_mul(going(w)));
            let minutes = over.unwrap_or(0).checked_add(left.unwrap_or(0)).filter(|m| *m > 0);
            Seen { id: cards[w].id, times: n, days: days_of.get(&w).copied().unwrap_or(0), minutes }
        })
        .collect();
    seen.sort_by_key(|s| (Reverse(s.days), Reverse(s.times), s.id));
    let people = people::of(conn, &seen.iter().map(|s| &cards[index[&s.id]]).collect::<Vec<_>>())?;

    let a_year_ago = back_a_year(today);
    let highlights = Highlights {
        first: dated.first().map(|&(d, w)| card(w, Some(d), None)),
        last: dated.iter().max().map(|&(d, w)| card(w, Some(d), None)),
        highest: rows.iter().max_by_key(|r| (r.1, r.2, Reverse(r.0))).map(|&(w, _, on)| card(w, on, None)),
        lowest: rows.iter().min_by_key(|r| (r.1, Reverse(r.2), r.0)).map(|&(w, _, on)| card(w, on, None)),
        year_ago: fins
            .iter()
            .filter_map(|f| f.on.map(|d| ((d - a_year_ago).num_days().abs(), d, f.w)))
            .filter(|(gap, ..)| *gap <= 15)
            .min()
            .map(|(_, d, w)| card(w, Some(d), None)),
        most_times: times.iter().filter(|(_, (n, _))| *n >= 2).max_by_key(|(w, (n, on))| (*n, *on, Reverse(**w))).map(|(&w, &(n, on))| card(w, on, Some(n))),
    };

    // The pile is how things are now: only the types filter it.
    let count = |s: Status| cards.iter().filter(|c| c.status == s).count() as u32;
    let (planned, finished_now, dropped) = (count(Status::Planned), count(Status::Finished), count(Status::Dropped));
    let last_12 = span(Period::Last12, today);
    let pace = fins.iter().filter(|f| f.on.is_some_and(|d| last_12.has(d))).count() as f32 / 12.0;
    let pile = Pile {
        planned,
        in_progress: count(Status::InProgress),
        finished: finished_now,
        dropped,
        months_to_clear: (pace > 0.0).then(|| planned as f32 / pace),
        drop_rate: (finished_now + dropped > 0).then(|| dropped as f32 / (finished_now + dropped) as f32),
    };

    let years: BTreeSet<i32> = fins.iter().filter_map(|f| f.on).chain(progress.iter().map(|p| p.0)).map(|d| d.year()).collect();
    Ok(Stats {
        years: years.into_iter().rev().collect(),
        finished_by_type: by_type,
        numbers: Numbers { finished, finished_before, average: mean(rows.iter().map(|r| r.1)), average_before, active_days, streak, best_streak, busiest_weekday },
        highlights,
        days,
        months,
        by_year,
        when,
        scores,
        timeline,
        groups,
        seen,
        people,
        pile,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::NewWork;
    use rusqlite::params;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    const TODAY: &str = "2026-12-05";

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn run(c: &Connection, period: Period) -> Stats {
        compute(c, &MediaType::ALL, period, d(TODAY)).unwrap()
    }

    #[test]
    fn the_timeline_has_each_dated_score_of_the_period_oldest_first() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "New", Some("2026-11-02"), Some(80));
        finished(&mut c, MediaType::Book, "Early", Some("2026-01-20"), Some(40));
        finished(&mut c, MediaType::Movie, "Old", Some("2024-05-01"), Some(99));
        finished(&mut c, MediaType::Movie, "No score", Some("2026-03-01"), None);
        finished(&mut c, MediaType::Movie, "No day", None, Some(10));
        let of = |p| run(&c, p).timeline.into_iter().map(|x| (x.title, x.score)).collect::<Vec<_>>();
        assert_eq!(of(Period::ThisYear), [("Early".to_string(), 40), ("New".to_string(), 80)]);
        assert_eq!(of(Period::All).first().unwrap().0, "Old");
        assert_eq!(of(Period::All).len(), 3, "a score with no day has no place in time");
    }

    /// A work finished on a day, or on none, with a score.
    fn finished(c: &mut Connection, ty: MediaType, title: &str, on: Option<&str>, score: Option<u8>) -> i64 {
        let new = NewWork { media_type: ty, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status: Status::Finished, finished_on: on.map(d), finished_now: false };
        let id = works::create(c, &new, d(TODAY).and_hms_opt(12, 0, 0).unwrap()).unwrap();
        c.execute("UPDATE work SET score = ?2 WHERE id = ?1", params![id, score]).unwrap();
        id
    }

    #[test]
    fn what_was_done_has_its_days_its_finishes_and_its_minutes() {
        let (_d, mut c) = setup();
        let movie = finished(&mut c, MediaType::Movie, "Movie", Some("2026-11-02"), Some(80));
        let old = finished(&mut c, MediaType::Movie, "Old", Some("2024-05-01"), None);
        let series = finished(&mut c, MediaType::Series, "Series", Some("2026-03-03"), None);
        let undated = finished(&mut c, MediaType::Book, "No day", None, None);
        c.execute("UPDATE work SET total = 10, creator = 'Avery Sample' WHERE id = ?1", [series]).unwrap();
        for id in [movie, old, series, undated] {
            c.execute(r#"INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'facts', 'tmdb', '[{"key":"format","value":"TV"},{"key":"runtime","value":"50 min"}]', '2026-12-01')"#, [id]).unwrap();
        }
        for on in ["2026-03-01", "2026-03-02", "2025-01-01"] {
            event(&c, series, "progress", on, None);
        }
        let of = |p| run(&c, p).seen.into_iter().map(|s| (s.id, s.times, s.days, s.minutes)).collect::<Vec<_>>();
        assert_eq!(of(Period::ThisYear), [(series, 1, 3, Some(500)), (movie, 1, 1, Some(50))]);
        assert_eq!(of(Period::All), [(series, 1, 4, Some(500)), (movie, 1, 1, Some(50)), (old, 1, 1, Some(50)), (undated, 1, 0, None)]);
        // A game played twice, and started again since: each time has its own hours.
        let game = finished(&mut c, MediaType::Game, "Game", Some("2026-04-01"), None);
        c.execute("UPDATE pass SET done = 30 WHERE work_id = ?1", [game]).unwrap();
        c.execute("INSERT INTO pass (work_id, finished_on, done) VALUES (?1, '2025-04-01', 10), (?1, NULL, 2)", [game]).unwrap();
        c.execute("UPDATE work SET status = 'in_progress' WHERE id = ?1", [game]).unwrap();
        let hours = |p| run(&c, p).seen.into_iter().find(|s| s.id == game).unwrap().minutes;
        assert_eq!((hours(Period::ThisYear), hours(Period::All)), (Some(1800), Some(2520)), "the 2 hours of the time that goes on have no day, so they are of all time only");
        // A series left midway: each year has the episodes of its own days. A movie stopped at a minute has those minutes.
        let on = finished(&mut c, MediaType::Series, "Going on", None, None);
        let half = finished(&mut c, MediaType::Movie, "Half", None, None);
        for (id, done) in [(on, 8), (half, 30)] {
            c.execute("UPDATE work SET status = 'in_progress', total = 100 WHERE id = ?1", [id]).unwrap();
            c.execute("UPDATE pass SET done = ?2 WHERE work_id = ?1", params![id, done]).unwrap();
            c.execute(r#"INSERT INTO work_extra (work_id, kind, source, json, fetched_on) VALUES (?1, 'facts', 'tmdb', '[{"key":"runtime","value":"50 min"}]', '2026-12-01')"#, [id]).unwrap();
        }
        for (id, day, done) in [(on, "2025-11-01", 5), (on, "2026-02-01", 6), (on, "2026-02-09", 8), (half, "2026-02-09", 30)] {
            c.execute("INSERT INTO event (work_id, kind, on_date, done) VALUES (?1, 'progress', ?2, ?3)", params![id, day, done]).unwrap();
        }
        let short = finished(&mut c, MediaType::Movie, "No length", Some("2026-03-01"), None);
        c.execute("UPDATE pass SET done = 95 WHERE work_id = ?1", [short]).unwrap();
        let spent = |p, id| run(&c, p).seen.into_iter().find(|s| s.id == id).and_then(|s| s.minutes);
        assert_eq!([Period::Year(2025), Period::ThisYear, Period::All].map(|p| spent(p, on)), [Some(250), Some(150), Some(400)]);
        assert_eq!([Period::Year(2025), Period::ThisYear, Period::All].map(|p| spent(p, half)), [None, Some(30), Some(30)]);
        // One that was imported in the middle, and began in another year, counts from its first mark.
        c.execute("UPDATE pass SET started_on = '2025-05-05', done = 40 WHERE work_id = ?1", [on]).unwrap();
        c.execute("DELETE FROM event WHERE work_id = ?1", [on]).unwrap();
        for (day, done) in [("2026-02-01", 38), ("2026-02-09", 40)] {
            c.execute("INSERT INTO event (work_id, kind, on_date, done) VALUES (?1, 'progress', ?2, ?3)", params![on, day, done]).unwrap();
        }
        assert_eq!(spent(Period::ThisYear, on), Some(100));
        // It ended and began again on the same day: the mark of that day is of the time that is over.
        c.execute("UPDATE pass SET started_on = '2026-02-01', finished_on = '2026-02-09', done = 100 WHERE work_id = ?1", [on]).unwrap();
        c.execute("INSERT INTO pass (work_id, started_on, done) VALUES (?1, '2026-02-09', 0)", [on]).unwrap();
        assert_eq!(spent(Period::ThisYear, on), Some(5000));
        // A movie that no Source gave a length keeps the minutes the person wrote, also when it is over.
        assert_eq!(spent(Period::ThisYear, short), Some(95));
        assert_eq!(run(&c, Period::ThisYear).people.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Avery Sample"]);
    }

    fn event(c: &Connection, id: i64, kind: &str, on: &str, at: Option<&str>) {
        c.execute("INSERT INTO event (work_id, kind, on_date, at_time) VALUES (?1, ?2, ?3, ?4)", params![id, kind, on, at]).unwrap();
    }

    #[test]
    fn period_bounds() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "A", Some("2025-12-05"), None);
        finished(&mut c, MediaType::Movie, "B", Some("2026-03-01"), None);
        finished(&mut c, MediaType::Movie, "C", Some("2024-06-01"), None);
        let n = |p| run(&c, p).numbers.finished;
        assert_eq!((n(Period::ThisYear), n(Period::Last12), n(Period::All), n(Period::Year(2025))), (1, 2, 3, 1));
    }

    #[test]
    fn comparison_only_with_a_record_a_year_before() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "B", Some("2026-03-01"), Some(80));
        let s = run(&c, Period::ThisYear).numbers;
        assert_eq!((s.finished_before, s.average_before), (None, None));
        finished(&mut c, MediaType::Movie, "A", Some("2025-03-01"), Some(60));
        let s = run(&c, Period::ThisYear).numbers;
        assert_eq!((s.finished, s.average, s.finished_before, s.average_before), (1, Some(80.0), Some(1), Some(60.0)));
        let s = run(&c, Period::All).numbers;
        assert_eq!((s.finished, s.finished_before, s.average_before), (2, None, None));
        assert_eq!(run(&c, Period::Year(2025)).numbers.finished_before, None);
    }

    #[test]
    fn streak_counts_until_yesterday() {
        let streak = |days: &[&str]| {
            let (_d, mut c) = setup();
            let id = finished(&mut c, MediaType::Book, "A", None, None);
            days.iter().for_each(|day| event(&c, id, "progress", day, Some("10:00")));
            run(&c, Period::All).numbers.streak
        };
        assert_eq!(streak(&["2026-12-03", "2026-12-04", "2026-12-05"]), 3);
        assert_eq!(streak(&["2026-12-03", "2026-12-04"]), 2);
        assert_eq!(streak(&["2026-12-01", "2026-12-02"]), 0);
    }

    #[test]
    fn hand_picked_dates_stay_out_of_when() {
        let (_d, mut c) = setup();
        let a = finished(&mut c, MediaType::Movie, "A", Some("2026-12-04"), None); // chosen by hand: no time
        let b = finished(&mut c, MediaType::Movie, "B", Some("2026-12-04"), None);
        c.execute("UPDATE pass SET finished_time = '21:07' WHERE work_id = ?1", [b]).unwrap();
        event(&c, a, "progress", "2026-12-05", Some("09:30"));
        event(&c, a, "scored", "2026-12-05", Some("09:31")); // only progress counts
        let w = run(&c, Period::All).when;
        let (fri, sat) = (d("2026-12-04").weekday().num_days_from_sunday() as usize, d("2026-12-05").weekday().num_days_from_sunday() as usize);
        assert_eq!(w.iter().flatten().sum::<u32>(), 2);
        assert_eq!((w[fri][21], w[sat][9]), (1, 1));
    }

    #[test]
    fn undated_works_only_in_all() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "A", None, Some(70));
        let s = |p| {
            let s = run(&c, p);
            (s.numbers.finished, s.scores.iter().sum::<u32>(), s.months.len())
        };
        assert_eq!(s(Period::All), (1, 1, 0));
        // Nothing counted, and the buckets of the period stay empty: 12 months, 13 for the last 365 days, 12 for a year.
        assert_eq!(s(Period::ThisYear), (0, 0, 12));
        assert_eq!(s(Period::Last12), (0, 0, 13));
        assert_eq!(s(Period::Year(2026)), (0, 0, 12));
    }

    #[test]
    fn months_turn_into_years_after_24() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "A", Some("2025-01-10"), None);
        finished(&mut c, MediaType::Movie, "B", Some("2026-11-02"), None);
        let s = run(&c, Period::All); // 23 months
        assert!(!s.by_year);
        assert_eq!((s.months.len(), s.months[0].start), (23, d("2025-01-01")));
        finished(&mut c, MediaType::Movie, "C", Some("2023-05-20"), None);
        let s = run(&c, Period::All);
        assert!(s.by_year);
        assert_eq!(s.months.iter().map(|b| (b.start, b.works.len(), b.last_year)).collect::<Vec<_>>(), [(d("2023-01-01"), 1, 0), (d("2024-01-01"), 0, 1), (d("2025-01-01"), 1, 0), (d("2026-01-01"), 1, 1)]);
        let s = run(&c, Period::Last12);
        assert!(!s.by_year);
        assert_eq!((s.months.len(), s.months.iter().map(|b| b.works.len()).sum::<usize>()), (13, 1));
    }

    #[test]
    fn group_minimums() {
        let (_d, mut c) = setup();
        let mut add = |title: &str, creator: &str, topics: &[&str], score: u8| {
            let new = NewWork { media_type: MediaType::Book, title: title.into(), year: Some(1994), creator: creator.into(), synopsis: String::new(), topics: topics.iter().map(|t| t.to_string()).collect(), status: Status::Finished, finished_on: Some(d("2026-05-01")), finished_now: false };
            let id = works::create(&mut c, &new, d(TODAY).and_hms_opt(12, 0, 0).unwrap()).unwrap();
            c.execute("UPDATE work SET score = ?2 WHERE id = ?1", params![id, score]).unwrap();
        };
        add("A", "Ann", &["Horror", "Grief"], 90);
        add("B", "Ann", &["Horror", "Grief"], 80);
        add("C", "Bob", &["Horror"], 70);
        let g = run(&c, Period::All).groups;
        assert_eq!(g.topics.iter().map(|x| (x.name.as_str(), x.scores.len())).collect::<Vec<_>>(), [("Horror", 3)]); // Grief has 2
        assert_eq!(g.creators.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Ann"]);
        assert_eq!((g.types[0].name.as_str(), g.decades[0].decade), ("book", 1990));
    }

    #[test]
    fn pile_ignores_the_period() {
        let (_d, mut c) = setup();
        finished(&mut c, MediaType::Movie, "Old", Some("2020-01-01"), None);
        finished(&mut c, MediaType::Movie, "Recent", Some("2026-06-01"), None);
        for (title, status) in [("P1", Status::Planned), ("P2", Status::Planned), ("P3", Status::Planned), ("D", Status::Dropped)] {
            let new = NewWork { media_type: MediaType::Movie, title: title.into(), year: None, creator: String::new(), synopsis: String::new(), topics: vec![], status, finished_on: None, finished_now: false };
            works::create(&mut c, &new, d(TODAY).and_hms_opt(12, 0, 0).unwrap()).unwrap();
        }
        let (all, year) = (run(&c, Period::All).pile, run(&c, Period::Year(1999)).pile);
        assert_eq!((year.planned, year.finished, year.dropped), (3, 2, 1));
        assert_eq!((all.planned, all.finished, all.dropped), (3, 2, 1));
        assert_eq!(year.months_to_clear, Some(3.0 / (1.0 / 12.0))); // one finish in the last 12 months
        assert_eq!(year.drop_rate, Some(1.0 / 3.0));
    }

    #[test]
    fn types_filter_everything() {
        let (_d, mut c) = setup();
        let m = finished(&mut c, MediaType::Movie, "M", Some("2025-02-01"), Some(80));
        let b = finished(&mut c, MediaType::Book, "B", Some("2026-02-01"), Some(60));
        event(&c, m, "progress", "2026-12-05", Some("10:00"));
        event(&c, b, "progress", "2026-12-04", Some("11:00"));
        let s = compute(&c, &[MediaType::Movie], Period::All, d(TODAY)).unwrap();
        assert_eq!(s.finished_by_type, [(MediaType::Movie, 1)]);
        assert_eq!((s.years.clone(), s.numbers.finished, s.numbers.average, s.numbers.active_days), (vec![2026, 2025], 1, Some(80.0), 2));
        assert_eq!((s.scores[80], s.scores[60], s.when.iter().flatten().sum::<u32>(), s.months.iter().map(|b| b.works.len() as u32).sum::<u32>()), (1, 0, 1, 1));
        assert_eq!((s.pile.finished, s.highlights.first.unwrap().work.id, s.groups.types.len(), s.days.len()), (1, m, 1, 1));
    }

    #[test]
    fn fast_with_5000_works() {
        let (_d, mut c) = setup();
        let tx = c.transaction().unwrap();
        for i in 0..5000 {
            let ty = to_text(&MediaType::ALL[i % 12]);
            let status = ["planned", "in_progress", "finished", "dropped"][i % 4];
            tx.execute("INSERT INTO work (media_type, title, status, score, year, creator, added_on, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, '2020-01-01', '2020-01-01 00:00:00')", params![ty, format!("W{i}"), status, (i % 101) as u8, 1950 + (i % 70) as i32, format!("C{}", i % 300)]).unwrap();
            let id = tx.last_insert_rowid();
            let day = d("2020-01-01") + Duration::days((i % 2500) as i64);
            tx.execute("INSERT INTO pass (work_id, finished_on, finished_time) VALUES (?1, ?2, '20:15')", params![id, day.to_string()]).unwrap();
            tx.execute("INSERT INTO event (work_id, kind, on_date, at_time, done) VALUES (?1, 'progress', ?2, '09:00', 5)", params![id, day.to_string()]).unwrap();
            tx.execute("INSERT INTO event (work_id, kind, on_date, at_time, score) VALUES (?1, 'scored', ?2, '09:05', 50)", params![id, day.to_string()]).unwrap();
        }
        tx.commit().unwrap();
        let start = std::time::Instant::now();
        let s = run(&c, Period::All);
        let took = start.elapsed();
        eprintln!("compute took {took:?}");
        assert!(s.numbers.finished > 4000);
        // Debug builds are not what the limit is about: only the release one is timed.
        assert!(cfg!(debug_assertions) || took < std::time::Duration::from_millis(100), "took {took:?}");
    }
}
