//! The list of MyAnimeList, which other programs also write: Kitsu, Taiga and more.
use super::{score, stand, words, Entry, ImportError, Pass, Told};
use crate::sources::text::plain;
use crate::sources::xml::{self, Node};
use crate::works::{MediaType, Status};

/// A lone `&` as the text that it is. Other programs forget to write it as the format asks, and some titles have one. What is inside CDATA stays.
fn mended(page: &str) -> String {
    let mut out = String::with_capacity(page.len());
    for (i, block) in page.split("<![CDATA[").enumerate() {
        let after = match block.split_once("]]>") {
            Some((inside, after)) if i > 0 => {
                out.push_str("<![CDATA[");
                out.push_str(inside);
                out.push_str("]]>");
                after
            }
            _ => block,
        };
        for (i, piece) in after.split('&').enumerate() {
            if i > 0 {
                let name = piece.split_once(';').map_or("", |(name, _)| name);
                let entity = !name.is_empty() && name.len() <= 10 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#');
                out.push_str(if entity { "&" } else { "&amp;" });
            }
            out.push_str(piece);
        }
    }
    out
}

/// `page` may have words before the list, as when it was copied from a browser.
pub fn read(file: &str, page: &str) -> Result<Told, ImportError> {
    let bad = || ImportError::Damaged(file.to_owned());
    let list = page.find("<myanimelist").map(|at| &page[at..]).ok_or_else(bad)?;
    let root = xml::parse(mended(list).as_bytes()).map_err(|_| bad())?;
    let mut told = Told::from("myanimelist");
    for node in &root.children {
        let anime = node.name == "anime";
        // The rest is who the person is there: it is not read.
        if anime || node.name == "manga" {
            let e = entry(&mut told, node, anime);
            told.entries.extend(e);
        }
    }
    Ok(told)
}

fn entry(told: &mut Told, node: &Node, anime: bool) -> Option<Entry> {
    let get = |name: &str| node.text_of(name).unwrap_or_default();
    let count = |name: &str| get(name).parse::<u32>().unwrap_or(0);
    let kind = if anime { MediaType::Anime } else { MediaType::Manga };
    // Kitsu writes no titles: the code is enough.
    let mut e = Entry::new(kind, &plain(get(if anime { "series_title" } else { "manga_title" })));
    let id = if anime { count("series_animedb_id") } else { count("manga_mangadb_id").max(count("manga_mediadb_id")) };
    if id > 0 {
        e.code("myanimelist", format!("{}/{id}", if anime { "anime" } else { "manga" }));
    } else if e.title.is_empty() {
        return None;
    }
    let status = get("my_status");
    let word = match status {
        "1" => "watching",
        "2" => "completed",
        "3" => "on hold",
        "4" => "dropped",
        "6" => "plan to watch",
        other => other,
    };
    stand(&mut e, word);
    e.done = count(if anime { "my_watched_episodes" } else { "my_read_chapters" });
    e.total = Some(count(if anime { "series_episodes" } else { "manga_chapters" })).filter(|n| *n > 0);
    e.score = score(get("my_score"), 10.0);
    e.review = plain(get("my_comments"));
    let tags = plain(get("my_tags"));
    // Kitsu puts the notes in both places.
    if tags != e.review {
        words(&tags).for_each(|w| e.tag(w));
    }
    let (from, to) = (told.day(get("my_start_date")), told.day(get("my_finish_date")));
    let again = ["1", "YES", "yes"].contains(&get(if anime { "my_rewatching" } else { "my_rereading" })) || ["rereading", "rewatching"].contains(&word.to_lowercase().replace([' ', '-'], "").as_str());
    // How many times after the first. While one goes on, the earlier ones are over.
    let times = count(if anime { "my_times_watched" } else { "my_times_read" }).min(1000) as usize;
    if e.status == Some(Status::Finished) || again {
        e.passes = vec![Pass::default(); times];
        e.passes.push(Pass { started: from, finished: to });
        if again {
            e.status = Some(Status::InProgress);
        }
    } else if e.status == Some(Status::InProgress) {
        e.begun = from;
    } else if e.status == Some(Status::Dropped) {
        (e.begun, e.dropped_on) = (from, to);
    }
    let volumes = count("my_read_volumes");
    if !anime && e.done == 0 && volumes > 0 && e.status == Some(Status::InProgress) {
        told.leave(&e.shown(), format!("The file counts {volumes} volumes read and no chapter. The work comes with no progress: set the chapter by hand."));
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{day, on};
    use super::*;

    fn list(works: &str) -> Vec<Entry> {
        read("list.xml", &format!("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<!-- made by a program -->\n<myanimelist><myinfo><user_id>7</user_id><user_name>someone</user_name></myinfo>{works}</myanimelist>")).unwrap().entries
    }

    #[test]
    fn an_anime_seen_again_has_all_its_times() {
        let all = list(
            "<anime><series_animedb_id>900001</series_animedb_id><series_title><![CDATA[Tide & Ebb]]></series_title><series_type>TV</series_type><series_episodes>12</series_episodes><my_watched_episodes>12</my_watched_episodes><my_start_date>2014-10-05</my_start_date><my_finish_date>2014-12-28</my_finish_date><my_score>8</my_score><my_status>Completed</my_status><my_comments><![CDATA[Slow.<br />Good &amp; long.]]></my_comments><my_times_watched>2</my_times_watched><my_tags><![CDATA[sea, with Ana]]></my_tags><my_rewatching>0</my_rewatching></anime>\
             <anime><series_animedb_id>900002</series_animedb_id><series_title>Rock & Roll &lt;3</series_title><series_episodes>0</series_episodes><my_watched_episodes>3</my_watched_episodes><my_start_date>2020-00-00</my_start_date><my_finish_date>0000-00-00</my_finish_date><my_score>0</my_score><my_status>On-Hold</my_status></anime>\
             <anime><series_animedb_id>900003</series_animedb_id><series_title>Again</series_title><series_episodes>24</series_episodes><my_watched_episodes>5</my_watched_episodes><my_finish_date>2019-03-02</my_finish_date><my_status>Completed</my_status><my_times_watched>0</my_times_watched><my_rewatching>1</my_rewatching></anime>",
        );
        let tide = &all[0];
        assert_eq!((tide.title.as_str(), tide.codes[0].1.as_str(), tide.score, tide.done, tide.total), ("Tide & Ebb", "anime/900001", Some(80), 12, Some(12)));
        assert_eq!(tide.passes, [Pass::default(), Pass::default(), Pass { started: Some(day("2014-10-05")), ..on("2014-12-28") }]);
        assert_eq!((tide.review.as_str(), tide.tags.join("|").as_str()), ("Slow.\nGood & long.", "sea|with Ana"));
        let rock = &all[1];
        assert_eq!((rock.title.as_str(), rock.status, rock.score, rock.total, rock.begun, rock.tags.join("|").as_str()), ("Rock & Roll <3", Some(Status::InProgress), None, None, None, "On hold"));
        assert_eq!((all[2].status, all[2].done, all[2].passes.as_slice()), (Some(Status::InProgress), 5, &[on("2019-03-02")][..]));
    }

    #[test]
    fn a_manga_has_other_names_for_the_same_things() {
        let told = read(
            "m.xml",
            "This XML file does not appear to have any style information.\n<myanimelist>\
             <manga><manga_mangadb_id>13</manga_mangadb_id><manga_title><![CDATA[Ship]]></manga_title><manga_chapters>40</manga_chapters><my_read_chapters>7</my_read_chapters><my_status>Plan to Read</my_status><my_rereading>NO</my_rereading></manga>\
             <manga><manga_mediadb_id>14</manga_mediadb_id><my_read_volumes>3</my_read_volumes><my_read_chapters>0</my_read_chapters><my_status>1</my_status><my_comments>note</my_comments><my_tags>note</my_tags></manga>\
             <manga><manga_mangadb_id>15</manga_mangadb_id><manga_title>Oar</manga_title><my_status>Completed</my_status><my_rereading>YES</my_rereading><my_times_read>1</my_times_read></manga>\
             <manga><manga_mangadb_id>16</manga_mangadb_id><manga_title>Mast</manga_title><my_status>Reading</my_status><my_start_date>2024-01-05</my_start_date><my_rereading>NO</my_rereading></manga>\
             <manga><manga_mangadb_id>17</manga_mangadb_id><manga_title>Sail</manga_title><my_status>Re-Reading</my_status></manga>\
             <manga><manga_mangadb_id>0</manga_mangadb_id><my_status>Reading</my_status></manga></myanimelist>",
        )
        .unwrap();
        assert_eq!(told.entries.iter().map(|e| (e.codes[0].1.as_str(), e.status, e.passes.len())).collect::<Vec<_>>(), [("manga/13", Some(Status::Planned), 0), ("manga/14", Some(Status::InProgress), 0), ("manga/15", Some(Status::InProgress), 2), ("manga/16", Some(Status::InProgress), 0), ("manga/17", Some(Status::InProgress), 1)]);
        assert_eq!(told.entries[3].begun, Some(day("2024-01-05")), "one that is read is not one read again");
        assert_eq!((told.entries[1].review.as_str(), told.entries[1].tags.len()), ("note", 0));
        assert_eq!(told.left.len(), 1, "volumes with no chapter are told");
    }

    #[test]
    fn a_list_that_was_cut_is_damaged() {
        assert!(matches!(read("x.xml", "<myanimelist><anime><series_title>Tide"), Err(ImportError::Damaged(_))));
    }
}
