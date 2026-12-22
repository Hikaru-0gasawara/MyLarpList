//! Which synopsis a work keeps when Sources give more than one, and what is cut from each before they are compared.

/// A synopsis with fewer characters is a thin one.
pub const THIN: usize = 500;
/// More characters than this say nothing more about which one is better.
const ENOUGH: usize = 2000;
/// Words that only one of these languages uses often. The first two are the ones the program shows.
const WORDS: [&[&str]; 6] = [
    &["não", "uma", "um", "com", "em", "os", "ao", "seu", "sua", "são", "mais", "dos", "das", "do", "da", "pelo", "pela", "mas", "ele", "ela", "também", "é", "quando", "à"],
    &["the", "of", "and", "to", "in", "is", "his", "her", "with", "that", "for", "on", "he", "she", "by", "an", "who", "from", "they", "when"],
    &["una", "un", "con", "en", "los", "las", "el", "su", "más", "del", "y", "pero", "es", "al", "lo", "cuando", "sus"],
    &["le", "les", "des", "et", "est", "dans", "une", "du", "qui", "pour", "sur", "avec", "ses", "au", "il", "elle", "ce"],
    &["der", "die", "und", "das", "ist", "ein", "eine", "den", "mit", "von", "zu", "im", "sich", "auf", "nicht", "er", "sie"],
    &["il", "di", "che", "della", "del", "per", "non", "sono", "gli", "nel", "è", "alla", "suo", "una"],
];

/// How often each language of `WORDS` shows.
fn hits(text: &str) -> [usize; 6] {
    let mut n = [0; 6];
    for word in text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) {
        for (i, words) in WORDS.iter().enumerate() {
            n[i] += usize::from(words.contains(&word));
        }
    }
    n
}

/// Clearly in Portuguese, by its words.
pub fn portuguese(text: &str) -> bool {
    let n = hits(text);
    n[0] >= 3 && n[1..].iter().all(|other| n[0] > *other)
}

/// Clearly in another language than Portuguese and English. A text of a few words is not.
pub fn foreign(text: &str) -> bool {
    let (letters, latin) = text.chars().filter(|c| c.is_alphabetic()).fold((0, 0), |(all, latin), c| (all + 1, latin + usize::from(c < '\u{250}')));
    let n = hits(text);
    let other = n[2..].iter().copied().max().unwrap_or(0);
    latin * 2 < letters || other >= 3 && other > n[0].max(n[1])
}

/// Whether the second of two texts is better, each with whether it is in Portuguese. Portuguese gives way only when it is thin and the other says twice as much;
/// in one language a text must say a quarter more, so that two alike do not take turns. One in a third language stays only while there is no other.
pub fn better(old: (&str, bool), new: (&str, bool)) -> bool {
    let long = |s: &str| s.chars().count().min(ENOUGH);
    let (was, is) = (long(old.0), long(new.0));
    if is == 0 || was == 0 {
        return is > 0;
    }
    match (foreign(old.0), foreign(new.0)) {
        (_, true) => return false,
        (true, false) => return true,
        _ => {}
    }
    match (old.1, new.1) {
        (false, true) => is >= THIN || was < is * 2,
        (true, false) => was < THIN && is >= was * 2,
        _ => is * 4 >= was * 5,
    }
}

/// Links of markdown as their text, without its marks for bold and italics.
fn unmarked(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find('[') {
        let Some((end, close)) = rest[at..].find("](").and_then(|m| rest[at + m..].find(')').map(|c| (at + m, at + m + c))) else { break };
        out.push_str(&rest[..at]);
        out.push_str(&rest[at + 1..end]);
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    let out = out.replace("**", "").replace("__", "");
    // One that stands alone starts an item of a list, or is a footnote.
    if out.matches('*').count() % 2 == 0 { out.replace('*', "") } else { out }
}

/// The words before what is not the story: links, prizes and notes of whoever wrote the page.
const AFTER: [&str; 9] = ["warning:", "note:", "notes:", "note ", "awards", "official ", "links:", "alternative ", "original "];

/// A line that starts what is not the story any more.
fn ends_it(line: &str) -> bool {
    let low = line.to_lowercase();
    line.chars().count() >= 3 && line.chars().all(|c| matches!(c, '-' | '_' | '*' | '=' | '—')) || AFTER.iter().any(|w| low.starts_with(w)) && (line.ends_with(':') || ["note", "awards", "warning"].iter().any(|w| low.starts_with(w)))
}

/// "From Viz:", which says whose words come next.
fn is_from(line: &str) -> bool {
    line.starts_with("From ") && line.ends_with(':') && line.chars().count() < 60
}

/// "(Source: ANN)" and the like, wherever it is.
fn without_credit(text: &str) -> String {
    let mut out = text.replace("[Written by MAL Rewrite]", "");
    for (open, close) in [("(source:", ')'), ("[source:", ']')] {
        while let Some(at) = out.to_ascii_lowercase().find(open) {
            let end = out[at..].find(close).map_or(out.len(), |c| at + c + close.len_utf8());
            out.replace_range(at..end, "");
        }
    }
    out
}

/// The story alone, of a text people wrote on a site with links and notes under it. A text with nothing but those comes back whole.
pub fn tidy(text: &str) -> String {
    let whole = without_credit(text);
    let mut lines: Vec<String> = vec![];
    for line in whole.lines().map(|l| unmarked(l).trim().to_string()) {
        if is_from(&line) && lines.iter().all(|l| l.is_empty()) {
            continue;
        }
        if ends_it(&line) || is_from(&line) {
            break;
        }
        if !(line.is_empty() && lines.last().is_none_or(|l| l.is_empty())) {
            lines.push(line);
        }
    }
    let story = lines.join("\n").trim().to_string();
    if story.is_empty() { whole.trim().to_string() } else { story }
}

/// What a sentence about the book as an object, a prize or its author says; the story does not.
const NOT_STORY: [&str; 24] = [
    "edição", "edições", "tradução", "traduzid", "tradutor", "prefácio", "posfácio", "capa dura", "nova capa", "prêmio", "best-seller", "bestseller", "best seller", "mais vendid", "nasceu em", "autor de",
    "autora de", "publicad", "ilustraç", "isbn", "editora", "new york times", "nobel", "exemplares",
];

/// The sentences of a line, each with its end.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    for (at, c) in line.char_indices() {
        let next = at + c.len_utf8();
        if matches!(c, '.' | '!' | '?' | '…') && line[next..].starts_with(' ') {
            out.push(line[from..next].trim());
            from = next;
        }
    }
    out.push(line[from..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// What an edition in Portuguese tells of the story, and how much of 100 was cut from it. `None`: not enough is left, too much, or not in Portuguese.
fn blurb(text: &str) -> Option<(String, usize)> {
    const QUOTES: [char; 5] = ['"', '“', '”', '«', '»'];
    let whole = text.trim();
    // Quotes around the whole text say nothing.
    let inside = whole.strip_prefix(QUOTES).and_then(|s| s.strip_suffix(QUOTES)).filter(|s| !s.contains(QUOTES)).unwrap_or(whole);
    let mut lines: Vec<String> = vec![];
    for line in inside.lines().map(|l| unmarked(l).trim().to_string()) {
        // A line that opens with a quote is what a newspaper said.
        if line.is_empty() || line.starts_with("--") || line.starts_with(QUOTES) && (line.ends_with(QUOTES) || line.contains(['—', '–'])) {
            continue;
        }
        let kept: Vec<&str> = sentences(&line).into_iter().filter(|s| !NOT_STORY.iter().any(|w| s.to_lowercase().contains(w))).collect();
        if !kept.is_empty() {
            lines.push(kept.join(" "));
        }
    }
    let story = lines.join("\n");
    let (was, is) = (whole.chars().count(), story.chars().count());
    ((300..=ENOUGH).contains(&is) && portuguese(&story)).then(|| (story, was.saturating_sub(is) * 100 / was))
}

/// The best of what the editions of a book tell: the longest of those almost all about the story, or else the longest.
pub fn of_editions<'a>(texts: impl Iterator<Item = &'a str>) -> Option<String> {
    texts.filter_map(blurb).max_by_key(|(story, cut)| (*cut <= 10, story.chars().count())).map(|(story, _)| story)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PT: &str = "Uma faroleira que vive sozinha numa ilha encontra uma carta com a sua letra. ";
    const EN: &str = "A keeper who lives alone on an island finds a letter that is in her own hand. ";
    const FR: &str = "Une gardienne de phare qui vit seule sur une île trouve une lettre dans le sable. ";

    #[test]
    fn the_language_is_read_from_the_words() {
        assert_eq!([PT, EN, FR].map(portuguese), [true, false, false]);
        assert_eq!([PT, EN, FR].map(foreign), [false, false, true]);
        assert_eq!(["", "Curta.", "Dune", "灯台守の女が砂浜で手紙を見つける。"].map(foreign), [false, false, false, true]);
        assert!(foreign("El guardián de un faro encuentra en la arena una carta y los secretos del mar con su letra."));
    }

    #[test]
    fn portuguese_wins_unless_it_is_thin_and_the_other_says_twice_as_much() {
        let (pt, en, fr) = (|n| (PT.repeat(n), true), |n| (EN.repeat(n), false), (FR.repeat(20), false));
        let wins = |old: &(String, bool), new: &(String, bool)| better((&old.0, old.1), (&new.0, new.1));
        let none = (String::new(), false);
        // 77 and 78 characters each time.
        assert!(!wins(&en(9), &pt(1)) && wins(&pt(1), &en(9)), "a line of Portuguese does not take the place of a whole text");
        assert!(wins(&en(9), &pt(6)) && !wins(&pt(6), &en(9)));
        assert!(wins(&en(20), &pt(7)) && !wins(&pt(7), &en(20)), "one that is not thin always wins");
        assert!(!wins(&en(8), &en(9)) && wins(&en(8), &en(10)) && !wins(&en(10), &en(8)), "a quarter more in the same language");
        assert!(!wins(&en(30), &en(60)), "a text can be long enough");
        assert!(wins(&none, &fr) && wins(&fr, &en(1)) && !wins(&en(1), &fr) && !wins(&en(1), &none), "a third language only while there is no other");
    }

    #[test]
    fn links_notes_and_credits_are_cut_and_the_story_stays() {
        assert_eq!(tidy("From Viz:  \nA boy **sails** with [his crew](https://example.com/a).\n\nThey laugh.\n\n**Official Translations:**  \n[English](https://example.com)"), "A boy sails with his crew.\n\nThey laugh.");
        assert_eq!(tidy("A boy sails.\n\n---\n- **Best seller**"), "A boy sails.");
        assert_eq!(tidy("A boy sails. (Source: ANN)\n[Written by MAL Rewrite]"), "A boy sails.");
        assert_eq!(tidy("From Viz:\nOne.\nFrom Kodansha:\nThe same again."), "One.");
        assert_eq!(tidy("A boy sails.\nNote: it won a prize."), "A boy sails.");
        assert_eq!(tidy("A boy reads *The Tide*.\n\nWarning: for adults only."), "A boy reads The Tide.");
        assert_eq!(tidy("Notes of a drowned sailor.\nOfficial secrets come out."), "Notes of a drowned sailor.\nOfficial secrets come out.");
        assert_eq!(tidy("Note: chapter 1 only."), "Note: chapter 1 only.", "nothing else to show");
    }

    #[test]
    fn an_edition_tells_the_story_without_its_prizes_and_reviews() {
        let story = PT.repeat(5);
        let told = |s: &str| of_editions([s].into_iter());
        let kept = story.trim().to_string();
        assert_eq!(told(&format!("\"{kept}\"")).as_deref(), Some(kept.as_str()));
        assert_eq!(told(&format!("“Uma obra-prima” — Folha\n{kept} Vencedor do Prêmio Jabuti.")).as_deref(), Some(kept.as_str()));
        assert_eq!([told(PT), told(&EN.repeat(5)), told(&PT.repeat(40)), told("")], [None, None, None, None]);
        // The longer one is mostly about its author.
        let about = format!("{}{}", PT.repeat(6), "O autor de tudo isto nasceu em Santos e mora no mar. ".repeat(9));
        assert_eq!(of_editions([about.as_str(), kept.as_str()].into_iter()).as_deref(), Some(kept.as_str()));
        assert_eq!(told(&about), Some(PT.repeat(6).trim().to_string()));
    }
}
