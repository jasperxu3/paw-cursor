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
            assert_eq!(skin.wait_frames.len(), 126, "skin {}", skin.id);
            assert!(!skin.manifest_json.is_empty());
        }
    }

    #[test]
    fn all_skins_share_one_wait_animation() {
        let first = EMBEDDED_SKINS[0].wait_frames;
        for skin in EMBEDDED_SKINS {
            assert_eq!(skin.wait_frames.len(), first.len());
            // Same static, not 8 copies: the slices are the very same memory.
            assert!(std::ptr::eq(skin.wait_frames.as_ptr(), first.as_ptr()), "skin {}", skin.id);
        }
    }

    #[test]
    fn wait_chain_meta_is_embedded() {
        assert_eq!(EMBEDDED_WAIT_FRAME_COUNT, 126);
        assert!((EMBEDDED_WAIT_FRAME_DURATION - 0.03125).abs() < 1e-9);
        assert_eq!(EMBEDDED_WAIT_HOTSPOT_X, 16.0);
        assert_eq!(EMBEDDED_WAIT_HOTSPOT_Y, 16.0);
        assert_eq!(SHARED_WAIT_FRAMES.len(), 126);
    }

    #[test]
    fn embedded_payload_is_at_most_1_mib() {
        // Wait frames are shared by all skins, so they count once.
        let mut runtime_total = 0usize;
        for frame in SHARED_WAIT_FRAMES {
            runtime_total += frame.len();
        }
        for skin in EMBEDDED_SKINS {
            runtime_total += skin.manifest_json.len();
            for (_, bytes) in skin.static_images {
                runtime_total += bytes.len();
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
