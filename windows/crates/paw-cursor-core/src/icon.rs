//! RT_ICON DIB and multi-size `.ico` encoding reused by the app's build script
//! and by runtime GDI+ tray icons. Uses the same 32-bit non-premultiplied BGRA
//! DIB + 1-bpp AND mask as the cursor encoder.

use crate::cur::build_dib;
use crate::error::{CoreError, Result};
use crate::image::{resize_premultiplied, RgbaImage, RenderedCanvas};

pub fn encode_icon_dib(image: &RgbaImage) -> Result<Vec<u8>> {
    if image.width != image.height {
        return Err(CoreError::new(format!(
            "icon image must be square, got {}x{}",
            image.width, image.height
        )));
    }
    let rendered = RenderedCanvas {
        canvas: image.width,
        content_size: image.width,
        pixels: image.pixels.clone(),
    };
    Ok(build_dib(&rendered))
}

/// Standard Windows `.ico` with type=1 entries. Accepts any source image; each
/// target size is downsampled in premultiplied space.
pub fn encode_ico_from_rgba(image: &RgbaImage, sizes: &[u32]) -> Result<Vec<u8>> {
    if sizes.is_empty() {
        return Err(CoreError::new("ICO requires at least one size"));
    }
    let mut dibs = Vec::with_capacity(sizes.len());
    for &size in sizes {
        if size == 0 || size > 256 {
            return Err(CoreError::new(format!("ICO size {size} out of range 1..=256")));
        }
        let pixels = if image.width == size && image.height == size {
            image.pixels.clone()
        } else {
            resize_premultiplied(image, size, size)?
        };
        let resized = RgbaImage::new(size, size, pixels)?;
        let rendered = RenderedCanvas {
            canvas: size,
            content_size: size,
            pixels: resized.pixels,
        };
        dibs.push((size, build_dib(&rendered)));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type ICO
    out.extend_from_slice(&(dibs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * dibs.len();
    for (size, dib) in &dibs {
        let byte_size = if *size == 256 { 0u8 } else { *size as u8 };
        out.push(byte_size);
        out.push(byte_size);
        out.push(0); // palette count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bit count
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += dib.len();
    }
    for (_, dib) in dibs {
        out.extend_from_slice(&dib);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(size: u32, rgba: [u8; 4]) -> RgbaImage {
        let pixels = rgba
            .iter()
            .copied()
            .cycle()
            .take((size * size * 4) as usize)
            .collect();
        RgbaImage::new(size, size, pixels).unwrap()
    }

    #[test]
    fn ico_contains_all_requested_sizes_and_dib_headers() {
        let image = solid(64, [254, 168, 70, 255]);
        let sizes = [16u32, 24, 32, 48, 64, 128, 256];
        let bytes = encode_ico_from_rgba(&image, &sizes).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 0);
        assert_eq!(u16::from_le_bytes([bytes[2], bytes[3]]), 1);
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 7);
        for (index, size) in sizes.iter().enumerate() {
            let entry = 6 + index * 16;
            let width = bytes[entry] as u32;
            let expected = if *size == 256 { 0 } else { *size };
            assert_eq!(width, expected);
            assert_eq!(bytes[entry + 1], expected as u8);
            let len = u32::from_le_bytes(bytes[entry + 8..entry + 12].try_into().unwrap());
            let offset = u32::from_le_bytes(bytes[entry + 12..entry + 16].try_into().unwrap());
            let dib = &bytes[offset as usize..(offset + len) as usize];
            assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
            assert_eq!(u32::from_le_bytes(dib[4..8].try_into().unwrap()), *size);
            assert_eq!(u32::from_le_bytes(dib[8..12].try_into().unwrap()), size * 2);
            assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 32);
        }
    }

    #[test]
    fn icon_dib_encodes_bgra_bottom_up_with_and_mask() {
        // Top-left opaque red, rest transparent; 2x2.
        let pixels = vec![
            255, 0, 0, 255, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let image = RgbaImage::new(2, 2, pixels).unwrap();
        let dib = encode_icon_dib(&image).unwrap();
        assert_eq!(dib.len(), 40 + 2 * 2 * 4 + 4 * 2);
        // First BGRA pixel in bottom-up order is transparent (bottom row).
        assert_eq!(&dib[40..44], &[0, 0, 0, 0]);
        // Last pixel is top-left red written as B,G,R,A.
        assert_eq!(&dib[40 + 8..40 + 12], &[0, 0, 255, 255]);
        // AND mask bottom-up: top row has transparent pixel -> bit 1.
        let mask = &dib[40 + 16..];
        assert_eq!(mask[0..4], [0xC0, 0, 0, 0]);
        let top_bits = u32::from_le_bytes(mask[4..8].try_into().unwrap());
        assert_eq!(top_bits, 0x40);
    }
}
