//! What people play: HowLongToBeat and BoardGameGeek.
use super::csv::{cell, Table};
use super::{add_up, score, stand, Entry, Pass, Told};
use crate::sources::text::plain;
use crate::works::{MediaType, Status};

/// The places of the ticks of HowLongToBeat. The three in the middle are tabs that the person names, even with the name of another column, so no column of these is found by its name.
const PLAYING: usize = 2;
const BACKLOG: usize = 3;
const CUSTOM: std::ops::Range<usize> = 5..8;
const COMPLETED: usize = 8;
const RETIRED: usize = 9;

/// "22:30:00" in whole hours. With fewer parts it is less than one.
fn hours(time: &str) -> u32 {
    let parts: Vec<u32> = time.split(':').map(|p| p.trim().parse().unwrap_or(0)).collect();
    match parts[..] {
        [h, m, _] => h + u32::from(m >= 30),
        _ => 0,
    }
}

pub fn howlongtobeat(t: &Table) -> Told {
    let mut told = Told::from("howlongtobeat");
    let mut rows = vec![];
    for row in &t.rows {
        let mut e = Entry::new(MediaType::Game, cell(row, 0));
        if e.title.is_empty() {
            continue;
        }
        let get = |name| t.cell(row, name);
        let ticked = |at: usize| !cell(row, at).is_empty();
        for at in CUSTOM.filter(|at| ticked(*at)) {
            let tab = t.name(at);
            if !tab.to_lowercase().starts_with("custom") && !stand(&mut e, tab) {
                e.tag(tab);
            }
        }
        let (from, to) = (told.day(get("start date")), told.day(get("completion date")));
        if ticked(COMPLETED) {
            e.status = Some(Status::Finished);
            e.passes.push(Pass { started: from, finished: to });
        } else if ticked(RETIRED) {
            (e.status, e.begun, e.dropped_on) = (Some(Status::Dropped), from, to);
        } else if ticked(PLAYING) {
            (e.status, e.begun) = (Some(Status::InProgress), from);
        } else if ticked(BACKLOG) {
            e.status = Some(Status::Planned);
        }
        e.done = hours(get("progress"));
        e.score = score(get("review"), 100.0);
        e.review = [get("review notes"), get("general notes"), get("retired notes")].iter().map(|n| plain(n)).filter(|n| !n.is_empty()).collect::<Vec<_>>().join("\n\n");
        e.added_on = told.day(get("added"));
        // It is not the system of the game, but the one the person has it on.
        e.tag(get("platform"));
        rows.push(e);
    }
    // One row for each time, or for each system.
    told.entries = add_up(rows);
    told
}

/// Without the marks of the site: "[b]Fun[/b]" is "Fun".
fn unmarked(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let mark = rest.find(']').map(|end| &rest[1..end]).filter(|m| {
            let name = m.trim_start_matches('/');
            m.len() < 200 && ["b", "i", "u", "s", "q", "-", "url", "size", "color", "thing", "user", "o", "c", "img", "spoiler"].contains(&name.split('=').next().unwrap_or_default().to_lowercase().as_str())
        });
        let skip = mark.map_or(1, |m| m.len() + 2);
        if mark.is_none() {
            out.push('[');
        }
        rest = &rest[skip..];
    }
    out + rest
}

pub fn boardgamegeek(t: &Table) -> Told {
    let mut told = Told::from("boardgamegeek");
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let id = get("objectid");
        let mut e = Entry::new(MediaType::BoardGame, get("objectname"));
        if e.title.is_empty() || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        e.code("boardgamegeek", id);
        // Before our era it is a number below zero.
        e.year = get("yearpublished").parse().ok().filter(|y| *y > 0);
        e.score = score(get("rating"), 10.0);
        e.review = plain(&unmarked(get("comment")));
        let is = |flag: &str| t.cell(row, flag) == "1";
        let plays: usize = get("numplays").parse().unwrap_or(0);
        if plays > 0 || e.score.is_some() {
            e.status = Some(Status::Finished);
            e.passes = vec![Pass::default(); plays.min(1000)];
        } else if ["wanttoplay", "wishlist", "wanttobuy", "preordered"].into_iter().any(is) {
            e.status = Some(Status::Planned);
        }
        for (flag, tag) in [("own", "Owned"), ("prevowned", "Previously owned"), ("wishlist", "Wishlist"), ("fortrade", "For trade")] {
            if is(flag) {
                e.tag(tag);
            }
        }
        told.entries.push(e);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::super::tests::{day, on};
    use super::*;

    const HEAD: &str = "\"Title\",\"Platform\",\"Playing\",\"Backlog\",\"Replay\",\"On hold\",\"To Buy\",\"Retired\",\"Completed\",\"Retired\",\"Retired Notes\",\"Start Date\",\"Completion Date\",\"Playthrough\",\"Progress\",\"Main Story\",\"General Notes\",\"Storefront\",\"Review\",\"Review Notes\",\"Added\",\"Updated\"\n";

    #[test]
    fn howlongtobeat_adds_up_the_rows_of_a_game() {
        let t = Table::read(&format!(
            "{HEAD}\"Papers, Please\",\"PC\",\"\",\"\",\"\",\"\",\"\",\"\",\"X\",\"\",\"\",\"2024-01-05\",\"2024-02-10\",\"First-Play\",\"22:30:00\",\"--\",\"\",\"Steam\",\"90\",\"One more run\",\"2024-01-05 18:02:11\",\"\"\n\
             \"Papers, Please\",\"Nintendo Switch\",\"\",\"\",\"\",\"\",\"\",\"\",\"X\",\"\",\"\",\"\",\"\",\"Replay\",\"5:10:00\",\"--\",\"\",\"\",\"0\",\"\",\"2025-01-05 18:02:11\",\"\"\n\
             Hill,PC,,,,X,X,,,,,2024-03-01,,First-Play,46:30,--,,,0,,,\n\
             Moor,PC,,,,,,,,X,Too long,2024-03-01,2024-04-01,First-Play,--,--,,,30,,,\n\
             Fen,PC,,X,,,,,,,,,,First-Play,--,--,,,0,,,\n"
        ))
        .unwrap();
        let all = howlongtobeat(&t).entries;
        assert_eq!(all.len(), 4);
        assert_eq!((all[0].passes.as_slice(), all[0].score, all[0].done, all[0].tags.join("|").as_str()), (&[Pass { started: Some(day("2024-01-05")), ..on("2024-02-10") }, Pass::default()][..], Some(90), 23, "PC|Nintendo Switch"));
        assert_eq!((all[1].status, all[1].tags.join("|").as_str(), all[1].begun, all[1].done), (Some(Status::InProgress), "On hold|To Buy|PC", None, 0));
        assert_eq!((all[2].status, all[2].dropped_on, all[2].review.as_str(), all[2].score), (Some(Status::Dropped), Some(day("2024-04-01")), "Too long", Some(30)));
        assert_eq!(all[3].status, Some(Status::Planned));
    }

    #[test]
    fn boardgamegeek_plays_are_times() {
        let t = Table::read(
            "objectname,rating,numplays,objectid,itemtype,own,wanttoplay,prevowned,wishlist,comment,collid,average,yearpublished,privatecomment\n\
             Harbor,7.5,2,13,standalone,1,0,0,0,\"[b]Fun[/b] [with 4]\nand [url=https://x.example]more[/url]\",1,6.9,1995,secret\n\
             Hill,0,,14,standalone,0,1,0,1,,2,8.3,0,\n\
             Fen,0,,15,expansion,1,0,0,0,,3,8.3,-3500,\n",
        )
        .unwrap();
        let all = boardgamegeek(&t).entries;
        assert_eq!((all[0].codes[0].1.as_str(), all[0].score, all[0].passes.len(), all[0].year), ("13", Some(75), 2, Some(1995)));
        assert_eq!(all[0].review, "Fun [with 4]\nand more");
        assert_eq!((all[1].status, all[1].tags.join("|").as_str(), all[1].year), (Some(Status::Planned), "Wishlist", None));
        assert_eq!((all[2].status, all[2].tags.join("|").as_str(), all[2].year), (None, "Owned", None));
    }
}
