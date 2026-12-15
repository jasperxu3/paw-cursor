use crate::error::{CoreError, Result};
use crate::image::{render_canvas, RgbaImage};
use crate::manifest::HotSpot;
use crate::scale::{hotspot_for_canvas, CursorScale};

pub const DEFAULT_CUR_SIZES: &[u32] = &[32, 48, 64, 96];
pub const CUR_TYPE: u16 = 2;
pub const BITMAPINFOHEADER_SIZE: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurEntryInfo {
    pub canvas: u32,
    pub hot_x: u16,
    pub hot_y: u16,
    pub image_offset: usize,
    pub image_size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurInfo {
    pub entries: Vec<CurEntryInfo>,
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| CoreError::new(format!("truncated u16 at offset {offset}")))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| CoreError::new(format!("truncated u32 at offset {offset}")))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn mask_row_stride(canvas: u32) -> usize {
    (((canvas as usize) + 31) / 32) * 4
}

fn byte_dimension(canvas: u32) -> Result<u8> {
    if canvas == 0 || canvas > 256 {
        return Err(CoreError::new(format!(
            "cursor canvas size {canvas} is outside 1..=256"
        )));
    }
    Ok(if canvas == 256 { 0 } else { canvas as u8 })
}

pub(crate) fn build_dib(rendered: &crate::image::RenderedCanvas) -> Vec<u8> {
    let canvas = rendered.canvas;
    let stride = mask_row_stride(canvas);
    let mut out = Vec::with_capacity(
        BITMAPINFOHEADER_SIZE + (canvas * canvas * 4) as usize + stride * canvas as usize,
    );

    // BITMAPINFOHEADER (40 bytes).
    push_u32(&mut out, BITMAPINFOHEADER_SIZE as u32); // biSize
    push_u32(&mut out, canvas); // biWidth
    push_u32(&mut out, canvas * 2); // biHeight = XOR + AND
    push_u16(&mut out, 1); // biPlanes
    push_u16(&mut out, 32); // biBitCount
    push_u32(&mut out, 0); // biCompression = BI_RGB
    push_u32(&mut out, 0); // biSizeImage
    push_u32(&mut out, 0); // biXPelsPerMeter
    push_u32(&mut out, 0); // biYPelsPerMeter
    push_u32(&mut out, 0); // biClrUsed
    push_u32(&mut out, 0); // biClrImportant
    debug_assert_eq!(out.len(), BITMAPINFOHEADER_SIZE);

    // 32-bit non-premultiplied BGRA, bottom-up.
    for y in (0..canvas).rev() {
        for x in 0..canvas {
            let [r, g, b, a] = rendered.pixel(x, y);
            out.push(b);
            out.push(g);
            out.push(r);
            out.push(a);
        }
    }

    // 1-bpp bottom-up AND mask, 4-byte row aligned, bit=1 where alpha == 0.
    for y in (0..canvas).rev() {
        let row_start = out.len();
        out.resize(row_start + stride, 0);
        for x in 0..canvas {
            let [_, _, _, alpha] = rendered.pixel(x, y);
            if alpha == 0 {
                out[row_start + (x as usize) / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

/// Encode one cursor image per size as a 32-bit BGRA DIB `.cur` file.
pub fn encode_cur_from_rgba(
    source: &RgbaImage,
    hot_spot: HotSpot,
    scale: CursorScale,
    sizes: &[u32],
) -> Result<Vec<u8>> {
    if sizes.is_empty() {
        return Err("cursor must contain at least one size".into());
    }
    if sizes.len() > u16::MAX as usize {
        return Err("too many cursor sizes".into());
    }
    let mut images: Vec<(u32, u16, u16, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &canvas in sizes {
        byte_dimension(canvas)?;
        let rendered = render_canvas(source, scale, canvas)?;
        let hot = hotspot_for_canvas(hot_spot.x, hot_spot.y, canvas, scale);
        let dib = build_dib(&rendered);
        images.push((canvas, hot.0, hot.1, dib));
    }

    let directory_size = 6 + images.len() * 16;
    let mut out = Vec::with_capacity(
        directory_size + images.iter().map(|(_, _, _, dib)| dib.len()).sum::<usize>(),
    );
    push_u16(&mut out, 0); // idReserved
    push_u16(&mut out, CUR_TYPE); // idType = cursor
    push_u16(&mut out, images.len() as u16); // idCount

    let mut offset = directory_size;
    for (canvas, hot_x, hot_y, dib) in &images {
        let dim = byte_dimension(*canvas)?;
        out.push(dim); // bWidth
        out.push(dim); // bHeight
        out.push(0); // bColorCount
        out.push(0); // bReserved
        push_u16(&mut out, *hot_x); // wHotSpotX for CUR
        push_u16(&mut out, *hot_y); // wHotSpotY for CUR
        push_u32(&mut out, dib.len() as u32);
        push_u32(&mut out, offset as u32);
        offset += dib.len();
    }
    debug_assert!(images.iter().all(|(_, _, _, dib)| !dib.is_empty()));
    for (_, _, _, dib) in images {
        out.extend_from_slice(&dib);
    }
    Ok(out)
}

/// Parse and structurally verify a 32-bit BGRA DIB `.cur` file.
pub fn verify_cur(data: &[u8]) -> Result<CurInfo> {
    if data.len() < 6 {
        return Err("CUR is shorter than ICONDIR header".into());
    }
    let reserved = read_u16(data, 0)?;
    let kind = read_u16(data, 2)?;
    let count = read_u16(data, 4)?;
    if reserved != 0 {
        return Err(format!("CUR reserved field is {reserved}, expected 0").into());
    }
    if kind != CUR_TYPE {
        return Err(format!("file type is {kind}, expected 2 (CUR)").into());
    }
    if count == 0 {
        return Err("CUR contains zero images".into());
    }
    let directory_end = 6 + count as usize * 16;
    if data.len() < directory_end {
        return Err("CUR directory is truncated".into());
    }

    let mut entries = Vec::with_capacity(count as usize);
    let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(count as usize);

    for index in 0..count as usize {
        let base = 6 + index * 16;
        let width_byte = data[base] as u32;
        let height_byte = data[base + 1] as u32;
        let canvas_w = if width_byte == 0 { 256 } else { width_byte };
        let canvas_h = if height_byte == 0 { 256 } else { height_byte };
        if canvas_w != canvas_h {
            return Err(format!(
                "CUR entry {index} is not square: {canvas_w}x{canvas_h}"
            ).into());
        }
        let color_count = data[base + 2];
        let entry_reserved = data[base + 3];
        if color_count != 0 || entry_reserved != 0 {
            return Err(format!(
                "CUR entry {index} has non-zero color count/reserved fields"
            ).into());
        }
        let hot_x = read_u16(data, base + 4)?;
        let hot_y = read_u16(data, base + 6)?;
        let image_size = read_u32(data, base + 8)? as usize;
        let image_offset = read_u32(data, base + 12)? as usize;

        if (hot_x as u32) >= canvas_w || (hot_y as u32) >= canvas_w {
            return Err(format!(
                "CUR entry {index} hotspot ({hot_x},{hot_y}) is outside {canvas_w}px canvas"
            ).into());
        }
        if image_offset < directory_end {
            return Err(format!(
                "CUR entry {index} image overlaps the directory"
            ).into());
        }
        let image_end = image_offset
            .checked_add(image_size)
            .ok_or_else(|| CoreError::new("CUR image range overflow"))?;
        if image_end > data.len() {
            return Err(format!(
                "CUR entry {index} image range {image_offset}..{image_end} exceeds file length {}",
                data.len()
            ).into());
        }
        if image_size < BITMAPINFOHEADER_SIZE {
            return Err(format!(
                "CUR entry {index} image is smaller than BITMAPINFOHEADER"
            ).into());
        }
        ranges.push((image_offset, image_end));

        let dib = &data[image_offset..image_end];
        let bi_size = read_u32(dib, 0)?;
        let bi_width = read_u32(dib, 4)? as i32;
        let bi_height = read_u32(dib, 8)? as i32;
        let bi_planes = read_u16(dib, 12)?;
        let bi_bit_count = read_u16(dib, 14)?;
        let bi_compression = read_u32(dib, 16)?;
        if bi_size != BITMAPINFOHEADER_SIZE as u32 {
            return Err(format!(
                "CUR entry {index} BITMAPINFOHEADER biSize is {bi_size}, expected 40"
            ).into());
        }
        if bi_width != canvas_w as i32 || bi_height != (canvas_w * 2) as i32 {
            return Err(format!(
                "CUR entry {index} DIB dimensions {bi_width}x{bi_height} do not match {canvas_w}x{}",
                canvas_w * 2
            ).into());
        }
        if bi_planes != 1 || bi_bit_count != 32 || bi_compression != 0 {
            return Err(format!(
                "CUR entry {index} DIB must be 32-bit BI_RGB (planes={bi_planes}, bpp={bi_bit_count}, compression={bi_compression})"
            ).into());
        }

        let pixel_bytes = (canvas_w as usize) * (canvas_w as usize) * 4;
        let stride = mask_row_stride(canvas_w);
        let mask_bytes = stride * canvas_w as usize;
        let expected_size = BITMAPINFOHEADER_SIZE + pixel_bytes + mask_bytes;
        if image_size != expected_size {
            return Err(format!(
                "CUR entry {index} image size {image_size} does not match expected {expected_size}"
            ).into());
        }
        let pixel_base = BITMAPINFOHEADER_SIZE;
        let mask_base = pixel_base + pixel_bytes;
        for stored_row in 0..canvas_w as usize {
            for x in 0..canvas_w as usize {
                let alpha = dib[pixel_base + (stored_row * canvas_w as usize + x) * 4 + 3];
                let mask_byte = dib[mask_base + stored_row * stride + x / 8];
                let mask_bit = (mask_byte & (0x80 >> (x % 8))) != 0;
                if mask_bit != (alpha == 0) {
                    return Err(format!(
                        "CUR entry {index} AND mask bit mismatch at canvas x={x}, stored row={stored_row}"
                    ).into());
                }
            }
            // Padding bits after the valid width must be zero.
            for x in (canvas_w as usize)..(stride * 8) {
                let mask_byte = dib[mask_base + stored_row * stride + x / 8];
                if (mask_byte & (0x80 >> (x % 8))) != 0 {
                    return Err(format!(
                        "CUR entry {index} AND mask padding bits are non-zero"
                    ).into());
                }
            }
        }

        entries.push(CurEntryInfo {
            canvas: canvas_w,
            hot_x,
            hot_y,
            image_offset,
            image_size,
        });
    }

    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[1].0 < pair[0].1 {
            return Err("CUR image ranges overlap".into());
        }
    }
    let max_end = ranges.iter().map(|(_, end)| *end).max().unwrap_or(directory_end);
    if max_end != data.len() {
        return Err(format!(
            "CUR has {} trailing bytes after last image",
            data.len() - max_end
        ).into());
    }
    Ok(CurInfo { entries })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::test_support::encode_png;
    use crate::image::decode_png;

    fn source_with_transparent_corner() -> RgbaImage {
        // 8x8 opaque blue with a transparent top-left 4x4 quadrant.
        let mut pixels = Vec::with_capacity(8 * 8 * 4);
        for y in 0..8 {
            for x in 0..8 {
                if x < 4 && y < 4 {
                    pixels.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    pixels.extend_from_slice(&[10, 20, 240, 255]);
                }
            }
        }
        RgbaImage::new(8, 8, pixels).unwrap()
    }

    #[test]
    fn encodes_four_size_cur_and_verifies_structure() {
        let source = source_with_transparent_corner();
        let scale = CursorScale::new_clamped(0.75);
        let bytes = encode_cur_from_rgba(
            &source,
            HotSpot { x: 10.0, y: 10.0 },
            scale,
            DEFAULT_CUR_SIZES,
        )
        .unwrap();
        let info = verify_cur(&bytes).unwrap();
        assert_eq!(info.entries.len(), 4);
        let canvases: Vec<u32> = info.entries.iter().map(|e| e.canvas).collect();
        assert_eq!(canvases, vec![32, 48, 64, 96]);
        for entry in &info.entries {
            // W = canvas * 0.75; hotspot = round(10/32 * W) clamped to W-1.
            let w = ((entry.canvas as f64) * 0.75).round() as u32;
            let expected_hot = ((10.0 / 32.0) * w as f64).round().min((w - 1) as f64) as u16;
            assert_eq!(entry.hot_x, expected_hot, "canvas {}", entry.canvas);
            assert_eq!(entry.hot_y, expected_hot, "canvas {}", entry.canvas);
        }

        // Check raw DIB header fields on the first image.
        let first = &info.entries[0];
        let dib = &bytes[first.image_offset..first.image_offset + first.image_size];
        assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
        assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()), 32);
        assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()), 64);
        assert_eq!(u16::from_le_bytes(dib[12..14].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 32);
        assert_eq!(u32::from_le_bytes(dib[16..20].try_into().unwrap()), 0);

        // AND mask uses 4-byte aligned rows (32px -> 4 bytes/row).
        let mask_start = 40 + 32 * 32 * 4;
        assert_eq!(first.image_size, 40 + 32 * 32 * 4 + 32 * 4);
        // Bottom-up: stored row 31 is the top image row y=0. At 0.75 scale the
        // 32px canvas holds 24px of content: x=0..11 comes from the transparent
        // quadrant, x=12..23 is opaque, and the x=24..31 remainder is
        // transparent canvas, so its mask bits are also 1.
        let top_row_offset = mask_start + 31 * 4;
        assert_eq!(
            &dib[top_row_offset..top_row_offset + 4],
            &[0xFF, 0xF0, 0, 0xFF]
        );
        // Stored row 0 is image bottom row y=31, which is outside the 24px
        // content and therefore transparent -> all four mask bytes set.
        assert_eq!(
            &dib[mask_start..mask_start + 4],
            &[0xFF, 0xFF, 0xFF, 0xFF]
        );
    }

    #[test]
    fn verifies_bgra_pixel_order_and_transparency() {
        let source = source_with_transparent_corner();
        let bytes = encode_cur_from_rgba(
            &source,
            HotSpot { x: 0.0, y: 0.0 },
            CursorScale::default(),
            &[32],
        )
        .unwrap();
        let info = verify_cur(&bytes).unwrap();
        let entry = &info.entries[0];
        let dib = &bytes[entry.image_offset..entry.image_offset + entry.image_size];
        // Top-left source quadrant is transparent: bottom-up row for y=0 is
        // stored row 31 (last row before mask).
        let top_left_pixel = 40 + (31 * 32) * 4;
        assert_eq!(&dib[top_left_pixel..top_left_pixel + 4], &[0, 0, 0, 0]);
        // Opaque pixel has non-premultiplied BGRA = B=240, G=20, R=10, A=255.
        let top_right_pixel = 40 + (31 * 32 + 31) * 4;
        assert_eq!(
            &dib[top_right_pixel..top_right_pixel + 4],
            &[240, 20, 10, 255]
        );
    }

    #[test]
    fn verify_cur_rejects_malformed_files() {
        let source = source_with_transparent_corner();
        let bytes = encode_cur_from_rgba(
            &source,
            HotSpot { x: 4.0, y: 4.0 },
            CursorScale::default(),
            &[32, 48],
        )
        .unwrap();
        assert!(verify_cur(&bytes).is_ok());

        let mut bad_magic = bytes.clone();
        bad_magic[2] = 1;
        assert!(verify_cur(&bad_magic).is_err());

        let mut bad_count = bytes.clone();
        bad_count[4..6].copy_from_slice(&0u16.to_le_bytes());
        assert!(verify_cur(&bad_count).is_err());

        let info = verify_cur(&bytes).unwrap();
        let first = &info.entries[0];

        let mut bad_hotspot = bytes.clone();
        let hotspot_x = first.image_offset; // just locate directory entry 0
        let dir_hot = 6 + 4;
        bad_hotspot[dir_hot..dir_hot + 2].copy_from_slice(&99u16.to_le_bytes());
        let _ = hotspot_x;
        assert!(verify_cur(&bad_hotspot).is_err());

        let mut bad_mask = bytes.clone();
        // Flip the top-left transparent bit in the AND mask.
        let mask_start = first.image_offset + 40 + 32 * 32 * 4;
        bad_mask[mask_start + 31 * 4] = 0;
        assert!(verify_cur(&bad_mask).is_err());

        let mut bad_dib = bytes.clone();
        bad_dib[first.image_offset + 14..first.image_offset + 16]
            .copy_from_slice(&24u16.to_le_bytes());
        assert!(verify_cur(&bad_dib).is_err());

        let mut truncated = bytes.clone();
        truncated.pop();
        assert!(verify_cur(&truncated).is_err());

        // Decoding a generated multi-size CUR texture round trips through PNG
        // helper as an extra sanity check that the test fixtures are valid.
        let png = encode_png(8, 8, &source.pixels);
        assert!(decode_png(&png).is_ok());
    }
}
