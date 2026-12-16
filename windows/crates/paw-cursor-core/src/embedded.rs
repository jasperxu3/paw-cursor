include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_all_eight_skins_in_recommended_order() {
        let ids: Vec<&str> = EMBEDDED_SKINS.iter().map(|s| s.id).collect();
        assert_eq!(
            ids,
            vec![
                "orange",
                "black",
                "calico",
                "tuxedo",
                "blue-white",
                "white",
                "silver-tabby",
                "siamese"
            ]
        );
        assert_eq!(BUILTIN_ORDER, ids.as_slice());
    }

    #[test]
    fn embeds_only_trimmed_windows_states() {
        let expected_static = [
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
        for skin in EMBEDDED_SKINS {
            let states: Vec<&str> = skin.static_images.iter().map(|(name, _)| *name).collect();
            assert_eq!(states, expected_static, "skin {}", skin.id);
            assert!(!states.contains(&"grab-closed"));
            assert_eq!(skin.wait_frames.len(), 24, "skin {}", skin.id);
            assert!(!skin.manifest_json.is_empty());
        }
    }

    #[test]
    fn builtin_skins_embed_their_own_wait_frames() {
        let mut first_frames = std::collections::HashSet::new();
        for skin in EMBEDDED_SKINS {
            assert_eq!(skin.wait_frames.len(), 24, "skin {}", skin.id);
            assert!(first_frames.insert(skin.wait_frames[0]), "skin {}", skin.id);
        }
        assert_eq!(first_frames.len(), EMBEDDED_SKINS.len());
        let orange = EMBEDDED_SKINS.iter().find(|s| s.id == "orange").unwrap();
        let black = EMBEDDED_SKINS.iter().find(|s| s.id == "black").unwrap();
        assert_ne!(orange.wait_frames[0], black.wait_frames[0]);
    }

    #[test]
    fn embedded_wait_frames_are_64_px_pngs() {
        for skin in EMBEDDED_SKINS {
            assert_eq!(skin.wait_frames.len(), 24, "skin {}", skin.id);
            for (index, frame) in skin.wait_frames.iter().enumerate() {
                assert!(frame.len() >= 24, "{} frame {}", skin.id, index + 1);
                assert_eq!(&frame[..8], b"\x89PNG\r\n\x1a\n");
                assert_eq!(&frame[12..16], b"IHDR");
                let width = u32::from_be_bytes(frame[16..20].try_into().unwrap());
                let height = u32::from_be_bytes(frame[20..24].try_into().unwrap());
                assert_eq!(
                    (width, height),
                    (64, 64),
                    "{} frame {}",
                    skin.id,
                    index + 1
                );
            }
        }
    }

    #[test]
    fn embedded_payload_is_at_most_1_mib() {
        let mut runtime_total = 0usize;
        for skin in EMBEDDED_SKINS {
            runtime_total += skin.manifest_json.len();
            for (_, bytes) in skin.static_images {
                runtime_total += bytes.len();
            }
            for frame in skin.wait_frames {
                runtime_total += frame.len();
            }
        }
        assert_eq!(runtime_total, EMBEDDED_TOTAL_BYTES);
        assert!(
            runtime_total <= 1024 * 1024,
            "embedded assets are {runtime_total} bytes, limit is 1 MiB"
        );
        // Basic sanity: at least the ~0.41 MiB expected payload is present.
        assert!(runtime_total > 400 * 1024);
    }
}
