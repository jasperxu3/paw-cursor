use crate::ani::{encode_ani_from_frames, verify_ani, DEFAULT_ANI_SIZES};
use crate::cur::{encode_cur_from_rgba, verify_cur, DEFAULT_CUR_SIZES};
use crate::error::{CoreError, Result};
use crate::image::decode_png;
use crate::scale::CursorScale;
use crate::theme::{Theme, STATIC_STATES, WAIT_STATE, WINDOWS_STATES};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    pub name: String,
    pub state: &'static str,
    pub size: usize,
}

pub fn file_name_for_state(state: &str) -> String {
    if state == WAIT_STATE {
        "wait.ani".to_string()
    } else {
        format!("{state}.cur")
    }
}

pub fn encode_state_bytes(
    theme: &Theme,
    state: &'static str,
    scale: CursorScale,
) -> Result<Vec<u8>> {
    encode_state_bytes_with_sizes(theme, state, scale, DEFAULT_CUR_SIZES, DEFAULT_ANI_SIZES)
}

pub fn encode_state_bytes_with_sizes(
    theme: &Theme,
    state: &'static str,
    scale: CursorScale,
    cur_sizes: &[u32],
    ani_sizes: &[u32],
) -> Result<Vec<u8>> {
    let resolved = theme.resolve_state(state)?;
    if state == WAIT_STATE {
        let mut frames = Vec::with_capacity(resolved.frames.len());
        for (index, bytes) in resolved.frames.iter().enumerate() {
            let image = decode_png(bytes).map_err(|err| {
                CoreError::new(format!(
                    "theme `{}` wait frame {} failed to decode: {err}",
                    theme.id,
                    index + 1
                ))
            })?;
            frames.push(image);
        }
        encode_ani_from_frames(
            &frames,
            resolved.hot_spot,
            scale,
            ani_sizes,
            resolved.frame_duration,
        )
    } else {
        let image = decode_png(&resolved.frames[0]).map_err(|err| {
            CoreError::new(format!(
                "theme `{}` state `{state}` failed to decode: {err}",
                theme.id
            ))
        })?;
        encode_cur_from_rgba(&image, resolved.hot_spot, scale, cur_sizes)
    }
}

/// Encode and self-verify all 12 Windows files in memory.
pub fn export_theme_bytes(theme: &Theme, scale: CursorScale) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::with_capacity(WINDOWS_STATES.len());
    for state in WINDOWS_STATES {
        let bytes = encode_state_bytes(theme, state, scale)?;
        if state == WAIT_STATE {
            verify_ani(&bytes).map_err(|err| {
                CoreError::new(format!("theme `{}` generated invalid wait.ani: {err}", theme.id))
            })?;
        } else {
            verify_cur(&bytes).map_err(|err| {
                CoreError::new(format!(
                    "theme `{}` generated invalid {state}.cur: {err}",
                    theme.id
                ))
            })?;
        }
        files.push((file_name_for_state(state), bytes));
    }
    Ok(files)
}

/// Validate a theme by exporting all 12 states in memory and verifying them.
pub fn validate_theme(theme: &Theme, scale: CursorScale) -> Result<()> {
    let files = export_theme_bytes(theme, scale)?;
    if files.len() != WINDOWS_STATES.len() {
        return Err(CoreError::new("theme did not produce all 12 Windows state files"));
    }
    Ok(())
}

/// Export all 12 Windows cursor files to `out_dir` after verifying each one.
pub fn export_theme_to_dir(
    theme: &Theme,
    scale: CursorScale,
    out_dir: &Path,
) -> Result<Vec<ExportedFile>> {
    fs::create_dir_all(out_dir)?;
    let files = export_theme_bytes(theme, scale)?;
    let mut exported = Vec::with_capacity(files.len());
    for (index, (name, bytes)) in files.into_iter().enumerate() {
        fs::write(out_dir.join(&name), &bytes)?;
        exported.push(ExportedFile {
            name,
            state: WINDOWS_STATES[index],
            size: bytes.len(),
        });
    }
    Ok(exported)
}

pub fn state_file_names() -> Vec<String> {
    WINDOWS_STATES
        .iter()
        .map(|state| file_name_for_state(state))
        .collect()
}

pub fn exported_static_states() -> &'static [&'static str; 11] {
    &STATIC_STATES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ani::{frame_jiffies, ANI_FLAG_ICON, ANI_HEADER_SIZE};
    use crate::slots::SLOT_DEFS;
    use crate::theme::ThemeCatalog;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "paw-cursor-core-export-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn repo_art_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../art")
    }

    #[test]
    fn exports_all_eight_builtin_skins_at_three_scales() {
        let catalog = ThemeCatalog::builtin();
        assert_eq!(catalog.themes.len(), 8);
        let names = state_file_names();
        assert_eq!(names.len(), 12);
        assert!(names.contains(&"wait.ani".to_string()));
        assert_eq!(
            names.iter().filter(|n| n.ends_with(".cur")).count(),
            11
        );
        for theme in &catalog.themes {
            for scale_value in [0.5, 0.75, 1.0] {
                let scale = CursorScale::new_clamped(scale_value);
                let bytes = export_theme_bytes(theme, scale).unwrap();
                assert_eq!(bytes.len(), 12, "{} at {scale_value}", theme.id);
                let map: std::collections::BTreeMap<String, Vec<u8>> =
                    bytes.into_iter().collect();
                let cur = verify_cur(&map["arrow.cur"]).unwrap();
                assert_eq!(
                    cur.entries.iter().map(|e| e.canvas).collect::<Vec<_>>(),
                    vec![32, 48, 64, 96]
                );
                let ani = verify_ani(&map["wait.ani"]).unwrap();
                assert_eq!(ani.frame_count, 126);
                assert_eq!(ani.default_rate, 2);
                assert_eq!(
                    ani.frames[0]
                        .entries
                        .iter()
                        .map(|e| e.canvas)
                        .collect::<Vec<_>>(),
                    vec![32, 48, 64]
                );
            }
        }
    }

    #[test]
    fn exported_wait_ani_has_126_frames_correct_anih_and_shared_rates() {
        let theme = ThemeCatalog::builtin()
            .find("orange")
            .expect("orange builtin")
            .clone();
        let bytes = encode_state_bytes(&theme, "wait", CursorScale::default()).unwrap();

        // Raw chunk layout matches what `windows_load.rs`-style tests parse.
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"ACON");
        assert_eq!(&bytes[12..16], b"anih");
        let anih_len = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        assert_eq!(anih_len, ANI_HEADER_SIZE);
        let anih = &bytes[20..20 + ANI_HEADER_SIZE];
        assert_eq!(u32::from_le_bytes(anih[0..4].try_into().unwrap()), 36);
        assert_eq!(u32::from_le_bytes(anih[4..8].try_into().unwrap()), 126); // cFrames
        assert_eq!(u32::from_le_bytes(anih[8..12].try_into().unwrap()), 126); // cSteps
        let expected_jiffies = frame_jiffies(0.03125);
        // 31.25 ms is 1.875 jiffies; the existing round-to-nearest rule stores 2.
        assert_eq!(expected_jiffies, 2);
        assert_eq!(
            u32::from_le_bytes(anih[28..32].try_into().unwrap()),
            expected_jiffies
        );
        assert_eq!(
            u32::from_le_bytes(anih[32..36].try_into().unwrap()),
            ANI_FLAG_ICON
        );

        let rate_offset = 20 + ANI_HEADER_SIZE;
        assert_eq!(&bytes[rate_offset..rate_offset + 4], b"rate");
        assert_eq!(
            u32::from_le_bytes(bytes[rate_offset + 4..rate_offset + 8].try_into().unwrap()),
            126 * 4
        );
        for index in 0..126 {
            let start = rate_offset + 8 + index * 4;
            assert_eq!(
                u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()),
                expected_jiffies,
                "rate entry {index}"
            );
        }

        let info = verify_ani(&bytes).unwrap();
        assert_eq!(info.frame_count, 126);
        assert_eq!(info.default_rate, expected_jiffies);
        assert_eq!(info.rates, vec![expected_jiffies; 126]);
        assert_eq!(info.frames.len(), 126);
        // Wait and AppStarting both point at this single wait.ani file.
        let wait_slots: Vec<(&str, &str)> = SLOT_DEFS
            .iter()
            .filter(|slot| slot.state == "wait")
            .map(|slot| (slot.role, slot.file))
            .collect();
        assert_eq!(
            wait_slots,
            vec![("AppStarting", "wait.ani"), ("Wait", "wait.ani")]
        );
    }

    #[test]
    fn exports_placeholder_with_fallbacks_and_writes_12_files() {
        let dir = temp_dir("placeholder");
        let theme = Theme::load_dir(&repo_art_dir().join("placeholder")).unwrap();
        let files = export_theme_to_dir(&theme, CursorScale::new_clamped(0.75), &dir).unwrap();
        assert_eq!(files.len(), 12);
        for file in &files {
            let path = dir.join(&file.name);
            assert!(path.is_file(), "missing {}", file.name);
            let bytes = fs::read(&path).unwrap();
            if file.name.ends_with(".cur") {
                assert!(verify_cur(&bytes).is_ok(), "{}", file.name);
            } else {
                let info = verify_ani(&bytes).unwrap();
                // Placeholder has no wait frames -> 1-frame arrow fallback.
                assert_eq!(info.frame_count, 1);
                assert_eq!(info.default_rate, 3);
            }
            assert_eq!(bytes.len(), file.size);
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_ani_sizes_are_encoded_when_requested() {
        let theme = Theme::builtin_themes()
            .unwrap()
            .into_iter()
            .find(|t| t.id == "orange")
            .unwrap();
        let bytes = encode_state_bytes_with_sizes(
            &theme,
            "wait",
            CursorScale::new_clamped(0.5),
            DEFAULT_CUR_SIZES,
            &[48],
        )
        .unwrap();
        let info = verify_ani(&bytes).unwrap();
        assert_eq!(info.frame_count, 126);
        assert_eq!(
            info.frames[0].entries.iter().map(|e| e.canvas).collect::<Vec<_>>(),
            vec![48]
        );
    }
}
