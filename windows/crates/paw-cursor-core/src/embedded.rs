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
    fn embedded_payload_is_at_most_600_kib() {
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
            runtime_total <= 600 * 1024,
            "embedded assets are {runtime_total} bytes, limit is 600 KiB"
        );
        // Basic sanity: at least the ~0.41 MiB expected payload is present.
        assert!(runtime_total > 400 * 1024);
    }
}
