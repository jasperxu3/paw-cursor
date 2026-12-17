use crate::error::{CoreError, Result};

pub const MIN_SCALE: f64 = 0.5;
pub const MAX_SCALE: f64 = 1.0;
pub const DEFAULT_SCALE: f64 = 1.0;
pub const BASE_POINT_SIZE: f64 = 32.0;
pub const MIN_EFFECTIVE_PT: u32 = 16;
pub const MAX_EFFECTIVE_PT: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorScale(f64);

impl Default for CursorScale {
    fn default() -> Self {
        Self(DEFAULT_SCALE)
    }
}

impl CursorScale {
    /// Clamp a programmatic preference (config / slider) into `0.5..=1.0`.
    /// Non-finite values fall back to the default `1.0`.
    pub fn new_clamped(value: f64) -> Self {
        if value.is_finite() {
            Self(value.clamp(MIN_SCALE, MAX_SCALE))
        } else {
            Self(DEFAULT_SCALE)
        }
    }

    /// Strict CLI parsing: reject non-numeric, NaN/inf and out-of-range input.
    pub fn parse_strict(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        let value: f64 = trimmed
            .parse()
            .map_err(|_| CoreError::new(format!("invalid --scale value `{raw}`: not a number")))?;
        if !value.is_finite() {
            return Err(CoreError::new(format!(
                "invalid --scale value `{raw}`: must be a finite number"
            )));
        }
        if !(MIN_SCALE..=MAX_SCALE).contains(&value) {
            return Err(CoreError::new(format!(
                "invalid --scale value `{raw}`: must be between 0.5 and 1.0"
            )));
        }
        Ok(Self(value))
    }

    pub fn value(self) -> f64 {
        self.0
    }

    /// Integer logical pointer size, `16..=32`.
    pub fn effective_pt(self) -> u32 {
        (BASE_POINT_SIZE * self.0)
            .round()
            .clamp(MIN_EFFECTIVE_PT as f64, MAX_EFFECTIVE_PT as f64) as u32
    }

    /// Actual quantized ratio after integer point snapping.
    pub fn quantized(self) -> f64 {
        self.effective_pt() as f64 / BASE_POINT_SIZE
    }
}

/// Content size `W = round(canvas * quantized)` clamped into `1..=canvas`.
pub fn effective_content_size(canvas: u32, scale: CursorScale) -> u32 {
    if canvas == 0 {
        return 1;
    }
    ((canvas as f64) * scale.quantized())
        .round()
        .clamp(1.0, canvas as f64) as u32
}

/// Hotspot converted from the 32-point logical grid and clamped inside `W`.
pub fn hotspot_for_canvas(
    hot_x: f64,
    hot_y: f64,
    canvas: u32,
    scale: CursorScale,
) -> (u16, u16) {
    let w = effective_content_size(canvas, scale);
    let x = ((hot_x / BASE_POINT_SIZE) * (w as f64))
        .round()
        .clamp(0.0, (w - 1) as f64) as u16;
    let y = ((hot_y / BASE_POINT_SIZE) * (w as f64))
        .round()
        .clamp(0.0, (w - 1) as f64) as u16;
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantizes_scale_to_integer_points() {
        assert_eq!(CursorScale::default().value(), 1.0);
        assert_eq!(CursorScale::default().effective_pt(), 32);
        assert_eq!(CursorScale::default().quantized(), 1.0);

        let half = CursorScale::new_clamped(0.5);
        assert_eq!(half.effective_pt(), 16);
        assert_eq!(half.quantized(), 0.5);

        let three_quarter = CursorScale::new_clamped(0.75);
        assert_eq!(three_quarter.effective_pt(), 24);
        assert_eq!(three_quarter.quantized(), 0.75);

        // 0.76 * 32 = 24.32 -> 24 points -> 0.75
        let snapped = CursorScale::new_clamped(0.76);
        assert_eq!(snapped.effective_pt(), 24);
        assert_eq!(snapped.quantized(), 0.75);
    }

    #[test]
    fn clamps_config_values_and_non_finite_values() {
        assert_eq!(CursorScale::new_clamped(2.5).value(), 1.0);
        assert_eq!(CursorScale::new_clamped(-1.0).value(), 0.5);
        assert_eq!(CursorScale::new_clamped(f64::NAN).value(), 1.0);
        assert_eq!(CursorScale::new_clamped(f64::INFINITY).value(), 1.0);
        assert_eq!(CursorScale::new_clamped(f64::NEG_INFINITY).value(), 1.0);
    }

    #[test]
    fn strict_parser_rejects_invalid_values() {
        assert_eq!(CursorScale::parse_strict("0.5").unwrap().value(), 0.5);
        assert_eq!(CursorScale::parse_strict(" 0.75 ").unwrap().value(), 0.75);
        assert_eq!(CursorScale::parse_strict("1").unwrap().value(), 1.0);
        for bad in ["abc", "", "NaN", "nan", "inf", "-inf", "0.49", "1.01", "-1", "2"] {
            assert!(
                CursorScale::parse_strict(bad).is_err(),
                "expected `{bad}` to be rejected"
            );
        }
    }

    #[test]
    fn content_size_and_hotspot_are_quantized_and_clamped() {
        let half = CursorScale::new_clamped(0.5);
        assert_eq!(effective_content_size(32, half), 16);
        assert_eq!(effective_content_size(48, half), 24);
        assert_eq!(effective_content_size(96, half), 48);

        let three_quarter = CursorScale::new_clamped(0.75);
        assert_eq!(effective_content_size(32, three_quarter), 24);
        assert_eq!(effective_content_size(48, three_quarter), 36);
        assert_eq!(effective_content_size(64, three_quarter), 48);
        assert_eq!(effective_content_size(96, three_quarter), 72);

        let full = CursorScale::default();
        assert_eq!(effective_content_size(32, full), 32);
        assert_eq!(effective_content_size(96, full), 96);

        // Hotspot 10/32 of a 16px content area is 5.
        assert_eq!(hotspot_for_canvas(10.0, 10.0, 32, half), (5, 5));
        // Clamps to W-1 for out-of-range hotspots.
        assert_eq!(hotspot_for_canvas(32.0, 100.0, 32, half), (15, 15));
        assert_eq!(hotspot_for_canvas(-4.0, -1.0, 32, half), (0, 0));
        assert_eq!(hotspot_for_canvas(16.0, 16.0, 96, full), (48, 48));
    }
}
