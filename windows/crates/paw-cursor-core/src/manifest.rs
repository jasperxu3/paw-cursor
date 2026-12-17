use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HotSpot {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CursorSpec {
    #[serde(rename = "hotSpot")]
    pub hot_spot: HotSpot,
    #[serde(rename = "frameCount", default)]
    pub frame_count: Option<u32>,
    #[serde(rename = "frameDuration", default)]
    pub frame_duration: Option<f64>,
}

impl CursorSpec {
    pub fn duration_secs(&self) -> f64 {
        match self.frame_duration {
            Some(value) if value.is_finite() && value > 0.0 => value,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PawManifest {
    pub name: String,
    pub cursors: BTreeMap<String, CursorSpec>,
}

impl PawManifest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let manifest: PawManifest = serde_json::from_slice(bytes)?;
        if manifest.name.trim().is_empty() {
            return Err("paw.json has an empty `name`".into());
        }
        Ok(manifest)
    }

    pub fn cursor(&self, state: &str) -> Option<&CursorSpec> {
        self.cursors.get(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_manifest_shape() {
        let bytes = br#"{
            "name": "Test Paw",
            "cursors": {
                "arrow": { "hotSpot": { "x": 10, "y": 11 }, "frameCount": 1, "frameDuration": 0 },
                "wait": { "hotSpot": { "x": 16, "y": 16 }, "frameCount": 24, "frameDuration": 0.05 }
            }
        }"#;
        let manifest = PawManifest::parse(bytes).unwrap();
        assert_eq!(manifest.name, "Test Paw");
        let arrow = manifest.cursor("arrow").unwrap();
        assert_eq!(arrow.hot_spot, HotSpot { x: 10.0, y: 11.0 });
        assert_eq!(arrow.frame_count, Some(1));
        assert_eq!(arrow.duration_secs(), 0.0);
        let wait = manifest.cursor("wait").unwrap();
        assert_eq!(wait.frame_count, Some(24));
        assert_eq!(wait.duration_secs(), 0.05);
    }

    #[test]
    fn rejects_corrupt_json_and_empty_name() {
        assert!(PawManifest::parse(b"{ not json").is_err());
        assert!(PawManifest::parse(br#"{"name":"","cursors":{}}"#).is_err());
        assert!(PawManifest::parse(br#"{"name":"X"}"#).is_err());
    }
}
