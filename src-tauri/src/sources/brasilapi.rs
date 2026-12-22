//! BrasilAPI: what the Brazilian Book Chamber tells of a Brazilian edition, by its ISBN, no key.
use std::collections::HashSet;

use super::synopsis::{portuguese, tidy};
use super::text::{get_json, plain};
use crate::net::Fetch;

/// The ISBN with its digits alone, when it is one of Brazil: they answer no other.
fn brazilian(isbn: &str) -> Option<String> {
    let digits: String = isbn.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    let group = digits.strip_prefix("978").filter(|_| digits.len() == 13).or((digits.len() == 10).then_some(digits.as_str()))?;
    let number = digits.bytes().enumerate().all(|(i, b)| b.is_ascii_digit() || i == 9 && digits.len() == 10 && b.eq_ignore_ascii_case(&b'x'));
    (number && (group.starts_with("65") || group.starts_with("85"))).then_some(digits)
}

/// The synopsis in Portuguese of the first of these ISBNs that has one, with three asked at most: most have none.
/// Only the Chamber is asked (`providers=cbl`): their other providers would send the ISBN on to Google.
pub fn synopsis(f: &dyn Fetch, isbns: &[String]) -> Option<String> {
    let mut seen = HashSet::new();
    // The old ISBN and the new one of an edition have these nine digits in common.
    let edition = |isbn: &str| isbn[if isbn.len() == 13 { 3 } else { 0 }..][..9].to_string();
    let asked = isbns.iter().filter_map(|isbn| brazilian(isbn)).filter(|isbn| seen.insert(edition(isbn))).take(3);
    asked.filter_map(|isbn| get_json(f, &format!("https://brasilapi.com.br/api/isbn/v1/{isbn}?providers=cbl")).ok()).map(|book| tidy(&plain(book["synopsis"].as_str().unwrap_or_default()))).find(|told| portuguese(told))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Recorded;

    fn url(isbn: &str) -> String {
        format!("https://brasilapi.com.br/api/isbn/v1/{isbn}?providers=cbl")
    }

    fn ask(rec: &Recorded, isbns: &[&str]) -> Option<String> {
        synopsis(rec, &isbns.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_first_brazilian_edition_with_a_synopsis_tells_it() {
        // `Recorded` stops the test at any other address: the Portuguese and the English editions are never asked, nor the same one twice.
        let rec = Recorded::new(&[(&url("9788533613409"), 200, Some("brasilapi-isbn-bare.json")), (&url("853250000X"), 404, None), (&url("9788535914849"), 200, Some("brasilapi-isbn-1984.json"))]);
        let told = ask(&rec, &["9789721039698", "9780441013593", "../x", "978-85-336-1340-9", "8533613407", "853250000X", "9788535914849"]).unwrap();
        assert!(told.starts_with("Um funcionário") && told.ends_with("um diário."), "{told}");
    }

    #[test]
    fn no_more_than_three_editions_are_asked() {
        let rec = Recorded::new(&[(&url("9788533613409"), 200, Some("brasilapi-isbn-bare.json")), (&url("9788533613410"), 500, None), (&url("853591484X"), 200, Some("not-json-example.html"))]);
        assert_eq!(ask(&rec, &["9788533613409", "9788533613410", "853591484X", "9788535914849"]), None);
    }
}
