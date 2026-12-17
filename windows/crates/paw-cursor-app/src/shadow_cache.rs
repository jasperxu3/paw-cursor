//! Cached soft drop-shadow underlay for the layered panel bitmap.
//!
//! The shadow is static for a given window size, DPI scale, margin and
//! light/dark mode, so it is computed once in floating point (premultiplied
//! BGRA) and then memcpy'd into the layered bitmap on every repaint.

use crate::ui::{
    panel_corner_coverage, shadow_layer_alpha, PANEL_RADIUS_LOGICAL, SHADOW_LAYERS,
    SHADOW_OFFSET_Y_LOGICAL, SHADOW_SPREAD_LOGICAL, WINDOW_HEIGHT, WINDOW_WIDTH,
};

/// Everything that changes the cached shadow pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowCacheKey {
    pub win_w: i32,
    pub win_h: i32,
    scale_bits: u32,
    pub margin: i32,
    pub dark: bool,
}

impl ShadowCacheKey {
    pub fn new(win_w: i32, win_h: i32, scale: f32, margin: i32, dark: bool) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        Self {
            win_w,
            win_h,
            scale_bits: scale.to_bits(),
            margin,
            dark,
        }
    }

    pub fn scale(&self) -> f32 {
        f32::from_bits(self.scale_bits)
    }
}

/// Holds the premultiplied BGRA shadow underlay for the last cache key.
#[derive(Debug, Default, Clone)]
pub struct ShadowCache {
    key: Option<ShadowCacheKey>,
    pixels: Vec<u8>,
}

impl ShadowCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ensure the cached pixels match `key`. Returns true when the shadow was
    /// recomputed, false when the existing buffer was reused.
    pub fn ensure(&mut self, key: ShadowCacheKey) -> bool {
        if self.key == Some(key) && self.pixels.len() == expected_len(key) {
            return false;
        }
        self.pixels = render_shadow_pixels(key);
        self.key = Some(key);
        true
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn key(&self) -> Option<ShadowCacheKey> {
        self.key
    }
}

fn expected_len(key: ShadowCacheKey) -> usize {
    let w = key.win_w.max(0) as usize;
    let h = key.win_h.max(0) as usize;
    w.saturating_mul(h).saturating_mul(4)
}

/// Render the stacked soft shadow into a premultiplied BGRA buffer.
///
/// Mirrors the original 12 stacked rounded-rect layers (spread 12 logical px,
/// offset 2 logical px down, peak alpha 0.26) but combines them analytically
/// in floating point, avoiding the 8-bit per-layer alpha quantization.
pub fn render_shadow_pixels(key: ShadowCacheKey) -> Vec<u8> {
    let win_w = key.win_w.max(0) as usize;
    let win_h = key.win_h.max(0) as usize;
    let mut pixels = vec![0u8; win_w.saturating_mul(win_h).saturating_mul(4)];
    if win_w == 0 || win_h == 0 {
        return pixels;
    }
    let scale = key.scale();
    let margin = key.margin as f32;
    let layers = SHADOW_LAYERS.max(1);
    let layer_alpha = shadow_layer_alpha();

    struct Layer {
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        radius: f32,
    }
    let layer_rects: Vec<Layer> = (1..=layers)
        .map(|layer| {
            let spread = SHADOW_SPREAD_LOGICAL * layer as f32 / layers as f32;
            Layer {
                left: -spread * scale + margin,
                top: (-spread + SHADOW_OFFSET_Y_LOGICAL) * scale + margin,
                width: (WINDOW_WIDTH + spread * 2.0) * scale,
                height: (WINDOW_HEIGHT + spread * 2.0) * scale,
                radius: (PANEL_RADIUS_LOGICAL + spread) * scale,
            }
        })
        .collect();

    for y in 0..win_h {
        let py = y as f32 + 0.5;
        let row = y * win_w * 4;
        for x in 0..win_w {
            let px = x as f32 + 0.5;
            let mut inv = 1.0_f32;
            for layer in &layer_rects {
                let lx = px - layer.left;
                let ly = py - layer.top;
                if lx < -1.0
                    || ly < -1.0
                    || lx > layer.width + 1.0
                    || ly > layer.height + 1.0
                {
                    continue;
                }
                let cov = panel_corner_coverage(
                    lx,
                    ly,
                    layer.width,
                    layer.height,
                    layer.radius,
                );
                if cov > 0.0 {
                    inv *= 1.0 - layer_alpha * cov;
                }
            }
            let alpha = 1.0 - inv;
            if alpha > 0.0 {
                let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                if a > 0 {
                    let idx = row + x * 4;
                    // Black shadow, premultiplied: B/G/R stay 0, alpha carries the strength.
                    pixels[idx + 3] = a;
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_cache_reuses_unchanged_key_and_recomputes_on_changes() {
        let mut cache = ShadowCache::new();
        let base = ShadowCacheKey::new(362, 602, 1.0, 16, false);
        assert!(cache.ensure(base), "first evaluation computes shadow");
        assert_eq!(cache.pixels().len(), 362 * 602 * 4);
        assert_eq!(cache.key(), Some(base));
        assert!(!cache.ensure(base), "same key reuses cached pixels");

        let same_again = ShadowCacheKey::new(362, 602, 1.0, 16, false);
        assert!(!cache.ensure(same_again), "equal key reuses cache");

        let size_changed = ShadowCacheKey::new(724, 1204, 1.0, 16, false);
        assert!(cache.ensure(size_changed), "window size change recomputes");
        assert_eq!(cache.pixels().len(), 724 * 1204 * 4);
        assert!(!cache.ensure(size_changed));

        let dpi_changed = ShadowCacheKey::new(724, 1204, 1.5, 16, false);
        assert!(cache.ensure(dpi_changed), "DPI/scale change recomputes");

        let margin_changed = ShadowCacheKey::new(724, 1204, 1.5, 24, false);
        assert!(cache.ensure(margin_changed), "margin change recomputes");

        let mode_changed = ShadowCacheKey::new(724, 1204, 1.5, 24, true);
        assert!(cache.ensure(mode_changed), "light/dark change recomputes");
        assert!(!cache.ensure(mode_changed));
        assert_eq!(cache.key(), Some(mode_changed));
    }

    #[test]
    fn shadow_pixels_have_soft_float_peak_and_transparent_corners() {
        let key = ShadowCacheKey::new(362, 602, 1.0, 16, false);
        let pixels = render_shadow_pixels(key);
        // Far corner pixel is fully transparent.
        assert_eq!(pixels[3], 0);
        // Just outside the card's left edge the stacked shadow is near its peak.
        let x = 14usize; // outer left shadow band (card starts at margin 16)
        let y = 300usize;
        let idx = (y * 362 + x) * 4;
        assert_eq!(&pixels[idx..idx + 3], &[0, 0, 0]);
        let a = pixels[idx + 3];
        assert!(a > 35 && a <= 67, "unexpected shadow alpha {a}");
        // All interior alpha values are covered (max peak ~0.26 * 255).
        let max_alpha = pixels.chunks_exact(4).map(|p| p[3]).max().unwrap_or(0);
        assert!(
            max_alpha >= 64 && max_alpha <= 67,
            "peak alpha {max_alpha} should match ~0.26"
        );
    }
}
