//! Small helpers every Source module shares.
use chrono::{Days, NaiveDate};
use serde_json::Value;

use crate::found::{Extra, Fact, Found, Person, Rating, PEOPLE_MAX};
use crate::net::{Fetch, NetError};

/// How many results a page of a search asks for, where the Source allows as many.
pub const PAGE: usize = 50;

/// How many results come before this page. Pages are counted from 1.
pub fn offset(page: u32, size: usize) -> usize {
    (page as usize).saturating_sub(1) * size
}

/// Cuts every `<name ...>...</name>` block, or everything after an unclosed one.
fn cut_blocks(html: &str, name: &str) -> String {
    let lower = html.to_ascii_lowercase(); // same byte offsets as `html`
    let (open, close) = (format!("<{name}"), format!("</{name}"));
    let mut out = String::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find(&open).map(|i| i + at) {
        out.push_str(&html[at..i]);
        match lower[i..].find(&close).and_then(|c| lower[i + c..].find('>').map(|g| i + c + g + 1)) {
            Some(end) => at = end,
            None => return out,
        }
    }
    out.push_str(&html[at..]);
    out
}

/// The letters and marks that pages write by name, beside those of XML.
const NAMED: [(&str, char); 30] = [
    ("mdash", '—'), ("ndash", '–'), ("hellip", '…'), ("lsquo", '‘'), ("rsquo", '’'), ("ldquo", '“'), ("rdquo", '”'), ("aacute", 'á'), ("agrave", 'à'), ("acirc", 'â'),
    ("atilde", 'ã'), ("auml", 'ä'), ("aring", 'å'), ("ccedil", 'ç'), ("eacute", 'é'), ("egrave", 'è'), ("ecirc", 'ê'), ("iacute", 'í'), ("oacute", 'ó'), ("ocirc", 'ô'),
    ("otilde", 'õ'), ("ouml", 'ö'), ("oslash", 'ø'), ("uacute", 'ú'), ("uuml", 'ü'), ("ntilde", 'ñ'), ("szlig", 'ß'), ("Eacute", 'É'), ("Ouml", 'Ö'), ("Uuml", 'Ü'),
];

pub(super) fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let Some(n) = name.strip_prefix('#') else { return NAMED.iter().find(|(named, _)| *named == name).map(|(_, c)| *c) };
            let code = match n.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

/// HTML to plain text: no tags, no script or style, `<br>` and `</p>` as line breaks, entities decoded. A `<` that opens no tag, as in "I <3 it" and "</3", stays.
pub fn plain(html: &str) -> String {
    let html = cut_blocks(&cut_blocks(html, "script"), "style");
    let mut text = String::new();
    let mut rest = html.as_str();
    while let Some(i) = rest.find('<') {
        text.push_str(&rest[..i]);
        rest = &rest[i..];
        let after = &rest[1..];
        if !after.starts_with('!') && !after.strip_prefix(['/', '?']).unwrap_or(after).starts_with(|c: char| c.is_ascii_alphabetic()) {
            text.push('<');
            rest = after;
            continue;
        }
        let Some(end) = rest.find('>') else { break };
        let tag = rest[1..end].trim().to_ascii_lowercase();
        if tag == "/p" || tag == "br" || tag.starts_with("br/") || tag.starts_with("br ") {
            text.push('\n');
        }
        rest = &rest[end + 1..];
    }
    text.push_str(rest);
    let mut decoded = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find('&') {
        decoded.push_str(&rest[..i]);
        rest = &rest[i..];
        // an entity is `&name;` with a short name; anything else stays as typed
        match rest.find(';').filter(|e| *e <= 10).and_then(|e| entity(&rest[1..e]).map(|c| (c, e))) {
            Some((c, e)) => {
                decoded.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    let mut lines: Vec<&str> = Vec::new();
    for line in decoded.lines().map(str::trim_end) {
        if !(line.is_empty() && lines.last().is_some_and(|l| l.is_empty())) {
            lines.push(line);
        }
    }
    lines.join("\n").trim().to_string()
}

/// The first 4 characters, when they are digits.
pub fn year_of(date: &str) -> Option<i32> {
    let year = date.get(..4)?;
    year.bytes().all(|b| b.is_ascii_digit()).then(|| year.parse().ok()).flatten()
}

fn number(value: f64, decimals: usize) -> String {
    if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.decimals$}") }
}

pub fn rating(origin: &str, value: f64, out_of: u16, votes: Option<u32>, via: Option<&str>) -> Rating {
    let shown = match (origin, out_of) {
        ("rotten_tomatoes" | "rotten_tomatoes_audience" | "kitsu" | "steam", _) => format!("{}%", number(value, 1)),
        (_, 100) => format!("{}/100", number(value, 1)),
        _ => format!("{value:.1}/{out_of}"),
    };
    Rating { origin: origin.to_string(), value, out_of, shown, votes, via: via.map(str::to_string), on: None, certified: false }
}

/// Lowercase, no accents of the Latin alphabet and no punctuation: "Amélie" is "amelie", "Steins;Gate" is "steinsgate".
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .replace('ß', "ss")
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// "Hunter x Hunter (2011)" is "Hunter x Hunter" when the work is from 2011: the year shows beside the title anyway.
pub fn without_year(title: &str, year: Option<i32>) -> String {
    match year.and_then(|y| title.strip_suffix(&format!(" ({y})"))) {
        Some(rest) if !rest.trim().is_empty() => rest.trim_end().to_string(),
        _ => title.to_string(),
    }
}

/// Percent-encodes everything but letters, digits and `-_.~`.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// A trailer's address, only for a YouTube key of 11 letters, digits, `-` or `_`: the screen opens it, so nothing else gets through.
pub fn youtube(key: &str) -> Option<String> {
    (key.len() == 11 && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| format!("https://www.youtube.com/watch?v={key}"))
}

/// The first letter in capitals, the rest as it is.
pub(super) fn capital(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// "Mondays and Thursdays at 21:00 (JST)", from days in any case. No time gives only the days; no days, nothing.
pub fn schedule(days: &[&str], time: &str, zone: Option<&str>) -> Option<String> {
    let days: Vec<String> = days.iter().filter(|d| !d.is_empty()).map(|d| format!("{}s", capital(&d.to_lowercase()))).collect();
    let (last, rest) = days.split_last()?;
    let mut said = if rest.is_empty() { last.clone() } else { format!("{} and {last}", rest.join(", ")) };
    if !time.is_empty() {
        said.push_str(&format!(" at {time}"));
        if let Some(zone) = zone {
            said.push_str(&format!(" ({zone})"));
        }
    }
    Some(said)
}

/// The two facts the Calendar reads of an anime that did not end, in Japan's time: the day of one episode, with its hour when it is known ("2026-10-04T00:30"), after which comes one a week, and the day of the last one.
/// Only of what comes out by the week: a movie has its day in `start`. Without the day of the end, it is counted from the start.
pub fn weekly(format: Option<&str>, one: Option<String>, start: Option<NaiveDate>, end: Option<&str>, episodes: Option<u64>) -> [(&'static str, Option<String>); 2] {
    let one = one.filter(|_| format.is_some_and(|f| f.eq_ignore_ascii_case("tv") || f.eq_ignore_ascii_case("ona")));
    let counted = || start?.checked_add_days(Days::new(7 * (episodes.filter(|n| *n > 0)? - 1)));
    let last = end.and_then(|d| d.parse().ok()).or_else(counted).filter(|_| one.is_some());
    [("airs", one), ("until", last.map(|d| d.to_string()))]
}

/// A format as a Source writes it, for the screen: "tv" is "TV", "light_novel" is "Light novel", "tv_special" is "TV special".
pub fn pretty(s: &str) -> String {
    if s.chars().count() <= 3 {
        return s.to_uppercase();
    }
    // A word of two letters inside a longer name is an abbreviation, like "tv".
    capital(&s.split('_').map(|w| if w.chars().count() <= 2 { w.to_uppercase() } else { w.to_string() }).collect::<Vec<_>>().join(" "))
}

/// A runtime as "24 min". Zero minutes is none.
pub fn minutes(n: Option<u64>) -> Option<String> {
    n.filter(|n| *n > 0).map(|n| format!("{n} min"))
}

/// How long a game takes, as "About 22 hours". Less than half an hour is still one.
pub fn about(hours: u64) -> String {
    if hours > 1 { format!("About {hours} hours") } else { "About 1 hour".to_string() }
}

/// The facts section from `(key, value)` pairs, each pair with no value left out. No value at all, no section.
pub fn facts(pairs: impl IntoIterator<Item = (&'static str, Option<String>)>) -> Option<Extra> {
    let facts: Vec<Fact> = pairs.into_iter().filter_map(|(key, value)| Some(Fact { key: key.to_string(), value: value? })).collect();
    (!facts.is_empty()).then_some(Extra::Facts(facts))
}

/// The jobs shown of the crew, in this order, each with the names that Sources give it. Executive producers are left out: they are many.
const JOBS: [(&str, &[&str]); 24] = [
    ("Creator", &["Creator", "Original Creator"]),
    ("Author", &["Author", "Story & Art"]),
    ("Director", &["Director"]),
    ("Writer", &["Writer", "Screenplay", "Teleplay", "Story", "Series Composition", "Script"]),
    ("Artist", &["Artist", "Art"]),
    ("Producer", &["Producer"]),
    ("Designer", &["Designer"]),
    ("Programmer", &["Programmer"]),
    ("Composer", &["Original Music Composer", "Composer", "Music"]),
    ("Cinematographer", &["Director of Photography", "Cinematography", "Cinematographer"]),
    ("Production designer", &["Production Design", "Production Designer"]),
    ("Art director", &["Art Direction", "Art Director"]),
    ("Character designer", &["Character Design", "Character Designer"]),
    // As the Sources of comics and of board games write them: in lowercase, so the crews of TMDB do not change.
    ("Writer", &["writer", "script"]),
    ("Penciler", &["penciler", "penciller", "pencils"]),
    ("Inker", &["inker", "inks"]),
    ("Artist", &["artist"]),
    ("Colorist", &["colorist", "colors"]),
    ("Letterer", &["letterer", "letters"]),
    ("Cover artist", &["cover"]),
    ("Editor", &["editor", "editing"]),
    ("Translator", &["translator"]),
    ("Designer", &["boardgamedesigner"]),
    ("Artist", &["boardgameartist"]),
];

/// The crew section from `(job, name, photo)`, by the order of `JOBS`. Someone with two jobs comes once, with both. No one, no section.
pub fn crew(all: &[(&str, &str, Option<String>)]) -> Option<Extra> {
    let mut out: Vec<Person> = vec![];
    for (role, jobs) in JOBS {
        for (_, name, photo) in all.iter().filter(|(job, name, _)| jobs.contains(job) && !name.trim().is_empty()) {
            match out.iter_mut().find(|p| p.name == *name) {
                Some(p) => {
                    if !p.role.split(", ").any(|r| r == role) {
                        p.role = format!("{}, {role}", p.role);
                    }
                    p.photo = p.photo.take().or_else(|| photo.clone());
                }
                None => out.push(Person { name: name.to_string(), role: role.to_string(), photo: photo.clone() }),
            }
        }
    }
    out.truncate(PEOPLE_MAX);
    (!out.is_empty()).then_some(Extra::Crew(out))
}

/// The crew section from `(role, name)`, in the order given, for the makers of what is read aloud or listened to, which `JOBS` does not name.
/// Someone with two roles comes once, with both. No one, no section.
pub fn credits<'a>(all: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<Extra> {
    let mut out: Vec<Person> = vec![];
    for (role, name) in all.into_iter().map(|(role, name)| (role, name.trim())).filter(|(_, name)| !name.is_empty()) {
        match out.iter_mut().find(|p| p.name == name) {
            Some(p) if p.role.split(", ").any(|r| r == role) => {}
            Some(p) => p.role = format!("{}, {role}", p.role),
            None => out.push(Person { name: name.to_string(), role: role.to_string(), photo: None }),
        }
    }
    out.truncate(PEOPLE_MAX);
    (!out.is_empty()).then_some(Extra::Crew(out))
}

/// The results whose title is the very text come first, for a site that puts a sequel before what it follows. The rest keeps its order.
pub fn exact_first(mut found: Vec<Found>, text: &str) -> Vec<Found> {
    let text = fold(text.trim());
    found.sort_by_key(|f| fold(&f.title) != text);
    found
}

/// A name to compare with the same one as another site writes it: "MIURA Kentaro", "Kentarou Miura" and "Kentarō Miura" are one person.
pub fn same_name(name: &str) -> String {
    let mut words: Vec<String> = name.split_whitespace().map(|w| fold(w).replace('ō', "o").replace('ū', "u").replace("ou", "o").replace("oo", "o").replace("uu", "u")).collect();
    words.sort();
    words.join(" ")
}

/// The genres of an album in one line. They are no topics of a story, so few of them become one.
pub fn sounds<'a>(genres: impl Iterator<Item = &'a str>) -> Option<String> {
    let all = genres.take(4).collect::<Vec<_>>().join(", ");
    let first = all.chars().next()?;
    Some(first.to_uppercase().chain(all.chars().skip(1)).collect())
}

/// What a reply has under this name. A reply that is a list or a text has nothing, where `reply[key]` of one that can change would panic.
pub fn take(reply: &mut Value, key: &str) -> Value {
    reply.get_mut(key).map(Value::take).unwrap_or_default()
}

/// The answer of a call after the first: one that is lost for good costs only what it has, and one that may work later fails the whole, or a Sync would write half of a work over the whole one.
pub fn optional(reply: Result<Value, NetError>) -> Result<Value, NetError> {
    match reply {
        Err(e) if e.passes() => Err(e),
        reply => Ok(reply.unwrap_or_default()),
    }
}

/// One GET, read as JSON. Anything that is not JSON is `Unreadable`.
pub fn get_json(f: &dyn Fetch, url: &str) -> Result<Value, NetError> {
    get_json_with(f, url, &[])
}

/// `get_json` with headers (a call with a header never follows a redirect).
pub fn get_json_with(f: &dyn Fetch, url: &str, headers: &[(&str, &str)]) -> Result<Value, NetError> {
    serde_json::from_slice(&f.get(url, headers)?.body).map_err(|_| NetError::Unreadable)
}

/// One POST with a JSON body, read as JSON.
pub fn post_json(f: &dyn Fetch, url: &str, body: &str) -> Result<Value, NetError> {
    serde_json::from_slice(&f.post_json(url, &[], body)?.body).map_err(|_| NetError::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_reads_sharp_s_as_ss() {
        assert_eq!(fold("Das Schloß"), fold("Das Schloss"));
    }

    #[test]
    fn a_title_loses_only_its_own_year_in_brackets() {
        assert_eq!(without_year("Hunter x Hunter (2011)", Some(2011)), "Hunter x Hunter");
        assert_eq!(without_year("Hunter x Hunter (2011)", Some(1999)), "Hunter x Hunter (2011)");
        assert_eq!(without_year("Hunter x Hunter (2011)", None), "Hunter x Hunter (2011)");
        assert_eq!(without_year("(2011)", Some(2011)), "(2011)");
        assert_eq!(without_year("One Piece", Some(1999)), "One Piece");
    }

    #[test]
    fn plain_text_drops_tags_and_scripts_and_decodes_entities() {
        let html = "<style>p{}</style><p>Tom &amp; Jerry &lt;3 &quot;hi&quot; it&#39;s<br>two&nbsp;words</p><SCRIPT type=x>alert(1)</SCRIPT>\n\n\n<p>&#65;&#x42;</p><p></p><p>end</p>";
        assert_eq!(plain(html), "Tom & Jerry <3 \"hi\" it's\ntwo words\n\nAB\n\nend");
        assert_eq!(plain("&amp;lt; <b>x</b>"), "&lt; x");
        assert_eq!(plain("The end </3 me. <i>Never</i> again<?xml:namespace prefix = o />"), "The end </3 me. Never again");
        assert_eq!(plain("I <3 it -> <i>all</i> of it, 1 < 2"), "I <3 it -> all of it, 1 < 2");
        assert_eq!(plain(""), "");
        assert_eq!(year_of("2008-01-20"), Some(2008));
        assert_eq!(year_of("19"), None);
        assert_eq!(year_of(""), None);
    }

    #[test]
    fn rating_keeps_the_original_format() {
        assert_eq!(rating("rotten_tomatoes", 96.0, 100, None, None).shown, "96%");
        assert_eq!(rating("kitsu", 82.5, 100, Some(3), Some("x")).shown, "82.5%");
        assert_eq!(rating("metacritic", 81.0, 100, None, None).shown, "81/100");
        assert_eq!(rating("imdb", 8.66, 10, Some(10), None).shown, "8.7/10");
        assert_eq!(rating("openlibrary", 4.2, 5, None, None).shown, "4.2/5");
        let r = rating("tvmaze", 9.2, 10, Some(7), Some("mdblist"));
        assert_eq!((r.origin.as_str(), r.value, r.out_of, r.votes, r.via.as_deref()), ("tvmaze", 9.2, 10, Some(7), Some("mdblist")));
    }

    #[test]
    fn text_goes_into_an_address_percent_encoded() {
        assert_eq!(encode("breaking bad&x=1/é"), "breaking%20bad%26x%3D1%2F%C3%A9");
    }

    #[test]
    fn a_youtube_key_must_be_eleven_safe_characters() {
        assert_eq!(youtube("dQw4w9WgXcQ").as_deref(), Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert_eq!(youtube("Ab-_0123456").as_deref(), Some("https://www.youtube.com/watch?v=Ab-_0123456"));
        for bad in ["short", "abc/def?ghi", "dQw4w9WgXcQQ", "dQw4w9WgXc ", "dQw4w9WgXé", ""] {
            assert_eq!(youtube(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_schedule_reads_as_a_sentence() {
        assert_eq!(schedule(&["Thursday"], "21:00", None).as_deref(), Some("Thursdays at 21:00"));
        assert_eq!(schedule(&["Monday", "Thursday"], "21:00", None).as_deref(), Some("Mondays and Thursdays at 21:00"));
        assert_eq!(schedule(&["sunday"], "00:30", Some("JST")).as_deref(), Some("Sundays at 00:30 (JST)"));
        assert_eq!(schedule(&[], "21:00", None), None);
        assert_eq!(schedule(&["Thursday"], "", None).as_deref(), Some("Thursdays"));
        assert_eq!(schedule(&["monday", "TUESDAY", "Wednesday"], "21:00", None).as_deref(), Some("Mondays, Tuesdays and Wednesdays at 21:00"));
    }

    #[test]
    fn pretty_names_a_format() {
        assert_eq!(pretty("tv"), "TV");
        assert_eq!(pretty("ova"), "OVA");
        assert_eq!(pretty("light_novel"), "Light novel");
        assert_eq!(pretty("tv_special"), "TV special");
        assert_eq!(pretty("one_shot"), "One shot");
        assert_eq!(pretty("movie"), "Movie");
        assert_eq!(pretty(""), "");
    }

    #[test]
    fn a_runtime_reads_in_minutes_and_zero_is_none() {
        assert_eq!(minutes(Some(24)).as_deref(), Some("24 min"));
        assert_eq!(minutes(Some(0)), None);
        assert_eq!(minutes(None), None);
    }

    #[test]
    fn facts_leave_out_the_keys_with_no_value_and_no_value_at_all_is_no_section() {
        let fact = |key: &str, value: &str| Fact { key: key.into(), value: value.into() };
        assert_eq!(facts([("format", Some("TV".into())), ("end", None), ("runtime", minutes(Some(24)))]), Some(Extra::Facts(vec![fact("format", "TV"), fact("runtime", "24 min")])));
        assert_eq!(facts([("end", None), ("runtime", minutes(Some(0)))]), None);
    }
}
