//! The podcasts someone follows, as every podcast app exports them: OPML.
use super::{Entry, ImportError, Told};
use crate::sources::xml::{self, Node};
use crate::works::MediaType::Podcast;

/// The address of a feed to compare with another: some apps write it with http, and some with a slash at the end.
pub fn feed_key(address: &str) -> String {
    let bare = address.trim().split_once("://").map_or(address.trim(), |(_, rest)| rest).trim_end_matches('/');
    let (host, path) = bare.split_at(bare.find('/').unwrap_or(bare.len()));
    format!("{}{path}", host.to_lowercase())
}

pub fn read(file: &str, page: &str) -> Result<Told, ImportError> {
    // Without the line that names its encoding: the text was already read by it.
    let list = page.find("<opml").map_or(page, |at| &page[at..]);
    let root = xml::parse(list.as_bytes()).map_err(|_| ImportError::Damaged(file.to_owned()))?;
    let mut told = Told::from("opml");
    walk(&root, &mut told);
    Ok(told)
}

/// Folders hold more of them.
fn walk(node: &Node, told: &mut Told) {
    // Each app has its own way with capitals.
    let attr = |name: &str| node.attrs.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()).filter(|v| !v.is_empty());
    if let (Some(address), Some(title)) = (attr("xmlUrl"), attr("text").or_else(|| attr("title"))) {
        // An app with no name for one writes its address, which may hold a secret.
        if title.contains("://") {
            told.leave("A podcast with no name", "The file gives only its address. Add it by hand.");
        } else {
            told.entries.push(Entry { feed: Some(feed_key(address)), ..Entry::new(Podcast, title) });
        }
    }
    node.children.iter().for_each(|c| walk(c, told));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_feed_of_the_tree_is_a_podcast() {
        let told = read(
            "p.opml",
            r#"<?xml version="1.0"?><opml version="1.0"><head><title>Feeds</title></head><body><outline text="feeds"><outline type="rss" text="Harbor Stories" xmlUrl="https://Feeds.example/Harbor/"/><outline XMLURL="http://feeds.example/get?id=2&amp;ver=2" title="Tea &amp; Trains"/></outline><outline text="https://x.example/secret" xmlUrl="https://x.example/secret"/></body></opml>"#,
        )
        .unwrap();
        assert_eq!(told.entries.iter().map(|e| (e.title.as_str(), e.feed.as_deref().unwrap())).collect::<Vec<_>>(), [("Harbor Stories", "feeds.example/Harbor"), ("Tea & Trains", "feeds.example/get?id=2&ver=2")]);
        assert_eq!(told.left.len(), 1);
        assert!(!format!("{:?}", told.left).contains("secret"));
        assert!(!serde_json::to_string(&told.entries).unwrap().contains("feeds.example"), "an address never goes to the screen");
    }
}
