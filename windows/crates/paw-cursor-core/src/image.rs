use crate::error::{CoreError, Result};
use crate::scale::{effective_content_size, CursorScale};
use std::io::Cursor;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Non-premultiplied RGBA8, row-major from top-left.
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(CoreError::new(format!(
                "image has non-positive dimensions {width}x{height}"
            )));
        }
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(CoreError::new(format!(
                "image buffer has {} bytes, expected {expected} for {width}x{height}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedCanvas {
    pub canvas: u32,
    pub content_size: u32,
    /// Non-premultiplied RGBA8 canvas x canvas, content anchored at (0, 0).
    pub pixels: Vec<u8>,
}

impl RenderedCanvas {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = (y as usize * self.canvas as usize + x as usize) * 4;
        [
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ]
    }
}

pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer)?;
    let width = info.width;
    let height = info.height;
    if width == 0 || height == 0 {
        return Err(CoreError::new(format!(
            "PNG has non-positive dimensions {width}x{height}"
        )));
    }
    let data = &buffer[..info.buffer_size()];
    let pixel_count = width as usize * height as usize;
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    match info.color_type {
        png::ColorType::Rgba => {
            if data.len() != pixel_count * 4 {
                return Err("RGBA PNG payload has unexpected length".into());
            }
            rgba.extend_from_slice(data);
        }
        png::ColorType::Rgb => {
            if data.len() != pixel_count * 3 {
                return Err("RGB PNG payload has unexpected length".into());
            }
            for chunk in data.chunks_exact(3) {
                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            if data.len() != pixel_count {
                return Err("Grayscale PNG payload has unexpected length".into());
            }
            for &v in data {
                rgba.extend_from_slice(&[v, v, v, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            if data.len() != pixel_count * 2 {
                return Err("GrayscaleAlpha PNG payload has unexpected length".into());
            }
            for chunk in data.chunks_exact(2) {
                rgba.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
        }
        other => {
            return Err(CoreError::new(format!(
                "unsupported PNG color type after expansion: {other:?}"
            )))
        }
    }
    RgbaImage::new(width, height, rgba)
}

fn axis_weights(src_len: u32, dst_len: u32) -> Vec<Vec<(usize, f64)>> {
    let mut result = Vec::with_capacity(dst_len as usize);
    let src_len_f = src_len as f64;
    let dst_len_f = dst_len as f64;
    for i in 0..dst_len {
        let start = i as f64 * src_len_f / dst_len_f;
        let end = (i + 1) as f64 * src_len_f / dst_len_f;
        let denom = end - start;
        let mut weights = Vec::new();
        let mut sx = start.floor() as i64;
        while (sx as f64) < end {
            let s0 = sx as f64;
            let s1 = s0 + 1.0;
            let overlap = end.min(s1) - start.max(s0);
            if overlap > 0.0 && sx >= 0 && (sx as u32) < src_len {
                weights.push((sx as usize, overlap / denom));
            }
            sx += 1;
        }
        if weights.is_empty() {
            let clamped = (start.round() as i64).clamp(0, (src_len - 1) as i64) as usize;
            weights.push((clamped, 1.0));
        }
        result.push(weights);
    }
    result
}

/// High-quality separable area-average / bilinear resize performed in
/// premultiplied-alpha space, then converted back to non-premultiplied RGBA.
pub fn resize_premultiplied(src: &RgbaImage, target_w: u32, target_h: u32) -> Result<Vec<u8>> {
    if target_w == 0 || target_h == 0 {
        return Err("resize target must be positive".into());
    }
    let sw = src.width as usize;
    let sh = src.height as usize;
    let dw = target_w as usize;
    let dh = target_h as usize;

    let x_weights = axis_weights(src.width, target_w);
    let y_weights = axis_weights(src.height, target_h);

    // Horizontal pass: sh x dw, channels are premultiplied [r, g, b, a] in 0..=1.
    let mut horizontal = vec![[0.0f64; 4]; sh * dw];
    for sy in 0..sh {
        for dx in 0..dw {
            let mut acc = [0.0f64; 4];
            for &(sx, weight) in &x_weights[dx] {
                let idx = (sy * sw + sx) * 4;
                let r = src.pixels[idx] as f64 / 255.0;
                let g = src.pixels[idx + 1] as f64 / 255.0;
                let b = src.pixels[idx + 2] as f64 / 255.0;
                let a = src.pixels[idx + 3] as f64 / 255.0;
                acc[0] += r * a * weight;
                acc[1] += g * a * weight;
                acc[2] += b * a * weight;
                acc[3] += a * weight;
            }
            horizontal[sy * dw + dx] = acc;
        }
    }

    // Vertical pass and unpremultiply.
    let mut out = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        for dx in 0..dw {
            let mut acc = [0.0f64; 4];
            for &(sy, weight) in &y_weights[dy] {
                let px = horizontal[sy * dw + dx];
                for c in 0..4 {
                    acc[c] += px[c] * weight;
                }
            }
            let alpha = acc[3].clamp(0.0, 1.0);
            let out_idx = (dy * dw + dx) * 4;
            if alpha <= 1e-9 {
                out[out_idx..out_idx + 4].fill(0);
            } else {
                let r = (acc[0] / acc[3]).clamp(0.0, 1.0);
                let g = (acc[1] / acc[3]).clamp(0.0, 1.0);
                let b = (acc[2] / acc[3]).clamp(0.0, 1.0);
                out[out_idx] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
                out[out_idx + 1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
                out[out_idx + 2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
                out[out_idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Ok(out)
}

/// Render the source image to `W x W` and place it at `(0, 0)` of a transparent
/// `canvas x canvas` canvas.
pub fn render_canvas(src: &RgbaImage, scale: CursorScale, canvas: u32) -> Result<RenderedCanvas> {
    if canvas == 0 {
        return Err("canvas must be positive".into());
    }
    let content_size = effective_content_size(canvas, scale);
    let content = resize_premultiplied(src, content_size, content_size)?;
    let mut pixels = vec![0u8; canvas as usize * canvas as usize * 4];
    let canvas_usize = canvas as usize;
    let content_usize = content_size as usize;
    for y in 0..content_usize {
        let src_start = y * content_usize * 4;
        let dst_start = y * canvas_usize * 4;
        pixels[dst_start..dst_start + content_usize * 4]
            .copy_from_slice(&content[src_start..src_start + content_usize * 4]);
    }
    Ok(RenderedCanvas {
        canvas,
        content_size,
        pixels,
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::io::Cursor;

    pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(Cursor::new(&mut out), width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::encode_png;
    use super::*;

    fn solid_image(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            pixels.extend_from_slice(&rgba);
        }
        RgbaImage::new(width, height, pixels).unwrap()
    }

    #[test]
    fn decodes_rgba_png_and_rejects_garbage() {
        let source = solid_image(2, 2, [10, 20, 30, 40]);
        let png = encode_png(2, 2, &source.pixels);
        let decoded = decode_png(&png).unwrap();
        assert_eq!(decoded, source);
        assert!(decode_png(b"not a png").is_err());
    }

    #[test]
    fn renders_at_top_left_with_transparent_remainder() {
        let source = solid_image(160, 160, [200, 100, 50, 255]);
        for (scale_value, canvas, expected_w) in [
            (0.5, 32, 16),
            (0.75, 32, 24),
            (1.0, 32, 32),
            (0.75, 96, 72),
        ] {
            let scale = CursorScale::new_clamped(scale_value);
            let rendered = render_canvas(&source, scale, canvas).unwrap();
            assert_eq!(rendered.content_size, expected_w);
            assert_eq!(rendered.canvas, canvas);

            // Content anchored at (0, 0).
            assert_eq!(rendered.pixel(0, 0), [200, 100, 50, 255]);
            assert_eq!(rendered.pixel(expected_w - 1, expected_w - 1), [200, 100, 50, 255]);

            if expected_w < canvas {
                // Right and bottom bands are fully transparent.
                assert_eq!(rendered.pixel(expected_w, 0), [0, 0, 0, 0]);
                assert_eq!(rendered.pixel(0, expected_w), [0, 0, 0, 0]);
                assert_eq!(
                    rendered.pixel(canvas - 1, canvas - 1),
                    [0, 0, 0, 0]
                );
            }
        }
    }

    #[test]
    fn premultiplied_downsampling_has_no_dark_fringe() {
        // Left pixel is opaque red, right pixel is transparent with zero RGB.
        // Naive averaging would produce dark red (128,0,0); premultiplied
        // filtering must un-premultiply back to pure red.
        let pixels = vec![255, 0, 0, 255, 0, 0, 0, 0];
        let source = RgbaImage::new(2, 1, pixels).unwrap();
        let resized = resize_premultiplied(&source, 1, 1).unwrap();
        assert_eq!(resized, vec![255, 0, 0, 128]);

        // Transparent pixels with unrelated RGB must not tint opaque neighbours.
        let pixels = vec![255, 0, 0, 255, 0, 255, 0, 0];
        let source = RgbaImage::new(2, 1, pixels).unwrap();
        let resized = resize_premultiplied(&source, 1, 1).unwrap();
        assert_eq!(resized, vec![255, 0, 0, 128]);
    }

    #[test]
    fn transparent_downscale_stays_zero() {
        let source = solid_image(8, 8, [0, 0, 0, 0]);
        let rendered = render_canvas(&source, CursorScale::default(), 32).unwrap();
        assert!(rendered.pixels.iter().all(|&b| b == 0));
    }
}
