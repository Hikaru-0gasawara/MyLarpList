//! A small reader of XML, for the Sources that do not answer in JSON.
use std::borrow::Cow;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::net::NetError;

/// How deep the elements of a page may go: a hostile one cannot fill the memory with levels.
const DEEPEST: usize = 64;

/// An element with its text joined, without the space around it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    /// The text of the first child with this name, when it has any.
    pub fn text_of(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.as_str()).filter(|t| !t.is_empty())
    }
}

fn open(e: &BytesStart) -> Node {
    let attrs = e.attributes().flatten().map(|a| (a.key.as_ref().to_owned(), a.normalized_value(XmlVersion::Implicit1_0).unwrap_or_else(|_| a.value.clone()).into_owned()));
    Node { name: e.name().as_ref().to_owned(), attrs: attrs.collect(), ..Node::default() }
}

/// What the bytes 0x80 to 0x9F are in windows-1252. The other high ones are the same letters as in Unicode.
const CURLY: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

/// The page as text: in UTF-8, or in the two old encodings of one byte a letter, which browsers read as one.
fn decoded(bytes: &[u8]) -> Cow<'_, str> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(100)]).to_lowercase();
    if !["iso-8859-1", "windows-1252"].iter().any(|old| head.contains(old)) {
        return String::from_utf8_lossy(bytes);
    }
    old(bytes).into()
}

/// The text of a file in windows-1252, the old encoding of one byte a letter.
pub fn old(bytes: &[u8]) -> String {
    bytes.iter().map(|b| if (0x80..0xa0).contains(b) { CURLY.chars().nth((b - 0x80).into()).unwrap_or_default() } else { *b as char }).collect()
}

/// The root element of a page.
pub fn parse(bytes: &[u8]) -> Result<Node, NetError> {
    let page = decoded(bytes);
    let mut reader = Reader::from_str(&page);
    let mut open_nodes: Vec<Node> = vec![Node::default()];
    loop {
        let closed = match reader.read_event().map_err(|_| NetError::Unreadable)? {
            Event::Start(e) => {
                if open_nodes.len() > DEEPEST {
                    return Err(NetError::Unreadable);
                }
                open_nodes.push(open(&e));
                continue;
            }
            Event::Empty(e) => open(&e),
            Event::End(_) if open_nodes.len() > 1 => open_nodes.pop().unwrap_or_default(),
            Event::Eof => break,
            other => {
                let said = match other {
                    Event::Text(t) => Some(t.into_inner().into_owned()),
                    Event::CData(t) => Some(t.into_inner().into_owned()),
                    Event::GeneralRef(r) => super::text::entity(&r.into_inner()).map(String::from),
                    _ => None,
                };
                if let (Some(said), Some(node)) = (said, open_nodes.last_mut()) {
                    node.text.push_str(&said);
                }
                continue;
            }
        };
        let node = Node { text: closed.text.trim().to_owned(), ..closed };
        open_nodes.last_mut().ok_or(NetError::Unreadable)?.children.push(node);
    }
    // One left open means that the page was cut.
    match open_nodes.as_mut_slice() {
        [top] => top.children.pop().ok_or(NetError::Unreadable),
        _ => Err(NetError::Unreadable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_a_tree_of_elements_with_their_text() {
        let root = parse(br#"<?xml version="1.0"?><items total="2"><item id="1"><name type="primary" value="A &amp; B"/><note> Two <![CDATA[<b>words</b>]]> &#38; &quot;more&quot; </note></item><item id="2"/></items>"#).unwrap();
        assert_eq!((root.name.as_str(), root.attr("total"), root.all("item").count()), ("items", Some("2"), 2));
        let first = root.child("item").unwrap();
        assert_eq!((first.child("name").unwrap().attr("value"), first.text_of("note")), (Some("A & B"), Some(r#"Two <b>words</b> & "more""#)));
        assert_eq!((first.text_of("name"), first.text_of("none")), (None, None));
    }

    #[test]
    fn what_is_not_a_whole_page_is_unreadable() {
        let deep = format!("{}{}", "<a>".repeat(100), "</a>".repeat(100));
        for bad in ["", "plain", "<a><b></a>", "<a><b>", deep.as_str()] {
            assert_eq!(parse(bad.as_bytes()), Err(NetError::Unreadable), "{bad:.20}");
        }
    }

    #[test]
    fn an_old_encoding_keeps_its_letters() {
        for old in ["ISO-8859-1", "windows-1252"] {
            let page = [format!("<?xml version=\"1.0\" encoding=\"{old}\"?><a>").as_bytes(), b"N\xe3o \xe9 \x93fic\xe7\xe3o\x94</a>"].concat();
            assert_eq!(parse(&page).unwrap().text, "Não é “ficção”");
        }
        assert_eq!(parse("<a>Não</a>".as_bytes()).unwrap().text, "Não");
    }
}
