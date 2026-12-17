use crate::embedded::{EMBEDDED_SKINS, EMBEDDED_TOTAL_BYTES};
use crate::error::{CoreError, Result};
use crate::image::{decode_png, RgbaImage};
use crate::manifest::{HotSpot, PawManifest};
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

pub const BUILTIN_ORDER: [&str; 8] = [
    "orange",
    "black",
    "calico",
    "tuxedo",
    "blue-white",
    "white",
    "silver-tabby",
    "siamese",
];

pub const WINDOWS_STATES: [&str; 12] = [
    "arrow",
    "help",
    "wait",
    "crosshair",
    "text",
    "not-allowed",
    "resize-ns",
    "resize-ew",
    "resize-nwse",
    "resize-nesw",
    "grab-open",
    "link",
];

pub const STATIC_STATES: [&str; 11] = [
    "arrow",
    "help",
    "crosshair",
    "text",
    "not-allowed",
    "resize-ns",
    "resize-ew",
    "resize-nwse",
    "resize-nesw",
    "grab-open",
    "link",
];

pub const WAIT_STATE: &str = "wait";
pub const DEFAULT_WAIT_DURATION_SECS: f64 = 0.05;

const STATIC_RESOLUTIONS: [&str; 4] = ["5x", "2x", "1x", "10x"];
const WAIT_FRAME_RESOLUTIONS: [&str; 4] = ["2x", "5x", "1x", "10x"];
/// Preview fallback order mirrored from the Mac catalog for slice 2 cards.
const PREVIEW_FILE_NAMES: [&str; 8] = [
    "arrow@2x.png",
    "arrow-01@2x.png",
    "arrow@1x.png",
    "arrow-01@1x.png",
    "arrow@5x.png",
    "arrow-01@5x.png",
    "arrow@10x.png",
    "arrow-01@10x.png",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeSource {
    BuiltIn,
    Custom(PathBuf),
}

impl ThemeSource {
    pub fn label(&self) -> String {
        match self {
            ThemeSource::BuiltIn => "built-in".to_string(),
            ThemeSource::Custom(dir) => format!("custom ({})", dir.display()),
        }
    }
}

#[derive(Debug, Clone)]
enum Storage {
    Embedded(usize),
    Directory(PathBuf),
}

#[derive(Debug, Clone)]
pub struct ResolvedState {
    /// State that actually supplied the artwork (`arrow` when falling back).
    pub source_state: &'static str,
    pub hot_spot: HotSpot,
    pub frame_duration: f64,
    pub frames: Vec<Cow<'static, [u8]>>,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub source: ThemeSource,
    pub manifest: PawManifest,
    storage: Storage,
}

impl Theme {
    pub fn is_builtin(&self) -> bool {
        matches!(self.source, ThemeSource::BuiltIn)
    }

    pub fn builtin_themes() -> Result<Vec<Theme>> {
        let mut themes = Vec::with_capacity(EMBEDDED_SKINS.len());
        for (index, skin) in EMBEDDED_SKINS.iter().enumerate() {
            let manifest = PawManifest::parse(skin.manifest_json).map_err(|err| {
                CoreError::new(format!("embedded theme `{}` manifest invalid: {err}", skin.id))
            })?;
            themes.push(Theme {
                id: skin.id.to_string(),
                name: manifest.name.clone(),
                source: ThemeSource::BuiltIn,
                manifest,
                storage: Storage::Embedded(index),
            });
        }
        Ok(themes)
    }

    pub fn load_dir(dir: &Path) -> Result<Theme> {
        let id = dir
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .ok_or_else(|| CoreError::new(format!("invalid theme directory `{}`", dir.display())))?
            .to_string();
        Self::load_dir_with_id(dir, id)
    }

    pub fn load_dir_with_id(dir: &Path, id: String) -> Result<Theme> {
        if !dir.is_dir() {
            return Err(CoreError::new(format!(
                "theme directory does not exist: {}",
                dir.display()
            )));
        }
        let manifest_path = dir.join("paw.json");
        let manifest_bytes = fs::read(&manifest_path).map_err(|err| {
            CoreError::new(format!(
                "failed to read {}: {err}",
                manifest_path.display()
            ))
        })?;
        let manifest = PawManifest::parse(&manifest_bytes)?;
        if !manifest.cursors.contains_key("arrow") {
            return Err(CoreError::new(format!(
                "theme `{id}` paw.json is missing required `arrow` entry"
            )));
        }
        let theme = Theme {
            id,
            name: manifest.name.clone(),
            source: ThemeSource::Custom(dir.to_path_buf()),
            manifest,
            storage: Storage::Directory(dir.to_path_buf()),
        };
        theme.validate_custom_images()?;
        Ok(theme)
    }

    fn validate_custom_images(&self) -> Result<()> {
        let arrow = self.resolve_arrow()?;
        decode_png(&arrow.frames[0])?;
        for state in STATIC_STATES {
            if state == "arrow" {
                continue;
            }
            if self.manifest.cursor(state).is_none() {
                continue;
            }
            if let Some(bytes) = self.resolve_static_bytes(state)? {
                decode_png(&bytes).map_err(|err| {
                    CoreError::new(format!(
                        "theme `{}` has invalid PNG for `{state}`: {err}",
                        self.id
                    ))
                })?;
            }
        }
        if self.manifest.cursor(WAIT_STATE).is_some() {
            if let Some((_, _, frames)) = self.resolve_wait_frames()? {
                for (index, frame) in frames.iter().enumerate() {
                    decode_png(frame).map_err(|err| {
                        CoreError::new(format!(
                            "theme `{}` has invalid wait frame {}: {err}",
                            self.id,
                            index + 1
                        ))
                    })?;
                }
            }
        }
        Ok(())
    }

    fn read_first_existing(dir: &Path, candidates: &[String]) -> Result<Option<Vec<u8>>> {
        for name in candidates {
            let path = dir.join(name);
            if path.is_file() {
                return Ok(Some(fs::read(path)?));
            }
        }
        Ok(None)
    }

    fn resolve_static_bytes(&self, state: &'static str) -> Result<Option<Cow<'static, [u8]>>> {
        match &self.storage {
            Storage::Embedded(index) => {
                let skin = &EMBEDDED_SKINS[*index];
                Ok(skin
                    .static_images
                    .iter()
                    .find(|(name, _)| *name == state)
                    .map(|(_, bytes)| Cow::Borrowed(*bytes)))
            }
            Storage::Directory(dir) => {
                let mut candidates = Vec::new();
                for resolution in STATIC_RESOLUTIONS {
                    candidates.push(format!("{state}@{resolution}.png"));
                    candidates.push(format!("{state}-01@{resolution}.png"));
                }
                Ok(Self::read_first_existing(dir, &candidates)?.map(Cow::Owned))
            }
        }
    }

    fn resolve_arrow(&self) -> Result<ResolvedState> {
        let spec = self.manifest.cursor("arrow").ok_or_else(|| {
            CoreError::new(format!(
                "theme `{}` paw.json is missing required `arrow` entry",
                self.id
            ))
        })?;
        let bytes = self.resolve_static_bytes("arrow")?.ok_or_else(|| {
            CoreError::new(format!(
                "theme `{}` is missing a usable `arrow` PNG",
                self.id
            ))
        })?;
        Ok(ResolvedState {
            source_state: "arrow",
            hot_spot: spec.hot_spot,
            frame_duration: spec.duration_secs(),
            frames: vec![bytes],
        })
    }

    fn resolve_wait_frames(&self) -> Result<Option<(HotSpot, f64, Vec<Cow<'static, [u8]>>)>> {
        let Some(spec) = self.manifest.cursor(WAIT_STATE) else {
            return Ok(None);
        };
        match &self.storage {
            Storage::Embedded(index) => {
                let skin = &EMBEDDED_SKINS[*index];
                let count = spec.frame_count.unwrap_or(1);
                if count == 0 {
                    return Ok(None);
                }
                if count > 1000 {
                    return Err(CoreError::new(format!(
                        "theme `{}` declares too many wait frames: {count}",
                        self.id
                    )));
                }
                if count as usize > skin.wait_frames.len() {
                    return Err(CoreError::new(format!(
                        "theme `{}` has {} embedded wait frames, expected {count}",
                        self.id,
                        skin.wait_frames.len()
                    )));
                }
                let duration = {
                    let value = spec.duration_secs();
                    if value > 0.0 {
                        value
                    } else {
                        DEFAULT_WAIT_DURATION_SECS
                    }
                };
                let frames = skin.wait_frames[..count as usize]
                    .iter()
                    .map(|bytes| Cow::Borrowed(*bytes))
                    .collect();
                Ok(Some((spec.hot_spot, duration, frames)))
            }
            Storage::Directory(dir) => {
                let count = spec.frame_count.unwrap_or(1);
                if count == 0 {
                    return Ok(None);
                }
                if count > 1000 {
                    return Err(CoreError::new(format!(
                        "theme `{}` declares too many wait frames: {count}",
                        self.id
                    )));
                }
                let mut frames = Vec::with_capacity(count as usize);
                for index in 1..=count {
                    let mut candidates = Vec::new();
                    for resolution in WAIT_FRAME_RESOLUTIONS {
                        candidates.push(format!("wait-{index:02}@{resolution}.png"));
                    }
                    match Self::read_first_existing(dir, &candidates)? {
                        Some(bytes) => frames.push(Cow::Owned(bytes)),
                        None if index == 1 => return Ok(None),
                        None => {
                            return Err(CoreError::new(format!(
                                "theme `{}` is missing wait frame {index}",
                                self.id
                            )))
                        }
                    }
                }
                let duration = {
                    let value = spec.duration_secs();
                    if value > 0.0 {
                        value
                    } else {
                        DEFAULT_WAIT_DURATION_SECS
                    }
                };
                Ok(Some((spec.hot_spot, duration, frames)))
            }
        }
    }

    fn fallback_from_arrow(&self, requested_state: &'static str) -> Result<ResolvedState> {
        let arrow = self.resolve_arrow()?;
        let frame_duration = if requested_state == WAIT_STATE {
            if arrow.frame_duration > 0.0 {
                arrow.frame_duration
            } else {
                DEFAULT_WAIT_DURATION_SECS
            }
        } else {
            0.0
        };
        Ok(ResolvedState {
            source_state: "arrow",
            hot_spot: arrow.hot_spot,
            frame_duration,
            frames: arrow.frames,
        })
    }

    pub fn resolve_state(&self, state: &'static str) -> Result<ResolvedState> {
        if state == WAIT_STATE {
            if let Some((hot_spot, frame_duration, frames)) = self.resolve_wait_frames()? {
                return Ok(ResolvedState {
                    source_state: WAIT_STATE,
                    hot_spot,
                    frame_duration,
                    frames,
                });
            }
            return self.fallback_from_arrow(WAIT_STATE);
        }
        if state == "arrow" {
            return self.resolve_arrow();
        }
        let Some(spec) = self.manifest.cursor(state) else {
            return self.fallback_from_arrow(state);
        };
        let Some(bytes) = self.resolve_static_bytes(state)? else {
            return self.fallback_from_arrow(state);
        };
        Ok(ResolvedState {
            source_state: state,
            hot_spot: spec.hot_spot,
            frame_duration: spec.duration_secs(),
            frames: vec![bytes],
        })
    }

    /// Raw PNG bytes of the `arrow` preview using the Mac card fallback order.
    pub fn arrow_preview_png_bytes(&self) -> Result<Vec<u8>> {
        match &self.storage {
            Storage::Embedded(index) => {
                let skin = &EMBEDDED_SKINS[*index];
                if let Some((_, bytes)) = skin
                    .static_images
                    .iter()
                    .find(|(name, _)| *name == "arrow")
                {
                    return Ok(bytes.to_vec());
                }
                let arrow = self.resolve_arrow()?;
                Ok(arrow.frames[0].to_vec())
            }
            Storage::Directory(dir) => {
                for name in PREVIEW_FILE_NAMES {
                    let path = dir.join(name);
                    if path.is_file() {
                        return Ok(fs::read(path)?);
                    }
                }
                let arrow = self.resolve_arrow()?;
                Ok(arrow.frames[0].to_vec())
            }
        }
    }

    pub fn arrow_preview_rgba(&self) -> Result<RgbaImage> {
        decode_png(&self.arrow_preview_png_bytes()?)
    }

    /// PNG bytes for the six-state preview stage. Reuses the embedded static
    /// `@5x` assets and the first embedded `wait-01@2x` frame; custom themes
    /// resolve through the normal manifest fallback rules.
    pub fn preview_png_bytes(&self, preview_state: &'static str) -> Result<Vec<u8>> {
        let resolved = self.resolve_state(preview_state)?;
        resolved
            .frames
            .first()
            .map(|bytes| bytes.to_vec())
            .ok_or_else(|| {
                CoreError::new(format!(
                    "theme `{}` preview state `{preview_state}` has no frames",
                    self.id
                ))
            })
    }
}

pub fn embedded_total_bytes() -> usize {
    EMBEDDED_TOTAL_BYTES
}

#[derive(Debug, Clone)]
pub struct ThemeCatalog {
    pub themes: Vec<Theme>,
    pub failures: Vec<(String, CoreError)>,
}

impl ThemeCatalog {
    pub fn builtin() -> Self {
        let mut catalog = Self {
            themes: Vec::new(),
            failures: Vec::new(),
        };
        match Theme::builtin_themes() {
            Ok(themes) => catalog.themes = themes,
            Err(err) => catalog.failures.push(("built-in".to_string(), err)),
        }
        catalog
    }

    pub fn load(custom_root: Option<&Path>) -> Self {
        let mut catalog = Self::builtin();
        let Some(root) = custom_root else {
            return catalog;
        };
        if !root.is_dir() {
            return catalog;
        }
        let mut dirs: Vec<PathBuf> = match fs::read_dir(root) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect(),
            Err(err) => {
                catalog
                    .failures
                    .push((root.display().to_string(), err.into()));
                return catalog;
            }
        };
        dirs.sort();
        for dir in dirs {
            let id = dir
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            match Theme::load_dir_with_id(&dir, id.clone()) {
                Ok(theme) => catalog.themes.push(theme),
                Err(err) => catalog.failures.push((id, err)),
            }
        }
        catalog
    }

    pub fn find(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.id == id)
    }

    /// Resolve either a directory path or a theme id (built-in or custom).
    pub fn resolve_spec(&self, spec: &str) -> Result<Theme> {
        let path = Path::new(spec);
        if path.is_dir() {
            return Theme::load_dir(path);
        }
        self.find(spec)
            .cloned()
            .ok_or_else(|| CoreError::new(format!("unknown theme id or directory: `{spec}`")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::test_support::encode_png;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn repo_art_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../art")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "paw-cursor-core-theme-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: [u8; 4]) {
        let pixels = vec![rgba[0], rgba[1], rgba[2], rgba[3]]
            .into_iter()
            .cycle()
            .take((width * height * 4) as usize)
            .collect::<Vec<_>>();
        fs::write(path, encode_png(width, height, &pixels)).unwrap();
    }

    fn minimal_manifest(name: &str, extra_cursor: &str) -> String {
        format!(
            r#"{{
                "name": "{name}",
                "cursors": {{
                    "arrow": {{ "hotSpot": {{ "x": 10, "y": 10 }}, "frameCount": 1, "frameDuration": 0 }}{extra_cursor}
                }}
            }}"#
        )
    }

    #[test]
    fn builtin_themes_follow_recommended_order_and_names() {
        let themes = Theme::builtin_themes().unwrap();
        let ids: Vec<&str> = themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, BUILTIN_ORDER.to_vec());
        assert_eq!(themes[0].name, "橘猫爪");
        assert!(themes.iter().all(|t| t.is_builtin()));
        assert_eq!(embedded_total_bytes(), EMBEDDED_TOTAL_BYTES);
    }

    #[test]
    fn builtin_wait_states_use_own_24_frames_and_paw_json_config() {
        let themes = Theme::builtin_themes().unwrap();
        for theme in &themes {
            let wait = theme.resolve_state("wait").unwrap();
            assert_eq!(wait.source_state, "wait", "{}", theme.id);
            assert_eq!(wait.frames.len(), 24, "{}", theme.id);
            assert_eq!(wait.hot_spot, HotSpot { x: 16.0, y: 16.0 }, "{}", theme.id);
            assert!(
                (wait.frame_duration - 0.052).abs() < 1e-9,
                "{} duration {}",
                theme.id,
                wait.frame_duration
            );
        }
        let orange = themes.iter().find(|t| t.id == "orange").unwrap();
        let black = themes.iter().find(|t| t.id == "black").unwrap();
        let orange_wait = orange.resolve_state("wait").unwrap();
        let black_wait = black.resolve_state("wait").unwrap();
        assert_ne!(orange_wait.frames[0], black_wait.frames[0]);
    }

    #[test]
    fn placeholder_dir_loads_and_falls_back_to_arrow() {
        let dir = repo_art_dir().join("placeholder");
        let theme = Theme::load_dir(&dir).unwrap();
        assert_eq!(theme.id, "placeholder");
        assert_eq!(theme.name, "栗色卡通手占位光标");
        let help = theme.resolve_state("help").unwrap();
        assert_eq!(help.source_state, "arrow");
        assert_eq!(help.frames.len(), 1);
        assert_eq!(help.hot_spot, HotSpot { x: 18.0, y: 4.0 });
        let wait = theme.resolve_state("wait").unwrap();
        assert_eq!(wait.source_state, "arrow");
        assert_eq!(wait.frames.len(), 1);
        assert_eq!(wait.frame_duration, DEFAULT_WAIT_DURATION_SECS);
        assert_eq!(theme.resolve_state("link").unwrap().source_state, "link");

        // Preview follows Mac fallback order (@2x before @5x).
        let preview = theme.arrow_preview_png_bytes().unwrap();
        let expected = fs::read(dir.join("arrow@2x.png")).unwrap();
        assert_eq!(preview, expected);
        let rgba = theme.arrow_preview_rgba().unwrap();
        assert!(rgba.width > 0 && rgba.height > 0);
    }

    #[test]
    fn custom_dir_minimum_arrow_only_falls_back_for_other_states() {
        let dir = temp_dir("custom-min");
        fs::write(dir.join("paw.json"), minimal_manifest("Minimal Paw", "")).unwrap();
        write_rgba_png(&dir.join("arrow@5x.png"), 64, 64, [200, 120, 40, 255]);
        let theme = Theme::load_dir(&dir).unwrap();
        assert_eq!(theme.id, dir.file_name().unwrap().to_string_lossy());
        assert_eq!(theme.name, "Minimal Paw");
        for state in WINDOWS_STATES {
            let resolved = theme.resolve_state(state).unwrap();
            let expected_source = if state == "arrow" { "arrow" } else { "arrow" };
            assert_eq!(resolved.source_state, expected_source, "state {state}");
            assert_eq!(resolved.hot_spot, HotSpot { x: 10.0, y: 10.0 });
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_dir_resolution_preference_order_and_validation_errors() {
        let dir = temp_dir("custom-errors");
        // Corrupt paw.json.
        fs::write(dir.join("paw.json"), b"{ nope").unwrap();
        assert!(Theme::load_dir(&dir).is_err());

        // Missing arrow entry in paw.json.
        fs::write(
            dir.join("paw.json"),
            r#"{"name":"No Arrow","cursors":{"link":{"hotSpot":{"x":1,"y":1},"frameCount":1,"frameDuration":0}}}"#,
        )
        .unwrap();
        assert!(Theme::load_dir(&dir).is_err());

        // Arrow entry present but PNG missing.
        fs::write(dir.join("paw.json"), minimal_manifest("Missing PNG", "")).unwrap();
        assert!(Theme::load_dir(&dir).is_err());

        // Corrupt arrow PNG.
        fs::write(dir.join("arrow@5x.png"), b"not png").unwrap();
        assert!(Theme::load_dir(&dir).is_err());

        // Valid arrow but corrupt help PNG that exists for a declared state.
        write_rgba_png(&dir.join("arrow@5x.png"), 8, 8, [255, 0, 0, 255]);
        fs::write(
            dir.join("paw.json"),
            minimal_manifest(
                "Corrupt Help",
                r#", "help": { "hotSpot": { "x": 4, "y": 4 }, "frameCount": 1, "frameDuration": 0 }"#,
            ),
        )
        .unwrap();
        fs::write(dir.join("help@5x.png"), b"broken").unwrap();
        assert!(Theme::load_dir(&dir).is_err());

        // Static resolution prefers @5x over @2x.
        fs::remove_file(dir.join("help@5x.png")).unwrap();
        write_rgba_png(&dir.join("help@2x.png"), 8, 8, [0, 255, 0, 255]);
        let theme = Theme::load_dir(&dir).unwrap();
        assert_eq!(theme.resolve_state("help").unwrap().source_state, "help");

        // Wait frames: only frame 1 present -> rejected when frameCount is 24.
        write_rgba_png(&dir.join("wait-01@2x.png"), 8, 8, [0, 0, 255, 255]);
        fs::write(
            dir.join("paw.json"),
            r#"{"name":"Bad Wait","cursors":{
                "arrow":{"hotSpot":{"x":4,"y":4},"frameCount":1,"frameDuration":0},
                "wait":{"hotSpot":{"x":4,"y":4},"frameCount":24,"frameDuration":0.05}
            }}"#,
        )
        .unwrap();
        assert!(Theme::load_dir(&dir).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_dir_with_wait_frames_uses_same_manifest_rules() {
        let dir = temp_dir("custom-wait");
        write_rgba_png(&dir.join("arrow@5x.png"), 8, 8, [255, 0, 0, 255]);
        write_rgba_png(&dir.join("wait-01@2x.png"), 8, 8, [0, 0, 255, 255]);
        write_rgba_png(&dir.join("wait-02@2x.png"), 8, 8, [0, 255, 0, 255]);
        fs::write(
            dir.join("paw.json"),
            r#"{"name":"Custom Wait","cursors":{
                "arrow":{"hotSpot":{"x":4,"y":4},"frameCount":1,"frameDuration":0},
                "wait":{"hotSpot":{"x":7,"y":9},"frameCount":2,"frameDuration":0.052}
            }}"#,
        )
        .unwrap();
        let theme = Theme::load_dir(&dir).unwrap();
        let wait = theme.resolve_state("wait").unwrap();
        assert_eq!(wait.source_state, "wait");
        assert_eq!(wait.frames.len(), 2);
        assert_eq!(wait.hot_spot, HotSpot { x: 7.0, y: 9.0 });
        assert!((wait.frame_duration - 0.052).abs() < 1e-9);
        assert_eq!(
            wait.frames[0].as_ref(),
            fs::read(dir.join("wait-01@2x.png")).unwrap().as_slice()
        );
        assert_ne!(wait.frames[0], wait.frames[1]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn catalog_scans_custom_root_and_skips_broken_dirs() {
        let root = temp_dir("catalog-root");
        let good = root.join("my-paw");
        fs::create_dir_all(&good).unwrap();
        fs::write(good.join("paw.json"), minimal_manifest("My Paw", "")).unwrap();
        write_rgba_png(&good.join("arrow@5x.png"), 16, 16, [1, 2, 3, 255]);
        let broken = root.join("zz-broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join("paw.json"), b"{}").unwrap();

        let catalog = ThemeCatalog::load(Some(&root));
        assert_eq!(catalog.themes.len(), 9);
        let ids: Vec<&str> = catalog.themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(&ids[..8], BUILTIN_ORDER.as_slice());
        assert_eq!(ids[8], "my-paw");
        assert_eq!(catalog.failures.len(), 1);
        assert_eq!(catalog.failures[0].0, "zz-broken");
        assert!(catalog.resolve_spec("orange").is_ok());
        assert!(catalog.resolve_spec("my-paw").is_ok());
        assert!(catalog.resolve_spec(&good.display().to_string()).is_ok());
        assert!(catalog.resolve_spec("unknown-paw").is_err());
        let _ = fs::remove_dir_all(root);
    }
}
