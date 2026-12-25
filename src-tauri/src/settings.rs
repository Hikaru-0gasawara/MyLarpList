use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::sources::{default_order, is_source};
use crate::works::MediaType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreFormat {
    Ten,
    Hundred,
    Percent,
    Letters,
    Stars,
}

/// One entry of a reorderable, hideable list (menu pages, menu types, home rows, work page sections).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    pub key: String,
    pub shown: bool,
}

// The origin of each list: every key it may hold, in its original order, with its default visibility.
// Later tasks append their pages here.
const PAGES: &[(&str, bool)] = &[("home", true), ("discover", true), ("progress", true), ("canvas", true), ("calendar", true), ("statistics", true), ("journal", true), ("collections", true)];
const TYPE_SLOTS: &[(&str, bool)] = &[
    ("all", true), ("movie", true), ("series", true), ("anime", true), ("manga", true), ("book", true),
    ("comic", false), ("music", false), ("game", false), ("podcast", false), ("audiobook", false), ("board_game", false), ("video", false),
];
// `continue` is the last works marked, `in_progress` a row for each type, and `popular` what the Sources list, of every type.
const ROWS: &[(&str, bool)] = &[("continue", true), ("popular", true), ("suggested", true), ("news", true), ("in_progress", true), ("recently_finished", true), ("planned", true), ("highest", false)];
/// The order they had before what is popular went up.
const OLD_ROWS: [&str; 8] = ["continue", "in_progress", "news", "suggested", "recently_finished", "planned", "popular", "highest"];
// The sections of the work page below the cover and the ticket.
const SECTIONS: &[(&str, bool)] = &[("scores", true), ("story", true), ("facts", true), ("watch", true), ("parts", true), ("people", true), ("links", true), ("mine", true)];
pub const PRESETS: [&str; 7] = ["dark", "light", "catppuccin_mocha", "catppuccin_latte", "dracula", "nord", "gruvbox_dark"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Base {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub background: String,
    pub panel: String,
    pub text: String,
    pub accent: String,
    pub sidebar: Option<String>,
    pub raised: Option<String>,
    pub border: Option<String>,
    pub text_muted: Option<String>,
    pub text_on_accent: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyTheme {
    pub name: String,
    pub base: Base,
    pub colors: Colors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Font {
    Segoe,
    Bahn,
    Sitka,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Comfortable,
    Compact,
}

/// Whether what is on the screen moves. `Windows`: as its own setting of animation effects says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    On,
    Windows,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brand {
    Name,
    Logo,
    Both,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateFormat {
    Long,
    LongMonthFirst,
    Iso,
    DayFirst,
    MonthFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clock {
    H24,
    H12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurationFormat {
    /// "1h 30m".
    Hours,
    /// "90 min".
    Minutes,
}

/// What the books and the manga are scored by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadBy {
    /// The volumes of a manga, and the acts of a book.
    Volumes,
    Chapters,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tier {
    pub key: String,
    pub name: String,
    pub min: u8,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub score_format: ScoreFormat,
    /// "system", a key of `PRESETS`, or "my:<name>" of one of `my_themes`.
    pub theme: String,
    pub my_themes: Vec<MyTheme>,
    pub tiers: Vec<Tier>,
    pub joke_tier: bool,
    pub backup_folder: Option<PathBuf>,
    pub font: Font,
    pub text_size: u8,
    pub density: Density,
    pub corners: u8,
    pub cover_size: u16,
    pub card_topics: u8,
    pub motion: Motion,
    pub menu_side: Side,
    /// Whether the menu is out of sight, so that the page has its room too.
    pub menu_hidden: bool,
    pub brand: Brand,
    pub menu_top: Vec<Slot>,
    pub menu_types: Vec<Slot>,
    pub home_rows: Vec<Slot>,
    pub work_sections: Vec<Slot>,
    pub read_by: ReadBy,
    /// Whether the name of an episode is hidden until it was seen once.
    pub hide_unseen: bool,
    pub date_format: DateFormat,
    pub clock: Clock,
    /// 0 is Sunday.
    pub week_start: u8,
    pub duration: DurationFormat,
    /// What the Estimates of Time Spent suppose, when nobody knows the real one.
    pub words_per_page: u16,
    pub words_per_minute: u16,
    pub chapter_minutes: u16,
    pub issue_minutes: u16,
    /// Sources the person turned off.
    pub sources_off: Vec<String>,
    /// The External Ratings the person does not want to see, by origin ("imdb").
    pub ratings_off: Vec<String>,
    /// Whether search shows adult results.
    pub show_adult: bool,
    /// Every Media Type has an entry: the Sources that serve it, in the order they answer.
    pub source_order: BTreeMap<MediaType, Vec<String>>,
    /// Whether the Catalogs the person downloaded renew themselves when their period is over.
    pub catalog_refresh: bool,
    /// Whether the IMDb Catalog is downloaded with the cast, which is 1.1 GB more.
    pub imdb_cast: bool,
    /// The Catalogs the app already offered to download, so it offers each once.
    pub catalogs_offered: Vec<String>,
    /// Whether works from a Source are checked in the background when the app opens.
    pub check_at_open: bool,
    /// Whether Discover and the Home suggest works from the person's scores.
    pub suggestions: bool,
    /// Whether the suggestions that carry a warning are shown.
    pub warned: bool,
    /// The country whose places to watch a work keeps, and whose days a movie comes out in: two capital letters, like "BR".
    pub watch_country: String,
    /// Whether the Calendar shows what comes out besides the works in the list. Off: nobody is asked.
    pub releases: bool,
    /// The types it shows nothing of, neither what comes out nor the dates of the list.
    pub releases_off: Vec<MediaType>,
    /// Whether it shows the dates of the works that are planned.
    pub calendar_planned: bool,
    /// The city whose cinemas are looked at, like "São Paulo, SP". None until the person chooses one: nobody is asked before.
    pub cinema_city: Option<String>,
    /// The chains, by name, and the cinemas, by code, that the person goes to. Empty: every one of the city.
    pub cinemas: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("Each tier must start above the one below it, the lowest at 0, and Six Seven at 67.")]
    TierOrder,
    #[error("A tier name must be 1 to 40 characters.")]
    TierName,
    #[error("A tier color must be # followed by six hex digits.")]
    TierColor,
    #[error("The tiers could not be told apart. Reset them in Settings › Scores.")]
    TierKeys,
    #[error("{what} must be from {lo} to {hi}.")]
    OutOfRange { what: &'static str, lo: u16, hi: u16 },
    #[error("A menu list must hold each of its entries exactly once.")]
    MenuList,
    #[error("A source list must hold each source that serves its type exactly once.")]
    SourceList,
    #[error("At least one page must stay visible in the menu.")]
    NoPage,
    #[error("At least one media type besides All must stay on.")]
    NoType,
    #[error("That theme does not exist.")]
    UnknownTheme,
    #[error("A theme name must be 1 to 40 characters and different from the other theme names.")]
    ThemeName,
    #[error("A theme color must be # followed by six lowercase hex digits.")]
    Color,
    #[error("The country must be two capital letters, like BR.")]
    Country,
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

const DEFAULT_TIERS: [(&str, &str, u8, &str); 10] = [
    ("cinema", "Absolute Cinema", 100, "#a9efff"),
    ("peak", "Peak Fiction", 97, "#2e9bff"),
    ("awesome", "Awesome", 90, "#05843b"),
    ("great", "Great", 80, "#25cb62"),
    ("good", "Good", 70, "#ffdc2b"),
    ("average", "Average", 60, "#ff8a14"),
    ("six_seven", "Six Seven", 67, "#ff5cb5"),
    ("bad", "Bad", 40, "#e4271b"),
    ("garbage", "Garbage", 1, "#962be0"),
    ("juice", "Pure Dumpster Juice", 0, "#524d00"),
];

/// The original colors before 2026-12-21, duller. Settings are saved whole, so without this a list from before would keep them.
const DULL: [(&str, &str); 9] = [
    ("peak", "#2273b5"), ("awesome", "#1d7a45"), ("great", "#55b56f"), ("good", "#e3bf3f"), ("average", "#e08a3c"),
    ("six_seven", "#ff6bb0"), ("bad", "#c23b2b"), ("garbage", "#7a3d9e"), ("juice", "#48450f"),
];

/// A tier that still has its old original color takes the new one; a color the person chose stays. Only for settings saved before the new ones: see `load`.
fn brighten(tiers: &mut [Tier]) {
    for t in tiers {
        if DULL.iter().any(|&(key, color)| key == t.key && color.eq_ignore_ascii_case(&t.color)) {
            t.color = DEFAULT_TIERS.iter().find(|d| d.0 == t.key).unwrap().3.into();
        }
    }
}

fn default_tiers() -> Vec<Tier> {
    DEFAULT_TIERS.iter().map(|&(key, name, min, color)| Tier { key: key.into(), name: name.into(), min, color: color.into() }).collect()
}

impl Default for Settings {
    fn default() -> Self {
        let slots = |origin: &[(&str, bool)]| origin.iter().map(|&(key, shown)| Slot { key: key.into(), shown }).collect();
        Settings {
            score_format: ScoreFormat::Ten,
            theme: "system".into(),
            my_themes: vec![],
            tiers: default_tiers(),
            joke_tier: true,
            backup_folder: None,
            font: Font::Segoe,
            text_size: 14,
            density: Density::Comfortable,
            corners: 12,
            cover_size: 148,
            card_topics: 3,
            motion: Motion::On,
            menu_side: Side::Right,
            menu_hidden: false,
            brand: Brand::Both,
            menu_top: slots(PAGES),
            menu_types: slots(TYPE_SLOTS),
            home_rows: slots(ROWS),
            work_sections: slots(SECTIONS),
            read_by: ReadBy::Volumes,
            hide_unseen: false,
            date_format: DateFormat::Long,
            clock: Clock::H24,
            week_start: 0,
            duration: DurationFormat::Hours,
            words_per_page: 275,
            words_per_minute: 250,
            chapter_minutes: 6,
            issue_minutes: 12,
            sources_off: vec![],
            ratings_off: vec![],
            show_adult: false,
            source_order: normalize_order(BTreeMap::new()),
            catalog_refresh: true,
            imdb_cast: false,
            catalogs_offered: vec![],
            check_at_open: true,
            suggestions: true,
            warned: true,
            watch_country: "BR".into(),
            releases: true,
            releases_off: vec![],
            calendar_planned: true,
            cinema_city: None,
            cinemas: vec![],
        }
    }
}

/// Per type: drops unknown, repeated and not-serving ids, and puts each missing id right after the id before it in the default order, or first.
/// The last one of the default order goes last: it is there for what no other one has.
fn normalize_order(mut saved: BTreeMap<MediaType, Vec<String>>) -> BTreeMap<MediaType, Vec<String>> {
    MediaType::ALL
        .into_iter()
        .map(|t| {
            let origin = default_order(t);
            let mut out: Vec<String> = vec![];
            for id in saved.remove(&t).unwrap_or_default() {
                if origin.contains(&id.as_str()) && !out.contains(&id) {
                    out.push(id);
                }
            }
            for (i, &id) in origin.iter().enumerate() {
                if !out.iter().any(|o| o == id) {
                    let after = i.checked_sub(1).and_then(|p| out.iter().position(|o| o == origin[p])).map_or(0, |p| p + 1);
                    out.insert(if i + 1 == origin.len() { out.len() } else { after }, id.into());
                }
            }
            (t, out)
        })
        .collect()
}

/// Drops unknown and repeated keys, and puts each missing key right after the key before it in `origin`, or first.
fn normalize(saved: Vec<Slot>, origin: &[(&str, bool)]) -> Vec<Slot> {
    let mut out: Vec<Slot> = vec![];
    for slot in saved {
        if origin.iter().any(|o| o.0 == slot.key) && !out.iter().any(|o| o.key == slot.key) {
            out.push(slot);
        }
    }
    for (i, &(key, shown)) in origin.iter().enumerate() {
        if !out.iter().any(|o| o.key == key) {
            let at = i.checked_sub(1).and_then(|p| out.iter().position(|o| o.key == origin[p].0)).map_or(0, |p| p + 1);
            out.insert(at, Slot { key: key.into(), shown });
        }
    }
    out
}

/// Rows that the person never moved, in the order of today. The ones they moved stay where they are.
fn in_new_order(mut rows: Vec<Slot>) -> Vec<Slot> {
    if rows.iter().filter_map(|r| OLD_ROWS.iter().position(|k| *k == r.key)).is_sorted() {
        rows.sort_by_key(|r| ROWS.iter().position(|o| o.0 == r.key));
    }
    rows
}

pub(crate) fn is_hex_color(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn check_lists(s: &Settings) -> Result<(), SettingsError> {
    for (list, origin) in [(&s.menu_top, PAGES), (&s.menu_types, TYPE_SLOTS), (&s.home_rows, ROWS), (&s.work_sections, SECTIONS)] {
        if list.len() != origin.len() || !origin.iter().all(|o| list.iter().any(|l| l.key == o.0)) {
            return Err(SettingsError::MenuList);
        }
    }
    let order_ok = MediaType::ALL.iter().all(|t| {
        let (mut have, mut want) = (s.source_order.get(t).cloned().unwrap_or_default(), default_order(*t).iter().map(|i| i.to_string()).collect::<Vec<_>>());
        have.sort();
        want.sort();
        have == want
    });
    if !order_ok || s.source_order.len() != MediaType::ALL.len() || !s.sources_off.iter().all(|id| is_source(id)) || !s.ratings_off.iter().all(|o| origin_ok(o)) {
        return Err(SettingsError::SourceList);
    }
    if !s.menu_top.iter().any(|p| p.shown) {
        return Err(SettingsError::NoPage);
    }
    if !s.menu_types.iter().any(|t| t.shown && t.key != "all") {
        return Err(SettingsError::NoType);
    }
    Ok(())
}

/// An origin of a rating, as `Rating` writes it. The screen knows their names, so a new one needs nothing here.
fn origin_ok(origin: &str) -> bool {
    (1..=40).contains(&origin.len()) && origin.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// A my theme that stands on its own: a name of 1 to 40 characters and only #rrggbb colors.
fn theme_ok(t: &MyTheme) -> bool {
    let c = &t.colors;
    // The colors go into style attributes, so nothing but #rrggbb may pass.
    let all = [Some(&c.background), Some(&c.panel), Some(&c.text), Some(&c.accent), c.sidebar.as_ref(), c.raised.as_ref(), c.border.as_ref(), c.text_muted.as_ref(), c.text_on_accent.as_ref()];
    (1..=40).contains(&t.name.trim().chars().count()) && all.into_iter().flatten().all(|v| is_hex_color(v))
}

fn check_themes(s: &Settings) -> Result<(), SettingsError> {
    let mut seen: Vec<String> = vec![];
    for t in &s.my_themes {
        let name = t.name.trim().to_lowercase();
        if !(1..=40).contains(&name.chars().count()) || seen.contains(&name) {
            return Err(SettingsError::ThemeName);
        }
        seen.push(name);
        if !theme_ok(t) {
            return Err(SettingsError::Color);
        }
    }
    let known = s.theme == "system" || PRESETS.contains(&s.theme.as_str()) || s.theme.strip_prefix("my:").is_some_and(|n| s.my_themes.iter().any(|t| t.name == n));
    if known { Ok(()) } else { Err(SettingsError::UnknownTheme) }
}

fn check(s: &Settings) -> Result<(), SettingsError> {
    check_tiers(&s.tiers)?;
    let ranges = [("Text size", s.text_size.into(), 12, 18), ("Corners", s.corners.into(), 0, 18), ("Cover size", s.cover_size, 90, 200), ("Card topics", s.card_topics.into(), 0, 3), ("Week start", s.week_start.into(), 0, 6),
        ("Words on a page", s.words_per_page, 50, 1000), ("Words read in a minute", s.words_per_minute, 50, 1000), ("Minutes for a chapter", s.chapter_minutes, 1, 240), ("Minutes for an issue", s.issue_minutes, 1, 240)];
    for (what, value, lo, hi) in ranges {
        if !(lo..=hi).contains(&value) {
            return Err(SettingsError::OutOfRange { what, lo, hi });
        }
    }
    check_lists(s)?;
    if s.watch_country.len() != 2 || !s.watch_country.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(SettingsError::Country);
    }
    check_themes(s)
}

fn check_tiers(tiers: &[Tier]) -> Result<(), SettingsError> {
    // The person adds and removes tiers: what stays is that each has a key of its own, and that the joke is there.
    let key_ok = |k: &str| (1..=40).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    let keys: std::collections::HashSet<&str> = tiers.iter().map(|t| t.key.as_str()).collect();
    if keys.len() != tiers.len() || !keys.contains("six_seven") || !keys.iter().all(|k| key_ok(k)) {
        return Err(SettingsError::TierKeys);
    }
    for t in tiers {
        if !(1..=40).contains(&t.name.trim().chars().count()) {
            return Err(SettingsError::TierName);
        }
        // The color goes into a style attribute, so nothing but #rrggbb may pass.
        let hex = t.color.strip_prefix('#').unwrap_or("");
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(SettingsError::TierColor);
        }
    }
    // Six Seven sits outside the ladder. The rest strictly go down to 0, so every score is in exactly one tier.
    let (joke, ladder): (Vec<&Tier>, Vec<&Tier>) = tiers.iter().partition(|t| t.key == "six_seven");
    if joke[0].min != 67 || ladder.first().is_none_or(|t| t.min > 100) || ladder.last().is_none_or(|t| t.min != 0) || ladder.windows(2).any(|w| w[0].min <= w[1].min) {
        return Err(SettingsError::TierOrder);
    }
    Ok(())
}

pub fn load(conn: &Connection) -> Result<Settings, SettingsError> {
    let json: Option<String> = conn.query_row("SELECT json FROM settings WHERE id = 1", [], |r| r.get(0)).optional()?;
    // Broken settings must not stop the list from opening: start from the defaults and keep each saved key that is valid on its own.
    let saved = json.and_then(|j| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&j).ok()).unwrap_or_default();
    let mut entries: Vec<_> = saved.into_iter().collect();
    // The theme is checked against my_themes, so it goes last.
    entries.sort_by_key(|(k, _)| k == "theme");
    let mut settings = Settings::default();
    // Discover came to the menu together with the new colors, and every save since writes it: an old color saved with it was chosen.
    let dull = !entries.iter().any(|(k, v)| k == "menu_top" && v.to_string().contains("\"discover\""));
    // Season left the menu together with the new order of the Home, and the releases came with it: what says otherwise was saved before.
    let before = !entries.iter().any(|(k, _)| k == "releases") || entries.iter().any(|(k, v)| k == "menu_top" && v.to_string().contains("\"season\""));
    let mut dropped: Vec<MyTheme> = vec![];
    for (key, mut value) in entries {
        // The theme in use was one that is gone: the preset of its base stands in.
        let gone = value.as_str().and_then(|v| v.strip_prefix("my:")).and_then(|n| dropped.iter().find(|d| d.name == n));
        if let (true, Some(d)) = (key == "theme", gone) {
            value = if d.base == Base::Light { "light" } else { "dark" }.into();
        }
        let mut trial = serde_json::to_value(&settings).unwrap();
        trial[&key] = value;
        if let Ok(mut s) = serde_json::from_value::<Settings>(trial) {
            if dull {
                brighten(&mut s.tiers);
            }
            s.menu_top = normalize(s.menu_top, PAGES);
            s.menu_types = normalize(s.menu_types, TYPE_SLOTS);
            if before && key == "home_rows" {
                s.home_rows = in_new_order(s.home_rows);
            }
            s.home_rows = normalize(s.home_rows, ROWS);
            s.work_sections = normalize(s.work_sections, SECTIONS);
            s.source_order = normalize_order(s.source_order);
            let mut kept: Vec<String> = vec![];
            for id in std::mem::take(&mut s.sources_off) {
                if is_source(&id) && !kept.contains(&id) {
                    kept.push(id);
                }
            }
            s.sources_off = kept;
            let mut seen = BTreeSet::new();
            s.ratings_off.retain(|origin| origin_ok(origin) && seen.insert(origin.clone()));
            let mut offered: Vec<String> = vec![];
            for id in std::mem::take(&mut s.catalogs_offered) {
                if crate::catalog::def(&id).is_some() && !offered.contains(&id) {
                    offered.push(id);
                }
            }
            s.catalogs_offered = offered;
            if key == "my_themes" {
                // One theme that cannot be read goes alone; the others stay.
                (s.my_themes, dropped) = std::mem::take(&mut s.my_themes).into_iter().partition(theme_ok);
            }
            if check(&s).is_ok() {
                settings = s;
            }
        }
    }
    Ok(settings)
}

pub fn save(conn: &Connection, settings: &Settings) -> Result<(), SettingsError> {
    check(settings)?;
    let json = serde_json::to_string(settings).unwrap();
    conn.execute("INSERT INTO settings (id, json) VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET json = excluded.json", params![json])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(dir.path()).unwrap();
        (dir, conn)
    }

    fn put(conn: &Connection, json: &str) {
        conn.execute("INSERT INTO settings (id, json) VALUES (1, ?1)", [json]).unwrap();
    }

    fn tier<'a>(s: &'a mut Settings, key: &str) -> &'a mut Tier {
        s.tiers.iter_mut().find(|t| t.key == key).unwrap()
    }

    #[test]
    fn defaults_when_empty() {
        let (_d, conn) = setup();
        assert_eq!(load(&conn).unwrap(), Settings::default());
    }

    #[test]
    fn settings_without_catalog_fields_open_with_refresh_on_and_cast_off() {
        let (_d, conn) = setup();
        put(&conn, r#"{"font":"mono"}"#);
        let s = load(&conn).unwrap();
        assert!(s.catalog_refresh && !s.imdb_cast && s.catalogs_offered.is_empty() && s.check_at_open);
        conn.execute("UPDATE settings SET json = ?1", [r#"{"catalog_refresh":"yes","imdb_cast":true,"catalogs_offered":["imdb","tmdb","imdb","manami"]}"#]).unwrap();
        let s = load(&conn).unwrap();
        assert!(s.catalog_refresh && s.imdb_cast);
        assert_eq!(s.catalogs_offered, ["imdb", "manami"]);
    }

    #[test]
    fn round_trip() {
        let (_d, conn) = setup();
        let mut s = Settings { score_format: ScoreFormat::Letters, theme: "dark".into(), backup_folder: Some("C:/backups".into()), ..Settings::default() };
        tier(&mut s, "great").name = "Very Good".into();
        save(&conn, &s).unwrap();
        save(&conn, &s).unwrap();
        assert_eq!(load(&conn).unwrap(), s);
        let rows: i64 = conn.query_row("SELECT count(*) FROM settings", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 1);
    }

    #[test]
    fn serde_names_are_snake_case() {
        let json = serde_json::to_value(Settings { score_format: ScoreFormat::Percent, ..Settings::default() }).unwrap();
        assert_eq!(json["score_format"], "percent");
        assert_eq!(json["theme"], "system");
        for (f, name) in [(ScoreFormat::Ten, "ten"), (ScoreFormat::Hundred, "hundred"), (ScoreFormat::Letters, "letters"), (ScoreFormat::Stars, "stars")] {
            assert_eq!(serde_json::to_value(f).unwrap(), name);
        }
        assert_eq!(serde_json::to_value(Font::Segoe).unwrap(), "segoe");
        assert_eq!(serde_json::to_value(DateFormat::LongMonthFirst).unwrap(), "long_month_first");
        assert_eq!(serde_json::to_value(Clock::H24).unwrap(), "h24");
    }

    #[test]
    fn unknown_and_missing_fields() {
        let (_d, conn) = setup();
        put(&conn, r#"{"theme":"dark","future":1}"#);
        assert_eq!(load(&conn).unwrap(), Settings { theme: "dark".into(), ..Settings::default() });
    }

    #[test]
    fn broken_json_falls_back() {
        let (_d, conn) = setup();
        put(&conn, "{{");
        assert_eq!(load(&conn).unwrap(), Settings::default());
    }

    fn names(list: &[Slot]) -> Vec<&str> {
        list.iter().map(|s| s.key.as_str()).collect()
    }

    fn my_theme(name: &str) -> MyTheme {
        MyTheme { name: name.into(), base: Base::Dark, colors: Colors { background: "#000000".into(), panel: "#111111".into(), text: "#ffffff".into(), accent: "#ff0000".into(), ..Colors::default() } }
    }

    #[test]
    fn stage_1_settings_load_with_the_new_defaults() {
        let (_d, conn) = setup();
        let tiers = serde_json::to_string(&default_tiers()).unwrap();
        put(&conn, &format!(r#"{{"score_format":"letters","theme":"dark","tiers":{tiers},"joke_tier":false,"backup_folder":null}}"#));
        assert_eq!(load(&conn).unwrap(), Settings { score_format: ScoreFormat::Letters, theme: "dark".into(), joke_tier: false, ..Settings::default() });
    }

    #[test]
    fn a_bad_field_resets_only_itself() {
        let (_d, conn) = setup();
        put(&conn, r#"{"text_size":99,"font":"comic","score_format":"letters","theme":"neon","cover_size":5000}"#);
        assert_eq!(load(&conn).unwrap(), Settings { score_format: ScoreFormat::Letters, ..Settings::default() });
    }

    #[test]
    fn missing_slots_come_back_in_their_place() {
        let (_d, conn) = setup();
        let mut saved: Vec<Slot> = TYPE_SLOTS.iter().filter(|t| t.0 != "video").map(|&(k, _)| Slot { key: k.into(), shown: true }).collect();
        saved.insert(2, Slot { key: "radio".into(), shown: true });
        saved.push(Slot { key: "movie".into(), shown: false });
        put(&conn, &serde_json::json!({ "menu_types": saved }).to_string());
        let types = load(&conn).unwrap().menu_types;
        assert_eq!(names(&types), TYPE_SLOTS.iter().map(|t| t.0).collect::<Vec<_>>());
        assert!(types.iter().find(|s| s.key == "movie").unwrap().shown);
        assert_eq!(types.last().unwrap(), &Slot { key: "video".into(), shown: false });
        // a missing slot with no earlier neighbour in the origin goes first
        assert_eq!(names(&normalize(vec![], &[("a", true), ("b", false)])), ["a", "b"]);
        assert_eq!(normalize(vec![Slot { key: "b".into(), shown: true }], &[("a", false), ("b", false)])[0], Slot { key: "a".into(), shown: false });
    }

    #[test]
    fn a_menu_saved_with_only_home_gets_the_others_after_it() {
        let (_d, conn) = setup();
        put(&conn, r#"{"menu_top":[{"key":"home","shown":false}]}"#);
        assert_eq!(load(&conn).unwrap().menu_top, [Slot { key: "home".into(), shown: false }, Slot { key: "discover".into(), shown: true }, Slot { key: "progress".into(), shown: true }, Slot { key: "canvas".into(), shown: true }, Slot { key: "calendar".into(), shown: true }, Slot { key: "statistics".into(), shown: true }, Slot { key: "journal".into(), shown: true }, Slot { key: "collections".into(), shown: true }]);
    }

    #[test]
    fn a_menu_saved_without_discover_gets_it_right_after_home() {
        let (_d, conn) = setup();
        put(&conn, r#"{"menu_top":[{"key":"collections","shown":true},{"key":"home","shown":true},{"key":"journal","shown":false},{"key":"progress","shown":true},{"key":"statistics","shown":true}]}"#);
        let top = load(&conn).unwrap().menu_top;
        assert_eq!(names(&top), ["collections", "home", "discover", "journal", "progress", "canvas", "calendar", "statistics"]);
        assert!(top[2].shown && !top[3].shown);
    }

    #[test]
    fn a_menu_saved_without_collections_gets_it_last() {
        let (_d, conn) = setup();
        put(&conn, r#"{"menu_top":[{"key":"home","shown":true},{"key":"progress","shown":false}]}"#);
        assert_eq!(load(&conn).unwrap().menu_top.last().unwrap(), &Slot { key: "collections".into(), shown: true });
    }

    #[test]
    fn a_menu_saved_without_journal_keeps_its_order_and_gets_it_before_collections() {
        let (_d, conn) = setup();
        put(&conn, r#"{"menu_top":[{"key":"collections","shown":true},{"key":"progress","shown":false},{"key":"home","shown":true}]}"#);
        let keys: Vec<_> = load(&conn).unwrap().menu_top.into_iter().map(|s| s.key).collect();
        assert_eq!(keys, ["collections", "progress", "canvas", "calendar", "statistics", "journal", "home", "discover"]);
    }

    #[test]
    fn the_numbers_of_the_estimates_have_defaults_and_limits() {
        let (_d, conn) = setup();
        put(&conn, r#"{"text_size":16,"chapter_minutes":0,"issue_minutes":20}"#);
        let s = load(&conn).unwrap();
        assert_eq!((s.text_size, s.words_per_page, s.words_per_minute, s.chapter_minutes, s.issue_minutes, s.duration), (16, 275, 250, 6, 20, DurationFormat::Hours));
        assert!(matches!(save(&conn, &Settings { words_per_minute: 0, ..s }), Err(SettingsError::OutOfRange { .. })), "it divides by this one");
    }

    #[test]
    fn a_menu_saved_without_statistics_gets_it_after_progress() {
        let (_d, conn) = setup();
        put(&conn, r#"{"menu_top":[{"key":"collections","shown":true},{"key":"journal","shown":false},{"key":"progress","shown":true},{"key":"home","shown":true}]}"#);
        let top = load(&conn).unwrap().menu_top;
        let keys: Vec<_> = top.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["collections", "journal", "progress", "canvas", "calendar", "statistics", "home", "discover"]);
        assert!(top[5].shown);
    }

    #[test]
    fn home_rows_nobody_moved_take_the_new_order_and_season_leaves_the_menu() {
        let rows = |keys: &[&str], hidden: &str| keys.iter().map(|k| Slot { key: k.to_string(), shown: *k != hidden }).collect::<Vec<_>>();
        let save_json = |home: Vec<Slot>, season: bool| {
            let top = if season { r#"[{"key":"home","shown":true},{"key":"season","shown":true}]"# } else { r#"[{"key":"home","shown":true}]"# };
            let (_d, conn) = setup();
            put(&conn, &format!(r#"{{"releases":true,"menu_top":{top},"home_rows":{}}}"#, serde_json::to_string(&home).unwrap()));
            load(&conn).unwrap()
        };
        let new: Vec<&str> = ROWS.iter().map(|r| r.0).collect();
        let s = save_json(rows(&OLD_ROWS, "planned"), true);
        assert_eq!(names(&s.home_rows), new);
        assert_eq!(s.home_rows.iter().filter(|r| !r.shown).map(|r| r.key.as_str()).collect::<Vec<_>>(), ["planned"], "what was hidden stays hidden");
        assert!(!names(&s.menu_top).contains(&"season"));
        // The rows of the first versions, with one that is gone.
        let (_d, conn) = setup();
        put(&conn, &format!(r#"{{"home_rows":{}}}"#, serde_json::to_string(&rows(&["in_progress", "up_next", "recently_finished", "planned", "highest"], "")).unwrap()));
        assert_eq!(names(&load(&conn).unwrap().home_rows), new);
        // Moved by the person, or put back in the old order since.
        let mut mine = OLD_ROWS;
        mine.swap(0, 5);
        assert_eq!(names(&save_json(rows(&mine, ""), true).home_rows), mine);
        assert_eq!(names(&save_json(rows(&OLD_ROWS, ""), false).home_rows), OLD_ROWS);
    }

    #[test]
    fn work_sections_are_normalized_and_checked_like_the_other_lists() {
        let (_d, conn) = setup();
        let d = Settings::default;
        assert_eq!(names(&d().work_sections), ["scores", "story", "facts", "watch", "parts", "people", "links", "mine"]);
        assert!(d().work_sections.iter().all(|s| s.shown));
        // An unknown key and a repeat go; each missing key comes back after the one before it in the origin.
        put(&conn, r#"{"work_sections":[{"key":"mine","shown":true},{"key":"story","shown":false},{"key":"nope","shown":true},{"key":"mine","shown":false}]}"#);
        let loaded = load(&conn).unwrap().work_sections;
        assert_eq!(names(&loaded), ["scores", "mine", "story", "facts", "watch", "parts", "people", "links"]);
        assert!(loaded[1].shown && !loaded[2].shown);
        for bad in [vec![d().work_sections[0].clone(); 8], d().work_sections[1..].to_vec()] {
            assert!(matches!(save(&conn, &Settings { work_sections: bad, ..d() }), Err(SettingsError::MenuList)));
        }
        let mut s = d();
        s.work_sections.swap(0, 7);
        s.work_sections[3].shown = false;
        save(&conn, &s).unwrap();
        assert_eq!(load(&conn).unwrap().work_sections, s.work_sections);
    }

    #[test]
    fn save_refuses() {
        let (_d, conn) = setup();
        let good = Settings { theme: "dark".into(), ..Settings::default() };
        save(&conn, &good).unwrap();
        let hide = |list: &[Slot], keep: &str| list.iter().map(|s| Slot { key: s.key.clone(), shown: s.key == keep }).collect::<Vec<_>>();
        let d = Settings::default;
        let cases: Vec<(Settings, fn(&SettingsError) -> bool)> = vec![
            (Settings { text_size: 11, ..d() }, |e| matches!(e, SettingsError::OutOfRange { .. })),
            (Settings { menu_top: d().menu_top.iter().map(|s| Slot { shown: false, ..s.clone() }).collect(), ..d() }, |e| matches!(e, SettingsError::NoPage)),
            (Settings { menu_types: hide(&d().menu_types, "all"), ..d() }, |e| matches!(e, SettingsError::NoType)),
            (Settings { menu_types: d().menu_types[1..].to_vec(), ..d() }, |e| matches!(e, SettingsError::MenuList)),
            (Settings { home_rows: vec![d().home_rows[0].clone(); 5], ..d() }, |e| matches!(e, SettingsError::MenuList)),
            (Settings { theme: "neon".into(), ..d() }, |e| matches!(e, SettingsError::UnknownTheme)),
            (Settings { theme: "my:Gone".into(), my_themes: vec![my_theme("Here")], ..d() }, |e| matches!(e, SettingsError::UnknownTheme)),
            (Settings { my_themes: vec![my_theme("Night"), my_theme("night")], ..d() }, |e| matches!(e, SettingsError::ThemeName)),
            (Settings { my_themes: vec![my_theme("  ")], ..d() }, |e| matches!(e, SettingsError::ThemeName)),
            (Settings { my_themes: vec![my_theme(&"x".repeat(41))], ..d() }, |e| matches!(e, SettingsError::ThemeName)),
        ];
        for (bad, is_expected) in cases {
            let err = save(&conn, &bad).unwrap_err();
            assert!(is_expected(&err), "{err}");
            assert_eq!(load(&conn).unwrap(), good);
        }
        for color in ["#abc", "red", "#ABCDEF", "#12345g"] {
            let mut t = my_theme("Night");
            t.colors.accent = color.into();
            assert!(matches!(save(&conn, &Settings { my_themes: vec![t], ..d() }), Err(SettingsError::Color)), "{color}");
            let mut t = my_theme("Night");
            t.colors.border = Some(color.into());
            assert!(matches!(save(&conn, &Settings { my_themes: vec![t], ..d() }), Err(SettingsError::Color)), "{color}");
        }
        assert_eq!(load(&conn).unwrap(), good);
    }

    #[test]
    fn save_keeps_order_and_visibility() {
        let (_d, conn) = setup();
        let mut s = Settings { my_themes: vec![my_theme("Night")], theme: "my:Night".into(), ..Settings::default() };
        s.menu_types.swap(1, 4);
        s.menu_types[2].shown = false;
        let before = s.menu_types.clone();
        save(&conn, &s).unwrap();
        assert_eq!(load(&conn).unwrap().menu_types, before);
        assert_eq!(load(&conn).unwrap(), s);
    }

    #[test]
    fn a_broken_my_theme_on_load_drops_only_that_theme() {
        let (_d, conn) = setup();
        let mut light = my_theme("Broken");
        light.base = Base::Light;
        let mut saved = serde_json::to_value(Settings { my_themes: vec![my_theme("Keep"), light, my_theme("Also")], ..Settings::default() }).unwrap();
        saved["my_themes"][1]["colors"].as_object_mut().unwrap().remove("panel");
        saved["theme"] = "my:Broken".into();
        put(&conn, &saved.to_string());
        let s = load(&conn).unwrap();
        assert_eq!(s.my_themes, vec![my_theme("Keep"), my_theme("Also")]);
        assert_eq!(s.theme, "light");
        saved["theme"] = "my:Also".into();
        let (_d, conn) = setup();
        put(&conn, &saved.to_string());
        assert_eq!(load(&conn).unwrap().theme, "my:Also");
    }

    #[test]
    fn the_old_original_colors_brighten_and_a_chosen_one_stays() {
        let (_dir, conn) = setup();
        let mut s = Settings::default();
        for (key, color) in DULL {
            tier(&mut s, key).color = color.into();
        }
        tier(&mut s, "good").color = "#123456".into();
        // The old color of another tier is a choice too.
        tier(&mut s, "cinema").color = "#48450f".into();
        // As a version without Discover saved them.
        let mut old = s.clone();
        old.menu_top.retain(|x| x.key != "discover");
        put(&conn, &serde_json::to_string(&old).unwrap());
        let mut want = Settings::default();
        tier(&mut want, "good").color = "#123456".into();
        tier(&mut want, "cinema").color = "#48450f".into();
        assert_eq!(load(&conn).unwrap().tiers, want.tiers);
        // From then on, an old color is one the person went back to.
        save(&conn, &s).unwrap();
        assert_eq!(load(&conn).unwrap().tiers, s.tiers);
    }

    #[test]
    fn invalid_tiers_on_load_reset_only_the_tiers() {
        let (_d, conn) = setup();
        let mut bad = Settings { theme: "light".into(), ..Settings::default() };
        tier(&mut bad, "great").min = 90;
        put(&conn, &serde_json::to_string(&bad).unwrap());
        assert_eq!(load(&conn).unwrap(), Settings { theme: "light".into(), ..Settings::default() });
    }

    #[test]
    fn refused_save_keeps_stored_settings() {
        let (_d, conn) = setup();
        let good = Settings { theme: "dark".into(), ..Settings::default() };
        save(&conn, &good).unwrap();
        let mut bad = Settings { theme: "light".into(), ..Settings::default() };
        tier(&mut bad, "great").min = 90;
        assert!(matches!(save(&conn, &bad), Err(SettingsError::TierOrder)));
        assert_eq!(load(&conn).unwrap(), good);
    }

    #[test]
    fn tier_order_is_checked() {
        let mut s = Settings::default();
        tier(&mut s, "great").min = 90;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
        let mut s = Settings::default();
        tier(&mut s, "awesome").min = 100;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
        let mut s = Settings::default();
        tier(&mut s, "cinema").min = 101;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
        // the cinema cut may move down while the order stays strict
        let mut s = Settings::default();
        tier(&mut s, "cinema").min = 98;
        assert!(check_tiers(&s.tiers).is_ok());
    }

    #[test]
    fn garbage_can_never_reach_zero() {
        let mut s = Settings::default();
        tier(&mut s, "garbage").min = 0;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
    }

    #[test]
    fn fixed_cuts_cannot_move() {
        let mut s = Settings::default();
        tier(&mut s, "six_seven").min = 66;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
        let mut s = Settings::default();
        tier(&mut s, "juice").min = 1;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
        // the order stays strict here, so only the fixed 0 can refuse it
        let mut s = Settings::default();
        tier(&mut s, "garbage").min = 5;
        tier(&mut s, "juice").min = 3;
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
    }

    #[test]
    fn tier_name_and_color() {
        for name in ["  ".to_string(), "x".repeat(41)] {
            let mut s = Settings::default();
            tier(&mut s, "good").name = name;
            assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierName)));
        }
        // 40 accented letters are 80 bytes but 40 characters
        let mut s = Settings::default();
        tier(&mut s, "good").name = "é".repeat(40);
        assert!(check_tiers(&s.tiers).is_ok());
        // the name is trimmed before it is counted
        let mut s = Settings::default();
        tier(&mut s, "good").name = format!("  {}  ", "x".repeat(40));
        assert!(check_tiers(&s.tiers).is_ok());
        for color in ["red", "#12", "#12345g", "#123456;", "#1234567", "123456"] {
            let mut s = Settings::default();
            tier(&mut s, "good").color = color.into();
            assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierColor)), "{color}");
        }
        let mut s = Settings::default();
        tier(&mut s, "good").color = "#AbC123".into();
        assert!(check_tiers(&s.tiers).is_ok());
    }

    #[test]
    fn tiers_can_be_added_and_removed() {
        let six_seven = || Settings::default().tiers.into_iter().find(|t| t.key == "six_seven").unwrap();
        let made = |key: &str, min: u8| Tier { key: key.into(), name: "Mine".into(), min, color: "#8a8f98".into() };
        // From one tier for every score to one tier for each score, and the choice is kept.
        let one = vec![made("3f2b1c9e-0d4a-4e6b-9a51-7c8d2e1f0a3b", 0), six_seven()];
        let all: Vec<Tier> = (0..=100).rev().map(|min| made(&format!("t{min}"), min)).chain([six_seven()]).collect();
        let (_d, conn) = setup();
        for tiers in [one, all] {
            let s = Settings { tiers, ..Settings::default() };
            save(&conn, &s).unwrap();
            assert_eq!(load(&conn).unwrap(), s);
        }
        let without = |key: &str| Settings::default().tiers.into_iter().filter(|t| t.key != key).collect::<Vec<_>>();
        assert!(check_tiers(&without("great")).is_ok());
        assert!(matches!(check_tiers(&without("juice")), Err(SettingsError::TierOrder)), "the lowest one must start at 0");
        assert!(matches!(check_tiers(&without("six_seven")), Err(SettingsError::TierKeys)));
        assert!(matches!(check_tiers(&[]), Err(SettingsError::TierKeys)));
        assert!(matches!(check_tiers(&[six_seven()]), Err(SettingsError::TierOrder)));
    }

    #[test]
    fn each_tier_has_a_key_of_its_own() {
        let mut s = Settings::default();
        s.tiers[2] = s.tiers[3].clone();
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierKeys)));
        for key in ["", "a b", "Great", "<b>", &"x".repeat(41)] {
            let mut s = Settings::default();
            tier(&mut s, "great").key = key.into();
            assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierKeys)), "{key}");
        }
        let mut s = Settings::default();
        s.tiers.swap(2, 3);
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierOrder)));
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        for e in [SettingsError::TierOrder, SettingsError::TierName, SettingsError::TierColor, SettingsError::TierKeys, SettingsError::OutOfRange { what: "Text size", lo: 12, hi: 18 }, SettingsError::MenuList, SettingsError::SourceList, SettingsError::NoPage, SettingsError::NoType, SettingsError::UnknownTheme, SettingsError::ThemeName, SettingsError::Color, SettingsError::Country, SettingsError::Sql(rusqlite::Error::QueryReturnedNoRows)] {
            whole_sentence(&e);
        }
    }

    #[test]
    fn the_country_must_be_two_capital_letters() {
        let (_d, conn) = setup();
        assert_eq!(Settings::default().watch_country, "BR");
        for bad in ["br", "BRA", "B1"] {
            assert!(matches!(save(&conn, &Settings { watch_country: bad.into(), ..Settings::default() }), Err(SettingsError::Country)), "{bad}");
        }
        assert_eq!(SettingsError::Country.to_string(), "The country must be two capital letters, like BR.");
        save(&conn, &Settings { watch_country: "US".into(), ..Settings::default() }).unwrap();
        assert_eq!(load(&conn).unwrap().watch_country, "US");
        conn.execute("UPDATE settings SET json = ?1", [r#"{"watch_country":"us","font":"mono"}"#]).unwrap();
        assert_eq!(load(&conn).unwrap(), Settings { font: Font::Mono, ..Settings::default() });
    }

    fn order(s: &Settings, t: MediaType) -> Vec<&str> {
        s.source_order[&t].iter().map(String::as_str).collect()
    }

    #[test]
    fn settings_from_stage_a_open_with_the_default_source_order() {
        let (_d, conn) = setup();
        put(&conn, r#"{"score_format":"stars","menu_side":"left"}"#);
        let s = load(&conn).unwrap();
        assert_eq!(s.score_format, ScoreFormat::Stars);
        assert_eq!(s.source_order.len(), 12);
        assert_eq!(order(&s, MediaType::Series), ["tvmaze", "tmdb", "imdb", "mdblist", "wikipedia"]);
        for t in MediaType::ALL {
            assert_eq!(order(&s, t), default_order(t));
        }
        assert!(s.sources_off.is_empty());
    }

    #[test]
    fn settings_without_show_adult_open_with_it_off() {
        let (_d, conn) = setup();
        put(&conn, r#"{"font":"mono"}"#);
        assert!(!load(&conn).unwrap().show_adult);
    }

    #[test]
    fn an_unknown_source_leaves_the_order_and_a_missing_one_comes_back() {
        let (_d, conn) = setup();
        put(&conn, r#"{"font":"mono","sources_off":["tmdb","nope","tmdb"],"ratings_off":["imdb","No!","imdb"],"source_order":{"movie":["mdblist","nope","tmdb"]}}"#);
        let s = load(&conn).unwrap();
        assert_eq!(s.font, Font::Mono);
        assert_eq!(order(&s, MediaType::Movie), ["mdblist", "tmdb", "imdb", "wikipedia"]);
        assert_eq!(s.sources_off, ["tmdb"]);
        assert_eq!(s.ratings_off, ["imdb"]);
    }

    #[test]
    fn save_refuses_a_bad_source_order_and_an_unknown_source_off() {
        let (_d, conn) = setup();
        let mut s = Settings::default();
        s.source_order.get_mut(&MediaType::Movie).unwrap().push("nope".into());
        assert!(matches!(save(&conn, &s), Err(SettingsError::SourceList)));
        let mut s = Settings::default();
        s.source_order.get_mut(&MediaType::Series).unwrap().pop();
        assert!(matches!(save(&conn, &s), Err(SettingsError::SourceList)));
        let mut s = Settings::default();
        s.sources_off = vec!["nope".into()];
        assert!(matches!(save(&conn, &s), Err(SettingsError::SourceList)));
        let mut s = Settings::default();
        s.sources_off = vec!["tmdb".into()];
        save(&conn, &s).unwrap();
    }

    #[test]
    fn a_source_never_enters_a_type_it_does_not_serve() {
        let (_d, conn) = setup();
        put(&conn, r#"{"source_order":{"book":["tmdb","openlibrary"],"game":["tmdb"]}}"#);
        let s = load(&conn).unwrap();
        assert_eq!(order(&s, MediaType::Book), default_order(MediaType::Book));
        assert_eq!(order(&s, MediaType::Game), default_order(MediaType::Game));
    }
}
