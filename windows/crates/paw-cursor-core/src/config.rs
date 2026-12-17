use crate::error::Result;
use crate::fsutil::atomic_write;
use crate::scale::CursorScale;
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "config.json";
pub const DEFAULT_KEEP_CURSOR_ON_QUIT: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    #[default]
    Light,
    Dark,
}

impl AppearanceMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

impl<'de> Deserialize<'de> for AppearanceMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::parse(&raw).unwrap_or_default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Zh,
    En,
}

impl Language {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "chinese" => Some(Self::Zh),
            "en" | "en-us" | "english" => Some(Self::En),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zh => "zh",
            Self::En => "en",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Zh => Self::En,
            Self::En => Self::Zh,
        }
    }
}

impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::parse(&raw).unwrap_or_default())
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    #[default]
    Stable,
    Beta,
}

impl UpdateChannel {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "stable" => Some(Self::Stable),
            "beta" => Some(Self::Beta),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }
}

impl<'de> Deserialize<'de> for UpdateChannel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::parse(&raw).unwrap_or_default())
    }
}

fn default_scale() -> f64 {
    CursorScale::default().value()
}

fn default_keep_cursor_on_quit() -> bool {
    DEFAULT_KEEP_CURSOR_ON_QUIT
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub selected_theme_id: Option<String>,
    #[serde(default = "default_scale")]
    pub cursor_scale: f64,
    #[serde(default = "default_keep_cursor_on_quit")]
    pub keep_cursor_on_quit: bool,
    #[serde(default)]
    pub appearance_mode: AppearanceMode,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub update_channel: UpdateChannel,
    #[serde(default)]
    pub tray_hint_shown: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            selected_theme_id: None,
            cursor_scale: CursorScale::default().value(),
            keep_cursor_on_quit: DEFAULT_KEEP_CURSOR_ON_QUIT,
            appearance_mode: AppearanceMode::Light,
            language: Language::Zh,
            update_channel: UpdateChannel::Stable,
            tray_hint_shown: false,
        }
    }
}

impl Config {
    pub fn normalized(&self) -> Self {
        let scale = CursorScale::new_clamped(self.cursor_scale);
        Self {
            selected_theme_id: self
                .selected_theme_id
                .as_ref()
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty()),
            cursor_scale: scale.value(),
            keep_cursor_on_quit: self.keep_cursor_on_quit,
            appearance_mode: self.appearance_mode,
            language: self.language,
            update_channel: self.update_channel,
            tray_hint_shown: self.tray_hint_shown,
        }
    }

    pub fn scale(&self) -> CursorScale {
        CursorScale::new_clamped(self.cursor_scale)
    }

    /// Load preferences; missing or corrupt files fall back to defaults and
    /// non-finite / out-of-range scales are safely clamped.
    pub fn load(path: &Path) -> Self {
        match fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<Config>(&bytes) {
                Ok(config) => config.normalized(),
                Err(_) => Config::default(),
            },
            Err(_) => Config::default(),
        }
    }

    pub fn load_existing(path: &Path) -> Result<Option<Self>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some(serde_json::from_slice::<Config>(&bytes)?.normalized())),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Atomically persist normalized preferences (`temp file + rename`).
    pub fn save(&self, path: &Path) -> Result<()> {
        let normalized = self.normalized();
        let bytes = serde_json::to_vec_pretty(&normalized)?;
        atomic_write(path, &bytes)
    }

    pub fn path_in(root: &Path) -> PathBuf {
        root.join(CONFIG_FILE_NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "paw-cursor-core-config-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_match_product_contract() {
        let config = Config::default();
        assert_eq!(config.selected_theme_id, None);
        assert_eq!(config.cursor_scale, 1.0);
        assert!(config.keep_cursor_on_quit);
        assert_eq!(config.appearance_mode, AppearanceMode::Light);
        assert_eq!(config.language, Language::Zh);
        assert_eq!(config.update_channel, UpdateChannel::Stable);
        assert!(!config.tray_hint_shown);
    }

    #[test]
    fn missing_or_corrupt_file_falls_back_to_defaults() {
        let dir = temp_dir("missing");
        let path = dir.join("config.json");
        assert_eq!(Config::load(&path), Config::default());
        fs::write(&path, b"{ broken").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn atomic_round_trip_and_clamping() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("config.json");
        let config = Config {
            selected_theme_id: Some("orange".into()),
            cursor_scale: 0.75,
            keep_cursor_on_quit: false,
            ..Config::default()
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path), config);
        // No temp files left next to config.json.
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["config.json".to_string()]);

        let clamped = Config {
            selected_theme_id: None,
            cursor_scale: 9.0,
            keep_cursor_on_quit: true,
            ..Config::default()
        };
        clamped.save(&path).unwrap();
        assert_eq!(Config::load(&path).cursor_scale, 1.0);

        let low = Config {
            selected_theme_id: None,
            cursor_scale: -3.0,
            keep_cursor_on_quit: true,
            ..Config::default()
        };
        low.save(&path).unwrap();
        assert_eq!(Config::load(&path).cursor_scale, 0.5);

        let nan = Config {
            selected_theme_id: None,
            cursor_scale: f64::NAN,
            keep_cursor_on_quit: true,
            ..Config::default()
        };
        nan.save(&path).unwrap();
        assert_eq!(Config::load(&path).cursor_scale, 1.0);

        let json_out_of_range = br#"{"selected_theme_id":"black","cursor_scale":4.2,"keep_cursor_on_quit":false}"#;
        fs::write(&path, json_out_of_range).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.cursor_scale, 1.0);
        assert_eq!(loaded.selected_theme_id.as_deref(), Some("black"));
        assert!(!loaded.keep_cursor_on_quit);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn partial_json_uses_defaults() {
        let dir = temp_dir("partial");
        let path = dir.join("config.json");
        fs::write(&path, br#"{"selected_theme_id":"calico"}"#).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.selected_theme_id.as_deref(), Some("calico"));
        assert_eq!(loaded.cursor_scale, 1.0);
        assert!(loaded.keep_cursor_on_quit);
        // New fields default cleanly when reading an old config.json.
        assert_eq!(loaded.appearance_mode, AppearanceMode::Light);
        assert_eq!(loaded.language, Language::Zh);
        assert_eq!(loaded.update_channel, UpdateChannel::Stable);
        assert!(!loaded.tray_hint_shown);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_config_file_defaults_to_chinese() {
        let dir = temp_dir("missing-zh");
        let path = dir.join("config.json");
        let loaded = Config::load(&path);
        assert_eq!(loaded.language, Language::Zh);
        assert_eq!(loaded, Config::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn config_missing_language_field_defaults_to_chinese() {
        let dir = temp_dir("missing-language");
        let path = dir.join("config.json");
        fs::write(
            &path,
            br#"{"selected_theme_id":"orange","cursor_scale":0.75,"keep_cursor_on_quit":false}"#,
        )
        .unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.language, Language::Zh);
        assert_eq!(loaded.selected_theme_id.as_deref(), Some("orange"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_language_value_defaults_to_chinese() {
        let dir = temp_dir("invalid-language");
        let path = dir.join("config.json");
        for raw in [
            br#"{"selected_theme_id":"black","language":"fr"}"#.as_slice(),
            br#"{"selected_theme_id":"black","language":""}"#.as_slice(),
            br#"{"selected_theme_id":"black","language":null}"#.as_slice(),
            br#"{"selected_theme_id":"black","language":123}"#.as_slice(),
            b"{ broken",
        ] {
            fs::write(&path, raw).unwrap();
            let loaded = Config::load(&path);
            assert_eq!(loaded.language, Language::Zh, "raw={}", String::from_utf8_lossy(raw));
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn new_preferences_round_trip_and_invalid_values_fall_back() {
        let dir = temp_dir("prefs");
        let path = dir.join("config.json");
        let config = Config {
            selected_theme_id: Some("orange".into()),
            cursor_scale: 0.75,
            keep_cursor_on_quit: false,
            appearance_mode: AppearanceMode::Dark,
            language: Language::En,
            update_channel: UpdateChannel::Beta,
            tray_hint_shown: true,
        };
        config.save(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"appearance_mode\": \"dark\""));
        assert!(raw.contains("\"language\": \"en\""));
        assert!(raw.contains("\"update_channel\": \"beta\""));
        assert!(raw.contains("\"tray_hint_shown\": true"));
        assert_eq!(Config::load(&path), config);

        // Unknown enum spellings never brick the whole config file.
        fs::write(
            &path,
            br#"{"selected_theme_id":"black","cursor_scale":0.5,"keep_cursor_on_quit":false,"appearance_mode":"sepia","language":"fr","update_channel":"nightly"}"#,
        )
        .unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.selected_theme_id.as_deref(), Some("black"));
        assert_eq!(loaded.cursor_scale, 0.5);
        assert!(!loaded.keep_cursor_on_quit);
        assert_eq!(loaded.appearance_mode, AppearanceMode::Light);
        assert_eq!(loaded.language, Language::Zh);
        assert_eq!(loaded.update_channel, UpdateChannel::Stable);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn tray_hint_flag_defaults_false_and_old_config_still_loads() {
        assert!(!Config::default().tray_hint_shown);
        let dir = temp_dir("tray-hint");
        let path = dir.join("config.json");
        // Old config.json written before tray_hint_shown existed.
        fs::write(
            &path,
            br#"{"selected_theme_id":"orange","cursor_scale":0.75,"keep_cursor_on_quit":false,"appearance_mode":"light","language":"zh","update_channel":"stable"}"#,
        )
        .unwrap();
        let legacy = Config::load(&path);
        assert!(!legacy.tray_hint_shown);
        assert_eq!(legacy.selected_theme_id.as_deref(), Some("orange"));

        let mut config = legacy;
        config.tray_hint_shown = true;
        config.save(&path).unwrap();
        assert!(Config::load(&path).tray_hint_shown);
        let _ = fs::remove_dir_all(dir);
    }
}
