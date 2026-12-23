//! The boxes of a page of Wikipedia, as its editors write them: the one at the side, with who made the work, and the one with the scores of the critics.
//! The plain text of a page leaves them out.

/// Cuts everything from `open` to `close`, both included.
pub fn cut(text: &str, open: &str, close: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        rest = match rest[i..].find(close) {
            Some(end) => &rest[i + end + close.len()..],
            None => "",
        };
    }
    out + rest
}

/// The page without its comments and its references: neither is ever part of a value.
pub fn clean(page: &str) -> String {
    let text = cut(page, "<!--", "-->");
    // "<ref name="x" />" closes itself, and "<ref …>…</ref>" does not.
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("<ref") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find('>') else { return out };
        rest = if rest[..end].ends_with('/') { &rest[end + 1..] } else { rest.find("</ref>").map_or("", |e| &rest[e + 6..]) };
    }
    out + rest
}

/// The values of a box, by its lowercase name: `("director", "[[Avery Sample]]")`. `page` is already clean. `None`: the page has no such box.
pub fn fields(page: &str, names: &[&str]) -> Option<Vec<(String, String)>> {
    let lower = page.to_ascii_lowercase(); // same byte offsets as `page`
    let start = names.iter().filter_map(|n| lower.find(&format!("{{{{{n}")).map(|i| i + 2 + n.len())).min()?;
    Some(values(page, start))
}

/// Every box of these names, with where it starts: a page may have a list of them. `page` is already clean.
pub fn boxes(page: &str, names: &[&str]) -> Vec<(usize, Vec<(String, String)>)> {
    let lower = page.to_ascii_lowercase(); // same byte offsets as `page`
    lower
        .match_indices("{{")
        .filter_map(|(i, _)| {
            let said = lower[i + 2..].trim_start();
            let rest = names.iter().find_map(|n| said.strip_prefix(n))?;
            // "Graphic novel list/header" is another box.
            rest.starts_with(|c: char| c.is_whitespace() || c == '|').then(|| (i, values(page, page.len() - rest.len())))
        })
        .collect()
}

/// The values of the box whose name ends at `start`.
fn values(page: &str, start: usize) -> Vec<(String, String)> {
    let (mut depth, mut from, mut parts, mut end) = (1usize, start, vec![], page.len());
    let bytes = page.as_bytes();
    let mut i = start;
    while i < bytes.len() {
        match &bytes[i..bytes.len().min(i + 2)] {
            b"{{" | b"[[" => {
                depth += 1;
                i += 2;
                continue;
            }
            b"}}" | b"]]" => {
                depth -= 1;
                if depth == 0 {
                    end = i;
                    break;
                }
                i += 2;
                continue;
            }
            two if two.first() == Some(&b'|') && depth == 1 => {
                parts.push(&page[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(page.get(from..end).unwrap_or_default());
    parts.iter().skip(1).filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_owned())).filter(|(_, v)| !v.is_empty()).collect()
}

/// Words that stand among the names of a value and are none: the regions of a release, and what a name did.
const NO_NAME: [&str; 12] = ["JP", "NA", "EU", "WW", "AU", "PAL", "KR", "CN", "UK", "US", "Co-producer", "Producer"];

/// The value without its notes, whose names start like these in any case, each up to its own end: another may stand inside.
fn without(value: &str, notes: &[&str]) -> String {
    let lower = value.to_ascii_lowercase(); // same byte offsets as `value`
    let (mut out, mut at) = (String::new(), 0);
    while let Some(i) = notes.iter().filter_map(|n| lower[at..].find(n)).min() {
        out.push_str(&value[at..at + i]);
        at += i;
        let mut depth = 0;
        loop {
            match lower.as_bytes().get(at..at + 2) {
                Some(b"{{") => (depth, at) = (depth + 1, at + 2),
                Some(b"}}") => (depth, at) = (depth - 1, at + 2),
                Some(_) => at += 1,
                None => at = value.len(),
            }
            if depth == 0 || at == value.len() {
                break;
            }
        }
    }
    out + &value[at..]
}

/// The names in a value, each with the page it links to: lists of every kind, line breaks and commas all part them.
pub fn names(value: &str) -> Vec<(String, Option<String>)> {
    let value = cut(&without(value, &["{{efn", "{{refn", "{{sfn", "{{small"]), "<small", "</small>");
    // What is bold is the name of a platform, or of several.
    let value = value.lines().map(|l| l.split("'''").step_by(2).collect::<Vec<_>>().join("\n")).collect::<Vec<_>>().join("\n");
    let mut out: Vec<(String, Option<String>)> = vec![];
    let mut push = |text: &str, page: Option<&str>| {
        // What is in brackets tells which version.
        let name = text.split('(').next().unwrap_or_default().trim_matches(|c: char| c.is_whitespace() || "*•:;'\"".contains(c));
        // A name that has a page may start with "the", and have a "/": "Xbox Series X/S".
        let first = name.chars().next().filter(|c| c.is_alphanumeric() && (page.is_some() || !c.is_lowercase()) && name.contains(char::is_alphabetic));
        let fits = !name.contains(['=', '{', '}', '<', '>', ')']) && (page.is_some() || !name.contains('/')) && name.chars().count() <= 60 && !name.ends_with(" by") && !NO_NAME.contains(&name);
        let Some(first) = first.filter(|_| fits) else { return };
        // "iOS" and "id Software" are written so.
        let name = if name.starts_with("the ") { first.to_uppercase().chain(name.chars().skip(1)).collect::<String>() } else { name.to_owned() };
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, page.map(|p| p.trim().to_owned()).filter(|p| !p.is_empty())));
        }
    };
    let mut rest = value.as_str();
    loop {
        let (plain, link) = rest.split_once("[[").map_or((rest, None), |(a, b)| (a, Some(b)));
        // The name of the list is a word before its first "|".
        let plain = plain.split("{{").enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once('|').map_or("", |(_, after)| after) }).collect::<Vec<_>>().join("\n");
        let plain = plain.replace("<br", "\n<").replace(" and ", "\n").replace(" & ", "\n").replace("}}", "\n");
        for piece in plain.split(['\n', '|', ',', ';']) {
            push(piece.trim_start_matches("<>").trim_start_matches("< />").trim_start_matches("</>"), None);
        }
        let Some((inside, after)) = link.and_then(|l| l.split_once("]]")) else { break };
        let (page, shown) = inside.split_once('|').unwrap_or((inside, inside));
        push(shown, Some(page.split('#').next().unwrap_or(page)));
        rest = after;
    }
    out
}

/// The first score out of 100 in the value of the box that this site has: "PC: 94/100".
pub fn score(fields: &[(String, String)], site: &str) -> Option<f64> {
    fields.iter().filter(|(k, _)| k == site || k.strip_prefix(site).is_some_and(|rest| rest.starts_with('_'))).find_map(|(_, v)| {
        let head = &v[..v.find("/100")?];
        let digits = head.bytes().rev().take_while(u8::is_ascii_digit).count();
        head[head.len() - digits..].parse().ok().filter(|n| *n <= 100.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "{{Short description|A game}}\n{{Infobox video game\n| title = The Tide\n| developer = [[Low Water]]{{efn|With help}}\n| director = {{Unbulleted list|[[Avery Sample]]|Casey Mock<!-- of the levels -->}}\n| producer = Dana Fake<ref name=\"x\" /><br />[[Eli Stub (designer)|Eli Stub]]\n| designer = {{plainlist|\n* Fay Dummy\n* Gus Null (sound)}}\n| artist = Hal Void, Ivy Blank and Jo Nil\n| platforms = {{ubl|'''Now'''|[[PlayStation 5]]|[[Windows]]}}\n| writer =\n}}\n'''The Tide''' is a game.\n{{Video game reviews\n| MC = PC: 94/100<ref>{{cite web |title=The Tide |url=x}}</ref><br/>PS5: 96/100\n| OC = 97% recommend\n}}";

    fn only(value: &str) -> Vec<String> {
        names(value).into_iter().map(|(n, _)| n).collect()
    }

    #[test]
    fn a_box_gives_its_values_and_each_kind_of_list_its_names() {
        let page = clean(PAGE);
        let all = fields(&page, &["infobox video game"]).unwrap();
        let get = |k: &str| only(&all.iter().find(|(n, _)| n == k).unwrap_or_else(|| panic!("no {k}")).1);
        assert_eq!(get("director"), ["Avery Sample", "Casey Mock"]);
        assert_eq!(get("producer"), ["Dana Fake", "Eli Stub"]);
        assert_eq!(get("designer"), ["Fay Dummy", "Gus Null"]);
        assert_eq!(get("artist"), ["Hal Void", "Ivy Blank", "Jo Nil"]);
        assert_eq!(get("platforms"), ["PlayStation 5", "Windows"]);
        assert_eq!(get("developer"), ["Low Water"]);
        assert!(!all.iter().any(|(k, _)| k == "writer"), "an empty value is none");
        assert_eq!(names("[[Eli Stub (designer)|Eli Stub]]"), [("Eli Stub".to_string(), Some("Eli Stub (designer)".to_string()))]);
        assert_eq!(fields(&page, &["infobox album"]), None);
        assert_eq!(only("{{vgrelease|JP|Low Water|WW|[[High Water]]}} (Additional work by [[the Beatles|the Beatles]], Rio, D.C.)"), ["Low Water", "High Water", "The Beatles", "Rio"]);
        // Notes in any case, with a template of their own; bold platforms; and names with a number, a "/" or a small letter.
        assert_eq!(only("[[Low Water]]{{Efn|With [[High Water]] {{small|(tools)}} and [[Dry Land]]}}<br>[[2K]], [[11 bit studios]]"), ["Low Water", "2K", "11 bit studios"]);
        assert_eq!(only("'''Amiga, Atari ST, C64'''<br>[[U.S. Gold]]"), ["U.S. Gold"]);
        assert_eq!(only("{{ubl|[[iOS]]|[[Xbox Series X/S]]|[[id Software]]|Coast/Tide|1996}}"), ["iOS", "Xbox Series X/S", "id Software"]);
        assert_eq!(only("[[Low Water]]{{Efn|never closed"), ["Low Water"]);
    }

    #[test]
    fn the_box_of_the_critics_gives_the_first_score_out_of_100() {
        let page = clean(PAGE);
        let all = fields(&page, &["video game reviews"]).unwrap();
        assert_eq!((score(&all, "mc"), score(&all, "oc"), score(&all, "adm")), (Some(94.0), None, None));
        let consoles = [("mc_ps2".to_string(), "81/100".to_string()), ("mcx".to_string(), "10/100".to_string())];
        assert_eq!(score(&consoles, "mc"), Some(81.0));
    }

    #[test]
    fn a_page_cut_in_the_middle_breaks_nothing() {
        for i in (0..PAGE.len()).filter(|i| PAGE.is_char_boundary(*i)) {
            let page = clean(&PAGE[..i]);
            for (_, v) in fields(&page, &["infobox video game", "video game reviews"]).unwrap_or_default() {
                names(&v);
            }
        }
    }
}
