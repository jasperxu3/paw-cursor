//! Stable optical centring for the looping `wait` preview animation.
//!
//! The core loader initially copies frame 1's optical offset onto every frame.
//! Frame 1 is only a small top-left entry tip, so its bounding box pushes the
//! whole loop toward the bottom-right of the preview disc. Recomputing one
//! offset from the union alpha bounding box of all frames keeps the animation
//! centred without retaining any extra buffers.

use paw_cursor_core::{AlphaBoundingBox, OpticalOffset, PreviewImage};

fn frame_bbox(frame: &PreviewImage) -> Option<AlphaBoundingBox> {
    let width = frame.width;
    let height = frame.height;
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if frame.pixels.len() < expected {
        return None;
    }
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..height {
        let row = (y as usize) * (width as usize) * 4;
        for x in 0..width {
            if frame.pixels[row + x as usize * 4 + 3] > 8 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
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

/// Replace every frame's optical offset with a single offset derived from the
/// union `alpha > 8` bounding box across all frames. Temporary scans are local
/// and dropped immediately; no large image data is kept resident.
pub fn apply_union_optical_offset(frames: &mut [PreviewImage]) {
    let mut union: Option<AlphaBoundingBox> = None;
    let mut canvas_width = 0u32;
    let mut canvas_height = 0u32;
    for frame in frames.iter() {
        if frame.width == 0 || frame.height == 0 {
            continue;
        }
        if canvas_width == 0 && canvas_height == 0 {
            canvas_width = frame.width;
            canvas_height = frame.height;
        }
        if frame.width != canvas_width || frame.height != canvas_height {
            continue;
        }
        let Some(bbox) = frame_bbox(frame) else {
            continue;
        };
        union = Some(match union {
            None => bbox,
            Some(current) => AlphaBoundingBox {
                min_x: current.min_x.min(bbox.min_x),
                min_y: current.min_y.min(bbox.min_y),
                max_x: current.max_x.max(bbox.max_x),
                max_y: current.max_y.max(bbox.max_y),
            },
        });
    }
    let offset = match union {
        Some(bbox) if canvas_width > 0 && canvas_height > 0 => {
            let w = canvas_width as f64;
            let h = canvas_height as f64;
            let fx = ((w - bbox.min_x as f64 - bbox.max_x as f64) / (2.0 * w)) as f32;
            let fy = ((h - bbox.min_y as f64 - bbox.max_y as f64) / (2.0 * h)) as f32;
            OpticalOffset {
                fraction_x: fx,
                fraction_y: fy,
                bbox: Some(bbox),
            }
        }
        _ => OpticalOffset::zero(),
    };
    for frame in frames.iter_mut() {
        frame.optical = offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_cursor_core::Theme;

    fn frame(width: u32, height: u32, opaque: (u32, u32, u32, u32)) -> PreviewImage {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        for y in opaque.1..opaque.3 {
            for x in opaque.0..opaque.2 {
                let index = ((y * width + x) * 4) as usize;
                pixels[index] = 255;
                pixels[index + 1] = 120;
                pixels[index + 2] = 40;
                pixels[index + 3] = 255;
            }
        }
        PreviewImage {
            width,
            height,
            pixels,
            optical: OpticalOffset::zero(),
            source_width: width,
            source_height: height,
        }
    }

    #[test]
    fn union_offset_avoids_first_frame_corner_bias() {
        let mut frames = vec![
            frame(100, 100, (0, 0, 10, 10)),
            frame(100, 100, (90, 90, 100, 100)),
        ];
        // Simulate the core loader copying frame 1's large top-left bias.
        let first = OpticalOffset {
            fraction_x: 0.45,
            fraction_y: 0.45,
            bbox: Some(AlphaBoundingBox {
                min_x: 0,
                min_y: 0,
                max_x: 10,
                max_y: 10,
            }),
        };
        for item in &mut frames {
            item.optical = first;
        }
        apply_union_optical_offset(&mut frames);
        let union = frames[0].optical;
        assert!(frames.iter().all(|f| f.optical == union));
        assert!(union.fraction_x.abs() < 1e-4, "fx={}", union.fraction_x);
        assert!(union.fraction_y.abs() < 1e-4, "fy={}", union.fraction_y);
        assert!(first.fraction_x.abs() > 0.4);
        let bbox = union.bbox.unwrap();
        assert_eq!((bbox.min_x, bbox.min_y, bbox.max_x, bbox.max_y), (0, 0, 100, 100));
    }

    #[test]
    fn builtin_wait_animation_uses_one_near_zero_union_offset() {
        let theme = Theme::builtin_themes()
            .unwrap()
            .into_iter()
            .find(|theme| theme.id == "orange")
            .unwrap();
        let mut animation = paw_cursor_core::load_theme_wait_animation(&theme, 128)
            .unwrap()
            .unwrap();
        let first_bias = animation.frames[0].optical;
        apply_union_optical_offset(&mut animation.frames);
        let union = animation.frames[0].optical;
        assert!(animation.frames.iter().all(|f| f.optical == union));
        assert!(
            union.fraction_x.abs() < 0.03,
            "fx={}",
            union.fraction_x
        );
        assert!(
            union.fraction_y.abs() < 0.05,
            "fy={}",
            union.fraction_y
        );
        // The new per-skin 24-frame wait art already spans the union in frame
        // 1, so the shared offset stays equal to frame 1's offset.
        assert_eq!(first_bias, union);
    }
}
