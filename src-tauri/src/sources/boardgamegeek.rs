//! BoardGameGeek: board games, with the token of an application.
use std::collections::HashSet;

use super::order::empty;
use super::synopsis::portuguese;
use super::text::{crew, encode, facts, fold, offset, plain, rating};
use super::xml::{parse, Node};
use crate::found::{Details, Extra, Found, Popularity};
use crate::net::{Fetch, NetError};
use crate::works::MediaType;

const API: &str = "https://boardgamegeek.com/xmlapi2";
/// How many games one call may name.
const MOST: usize = 20;
/// Their category of the games for adults only.
const ADULT: &str = "Mature / Adult";

/// One call. A 202 has no data: the reply is still being prepared, so the person is asked to try again in a minute.
fn ask(f: &dyn Fetch, key: Option<&str>, path: &str) -> Result<Node, NetError> {
    let token = format!("Bearer {}", key.ok_or(NetError::Refused)?);
    let reply = f.get(&format!("{API}/{path}"), &[("Authorization", &token)])?;
    if reply.status == 202 {
        return Err(NetError::Busy);
    }
    parse(&reply.body).ok().filter(|root| root.name == "items").ok_or(NetError::Unreadable)
}

/// The cheapest call that needs the token: a search of one exact name.
pub fn check(f: &dyn Fetch, key: &str) -> Result<(), NetError> {
    ask(f, Some(key), "search?type=boardgame&exact=1&query=Gloomhaven").map(|_| ())
}

/// Most of what they say is in the `value` of an element with no text.
fn value<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    node.child(name)?.attr("value").map(str::trim).filter(|v| !v.is_empty())
}

/// A number over zero: they write 0 for what they do not know.
fn number(node: &Node, name: &str) -> Option<u32> {
    value(node, name)?.parse().ok().filter(|n| *n > 0)
}

fn year(node: &Node) -> Option<i32> {
    number(node, "yearpublished").map(|y| y as i32)
}

/// What a game points to, such as its designers. "(Uncredited)" and the like are no one.
fn links<'a>(game: &'a Node, kind: &'a str) -> impl Iterator<Item = &'a str> {
    game.all("link").filter(move |l| l.attr("type") == Some(kind)).filter_map(|l| l.attr("value")).filter(|v| !v.is_empty() && !v.starts_with('('))
}

fn title(game: &Node) -> Option<String> {
    game.all("name").find(|n| n.attr("type") == Some("primary"))?.attr("value").filter(|v| !v.is_empty()).map(str::to_string)
}

fn designers(game: &Node) -> String {
    links(game, "boardgamedesigner").take(3).collect::<Vec<_>>().join(", ")
}

fn https(url: Option<&str>) -> Option<String> {
    url.filter(|u| u.starts_with("https://")).map(str::to_string)
}

fn score(game: &Node) -> Option<&Node> {
    game.child("statistics")?.child("ratings")
}

/// One page of the games with these ids, in their order, each with how many people rated it, and whether there is another page.
/// Only this second call has the pictures, and tells the expansions and the games for adults from the others.
fn games(f: &dyn Fetch, key: Option<&str>, t: MediaType, ids: &[String], page: u32, adult: bool) -> Result<(Vec<(u32, Found)>, bool), NetError> {
    let Some(asked) = ids.chunks(MOST).nth(offset(page, 1)) else { return Ok((vec![], false)) };
    let reply = ask(f, key, &format!("thing?id={}&stats=1", asked.join(",")))?;
    let mut found: Vec<(u32, Found)> = reply
        .all("item")
        .filter(|game| game.attr("type") == Some("boardgame"))
        .filter_map(|game| {
            let is_adult = links(game, "boardgamecategory").any(|c| c == ADULT);
            (adult || !is_adult).then_some(())?;
            let one = Found {
                source: "boardgamegeek".into(),
                code: game.attr("id")?.to_string(),
                media_type: t,
                title: title(game)?,
                year: year(game),
                creator: designers(game),
                thumb: https(game.text_of("thumbnail")),
                adult: is_adult,
                anime_like: false,
                topics: vec![],
                on: None,
            };
            Some((score(game).and_then(|s| number(s, "usersrated")).unwrap_or(0), one))
        })
        .collect();
    found.sort_by_key(|(_, game)| asked.iter().position(|id| *id == game.code));
    Ok((found, ids.len() > offset(page, MOST) + MOST))
}

/// An id goes back into an address, so it must be a number.
fn id_of(item: &Node) -> Option<String> {
    item.attr("id").filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).map(str::to_string)
}

pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let reply = ask(f, key, &format!("search?type=boardgame&query={}", encode(text)))?;
    let wanted = fold(text);
    let mut hits: Vec<(bool, bool, u64, String)> = reply
        .all("item")
        .filter_map(|item| {
            let (id, name) = (id_of(item)?, fold(value(item, "name")?));
            Some((name != wanted, !name.starts_with(&wanted), id.parse().ok()?, id))
        })
        .collect();
    // All the games come at once in no useful order: the exact name first, then those that start with it, then the lowest ids, since the known games came to the site first.
    hits.sort();
    // One game may come twice, by two of its names.
    let mut seen = HashSet::new();
    let ids: Vec<String> = hits.into_iter().map(|hit| hit.3).filter(|id| seen.insert(id.clone())).collect();
    let (mut found, more) = games(f, key, t, &ids, page, adult)?;
    found.sort_by_key(|(votes, _)| std::cmp::Reverse(*votes));
    Ok((found.into_iter().map(|(_, game)| game).collect(), more))
}

/// The 50 games most looked at now: they give no list of the best known ones.
pub fn popular(f: &dyn Fetch, key: Option<&str>, t: MediaType, page: u32, adult: bool) -> Result<(Vec<Found>, bool), NetError> {
    let ids: Vec<String> = ask(f, key, "hot?type=boardgame")?.all("item").filter_map(id_of).collect();
    let (found, more) = games(f, key, t, &ids, page, adult)?;
    Ok((found.into_iter().map(|(_, game)| game).collect(), more))
}

/// "2–4", or one number when both are the same or only one is known.
fn range(from: Option<u32>, to: Option<u32>) -> Option<String> {
    match (from, to) {
        (Some(a), Some(b)) if a < b => Some(format!("{a}–{b}")),
        (one, other) => one.or(other).map(|n| n.to_string()),
    }
}

pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError> {
    let reply = ask(f, key, &format!("thing?id={}&stats=1", encode(code)))?;
    let game = reply.child("item").ok_or(NetError::Unreadable)?;
    let title = title(game).ok_or(NetError::Unreadable)?;
    let score = score(game);
    let votes = score.and_then(|s| number(s, "usersrated"));
    let average = score.and_then(|s| value(s, "average")?.parse::<f64>().ok());
    // "Not Ranked" is no number.
    let rank = score.and_then(|s| s.child("ranks")?.all("rank").find(|r| r.attr("name") == Some("boardgame"))?.attr("value")?.parse().ok());
    let made: Vec<(&str, &str, Option<String>)> = ["boardgamedesigner", "boardgameartist"].into_iter().flat_map(|job| links(game, job).map(move |name| (job, name, None))).collect();
    let extras = [
        crew(&made),
        facts([
            ("players", range(number(game, "minplayers"), number(game, "maxplayers"))),
            ("playtime", range(number(game, "minplaytime"), number(game, "maxplaytime").or(number(game, "playingtime"))).map(|m| format!("{m} min"))),
            ("age_rating", number(game, "minage").map(|age| format!("{age}+"))),
            ("publisher", links(game, "boardgamepublisher").next().map(str::to_string)),
            ("start", year(game).map(|y| y.to_string())),
        ]),
        rank.map(|rank| Extra::Popularity(Popularity { rank: Some(rank), members: None })),
    ];
    // Their terms do not allow a change to the text, so nothing is cut from it.
    let synopsis = plain(game.text_of("description").unwrap_or_default());
    Ok(Details {
        title,
        year: year(game),
        creator: designers(game),
        synopsis_pt: portuguese(&synopsis),
        synopsis,
        cover: https(game.text_of("image")),
        genres: links(game, "boardgamecategory").chain(links(game, "boardgamemechanic")).map(str::to_string).collect(),
        ratings: average.zip(votes).map(|(average, votes)| rating("boardgamegeek", average, 10, Some(votes), None)).into_iter().collect(),
        extras: extras.into_iter().flatten().map(|e| ("boardgamegeek".to_string(), e)).collect(),
        ..empty("boardgamegeek", code, t)
    })
}

/// By its own code.
pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError> {
    let Some((_, code)) = codes.iter().find(|(source, _)| source == "boardgamegeek") else { return Ok(None) };
    details(f, key, t, code).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::found::facts_of;
    use crate::net::{Recorded, Reply};
    use crate::works::MediaType::BoardGame;

    const KEY: Option<&str> = Some("example");

    /// Answers only the calls that have the token in the header, where it belongs.
    struct Site(Recorded);
    impl Fetch for Site {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
            assert_eq!(headers, [("Authorization", "Bearer example")]);
            self.0.get(url, headers)
        }
        fn post_json(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            Err(NetError::Refused)
        }
    }

    fn site(answers: &[(&str, u16, &str)]) -> Site {
        let answers: Vec<(String, u16, Option<&str>)> = answers.iter().map(|(path, status, file)| (format!("{API}/{path}"), *status, Some(*file))).collect();
        Site(Recorded::new(&answers.iter().map(|(url, status, file)| (url.as_str(), *status, *file)).collect::<Vec<_>>()))
    }

    fn game(status: u16, file: &str) -> Result<Details, NetError> {
        details(&site(&[("thing?id=200&stats=1", status, file)]), KEY, BoardGame, "200")
    }

    #[test]
    fn the_known_game_comes_first_without_expansions_or_games_for_adults() {
        let site = site(&[("search?type=boardgame&query=harbor", 200, "boardgamegeek-search-hand.xml"), ("thing?id=400,200,300,90&stats=1", 200, "boardgamegeek-things-hand.xml")]);
        let titles = |adult| search(&site, KEY, BoardGame, "harbor", 1, adult).map(|(found, more)| (found.into_iter().map(|f| (f.title, f.adult)).collect::<Vec<_>>(), more)).unwrap();
        assert_eq!(titles(false), (vec![("Harbor Lights".to_string(), false), ("Harbor".to_string(), false)], false));
        assert_eq!(titles(true).0[1], ("Old Harbor".to_string(), true));
        let (found, _) = search(&site, KEY, BoardGame, "harbor", 1, false).unwrap();
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.code.as_str(), f.year, f.creator.as_str()), ("boardgamegeek", "200", Some(2015), "Robin Sketch, Casey Mock"));
        assert_eq!(f.thumb.as_deref(), Some("https://cf.geekdo-images.com/example__thumb/img/x=/fit-in/200x150/filters:strip_icc()/pic200.jpg"));
        assert_eq!((found[1].thumb.as_deref(), found[1].creator.as_str()), (None, ""), "a picture that is not https, and a designer who is no one");
        assert_eq!(search(&site, KEY, BoardGame, "harbor", 2, false).unwrap(), (vec![], false));
    }

    #[test]
    fn the_popular_games_keep_the_order_of_the_site() {
        let site = site(&[("hot?type=boardgame", 200, "boardgamegeek-hot-hand.xml"), ("thing?id=400,90,200&stats=1", 200, "boardgamegeek-things-hand.xml")]);
        let (found, more) = popular(&site, KEY, BoardGame, 1, false).unwrap();
        assert_eq!((found.iter().map(|f| f.code.as_str()).collect::<Vec<_>>(), more), (vec!["400", "200"], false));
    }

    #[test]
    fn boardgamegeek_details_read_the_whole_record() {
        let d = game(200, "boardgamegeek-thing-hand.xml").unwrap();
        assert_eq!((d.title.as_str(), d.year, d.creator.as_str(), d.total), ("Harbor Lights", Some(2015), "Robin Sketch, Casey Mock", None));
        assert_eq!(d.synopsis, "Each player keeps a lighthouse — and its boats.\n\nThe last lamp to go out wins & the others clean up.\n\n—description from the designer");
        assert_eq!(d.cover.as_deref(), Some("https://cf.geekdo-images.com/example__original/img/y=/0x0/filters:format(jpeg)/pic200.jpg"));
        assert_eq!(d.genres, ["Nautical", "Hand Management"]);
        assert_eq!((d.ratings[0].origin.as_str(), d.ratings[0].shown.as_str(), d.ratings[0].votes), ("boardgamegeek", "7.8/10", Some(9000)));
        assert_eq!(facts_of(&d.extras), ["players: 2–4", "playtime: 60–90 min", "age_rating: 12+", "publisher: Example Games", "start: 2015"]);
        let Some((_, Extra::Crew(crew))) = d.extras.first() else { panic!("no crew") };
        assert_eq!(crew.iter().map(|p| (p.name.as_str(), p.role.as_str())).collect::<Vec<_>>(), [("Robin Sketch", "Designer, Artist"), ("Casey Mock", "Designer"), ("Avery Sample", "Artist")]);
        assert!(d.extras.contains(&("boardgamegeek".to_string(), Extra::Popularity(Popularity { rank: Some(123), members: None }))));
    }

    #[test]
    fn a_game_with_zeros_for_what_they_do_not_know_has_none_of_it() {
        let d = game(200, "boardgamegeek-thing-bare-hand.xml").unwrap();
        assert_eq!((d.title.as_str(), d.synopsis.as_str(), d.year, d.cover, d.ratings.len()), ("Bare Example", "", None, None, 0));
        assert_eq!(facts_of(&d.extras), ["players: 1"]);
        assert_eq!(d.extras.len(), 1, "no crew and no rank");
    }

    #[test]
    fn a_reply_still_being_prepared_is_busy_and_a_refused_token_says_so() {
        assert_eq!(game(202, "boardgamegeek-thing-hand.xml").unwrap_err(), NetError::Busy);
        assert_eq!(game(200, "not-json-example.html").unwrap_err(), NetError::Unreadable);
        let test = |status| check(&site(&[("search?type=boardgame&exact=1&query=Gloomhaven", status, "boardgamegeek-search-hand.xml")]), "example");
        assert_eq!((test(200), test(401)), (Ok(()), Err(NetError::Status(401))));
    }

    #[test]
    fn a_game_is_found_by_its_own_code_only() {
        let site = site(&[("thing?id=200&stats=1", 200, "boardgamegeek-thing-hand.xml")]);
        let by = |source: &str, code: &str| lookup(&site, KEY, BoardGame, &[(source.into(), code.into())]).unwrap().map(|d| d.title);
        assert_eq!((by("boardgamegeek", "200").as_deref(), by("title", "Harbor Lights")), (Some("Harbor Lights"), None));
    }
}
