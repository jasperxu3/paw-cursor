use crate::cur::{encode_cur_from_rgba, verify_cur, CurInfo};
use crate::error::{CoreError, Result};
use crate::image::RgbaImage;
use crate::manifest::HotSpot;
use crate::scale::CursorScale;

pub const DEFAULT_ANI_SIZES: &[u32] = &[32, 48, 64];
pub const ANI_HEADER_SIZE: usize = 36;
pub const ANI_FLAG_ICON: u32 = 0x01;

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| CoreError::new(format!("truncated u32 at offset {offset}")))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    push_u32(out, data.len() as u32);
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// Convert a frame duration in seconds to ANI jiffies (1/60 s), minimum 1.
pub fn frame_jiffies(duration_secs: f64) -> u32 {
    if !duration_secs.is_finite() {
        return 1;
    }
    let jiffies = (duration_secs * 60.0).round();
    if !jiffies.is_finite() || jiffies < 1.0 {
        1
    } else if jiffies > u32::MAX as f64 {
        u32::MAX
    } else {
        jiffies as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AniInfo {
    pub frame_count: usize,
    pub rates: Vec<u32>,
    pub default_rate: u32,
    pub frames: Vec<CurInfo>,
}

/// Encode frames into a standard RIFF ACON `.ani` in strict chunk order:
/// `anih` -> `rate` -> `LIST 'fram'` (each frame an `icon` chunk holding a
/// multi-size `.cur`).
pub fn encode_ani_from_frames(
    frames: &[RgbaImage],
    hot_spot: HotSpot,
    scale: CursorScale,
    sizes: &[u32],
    frame_duration_secs: f64,
) -> Result<Vec<u8>> {
    if frames.is_empty() {
        return Err("ANI requires at least one frame".into());
    }
    if frames.len() > u32::MAX as usize {
        return Err("too many ANI frames".into());
    }
    let jiffies = frame_jiffies(frame_duration_secs);
    let frame_count = frames.len() as u32;

    let mut frame_curs = Vec::with_capacity(frames.len());
    for frame in frames {
        frame_curs.push(encode_cur_from_rgba(frame, hot_spot, scale, sizes)?);
    }

    let mut body = Vec::new();

    // anih: 36-byte ANIHEADER, flags 0x01 (AF_ICON raw cursor frames).
    let mut anih = Vec::with_capacity(ANI_HEADER_SIZE);
    push_u32(&mut anih, ANI_HEADER_SIZE as u32); // cbSize
    push_u32(&mut anih, frame_count); // cFrames
    push_u32(&mut anih, frame_count); // cSteps
    push_u32(&mut anih, 0); // cx
    push_u32(&mut anih, 0); // cy
    push_u32(&mut anih, 0); // cBitCount
    push_u32(&mut anih, 0); // cPlanes
    push_u32(&mut anih, jiffies); // iDispRate (default)
    push_u32(&mut anih, ANI_FLAG_ICON); // fl
    debug_assert_eq!(anih.len(), ANI_HEADER_SIZE);
    push_chunk(&mut body, b"anih", &anih);

    // rate: one u32 jiffies per frame.
    let mut rate = Vec::with_capacity(frames.len() * 4);
    for _ in frames {
        push_u32(&mut rate, jiffies);
    }
    push_chunk(&mut body, b"rate", &rate);

    // LIST 'fram' with one 'icon' chunk per frame.
    let mut list_data = Vec::new();
    list_data.extend_from_slice(b"fram");
    for cur in &frame_curs {
        push_chunk(&mut list_data, b"icon", cur);
    }
    push_chunk(&mut body, b"LIST", &list_data);

    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"RIFF");
    push_u32(&mut out, (4 + body.len()) as u32);
    out.extend_from_slice(b"ACON");
    out.extend_from_slice(&body);
    Ok(out)
}

fn parse_chunks(data: &[u8], start: usize, end: usize) -> Result<Vec<([u8; 4], usize, usize)>> {
    let mut chunks = Vec::new();
    let mut offset = start;
    while offset < end {
        if offset + 8 > end {
            return Err("truncated RIFF chunk header".into());
        }
        let mut id = [0u8; 4];
        id.copy_from_slice(&data[offset..offset + 4]);
        let size = read_u32(data, offset + 4)? as usize;
        let data_start = offset + 8;
        let data_end = data_start
            .checked_add(size)
            .ok_or_else(|| CoreError::new("RIFF chunk size overflow"))?;
        if data_end > end {
            return Err(format!(
                "RIFF chunk {:?} data exceeds container bounds",
                String::from_utf8_lossy(&id)
            ).into());
        }
        let padded_end = data_end + (size % 2);
        if padded_end > end {
            return Err("RIFF chunk padding byte is missing".into());
        }
        if size % 2 == 1 && data[data_end] != 0 {
            return Err("RIFF chunk padding byte is non-zero".into());
        }
        chunks.push((id, data_start, size));
        offset = padded_end;
    }
    if offset != end {
        return Err("RIFF chunk list does not align with container end".into());
    }
    Ok(chunks)
}

/// Parse and structurally verify a RIFF ACON `.ani`: chunk order, header,
/// rates, icon chunks and every embedded `.cur` frame.
pub fn verify_ani(data: &[u8]) -> Result<AniInfo> {
    if data.len() < 12 {
        return Err("ANI is shorter than RIFF header".into());
    }
    if &data[0..4] != b"RIFF" {
        return Err("ANI missing RIFF magic".into());
    }
    let riff_size = read_u32(data, 4)? as usize;
    if riff_size + 8 != data.len() {
        return Err(format!(
            "ANI RIFF size {riff_size} does not match file length {}",
            data.len()
        ).into());
    }
    if &data[8..12] != b"ACON" {
        return Err("ANI form type is not ACON".into());
    }

    let chunks = parse_chunks(data, 12, data.len())?;
    if chunks.len() != 3 {
        return Err(format!(
            "ANI must contain exactly 3 top-level chunks (anih, rate, LIST), found {}",
            chunks.len()
        ).into());
    }
    if chunks[0].0 != *b"anih" || chunks[1].0 != *b"rate" || chunks[2].0 != *b"LIST" {
        return Err("ANI chunk order must be anih -> rate -> LIST 'fram'".into());
    }

    // anih
    let (_, anih_start, anih_size) = chunks[0];
    if anih_size != ANI_HEADER_SIZE {
        return Err(format!(
            "ANI anih chunk is {anih_size} bytes, expected 36"
        ).into());
    }
    let anih = &data[anih_start..anih_start + anih_size];
    let cb_size = read_u32(anih, 0)?;
    let c_frames = read_u32(anih, 4)?;
    let c_steps = read_u32(anih, 8)?;
    let cx = read_u32(anih, 12)?;
    let cy = read_u32(anih, 16)?;
    let c_bit_count = read_u32(anih, 20)?;
    let c_planes = read_u32(anih, 24)?;
    let default_rate = read_u32(anih, 28)?;
    let flags = read_u32(anih, 32)?;
    if cb_size != ANI_HEADER_SIZE as u32 {
        return Err(format!("ANI anih cbSize is {cb_size}, expected 36").into());
    }
    if c_frames == 0 {
        return Err("ANI anih declares zero frames".into());
    }
    if c_frames != c_steps {
        return Err(format!(
            "ANI anih cFrames ({c_frames}) != cSteps ({c_steps})"
        ).into());
    }
    if cx != 0 || cy != 0 {
        return Err(format!("ANI anih cx/cy must be 0, found {cx}/{cy}").into());
    }
    if c_bit_count != 0 || c_planes != 0 {
        return Err("ANI anih bit count/planes must be 0 for AF_ICON".into());
    }
    if flags != ANI_FLAG_ICON {
        return Err(format!(
            "ANI anih flags are 0x{flags:x}, expected 0x01 (AF_ICON)"
        ).into());
    }
    if default_rate == 0 {
        return Err("ANI anih default rate must be >= 1 jiffy".into());
    }

    // rate
    let (_, rate_start, rate_size) = chunks[1];
    if rate_size != c_frames as usize * 4 {
        return Err(format!(
            "ANI rate chunk is {rate_size} bytes, expected {}",
            c_frames as usize * 4
        ).into());
    }
    let mut rates = Vec::with_capacity(c_frames as usize);
    for index in 0..c_frames as usize {
        let rate = read_u32(data, rate_start + index * 4)?;
        if rate == 0 {
            return Err(format!("ANI rate entry {index} is 0").into());
        }
        rates.push(rate);
    }
    if rates[0] != default_rate {
        return Err(format!(
            "ANI anih iDispRate ({default_rate}) does not match first frame rate ({})",
            rates[0]
        ).into());
    }

    // LIST 'fram'
    let (_, list_start, list_size) = chunks[2];
    let list = &data[list_start..list_start + list_size];
    if list.len() < 4 || &list[0..4] != b"fram" {
        return Err("ANI LIST chunk is not of type 'fram'".into());
    }
    let icon_chunks = parse_chunks(list, 4, list.len())?;
    if icon_chunks.len() != c_frames as usize {
        return Err(format!(
            "ANI LIST 'fram' has {} icon chunks, anih declares {c_frames} frames",
            icon_chunks.len()
        ).into());
    }
    let mut frames = Vec::with_capacity(icon_chunks.len());
    let mut expected_canvases: Option<Vec<u32>> = None;
    for (index, (id, start, size)) in icon_chunks.into_iter().enumerate() {
        if id != *b"icon" {
            return Err(format!(
                "ANI frame {index} chunk is not 'icon' (found {:?})",
                String::from_utf8_lossy(&id)
            ).into());
        }
        if size == 0 {
            return Err(format!("ANI frame {index} icon chunk is empty").into());
        }
        let cur = verify_cur(&list[start..start + size])
            .map_err(|err| CoreError::new(format!("ANI frame {index} CUR invalid: {err}")))?;
        let canvases: Vec<u32> = cur.entries.iter().map(|e| e.canvas).collect();
        match &expected_canvases {
            Some(expected) if *expected != canvases => {
                return Err(format!(
                    "ANI frame {index} sizes {canvases:?} differ from frame 0 sizes {expected:?}"
                ).into())
            }
            None => expected_canvases = Some(canvases),
            _ => {}
        }
        frames.push(cur);
    }

    Ok(AniInfo {
        frame_count: c_frames as usize,
        rates,
        default_rate,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cur::DEFAULT_CUR_SIZES;
    use crate::image::test_support::encode_png;
    use crate::image::decode_png;

    fn test_frame(seed: u8) -> RgbaImage {
        let mut pixels = Vec::with_capacity(8 * 8 * 4);
        for y in 0..8 {
            for x in 0..8 {
                if (x + y) % 3 == 0 {
                    pixels.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    pixels.extend_from_slice(&[seed, (x * 30) as u8, (y * 30) as u8, 255]);
                }
            }
        }
        RgbaImage::new(8, 8, pixels).unwrap()
    }

    #[test]
    fn jiffies_formula_matches_duration() {
        assert_eq!(frame_jiffies(0.05), 3);
        assert_eq!(frame_jiffies(0.0), 1);
        assert_eq!(frame_jiffies(-1.0), 1);
        assert_eq!(frame_jiffies(f64::NAN), 1);
        assert_eq!(frame_jiffies(f64::INFINITY), 1);
        assert_eq!(frame_jiffies(0.5), 30);
        assert_eq!(frame_jiffies(0.001), 1);
    }

    #[test]
    fn encodes_24_frame_three_size_ani_and_verifies_chunks() {
        let frames: Vec<RgbaImage> = (1..=24).map(|i| test_frame(i as u8)).collect();
        let bytes = encode_ani_from_frames(
            &frames,
            HotSpot { x: 16.0, y: 16.0 },
            CursorScale::default(),
            DEFAULT_ANI_SIZES,
            0.05,
        )
        .unwrap();

        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"ACON");
        let riff_size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff_size + 8, bytes.len());

        // Strict chunk order: anih (36 bytes) -> rate -> LIST 'fram'.
        assert_eq!(&bytes[12..16], b"anih");
        assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 36);
        let anih = &bytes[20..56];
        assert_eq!(u32::from_le_bytes(anih[0..4].try_into().unwrap()), 36);
        assert_eq!(u32::from_le_bytes(anih[4..8].try_into().unwrap()), 24);
        assert_eq!(u32::from_le_bytes(anih[8..12].try_into().unwrap()), 24);
        assert_eq!(u32::from_le_bytes(anih[12..16].try_into().unwrap()), 0);
        assert_eq!(u32::from_le_bytes(anih[16..20].try_into().unwrap()), 0);
        assert_eq!(u32::from_le_bytes(anih[28..32].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(anih[32..36].try_into().unwrap()), 0x01);

        let rate_offset = 56;
        assert_eq!(&bytes[rate_offset..rate_offset + 4], b"rate");
        assert_eq!(
            u32::from_le_bytes(bytes[rate_offset + 4..rate_offset + 8].try_into().unwrap()),
            24 * 4
        );
        for i in 0..24 {
            let start = rate_offset + 8 + i * 4;
            assert_eq!(
                u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()),
                3
            );
        }
        let list_offset = rate_offset + 8 + 24 * 4;
        assert_eq!(&bytes[list_offset..list_offset + 4], b"LIST");
        assert_eq!(&bytes[list_offset + 8..list_offset + 12], b"fram");

        let info = verify_ani(&bytes).unwrap();
        assert_eq!(info.frame_count, 24);
        assert_eq!(info.default_rate, 3);
        assert_eq!(info.rates, vec![3; 24]);
        assert_eq!(info.frames.len(), 24);
        for frame in &info.frames {
            let sizes: Vec<u32> = frame.entries.iter().map(|e| e.canvas).collect();
            assert_eq!(sizes, vec![32, 48, 64]);
        }

        // PNG fixture sanity.
        assert!(decode_png(&encode_png(8, 8, &test_frame(1).pixels)).is_ok());
    }

    #[test]
    fn supports_custom_ani_size_slice() {
        let frames = vec![test_frame(1), test_frame(2)];
        let bytes = encode_ani_from_frames(
            &frames,
            HotSpot { x: 4.0, y: 4.0 },
            CursorScale::new_clamped(0.5),
            &[32],
            0.1,
        )
        .unwrap();
        let info = verify_ani(&bytes).unwrap();
        assert_eq!(info.frame_count, 2);
        assert_eq!(info.default_rate, 6);
        assert_eq!(
            info.frames[0].entries.iter().map(|e| e.canvas).collect::<Vec<_>>(),
            vec![32]
        );
        assert_eq!(info.frames[0].entries[0].hot_x, 2);
    }

    #[test]
    fn verify_ani_rejects_bad_order_rates_and_truncation() {
        let frames = vec![test_frame(1); 4];
        let bytes = encode_ani_from_frames(
            &frames,
            HotSpot { x: 16.0, y: 16.0 },
            CursorScale::default(),
            DEFAULT_ANI_SIZES,
            0.05,
        )
        .unwrap();
        assert!(verify_ani(&bytes).is_ok());

        let mut bad_magic = bytes.clone();
        bad_magic[8] = b'X';
        assert!(verify_ani(&bad_magic).is_err());

        // Swap anih chunk id to break required ordering.
        let mut bad_order = bytes.clone();
        bad_order[12..16].copy_from_slice(b"xxxx");
        assert!(verify_ani(&bad_order).is_err());

        // Zero the first rate entry.
        let mut bad_rate = bytes.clone();
        bad_rate[56 + 8..56 + 12].copy_from_slice(&0u32.to_le_bytes());
        assert!(verify_ani(&bad_rate).is_err());

        let mut truncated = bytes.clone();
        truncated.truncate(truncated.len() - 10);
        assert!(verify_ani(&truncated).is_err());

        // Corrupt an embedded frame CUR AND mask inside LIST 'fram'.
        let mut bad_frame = bytes.clone();
        let cur_search = bad_frame
            .windows(4)
            .position(|w| w == b"icon")
            .unwrap()
            + 8;
        assert_eq!(&bad_frame[cur_search..cur_search + 4], &[0, 0, 2, 0]);
        // Flip a byte in the AND mask region of the first 32px image.
        let mask_byte = cur_search + 6 + 16 + 40 + 32 * 32 * 4 + 31 * 4;
        bad_frame[mask_byte] ^= 0xFF;
        assert!(verify_ani(&bad_frame).is_err());

        // Custom CUR sizes constant remains the static default.
        assert_eq!(DEFAULT_CUR_SIZES, &[32, 48, 64, 96]);
    }
}
