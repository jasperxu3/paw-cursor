//! Cross-platform composition for the Windows tray icon: the embedded colorful
//! orange paw (`art/orange/arrow@10x.png`) optically centered in a square, and
//! its desaturated ~60% opacity "system mouse restored" variant.

use paw_cursor_core::{decode_png, resize_premultiplied, Result, RgbaImage};

pub static ORANGE_PAW_ARROW_PNG: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/orange_paw_arrow_10x.png"));

/// Visible margin (in icon pixels) kept around the paw bounding box.
pub const TRAY_ICON_MARGIN: u32 = 1;
/// Opacity multiplier for the restored-to-system state.
pub const RESTORED_OPACITY: f32 = 0.60;

/// Map `GetSystemMetrics(SM_CXSMICON)` to the icon edge length we render.
/// Common shell values are 16/20/24/32 at 100%–200% DPI.
pub fn tray_icon_size_for_metric(sm_cxsmicon: i32) -> u32 {
    sm_cxsmicon.clamp(16, 64) as u32
}

fn alpha_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width;
    let mut min_y = image.height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..image.height {
        for x in 0..image.width {
            let alpha = image.pixel(x, y)[3];
            if alpha > 0 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    found.then_some((min_x, min_y, max_x, max_y))
}

fn crop(image: &RgbaImage, min_x: u32, min_y: u32, w: u32, h: u32) -> Result<RgbaImage> {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&image.pixel(min_x + x, min_y + y));
        }
    }
    RgbaImage::new(w, h, pixels)
}

/// Compose the tray icon at `size × size` RGBA.
///
/// `active = true`: colorful orange paw.
/// `active = false`: same paw desaturated to gray (luma preserved) at ~60%
/// opacity, readable on both light and dark taskbars.
pub fn render_tray_image(active: bool, size: u32) -> Result<RgbaImage> {
    let size = size.max(1);
    let source = decode_png(ORANGE_PAW_ARROW_PNG)?;
    let Some((min_x, min_y, max_x, max_y)) = alpha_bounds(&source) else {
        return Err("embedded orange paw has no visible pixels".into());
    };
    let bbox_w = max_x - min_x + 1;
    let bbox_h = max_y - min_y + 1;
    let cropped = crop(&source, min_x, min_y, bbox_w, bbox_h)?;

    let margin = if size >= TRAY_ICON_MARGIN * 2 + 2 {
        TRAY_ICON_MARGIN
    } else {
        0
    };
    let available = (size - margin * 2).max(1);
    let max_dim = bbox_w.max(bbox_h) as f64;
    let scale = available as f64 / max_dim;
    let dest_w = ((bbox_w as f64 * scale).round() as u32).clamp(1, available);
    let dest_h = ((bbox_h as f64 * scale).round() as u32).clamp(1, available);
    let resized = resize_premultiplied(&cropped, dest_w, dest_h)?;

    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let offset_x = (size - dest_w) / 2;
    let offset_y = (size - dest_h) / 2;
    for y in 0..dest_h {
        for x in 0..dest_w {
            let src_idx = ((y * dest_w + x) * 4) as usize;
            let dst_idx = (((offset_y + y) * size + (offset_x + x)) * 4) as usize;
            let r = resized[src_idx];
            let g = resized[src_idx + 1];
            let b = resized[src_idx + 2];
            let a = resized[src_idx + 3];
            if active {
                pixels[dst_idx..dst_idx + 4].copy_from_slice(&[r, g, b, a]);
            } else {
                let luma = (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let gray = [luma, luma, luma];
                let alpha = (a as f32 * RESTORED_OPACITY)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                pixels[dst_idx] = gray[0];
                pixels[dst_idx + 1] = gray[1];
                pixels[dst_idx + 2] = gray[2];
                pixels[dst_idx + 3] = alpha;
            }
        }
    }
    RgbaImage::new(size, size, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_shell_icon_sizes_are_kept() {
        assert_eq!(tray_icon_size_for_metric(16), 16);
        assert_eq!(tray_icon_size_for_metric(20), 20);
        assert_eq!(tray_icon_size_for_metric(24), 24);
        assert_eq!(tray_icon_size_for_metric(32), 32);
        assert_eq!(tray_icon_size_for_metric(4), 16);
    }

    #[test]
    fn tray_image_has_exact_size_centered_margin_and_both_states() {
        for size in [16u32, 20, 24, 32] {
            let active = render_tray_image(true, size).expect("active tray image");
            let restored = render_tray_image(false, size).expect("restored tray image");
            assert_eq!(active.width, size);
            assert_eq!(active.height, size);
            assert_eq!(restored.width, size);
            assert_eq!(restored.height, size);

            let active_bounds = alpha_bounds(&active).expect("active pixels");
            assert!(active_bounds.0 >= TRAY_ICON_MARGIN, "size {size}");
            assert!(active_bounds.1 >= TRAY_ICON_MARGIN, "size {size}");
            assert!(active_bounds.2 <= size - 1 - TRAY_ICON_MARGIN, "size {size}");
            assert!(active_bounds.3 <= size - 1 - TRAY_ICON_MARGIN, "size {size}");
            // Centered within one pixel (integer rounding of the offset).
            let left = active_bounds.0;
            let right = size - 1 - active_bounds.2;
            let top = active_bounds.1;
            let bottom = size - 1 - active_bounds.3;
            assert!(left.abs_diff(right) <= 1, "size {size}: {left} vs {right}");
            assert!(top.abs_diff(bottom) <= 1, "size {size}: {top} vs {bottom}");

            assert_ne!(active.pixels, restored.pixels, "states must differ");
            let mut saw_restored_alpha = false;
            for (a, r) in active.pixels.chunks_exact(4).zip(restored.pixels.chunks_exact(4)) {
                if r[3] == 0 {
                    continue;
                }
                assert_eq!(r[0], r[1], "restored pixel must be gray");
                assert_eq!(r[1], r[2], "restored pixel must be gray");
                if a[3] == 255 && r[3] == 153 {
                    saw_restored_alpha = true;
                }
                assert!(r[3] <= 153, "restored alpha {} too opaque", r[3]);
            }
            assert!(saw_restored_alpha, "size {size}: expected ~60% opacity");
            assert!(active.pixels.chunks_exact(4).any(|p| p[3] == 255));
        }
    }
}
