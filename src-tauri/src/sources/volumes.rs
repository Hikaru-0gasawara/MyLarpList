//! The volumes of a manga, as the lists of Wikipedia tell of them: the day each came out in its first edition, in English, in Brazil and in Portugal.
use chrono::NaiveDate;

use super::text::fold;
use super::wikitext;
use crate::found::Volume;
use crate::parts::COUNT_MAX;

/// The box of one volume, in Portuguese and in English.
const BOXES: [&str; 2] = ["volume de mangá", "graphic novel list"];
const MONTHS: [[&str; 2]; 12] = [
    ["january", "janeiro"], ["february", "fevereiro"], ["march", "março"], ["april", "abril"], ["may", "maio"], ["june", "junho"],
    ["july", "julho"], ["august", "agosto"], ["september", "setembro"], ["october", "outubro"], ["november", "novembro"], ["december", "dezembro"],
];
/// What the heading of a list of volumes says, when it does not say the name of the work.
const LISTS: [&str; 5] = ["volume", "mang", "chapter", "capitulo", "list"];
/// What the heading of the list of the work itself may say beside its name, the longer words first.
const BESIDE: [&str; 14] = ["capitulos", "capitulo", "chapters", "chapter", "volumes", "volume", "mangas", "manga", "lista", "list", "and", "of", "de", "do"];

/// The first day in the text, in either language: "2019-03-04", or "2012-02" when it only says the month. `None`: it says no day, as "—" or "TBA".
fn day(text: &str) -> Option<String> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "de").collect();
    let (at, month) = words.iter().enumerate().find_map(|(i, w)| Some((i, MONTHS.iter().position(|m| m.contains(w))? as u32 + 1)))?;
    let number = |i: usize| words.get(i)?.trim_end_matches('º').parse::<u32>().ok();
    let year = [at + 1, at + 2].into_iter().filter_map(number).find(|y| (1900..2200).contains(y))?;
    // "March 4, 2019" or "4 de março de 2019".
    let whole = [Some(at + 1), at.checked_sub(1)].into_iter().flatten().filter_map(number).find_map(|d| NaiveDate::from_ymd_opt(year as i32, month, d));
    Some(whole.map_or_else(|| format!("{year}-{month:02}"), |d| d.to_string()))
}

/// The text of each edition: after a break, or, when nothing else parts them, with the country it stands beside.
fn editions(said: &str) -> Vec<&str> {
    let mut out = vec![];
    for piece in said.split("<br") {
        let lower = piece.to_ascii_lowercase(); // same byte offsets as `piece`
        // Where each country is written, and where that ends.
        let end = |i: usize, m: &str| if m.starts_with('{') { lower[i..].find("}}").map_or(lower.len(), |e| i + e + 2) } else { i + m.len() };
        let mut marks: Vec<(usize, usize)> = ["{{bra", "{{prt", "brasil", "portugal"].iter().flat_map(|m| lower.match_indices(m)).map(|(i, m)| (i, end(i, m))).collect();
        marks.sort_unstable();
        // Where the next one starts: at its country, or after the country of this one when the day comes first.
        let country_first = marks.first().is_some_and(|first| day(&piece[..first.0]).is_none());
        let mut from = 0;
        for pair in marks.windows(2) {
            let to = if country_first { pair[1].0 } else { pair[0].1.min(pair[1].0) };
            out.push(&piece[from..to]);
            from = to;
        }
        out.push(&piece[from..]);
    }
    out
}

/// The days of the editions of Brazil and of Portugal. Each country is named by a template or by its flag; else the number of the book tells which one it is.
fn in_portuguese(said: &str, isbn: &str) -> (Option<String>, Option<String>) {
    if let Some(each) = wikitext::fields(said, &["distribuição de animangá"]) {
        let of = |country: &str| each.iter().find(|(k, _)| k == country).and_then(|(_, v)| day(v));
        return (of("br"), of("pt"));
    }
    let digits: String = isbn.chars().filter(char::is_ascii_digit).collect();
    let (mut br, mut pt) = (None, None);
    for piece in editions(said) {
        let lower = piece.to_lowercase();
        let portugal = lower.contains("{{prt") || lower.contains("portugal") || !lower.contains("{{bra") && !lower.contains("brasil") && ["978972", "978989"].iter().any(|p| digits.starts_with(p));
        let edition = if portugal { &mut pt } else { &mut br };
        *edition = edition.take().or_else(|| day(piece));
    }
    (br, pt)
}

fn volume(fields: &[(String, String)]) -> Option<Volume> {
    let get = |names: &[&str]| names.iter().find_map(|n| fields.iter().find(|(k, _)| k == n)).map(|(_, v)| v.as_str()).unwrap_or_default();
    let number = get(&["volumenumber", "numvolume"]).trim().parse().ok()?;
    let (br, pt) = in_portuguese(get(&["lançamentolic"]), get(&["isbnlic"]));
    // One sold as a file before it was printed has both days, and what stands on a shelf is printed.
    let english = get(&["licensedreldate"]);
    let english = english.split("<br").find(|p| p.contains("print")).unwrap_or(english);
    Some(Volume { number, original: day(get(&["originalreldate", "reldate", "lançamentooriginal", "lançamento"])), br, pt, en: day(english) })
}

/// The headings a place of the page is under, the outer first. `heads`: where each one is, its level and its name.
fn under(heads: &[(usize, usize, String)], at: usize) -> Vec<&str> {
    let mut path: Vec<(usize, &str)> = vec![];
    for (_, level, name) in heads.iter().take_while(|(i, ..)| *i < at) {
        path.retain(|(l, _)| l < level);
        path.push((*level, name));
    }
    path.into_iter().map(|(_, name)| name).collect()
}

/// The volumes a page lists of the work with one of these names. A page may also list side stories and novels, each counted from 1 again:
/// the list is the one whose heading has the name and nothing else, or the first one that says no name, or the one whose heading says the least beside the name.
pub fn read(page: &str, names: &[&str]) -> Vec<Volume> {
    let page = wikitext::clean(page);
    let mut at = 0;
    let mut heads = vec![];
    for line in page.split_inclusive('\n') {
        let text = line.trim();
        let level = text.chars().take_while(|c| *c == '=').count();
        if level >= 2 && text.ends_with("==") {
            heads.push((at, level, fold(text.trim_matches('='))));
        }
        at += line.len();
    }
    let mut lists: Vec<(Vec<&str>, Vec<Volume>)> = vec![];
    for (at, fields) in wikitext::boxes(&page, &BOXES) {
        let Some(v) = volume(&fields) else { continue };
        match lists.last_mut() {
            Some((_, list)) if list.last().is_some_and(|last| last.number < v.number) => list.push(v),
            _ => lists.push((under(&heads, at), vec![v])),
        }
    }
    let names: Vec<String> = names.iter().map(|n| fold(n.split(" (").next().unwrap_or(n)).trim().to_string()).filter(|n| !n.is_empty()).collect();
    // What a heading says beside the name of the work. `None`: it does not say the name.
    let beside = |h: &str| names.iter().filter(|n| h.contains(n.as_str())).map(|n| h.replacen(n.as_str(), "", 1)).min_by_key(String::len);
    // A section may hold the novels and the manga, so the innermost heading that says one of them tells which it is.
    let novel = |path: &[&str]| path.iter().rev().map(|h| beside(h).unwrap_or_else(|| h.to_string())).find(|h| h.contains("novel") || h.contains("mang")).is_some_and(|h| !h.contains("mang"));
    lists.retain(|(path, _)| !novel(path));
    let more = |path: &[&str]| path.iter().filter_map(|h| beside(h)).map(|h| BESIDE.iter().fold(h, |h, word| h.replace(word, "")).len()).min();
    let least = lists.iter().enumerate().filter_map(|(i, (path, _))| Some((more(path)?, i))).min();
    let own = least.filter(|(more, _)| *more == 0);
    let plain = || lists.iter().position(|(path, _)| more(path).is_none() && path.last().is_none_or(|h| LISTS.iter().any(|w| h.contains(w))));
    let Some(chosen) = own.map(|(_, i)| i).or_else(plain).or(least.map(|(_, i)| i)) else { return vec![] };
    lists.swap_remove(chosen).1.into_iter().filter(|v| (1..=COUNT_MAX).contains(&v.number)).collect()
}

/// The pages that hold the list, when this one does not: those it is made of, or else the first list it points to, with the others of the same list when it is cut in pages.
pub fn pages(page: &str) -> Vec<String> {
    let page = wikitext::clean(page);
    let name = |rest: &str| rest.split(['|', ']', '}', '{', '#', '\n', '<']).next().unwrap_or_default().trim().to_string();
    // "List of Tide chapters (1–186)" is a part of the list.
    let whole = |n: &str| n.split(" (").next().unwrap_or_default().to_string();
    let listed = |n: &String| ["chapters", "volumes"].iter().any(|e| whole(n).ends_with(e)) || ["Lista de capítulos", "Lista de volumes"].iter().any(|s| n.starts_with(s) && n.len() > s.len());
    let made: Vec<String> = page.split("{{:").skip(1).map(name).filter(|n| n.starts_with("List") && listed(n)).collect();
    if !made.is_empty() {
        return made;
    }
    let mut found: Vec<(usize, String)> = ["List of ", "Lista de "].iter().flat_map(|start| page.match_indices(start)).map(|(i, _)| (i, name(&page[i..]))).collect();
    found.sort();
    let mut out: Vec<String> = vec![];
    for (_, n) in found.into_iter().filter(|(_, n)| listed(n) && !n.contains("''")) { // with quotes it is a heading or the text, and no page
        if !out.contains(&n) && out.first().is_none_or(|first| whole(first) == whole(&n)) {
            out.push(n);
        }
    }
    out
}

/// Adds what another page tells of the same volumes. A whole day says more than a month.
pub fn join(all: &mut Vec<Volume>, more: Vec<Volume>) {
    let best = |a: &mut Option<String>, b: Option<String>| {
        if a.as_ref().map_or(0, String::len) < b.as_ref().map_or(0, String::len) {
            *a = b;
        }
    };
    for v in more {
        match all.iter_mut().find(|a| a.number == v.number) {
            Some(a) => {
                best(&mut a.original, v.original);
                best(&mut a.br, v.br);
                best(&mut a.pt, v.pt);
                best(&mut a.en, v.en);
            }
            None => all.push(v),
        }
    }
    all.sort_by_key(|v| v.number);
}

/// How many volumes of the first edition are out on this day.
pub fn out(all: &[Volume], today: NaiveDate) -> Option<u32> {
    let today = today.to_string();
    all.iter().filter(|v| v.original.as_ref().is_some_and(|on| **on <= today[..on.len()])).map(|v| v.number).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(list: &[Volume]) -> Vec<(u32, Option<&str>, Option<&str>, Option<&str>, Option<&str>)> {
        list.iter().map(|v| (v.number, v.original.as_deref(), v.br.as_deref(), v.pt.as_deref(), v.en.as_deref())).collect()
    }

    #[test]
    fn a_day_is_read_in_both_languages_and_a_month_alone_stays_a_month() {
        for (text, on) in [
            ("March 4, 2019", Some("2019-03-04")), ("4 March 2019", Some("2019-03-04")), ("4 de março de 2019", Some("2019-03-04")), ("1º de Abril de 2020 {{BRAb}}", Some("2020-04-01")),
            ("[[17 de Fevereiro]] de [[2012]] {{JPNb}}", Some("2012-02-17")), ("fevereiro de 2012", Some("2012-02")), ("Dezembro de 2027 e 2028", Some("2027-12")), ("February 31, 2020", Some("2020-02")),
            ("July 15, 2005 (Shōnen Magazine Comics)", Some("2005-07-15")), ("—", None), ("TBA", None), ("", None), ("maio", None), ("in 2019", None),
        ] {
            assert_eq!(day(text).as_deref(), on, "{text}");
        }
    }

    #[test]
    fn each_country_keeps_its_own_day() {
        let both = |said: &str, isbn: &str| in_portuguese(said, isbn);
        let on = |d: &str| Some(d.to_string());
        assert_eq!(both("{{distribuição de animangá|BR=26 de março de 2021|PT=3 de maio de 2022}}", ""), (on("2021-03-26"), on("2022-05-03")));
        assert_eq!(both("[[Julho]] de [[2015]] {{BRAb}} <br />[[Maio]] de [[2016]] {{PRTb}}", "978-85-1"), (on("2015-07"), on("2016-05")));
        assert_eq!(both("Agosto de 2014", "978-85-426-0134-3"), (on("2014-08"), None));
        assert_eq!(both("Agosto de 2014", "978-989-583-273-6"), (None, on("2014-08")));
        assert_eq!(both("—", ""), (None, None));
        // Nothing but the country parts them.
        for said in ["26 de março de 2021 {{BRAb}}, 3 de maio de 2022 {{PRTb}}", "{{BRAb}} 26 de março de 2021\n{{PRTb}} 3 de maio de 2022", "26 de março de 2021 (Brasil); 3 de maio de 2022 (Portugal)", "3 de maio de 2022 {{PRTb}} 26 de março de 2021 {{BRAb}}"] {
            assert_eq!(both(said, "978-989-1"), (on("2021-03-26"), on("2022-05-03")), "{said}");
        }
    }

    const PT: &str = "== Mídia ==\n=== Mangás ===\n==== O Rascunho da Maré ====\n{{Volume de mangá/Cabeçalho\n| Idioma = Japonês\n}}\n{{Volume de mangá\n| NumVolume = 1\n| Lançamento = 22 de outubro de 2008<ref>{{citar web|url=x}}</ref>\n}}\n{{Volume de mangá\n| NumVolume = 2\n| Lançamento = 3 de março de 2009\n}}\n==== A Maré ====\n{{Volume de mangá\n | NumVolume = 0\n | LançamentoOriginal = 1 de maio de 2010\n}}\n{{Volume de mangá\n | NumVolume = 1\n | LançamentoOriginal = 4 de março de 2019\n | LançamentoLic = {{distribuição de animangá|BR=26 de março de 2021<ref name=\"a\"/>}}\n | ISBNLic = 978-65-551\n}}\n{{Volume de mangá\n | NumVolume = 2\n | LançamentoOriginal = maio de 2019\n | LançamentoLic = —\n}}\n=== Light novel ===\n{{Volume de mangá\n | NumVolume = 1\n | LançamentoOriginal = 4 de março de 2001\n}}\n";
    const EN: &str = "==Volumes==\n{{Graphic novel list/header\n| Language = Japanese\n}}\n{{Graphic novel list\n| VolumeNumber = 1\n| OriginalRelDate = March 4, 2019\n| LicensedRelDate = March 16, 2021 (digital)<br>June 21, 2022 (print)\n}}\n{{Graphic novel list\n|VolumeNumber = 2\n|RelDate = May 2, 2019\n|LicensedRelDate = TBA\n}}\n{{Graphic novel list\n|VolumeNumber = 3\n|RelDate = January 5, 2027\n}}\n==Side stories==\n{{Graphic novel list\n|VolumeNumber = 1\n|RelDate = May 2, 2001\n}}";

    #[test]
    fn the_list_of_the_work_is_told_from_the_others_of_its_page() {
        let mut list = read(PT, &["The Tide", "A Maré (mangá)"]);
        assert_eq!(all(&list), [(1, Some("2019-03-04"), Some("2021-03-26"), None, None), (2, Some("2019-05"), None, None, None)]);
        // No heading has the name: the first list that says only what it is.
        let en = read(EN, &["The Tide"]);
        assert_eq!(all(&en), [(1, Some("2019-03-04"), None, None, Some("2022-06-21")), (2, Some("2019-05-02"), None, None, None), (3, Some("2027-01-05"), None, None, None)]);
        join(&mut list, en);
        assert_eq!(all(&list), [(1, Some("2019-03-04"), Some("2021-03-26"), None, Some("2022-06-21")), (2, Some("2019-05-02"), None, None, None), (3, Some("2027-01-05"), None, None, None)]);
        let on = |d: &str| out(&list, d.parse().unwrap());
        assert_eq!((on("2018-01-01"), on("2019-05-01"), on("2026-12-23"), on("2027-01-05")), (None, Some(1), Some(2), Some(3)));
        // Only a side story is listed here, under its own name: that is not this work.
        assert!(read(&EN[EN.find("==Side").unwrap()..], &["The Tide"]).is_empty());
        assert!(read("==''The Tide: Nagi'' volumes==\n==''The Tide'' volumes==\n", &["The Tide"]).is_empty());
    }

    #[test]
    fn the_shortest_heading_with_the_name_wins() {
        let page = "== ''The Tide: Ebb'' volumes ==\n{{Graphic novel list\n|VolumeNumber=1\n|RelDate=May 2, 2001\n}}\n== ''The Tide'' volumes ==\n{{Graphic novel list\n|VolumeNumber=1\n|RelDate=May 2, 2011\n}}";
        assert_eq!(all(&read(page, &["The Tide"])), [(1, Some("2011-05-02"), None, None, None)]);
        // A side story with the name in its own is not the list, while another says only that it is one.
        let plain = page.replace("''The Tide'' volumes", "Volumes");
        assert_eq!(all(&read(&plain, &["The Tide"])), [(1, Some("2011-05-02"), None, None, None)]);
        assert_eq!(all(&read(&plain, &["The Tide: Ebb"])), [(1, Some("2001-05-02"), None, None, None)]);
    }

    #[test]
    fn a_novel_is_left_out_and_not_what_shares_its_section() {
        let list = |on: &str| format!("{{{{Graphic novel list\n|VolumeNumber=1\n|RelDate={on}\n}}}}\n");
        let page = format!("== Light novels and manga ==\n=== Light novels ===\n{}=== Manga ===\n{}", list("May 2, 2001"), list("May 2, 2011"));
        assert_eq!(all(&read(&page, &["The Tide"])), [(1, Some("2011-05-02"), None, None, None)]);
        assert_eq!(read(&format!("== The Novel's Extra ==\n{}", list("May 2, 2011")), &["The Novel's Extra"]).len(), 1);
        assert!(read(&format!("== The Tide ==\n=== Light novel ===\n{}", list("May 2, 2001")), &["The Tide"]).is_empty());
    }

    #[test]
    fn a_page_without_a_list_says_where_it_is() {
        assert_eq!(pages("{{Infobox\n| volume_list = List of Tide chapters#Ebb\n}}\nSee [[List of best-selling manga]]."), ["List of Tide chapters"]);
        assert_eq!(pages("The [[List of best-selling manga|best]].\n|volumes = 43 ([[Lista de capítulos de Maré|Lista de capítulos]])"), ["Lista de capítulos de Maré"]);
        assert_eq!(pages("{{Main|List of Tide chapters (1–9)}}\n{{:List of Tide chapters (1–9)}}\n{{:List of Tide chapters (10–current)}}"), ["List of Tide chapters (1–9)", "List of Tide chapters (10–current)"]);
        // A list of something else is not it, and one that is cut in pages is all of them.
        assert_eq!(pages("{{Main|List of The Tide chapters}}\n{{:List of The Tide episodes}}"), ["List of The Tide chapters"]);
        assert_eq!(pages("[[List of Tide chapters (1–186)]] [[List of Tide chapters (187–388)|2]] [[List of Tide chapters (1–186)]] [[List of Ebb chapters]]"), ["List of Tide chapters (1–186)", "List of Tide chapters (187–388)"]);
        assert_eq!(pages("This is the '''List of ''Tide'' chapters'''. [[List of Tide volumes]]"), ["List of Tide volumes"]);
        assert!(pages("Nothing here, not even a List of").is_empty());
    }

    #[test]
    fn a_page_cut_in_the_middle_breaks_nothing() {
        for page in [PT, EN] {
            for i in (0..page.len()).filter(|i| page.is_char_boundary(*i)) {
                read(&page[..i], &["A Maré"]);
                pages(&page[..i]);
            }
        }
    }
}
