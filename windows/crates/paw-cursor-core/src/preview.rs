//! Lightweight preview decoding + optical centering (`alpha > 8` bbox).
//! Only the current preview image is decoded to a small RGBA buffer; the full
//! `@5x` image is dropped right after downsampling so the app never keeps all
//! large images resident.

use crate::error::{CoreError, Result};
use crate::image::{decode_png, resize_premultiplied, RgbaImage};
use crate::theme::Theme;

pub const PREVIEW_STATES: [&str; 6] = [
    "arrow",
    "link",
    "text",
    "grab-open",
    "wait",
    "not-allowed",
];

/// Exclusive max edges, continuous over the pixel grid (matches prototype JS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlphaBoundingBox {
    pub min_x: u32,
    pub min_y: u32,
    pub max_x: u32,
    pub max_y: u32,
}

impl AlphaBoundingBox {
    pub fn width(&self) -> u32 {
        self.max_x.saturating_sub(self.min_x)
    }

    pub fn height(&self) -> u32 {
        self.max_y.saturating_sub(self.min_y)
    }

    pub fn center(&self) -> (f32, f32) {
        (
            (self.min_x as f32 + self.max_x as f32) / 2.0,
            (self.min_y as f32 + self.max_y as f32) / 2.0,
        )
    }
}

/// Scan the image for pixels with `alpha > 8` and return their bounding box.
pub fn alpha_bbox(image: &RgbaImage) -> Option<AlphaBoundingBox> {
    let mut min_x = image.width;
    let mut min_y = image.height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..image.height {
        let row = (y as usize) * (image.width as usize) * 4;
        for x in 0..image.width {
            let alpha = image.pixels[row + x as usize * 4 + 3];
            if alpha > 8 {
                found = true;
                if x < min_x {
                    min_x = x;
                }
                if x + 1 > max_x {
                    max_x = x + 1;
                }
                if y < min_y {
                    min_y = y;
                }
                if y + 1 > max_y {
                    max_y = y + 1;
                }
            }
        }
    }
    found.then_some(AlphaBoundingBox {
        min_x,
        min_y,
        max_x,
        max_y,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpticalOffset {
    /// Fraction of the rendered box to translate by so the visible alpha
    /// content center lands on the geometric center of the box.
    pub fraction_x: f32,
    pub fraction_y: f32,
    pub bbox: Option<AlphaBoundingBox>,
}

impl OpticalOffset {
    pub fn zero() -> Self {
        Self {
            fraction_x: 0.0,
            fraction_y: 0.0,
            bbox: None,
        }
    }

    /// Pixel translation for a rendered square/rect of `box_width x box_height`.
    pub fn translate_px(&self, box_width: f32, box_height: f32) -> (f32, f32) {
        (self.fraction_x * box_width, self.fraction_y * box_height)
    }
}

/// Compute the optical centering translate using the prototype formula:
/// `tx% = ((w - minX - maxX) / (2w)) * 100`, keeping the full canvas aspect
/// so a smaller `link` cursor still renders smaller than `arrow`.
pub fn optical_center_offset(image: &RgbaImage) -> OpticalOffset {
    let Some(bbox) = alpha_bbox(image) else {
        return OpticalOffset::zero();
    };
    let w = image.width as f64;
    let h = image.height as f64;
    let fx = ((w - bbox.min_x as f64 - bbox.max_x as f64) / (2.0 * w)) as f32;
    let fy = ((h - bbox.min_y as f64 - bbox.max_y as f64) / (2.0 * h)) as f32;
    OpticalOffset {
        fraction_x: fx,
        fraction_y: fy,
        bbox: Some(bbox),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    /// Non-premultiplied RGBA8, already downsampled to the requested bound.
    pub pixels: Vec<u8>,
    pub optical: OpticalOffset,
    pub source_width: u32,
    pub source_height: u32,
}

impl PreviewImage {
    pub fn bbox(&self) -> Option<AlphaBoundingBox> {
        self.optical.bbox
    }
}

fn fit_within(width: u32, height: u32, max_dimension: u32) -> (u32, u32) {
    let max_side = width.max(height);
    if max_side <= max_dimension || max_side == 0 {
        return (width, height);
    }
    let scale = max_dimension as f64 / max_side as f64;
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// Decode a preview PNG, compute its optical offset on the full-resolution
/// image, then downsample to `max_dimension` and release the large buffer.
pub fn decode_preview_png(png_bytes: &[u8], max_dimension: u32) -> Result<PreviewImage> {
    if max_dimension == 0 {
        return Err(CoreError::new("preview max_dimension must be positive"));
    }
    let decoded = decode_png(png_bytes)?;
    let optical = optical_center_offset(&decoded);
    let source_width = decoded.width;
    let source_height = decoded.height;
    let (width, height) = fit_within(source_width, source_height, max_dimension);
    let pixels = if width == source_width && height == source_height {
        decoded.pixels
    } else {
        resize_premultiplied(&decoded, width, height)?
    };
    Ok(PreviewImage {
        width,
        height,
        pixels,
        optical,
        source_width,
        source_height,
    })
}

/// Load one of the six preview-stage states lazily from a theme. Built-in
/// themes reuse the embedded `@5x` static PNGs and the skin's own
/// `wait-01@2x` first frame.
pub fn load_theme_preview(theme: &Theme, preview_state: &str, max_dimension: u32) -> Result<PreviewImage> {
    let static_state: &'static str = match preview_state {
        "arrow" => "arrow",
        "link" => "link",
        "text" => "text",
        "grab-open" => "grab-open",
        "wait" => "wait",
        "not-allowed" => "not-allowed",
        _ => {
            return Err(CoreError::new(format!(
                "unknown preview state `{preview_state}`"
            )))
        }
    };
    let png = theme.preview_png_bytes(static_state)?;
    decode_preview_png(&png, max_dimension)
}

/// The looping `wait` animation for the preview stage: every frame decoded
/// to a small RGBA buffer. All frames share the first frame's optical offset
/// so the paw does not jitter while the loop plays.
#[derive(Debug, Clone)]
pub struct WaitAnimation {
    /// Seconds each frame is shown (52 ms for the finished 24-frame wait loop).
    pub frame_duration: f64,
    pub frames: Vec<PreviewImage>,
}

impl WaitAnimation {
    /// Whole-millisecond step used by the preview loop and its Win32 timer.
    pub fn frame_step_ms(&self) -> u64 {
        let step = (self.frame_duration * 1000.0).round();
        if step.is_finite() && step > 0.0 {
            step as u64
        } else {
            0
        }
    }

    /// Timer interval matching the ANI frame duration, clamped to >= 1 ms.
    pub fn timer_interval_ms(&self) -> u32 {
        let step = self.frame_step_ms();
        if step == 0 {
            1
        } else {
            step.min(u32::MAX as u64) as u32
        }
    }

    /// Index of the frame shown `elapsed_ms` after the loop started.
    pub fn frame_index(&self, elapsed_ms: u64) -> usize {
        let count = self.frames.len() as u64;
        let step_ms = self.frame_step_ms();
        if count <= 1 || step_ms == 0 {
            return 0;
        }
        ((elapsed_ms / step_ms) % count) as usize
    }

    pub fn frame_at(&self, elapsed_ms: u64) -> &PreviewImage {
        &self.frames[self.frame_index(elapsed_ms)]
    }
}

/// Decode all `wait` frames of a theme for the preview stage. `None` when the
/// theme's wait is a single still image (or falls back to `arrow`).
pub fn load_theme_wait_animation(theme: &Theme, max_dimension: u32) -> Result<Option<WaitAnimation>> {
    let resolved = theme.resolve_state("wait")?;
    if resolved.source_state != "wait" || resolved.frames.len() < 2 || resolved.frame_duration <= 0.0 {
        return Ok(None);
    }
    let mut frames = Vec::with_capacity(resolved.frames.len());
    for bytes in &resolved.frames {
        frames.push(decode_preview_png(bytes, max_dimension)?);
    }
    let optical = frames[0].optical;
    for frame in &mut frames {
        frame.optical = optical;
    }
    Ok(Some(WaitAnimation {
        frame_duration: resolved.frame_duration,
        frames,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn orange() -> Theme {
        Theme::builtin_themes()
            .unwrap()
            .into_iter()
            .find(|theme| theme.id == "orange")
            .unwrap()
    }

    #[test]
    fn alpha_bbox_ignores_faint_pixels_and_handles_empty_images() {
        let mut pixels = vec![0u8; 4 * 4 * 4];
        // Faint pixel alpha=8 must be ignored (threshold is alpha > 8).
        pixels[(1 * 4 + 1) * 4 + 3] = 8;
        let faint = RgbaImage::new(4, 4, pixels).unwrap();
        assert_eq!(alpha_bbox(&faint), None);
        assert_eq!(optical_center_offset(&faint), OpticalOffset::zero());

        let mut pixels = vec![0u8; 4 * 4 * 4];
        // Two pixels: (1,1) and (2,3) -> bbox [1,1,3,4).
        pixels[(1 * 4 + 1) * 4 + 3] = 9;
        pixels[(3 * 4 + 2) * 4 + 3] = 255;
        let image = RgbaImage::new(4, 4, pixels).unwrap();
        let bbox = alpha_bbox(&image).unwrap();
        assert_eq!(
            bbox,
            AlphaBoundingBox {
                min_x: 1,
                min_y: 1,
                max_x: 3,
                max_y: 4
            }
        );
        let offset = optical_center_offset(&image);
        // tx = (4 - 1 - 3) / 8 = 0; ty = (4 - 1 - 4) / 8 = -0.125.
        assert!((offset.fraction_x - 0.0).abs() < 1e-6);
        assert!((offset.fraction_y - (-0.125)).abs() < 1e-6);
        assert_eq!(bbox.width(), 2);
        assert_eq!(bbox.height(), 3);
    }

    #[test]
    fn orange_link_preview_optical_centering_matches_art() {
        let theme = orange();
        let arrow = load_theme_preview(&theme, "arrow", 96).unwrap();
        let link = load_theme_preview(&theme, "link", 96).unwrap();
        assert_eq!(link.source_width, 160);
        assert_eq!(link.source_height, 160);
        assert_eq!((link.width, link.height), (96, 96));
        // Prototype-verified @5x bbox for art/orange/link@5x.png.
        let bbox = link.bbox().unwrap();
        assert_eq!(
            bbox,
            AlphaBoundingBox {
                min_x: 5,
                min_y: 5,
                max_x: 111,
                max_y: 110
            }
        );
        assert!((link.optical.fraction_x - 0.1375).abs() < 1e-4);
        assert!((link.optical.fraction_y - 0.140625).abs() < 1e-4);
        // Link keeps its smaller relative scale because the canvas stays 160.
        let arrow_bbox = arrow.bbox().unwrap();
        assert!(
            link.bbox().unwrap().width() < arrow_bbox.width(),
            "link bbox should stay smaller than arrow bbox"
        );
        assert_eq!(link.width, arrow.width);
        let (dx, dy) = link.optical.translate_px(67.0, 67.0);
        assert!((dx - 9.2125).abs() < 0.01);
        assert!((dy - 9.4219).abs() < 0.01);
    }

    #[test]
    fn all_six_preview_states_decode_small_without_keeping_full_images() {
        let theme = orange();
        for state in PREVIEW_STATES {
            let preview = load_theme_preview(&theme, state, 64).unwrap();
            assert!(preview.width <= 64 && preview.height <= 64, "{state}");
            assert_eq!(preview.pixels.len(), (preview.width * preview.height * 4) as usize);
            assert!(preview.bbox().is_some(), "{state}");
            assert_eq!(preview.source_width, if state == "wait" { 64 } else { 160 });
        }
        assert!(load_theme_preview(&theme, "bogus", 64).is_err());
    }

    #[test]
    fn builtin_wait_animation_has_24_frames_at_52ms() {
        for theme in Theme::builtin_themes().unwrap() {
            let animation = load_theme_wait_animation(&theme, 96).unwrap().unwrap();
            assert_eq!(animation.frames.len(), 24, "{}", theme.id);
            assert!((animation.frame_duration - 0.052).abs() < 1e-9, "{}", theme.id);
            assert_eq!(animation.frame_step_ms(), 52, "{}", theme.id);
            assert_eq!(animation.timer_interval_ms(), 52, "{}", theme.id);
            let first = animation.frames[0].optical;
            assert!(animation.frames.iter().all(|frame| frame.optical == first));
        }
    }

    #[test]
    fn wait_animation_frame_index_loops_every_52_ms() {
        let theme = orange();
        let animation = load_theme_wait_animation(&theme, 32).unwrap().unwrap();
        let step = animation.frame_step_ms();
        assert_eq!(step, 52);
        assert_eq!(animation.frame_index(0), 0);
        assert_eq!(animation.frame_index(step - 1), 0);
        assert_eq!(animation.frame_index(step), 1);
        assert_eq!(animation.frame_index(step * 23), 23);
        assert_eq!(animation.frame_index(step * 24), 0);
        assert_eq!(animation.frame_index(step * 24 - 1), 23);
        assert_eq!(animation.frame_at(step * 24 + 51).source_width, animation.frames[0].source_width);
        assert_eq!(animation.frame_index(step * 24 + 52), 1);
    }
}
