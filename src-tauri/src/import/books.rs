//! What people read: Goodreads, StoryGraph and Hardcover. Every row is a Book, also one that was heard: the three are lists of books.
use super::csv::Table;
use super::{isbn, score, stand, words, Entry, Pass, Told};
use crate::sources::text::plain;
use crate::works::MediaType::Book;
use crate::works::Status;

/// "The Glass Harbor (Harbor, #1)" without the series.
fn title(said: &str) -> &str {
    match said.trim_end().strip_suffix(')').and_then(|t| t.rsplit_once(" (")) {
        Some((title, series)) if series.contains('#') && !title.trim().is_empty() => title.trim_end(),
        _ => said,
    }
}

/// What the person wrote for all and what they wrote for themselves. Nothing leaves this computer, so both are kept.
fn review(public: &str, private: &str) -> String {
    [public, private].iter().map(|t| plain(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// Puts the times of a book where its status asks: `times` in all, of which only these have days.
fn passes(e: &mut Entry, mut dated: Vec<Pass>, times: usize) {
    let last = dated.iter().filter(|p| p.finished.is_some()).max().copied();
    match e.status {
        Some(Status::Dropped) => {
            if let Some(last) = last {
                (e.begun, e.dropped_on) = (last.started, last.finished);
                dated.retain(|p| *p != last);
            } else {
                e.begun = dated.iter().filter_map(|p| p.started).max();
            }
            e.passes = dated.into_iter().filter(|p| p.finished.is_some()).collect();
        }
        Some(Status::Finished | Status::InProgress) => {
            let going = e.status == Some(Status::InProgress);
            if going {
                e.begun = dated.iter().filter(|p| p.finished.is_none()).filter_map(|p| p.started).max();
            }
            // One that began on the day another did, and has no end, is the same one told twice.
            dated.retain(|p| p.finished.is_some() || !going && p.started.is_some());
            let ended: Vec<_> = dated.iter().filter(|p| p.finished.is_some()).filter_map(|p| p.started).collect();
            dated.retain(|p| p.finished.is_some() || p.started.is_none_or(|s| !ended.contains(&s)));
            // The time that goes on is counted too.
            let over = times.min(1000).saturating_sub(usize::from(going));
            e.passes = vec![Pass::default(); over.saturating_sub(dated.len())];
            e.passes.extend(dated);
        }
        // Read before, whatever the shelf it is on now.
        _ => {
            dated.retain(|p| p.finished.is_some());
            e.passes = vec![Pass::default(); times.min(1000).saturating_sub(dated.len())];
            e.passes.extend(dated);
        }
    }
}

pub fn goodreads(t: &Table) -> Told {
    let mut told = Told::from("goodreads");
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let mut e = Entry::new(Book, title(get("title")));
        if e.title.is_empty() {
            continue;
        }
        e.creator = get("author").to_owned();
        e.year = [get("original publication year"), get("year published")].iter().find_map(|y| y.parse().ok().filter(|y| *y != 0));
        e.isbn = isbn(get("isbn13")).or_else(|| isbn(get("isbn"))).into_iter().collect();
        e.score = score(get("my rating"), 5.0);
        e.review = review(get("my review"), get("private notes"));
        e.added_on = told.day(get("date added"));
        let shelf = get("exclusive shelf");
        // A shelf of the person's own, which says nothing of where they stand, is a tag like the others.
        if !stand(&mut e, shelf) {
            e.tag(shelf);
        }
        words(get("bookshelves")).filter(|w| !w.eq_ignore_ascii_case(shelf)).for_each(|w| e.tag(w));
        let read = told.day(get("date read")).map(|d| Pass { finished: Some(d), started: None });
        // Of a book that is being read, the day is the one of an earlier time.
        passes(&mut e, read.into_iter().collect(), get("read count").parse().unwrap_or(0));
        told.entries.push(e);
    }
    told
}

pub fn storygraph(t: &Table) -> Told {
    let mut told = Told::from("storygraph");
    // The files of 2021 have other names.
    let either = |row: &[String], a: &str, b: &str| Some(t.cell(row, a)).filter(|c| !c.is_empty()).unwrap_or_else(|| t.cell(row, b)).to_owned();
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let mut e = Entry::new(Book, get("title"));
        if e.title.is_empty() {
            continue;
        }
        e.creator = either(row, "authors", "author");
        // Of a book with none it is a code of the site.
        e.isbn = isbn(&either(row, "isbn/uid", "isbn")).into_iter().collect();
        e.score = score(get("star rating"), 5.0);
        e.review = plain(get("review"));
        e.added_on = told.day(get("date added"));
        stand(&mut e, get("read status"));
        words(get("tags")).for_each(|w| e.tag(w));
        let mut dated: Vec<Pass> = vec![];
        for span in words(get("dates read")) {
            // One day alone is the one it was finished on.
            let (from, to) = span.split_once('-').unwrap_or(("", span));
            dated.push(Pass { started: told.day(from), finished: told.day(to) });
        }
        if dated.is_empty() {
            dated.extend(told.day(get("last date read")).map(|d| Pass { finished: Some(d), started: None }));
        }
        passes(&mut e, dated, get("read count").parse().unwrap_or(0));
        told.entries.push(e);
    }
    told
}

pub fn hardcover(t: &Table) -> Told {
    let mut told = Told::from("hardcover");
    for row in &t.rows {
        let get = |name| t.cell(row, name);
        let mut e = Entry::new(Book, get("title"));
        if e.title.is_empty() {
            continue;
        }
        if get("status").eq_ignore_ascii_case("ignored") {
            told.leave(&e.title, "You marked it as ignored on Hardcover.");
            continue;
        }
        // "Ana Prado, Eva Lind (Translator)": who has a part in parentheses did not write it.
        e.creator = words(get("author")).filter(|a| !a.ends_with(')') || a.ends_with("(Author)")).map(|a| a.trim_end_matches("(Author)").trim()).collect::<Vec<_>>().join(", ");
        e.year = get("publish date").get(..4).and_then(|y| y.parse().ok());
        e.isbn = isbn(get("isbn 13")).or_else(|| isbn(get("isbn 10"))).into_iter().collect();
        e.score = score(get("rating"), 5.0);
        e.review = review(&get("review").replace("\\n", "\n"), &get("private notes").replace("\\n", "\n"));
        e.reviewed_on = if e.review.is_empty() { None } else { told.day(get("review date")) };
        e.added_on = told.day(get("date added"));
        stand(&mut e, get("status"));
        words(get("tags")).for_each(|w| e.tag(w));
        for list in words(get("lists")) {
            let (name, place) = list.strip_suffix(')').and_then(|l| l.rsplit_once(" (#")).map_or((list, None), |(name, n)| (name, n.parse::<f32>().ok()));
            e.lists.push((name.to_owned(), place.map_or(told.entries.len() as u32, |n| n as u32)));
        }
        // The two are pairs by their place, and one with no day is empty.
        let (from, to): (Vec<&str>, Vec<&str>) = (get("date started").split(',').collect(), get("date finished").split(',').collect());
        let dated: Vec<Pass> = (0..from.len().max(to.len())).map(|i| Pass { started: from.get(i).and_then(|d| told.day(d)), finished: to.get(i).and_then(|d| told.day(d)) }).filter(|p| *p != Pass::default()).collect();
        let times = dated.len();
        passes(&mut e, dated, times);
        told.entries.push(e);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::super::tests::{day, on};
    use super::*;

    fn span(a: &str, b: &str) -> Pass {
        Pass { started: Some(day(a)), ..on(b) }
    }

    #[test]
    fn goodreads_reads_shelves_and_counts() {
        let t = Table::read(
            "Book Id,Title,Author,Author l-f,Additional Authors,ISBN,ISBN13,My Rating,Publisher,Binding,Number of Pages,Year Published,Original Publication Year,Date Read,Date Added,Bookshelves,Bookshelves with positions,Exclusive Shelf,My Review,Spoiler,Private Notes,Read Count,Owned Copies\n\
             1,\"The Glass Harbor (Harbor, #1)\",Ana  Prado,\"Prado, Ana\",Rui Leme,\"=\"\"0261103571\"\"\",\"=\"\"9780261103573\"\"\",4.5,P,Paperback,320,2019,2018,2026/03/14,2026/02/01,\"favorites, sea\",\"favorites (#1), sea (#4)\",read,Good.<br/>Sad end.,,lent to Rui,3,1\n\
             2,Salt Roads (Part One),Tom Beck,,,\"=\"\"\"\"\",\"=\"\"\"\"\",0,,,,2021,,,2026/05/02,to-read,,to-read,,,,0,0\n\
             3,Slow,Mia Holt,,,,,0,,,,,,2020/01/01,2019/01/01,,,currently-reading,,,,2,0\n\
             4,Stop,Mia Holt,,,,,2,,,,,,2020/01/01,2019/01/01,did-not-finish,,did-not-finish,,,,0,0\n\
             5,Odd,Mia Holt,,,,,0,,,,,,,2019/01/01,\"at-the-cabin\",,at-the-cabin,,,,0,0\n\
             6,Old,Mia Holt,,,,,0,,,,,,2018/01/01,2017/01/01,,,favorites,,,,2,0\n\
             7,Next,Mia Holt,,,,,0,,,,,,2018/01/01,2017/01/01,,,to-read,,,,1,0\n",
        )
        .unwrap();
        let told = goodreads(&t);
        let one = &told.entries[0];
        assert_eq!((one.title.as_str(), one.year, one.isbn.join("").as_str(), one.score), ("The Glass Harbor", Some(2018), "9780261103573", Some(90)));
        assert_eq!((one.passes.as_slice(), one.tags.join("|").as_str(), one.review.as_str()), (&[Pass::default(), Pass::default(), on("2026-03-14")][..], "favorites|sea", "Good.\nSad end.\n\nlent to Rui"));
        let two = &told.entries[1];
        assert_eq!((two.title.as_str(), two.status, two.isbn.len(), two.tags.len(), two.passes.len()), ("Salt Roads (Part One)", Some(Status::Planned), 0, 0, 0));
        assert_eq!((told.entries[2].status, told.entries[2].passes.as_slice()), (Some(Status::InProgress), &[on("2020-01-01")][..]));
        assert_eq!((told.entries[3].status, told.entries[3].dropped_on, told.entries[3].passes.len()), (Some(Status::Dropped), Some(day("2020-01-01")), 0));
        assert_eq!((told.entries[4].status, told.entries[4].tags.join("|").as_str(), told.entries[4].passes.len()), (None, "at-the-cabin", 0));
        assert_eq!((told.entries[5].status, told.entries[5].passes.as_slice()), (None, &[Pass::default(), on("2018-01-01")][..]), "read twice, on a shelf of the person");
        assert_eq!((told.entries[6].status, told.entries[6].passes.as_slice()), (Some(Status::Planned), &[on("2018-01-01")][..]));
    }

    #[test]
    fn storygraph_reads_every_time() {
        let t = Table::read(
            "Title,Authors,Contributors,ISBN/UID,Format,Read Status,Date Added,Last Date Read,Dates Read,Read Count,Star Rating,Review,Tags,Owned?\n\
             A,\"Ana Prado, Rui Leme\",,9780261103573,paperback,read,2026/02/01,2026/03/24,\"2026/03/19-2026/03/24, 2019/03/24, 2012\",4,4.25,<div>Fine</div>,\"sea, book-club\",Yes\n\
             B,Tom Beck,,B000000001,audio,currently-reading,,,\"2026/05/25-, 2020/01/02-2020/02/03\",2,,,,No\n\
             C,Tom Beck,,,digital,did-not-finish,,,2026/05/25-2026/06/01,0,1.0,,,No\n\
             D,Tom Beck,,,digital,read,,,\"2026/05/25-, 2026/05/25-2026/06/01\",1,,,,No\n\
             E,Tom Beck,,,digital,,,,,0,,,,No\n",
        )
        .unwrap();
        let told = storygraph(&t);
        let all = &told.entries;
        assert_eq!((all[0].passes.as_slice(), all[0].score, told.vague), (&[Pass::default(), Pass::default(), span("2026-03-19", "2026-03-24"), on("2019-03-24")][..], Some(85), 1), "four times, two with their days");
        assert_eq!((all[0].review.as_str(), all[0].tags.len()), ("Fine", 2));
        assert_eq!((all[1].status, all[1].begun, all[1].passes.as_slice(), all[1].isbn.len()), (Some(Status::InProgress), Some(day("2026-05-25")), &[span("2020-01-02", "2020-02-03")][..], 0));
        assert_eq!((all[2].begun, all[2].dropped_on, all[2].passes.len()), (Some(day("2026-05-25")), Some(day("2026-06-01")), 0));
        assert_eq!(all[3].passes, [span("2026-05-25", "2026-06-01")], "the same time told twice");
        assert_eq!(all[4].status, None);
    }

    #[test]
    fn hardcover_pairs_the_days_by_their_place() {
        let t = Table::read(
            "Title,Author,Series,Status,Privacy,Hardcover Book ID,ISBN 10,ISBN 13,Publish Date,Tags,Lists,Date Added,Date Started,Date Finished,Rating,Review,Review Date,Private Notes\n\
             A,\"Ana Prado, Eva Lind (Translator)\",Harbor (#1.0),Read,Public,1,0261103571,9780261103573,2019-04-02,sea,\"Owned, Sea Books (#3)\",2026-02-01,\"2019-03-01, 2026-03-19\",\"2019-03-24, 2026-03-24\",4.5,Good\\nSad end,2026-03-25T10:00:00Z,\n\
             B,Tom Beck,,Stopped,Private,2,,,,,,2026-06-10,2026-06-12,,2.0,,,Too slow\n\
             C,Tom Beck,,Read,Public,3,,,,,,,\",2026-01-02\",\"2025-01-01,\",,,,\n\
             D,Tom Beck,,Ignored,Public,4,,,,,,,,,,,,\n",
        )
        .unwrap();
        let told = hardcover(&t);
        let all = &told.entries;
        assert_eq!((all[0].creator.as_str(), all[0].review.as_str(), all[0].passes.as_slice()), ("Ana Prado", "Good\nSad end", &[span("2019-03-01", "2019-03-24"), span("2026-03-19", "2026-03-24")][..]));
        assert_eq!(all[0].lists, [("Owned".to_owned(), 0), ("Sea Books".to_owned(), 3)]);
        assert_eq!((all[1].status, all[1].begun, all[1].review.as_str(), all[1].score), (Some(Status::Dropped), Some(day("2026-06-12")), "Too slow", Some(40)));
        assert_eq!(all[2].passes, [on("2025-01-01"), Pass { started: Some(day("2026-01-02")), finished: None }]);
        assert_eq!((all.len(), told.left.len()), (3, 1));
    }
}
