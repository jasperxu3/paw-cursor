use crate::error::Result;
use crate::fsutil::atomic_write;
use crate::scale::CursorScale;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "config.json";
pub const DEFAULT_KEEP_CURSOR_ON_QUIT: bool = true;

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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            selected_theme_id: None,
            cursor_scale: CursorScale::default().value(),
            keep_cursor_on_quit: DEFAULT_KEEP_CURSOR_ON_QUIT,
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
        };
        clamped.save(&path).unwrap();
        assert_eq!(Config::load(&path).cursor_scale, 1.0);

        let low = Config {
            selected_theme_id: None,
            cursor_scale: -3.0,
            keep_cursor_on_quit: true,
        };
        low.save(&path).unwrap();
        assert_eq!(Config::load(&path).cursor_scale, 0.5);

        let nan = Config {
            selected_theme_id: None,
            cursor_scale: f64::NAN,
            keep_cursor_on_quit: true,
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
        let _ = fs::remove_dir_all(dir);
    }
}
