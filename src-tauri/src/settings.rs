use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreFormat {
    Ten,
    Hundred,
    Percent,
    Letters,
    Stars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    System,
    Dark,
    Light,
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
    pub theme: Theme,
    pub tiers: Vec<Tier>,
    pub joke_tier: bool,
    pub backup_folder: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("The tier minimums must go down from the cinema cut, with Six Seven at 67 and Pure Dumpster Juice at 0.")]
    TierOrder,
    #[error("A tier name must be 1 to 40 characters.")]
    TierName,
    #[error("A tier color must be # followed by six hex digits.")]
    TierColor,
    #[error("The tiers must keep their keys and order.")]
    TierKeys,
    #[error("The list could not be read or saved. Details: {0}.")]
    Sql(#[from] rusqlite::Error),
}

const DEFAULT_TIERS: [(&str, &str, u8, &str); 10] = [
    ("cinema", "Absolute Cinema", 100, "#a9efff"),
    ("peak", "Peak Fiction", 97, "#2273b5"),
    ("awesome", "Awesome", 90, "#1d7a45"),
    ("great", "Great", 80, "#55b56f"),
    ("good", "Good", 70, "#e3bf3f"),
    ("average", "Average", 60, "#e08a3c"),
    ("six_seven", "Six Seven", 67, "#ff6bb0"),
    ("bad", "Bad", 40, "#c23b2b"),
    ("garbage", "Garbage", 1, "#7a3d9e"),
    ("juice", "Pure Dumpster Juice", 0, "#48450f"),
];

fn default_tiers() -> Vec<Tier> {
    DEFAULT_TIERS.iter().map(|&(key, name, min, color)| Tier { key: key.into(), name: name.into(), min, color: color.into() }).collect()
}

impl Default for Settings {
    fn default() -> Self {
        Settings { score_format: ScoreFormat::Ten, theme: Theme::System, tiers: default_tiers(), joke_tier: true, backup_folder: None }
    }
}

fn check_tiers(tiers: &[Tier]) -> Result<(), SettingsError> {
    if tiers.len() != DEFAULT_TIERS.len() || tiers.iter().zip(DEFAULT_TIERS).any(|(t, d)| t.key != d.0) {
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
    let min = |key: &str| tiers.iter().find(|t| t.key == key).unwrap().min;
    // Six Seven sits outside the ladder; the rest must strictly go down, which also keeps garbage above 0.
    let ladder: Vec<u8> = tiers.iter().filter(|t| t.key != "six_seven").map(|t| t.min).collect();
    if min("six_seven") != 67 || min("juice") != 0 || ladder[0] > 100 || ladder.windows(2).any(|w| w[0] <= w[1]) {
        return Err(SettingsError::TierOrder);
    }
    Ok(())
}

pub fn load(conn: &Connection) -> Result<Settings, SettingsError> {
    let json: Option<String> = conn.query_row("SELECT json FROM settings WHERE id = 1", [], |r| r.get(0)).optional()?;
    // Broken settings must not stop the list from opening.
    let mut settings: Settings = json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    if check_tiers(&settings.tiers).is_err() {
        settings.tiers = default_tiers();
    }
    Ok(settings)
}

pub fn save(conn: &Connection, settings: &Settings) -> Result<(), SettingsError> {
    check_tiers(&settings.tiers)?;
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
    fn round_trip() {
        let (_d, conn) = setup();
        let mut s = Settings { score_format: ScoreFormat::Letters, theme: Theme::Dark, backup_folder: Some("C:/backups".into()), ..Settings::default() };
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
        assert_eq!(serde_json::to_value(Theme::Light).unwrap(), "light");
    }

    #[test]
    fn unknown_and_missing_fields() {
        let (_d, conn) = setup();
        put(&conn, r#"{"theme":"dark","future":1}"#);
        assert_eq!(load(&conn).unwrap(), Settings { theme: Theme::Dark, ..Settings::default() });
    }

    #[test]
    fn broken_json_falls_back() {
        let (_d, conn) = setup();
        put(&conn, "{{");
        assert_eq!(load(&conn).unwrap(), Settings::default());
    }

    #[test]
    fn unknown_enum_value_falls_back_to_all_defaults() {
        let (_d, conn) = setup();
        put(&conn, r#"{"theme":"neon","score_format":"stars"}"#);
        assert_eq!(load(&conn).unwrap(), Settings::default());
    }

    #[test]
    fn invalid_tiers_on_load_reset_only_the_tiers() {
        let (_d, conn) = setup();
        let mut bad = Settings { theme: Theme::Light, ..Settings::default() };
        tier(&mut bad, "great").min = 90;
        put(&conn, &serde_json::to_string(&bad).unwrap());
        assert_eq!(load(&conn).unwrap(), Settings { theme: Theme::Light, ..Settings::default() });
    }

    #[test]
    fn refused_save_keeps_stored_settings() {
        let (_d, conn) = setup();
        let good = Settings { theme: Theme::Dark, ..Settings::default() };
        save(&conn, &good).unwrap();
        let mut bad = Settings { theme: Theme::Light, ..Settings::default() };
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
    fn tier_keys_are_fixed() {
        let mut s = Settings::default();
        s.tiers.remove(2);
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierKeys)));
        let mut s = Settings::default();
        s.tiers[2] = s.tiers[3].clone();
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierKeys)));
        let mut s = Settings::default();
        s.tiers.swap(2, 3);
        assert!(matches!(check_tiers(&s.tiers), Err(SettingsError::TierKeys)));
    }

    fn whole_sentence(e: &dyn std::error::Error) {
        let t = e.to_string();
        assert!(t.chars().next().unwrap().is_uppercase(), "{t}");
        assert!(t.ends_with('.') && !t.ends_with(".."), "{t}");
    }

    #[test]
    fn error_texts_are_whole_sentences() {
        for e in [SettingsError::TierOrder, SettingsError::TierName, SettingsError::TierColor, SettingsError::TierKeys, SettingsError::Sql(rusqlite::Error::QueryReturnedNoRows)] {
            whole_sentence(&e);
        }
    }
}
