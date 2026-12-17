use std::fs;

fn rounded_rect_sdf(x: f64, y: f64, cx: f64, cy: f64, half: f64, radius: f64) -> f64 {
    let qx = (x - cx).abs() - (half - radius);
    let qy = (y - cy).abs() - (half - radius);
    let outside = ((qx.max(0.0)).powi(2) + (qy.max(0.0)).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

#[test]
fn app_icon_256px_has_pure_white_squircle_edge_ring() {
    let ico = fs::read(concat!(env!("OUT_DIR"), "/paw-cursor.ico")).expect("read generated ico");
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut dib = None;
    for index in 0..count {
        let entry = 6 + index * 16;
        let width = ico[entry];
        let height = ico[entry + 1];
        if width == 0 && height == 0 {
            let len = u32::from_le_bytes(ico[entry + 8..entry + 12].try_into().unwrap()) as usize;
            let offset =
                u32::from_le_bytes(ico[entry + 12..entry + 16].try_into().unwrap()) as usize;
            dib = Some(&ico[offset..offset + len]);
            break;
        }
    }
    let dib = dib.expect("256px entry present");
    let header = u32::from_le_bytes(dib[0..4].try_into().unwrap());
    assert_eq!(header, 40);
    let bitmap_width = u32::from_le_bytes(dib[4..8].try_into().unwrap());
    let bitmap_height = u32::from_le_bytes(dib[8..12].try_into().unwrap()) / 2;
    assert_eq!(bitmap_width, 256);
    assert_eq!(bitmap_height, 256);

    let pixels = &dib[40..40 + 256 * 256 * 4];
    let mut ring_pixels = 0usize;
    for py in 0..256u32 {
        for px in 0..256u32 {
            let x64 = (px as f64 + 0.5) / 256.0 * 64.0;
            let y64 = (py as f64 + 0.5) / 256.0 * 64.0;
            let sdf = rounded_rect_sdf(x64, y64, 32.0, 32.0, 29.0, 12.5);
            // Inner edge band of the squircle, outside the central paw area.
            let in_paw_box = (9.0..=55.0).contains(&x64) && (9.0..=55.0).contains(&y64);
            if sdf > 0.0 || sdf <= -1.5 || in_paw_box {
                continue;
            }
            // DIB rows are bottom-up BGRA.
            let row = 255 - py;
            let offset = ((row * 256 + px) * 4) as usize;
            let b = pixels[offset];
            let g = pixels[offset + 1];
            let r = pixels[offset + 2];
            assert_eq!(
                (r, g, b),
                (255, 255, 255),
                "non-white squircle edge pixel at ({px}, {py})"
            );
            ring_pixels += 1;
        }
    }
    assert!(ring_pixels > 0, "expected to inspect the edge ring");
}
