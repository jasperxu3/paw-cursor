use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const SKINS: &[&str] = &[
    "orange",
    "black",
    "calico",
    "tuxedo",
    "blue-white",
    "white",
    "silver-tabby",
    "siamese",
];

/// Only the 11 static states actually used by the Windows 17 cursor slots.
const STATIC_STATES: &[&str] = &[
    "arrow",
    "help",
    "crosshair",
    "text",
    "not-allowed",
    "resize-ns",
    "resize-ew",
    "resize-nwse",
    "resize-nesw",
    "grab-open",
    "link",
];

/// Each built-in skin embeds its own 24-frame 64×64 `@2x` wait loop.
const WAIT_FRAMES: u32 = 24;
const WAIT_FRAME_EDGE: u32 = 64;
const EMBEDDED_LIMIT_BYTES: usize = 1024 * 1024;

fn find_art_dir(manifest_dir: &Path) -> PathBuf {
    // The crate lives at windows/crates/paw-cursor-core, so ../../../art is the
    // repository art directory. Also accept ../../art (relative to windows/)
    // so the lookup works if the workspace layout is adjusted.
    let candidates = [
        manifest_dir.join("../../../art"),
        manifest_dir.join("../../art"),
    ];
    for candidate in candidates {
        if candidate.is_dir() {
            return candidate;
        }
    }
    panic!(
        "could not locate art/ from {} (tried ../../../art and ../../art)",
        manifest_dir.display()
    );
}

fn include_expr(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    format!("include_bytes!({normalized:?})")
}

fn extract_object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let open = rest.find('{')?;
    let bytes = rest.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, byte) in bytes.iter().enumerate().skip(open) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[open..=index]);
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_number(json: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let colon = rest.find(':')?;
    let value = rest[colon + 1..].trim_start();
    let number: String = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        .collect();
    number.parse().ok()
}

fn png_dimensions(path: &Path) -> (u32, u32) {
    let bytes = fs::read(path).unwrap_or_else(|err| {
        panic!("failed to read embedded wait frame {}: {err}", path.display())
    });
    assert!(
        bytes.len() >= 24 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR",
        "embedded wait frame {} is not a valid PNG",
        path.display()
    );
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
    (width, height)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let art_dir = find_art_dir(&manifest_dir);
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let mut out = String::new();
    out.push_str(
        "pub struct EmbeddedSkin {\n\
         \x20   pub id: &'static str,\n\
         \x20   pub manifest_json: &'static [u8],\n\
         \x20   pub static_images: &'static [(&'static str, &'static [u8])],\n\
         \x20   pub wait_frames: &'static [&'static [u8]],\n\
         }\n\n",
    );
    out.push_str(&format!(
        "pub const BUILTIN_ORDER: &[&str] = &[{}];\n\n",
        SKINS.iter()
            .map(|s| format!("{s:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    ));

    let mut total_bytes: usize = 0;

    out.push_str("pub static EMBEDDED_SKINS: &[EmbeddedSkin] = &[\n");

    for skin in SKINS {
        let skin_dir = art_dir.join(skin);
        println!("cargo:rerun-if-changed={}", art_dir.join(skin).display());
        println!("cargo:rerun-if-changed={}", skin_dir.join("paw.json").display());

        let manifest_path = skin_dir.join("paw.json");
        let manifest_bytes = fs::read(&manifest_path).unwrap_or_else(|err| {
            panic!("failed to read embedded manifest {}: {err}", manifest_path.display())
        });
        let manifest_text = std::str::from_utf8(&manifest_bytes).unwrap_or_else(|err| {
            panic!("embedded manifest {} is not UTF-8: {err}", manifest_path.display())
        });
        let wait_spec = extract_object(manifest_text, "wait").unwrap_or_else(|| {
            panic!("{} is missing the `wait` cursor entry", manifest_path.display())
        });
        let wait_frame_count = extract_number(wait_spec, "frameCount").unwrap_or_else(|| {
            panic!("{} wait entry is missing `frameCount`", manifest_path.display())
        });
        let wait_frame_duration = extract_number(wait_spec, "frameDuration").unwrap_or_else(|| {
            panic!("{} wait entry is missing `frameDuration`", manifest_path.display())
        });
        let wait_hot_spot = extract_object(wait_spec, "hotSpot").unwrap_or_else(|| {
            panic!("{} wait entry is missing `hotSpot`", manifest_path.display())
        });
        let wait_hot_spot_x = extract_number(wait_hot_spot, "x").unwrap_or_else(|| {
            panic!("{} wait hotSpot is missing `x`", manifest_path.display())
        });
        let wait_hot_spot_y = extract_number(wait_hot_spot, "y").unwrap_or_else(|| {
            panic!("{} wait hotSpot is missing `y`", manifest_path.display())
        });
        assert!(
            wait_frame_count.is_finite() && wait_frame_count > 0.0,
            "{} wait frameCount is invalid",
            manifest_path.display()
        );
        assert_eq!(
            wait_frame_count as u32,
            WAIT_FRAMES,
            "{} wait frameCount is {wait_frame_count}, expected {WAIT_FRAMES}",
            manifest_path.display()
        );
        assert!(
            wait_frame_duration.is_finite() && wait_frame_duration > 0.0,
            "{} wait frameDuration is invalid",
            manifest_path.display()
        );
        assert!(
            wait_hot_spot_x.is_finite() && wait_hot_spot_y.is_finite(),
            "{} wait hotSpot is invalid",
            manifest_path.display()
        );
        total_bytes += manifest_bytes.len();

        out.push_str("    EmbeddedSkin {\n");
        out.push_str(&format!("        id: {skin:?},\n"));
        out.push_str(&format!(
            "        manifest_json: {},\n",
            include_expr(&manifest_path)
        ));

        out.push_str("        static_images: &[\n");
        for state in STATIC_STATES {
            let path = skin_dir.join(format!("{state}@5x.png"));
            println!("cargo:rerun-if-changed={}", path.display());
            let bytes = fs::metadata(&path).unwrap_or_else(|err| {
                panic!("failed to stat embedded asset {}: {err}", path.display())
            });
            total_bytes += bytes.len() as usize;
            out.push_str(&format!(
                "            ({state:?}, {}),\n",
                include_expr(&path)
            ));
        }
        out.push_str("        ],\n");

        out.push_str("        wait_frames: &[\n");
        for frame in 1..=WAIT_FRAMES {
            let path = skin_dir.join(format!("wait-{frame:02}@2x.png"));
            println!("cargo:rerun-if-changed={}", path.display());
            assert!(
                path.is_file(),
                "missing wait frame {} for skin {skin}",
                path.display()
            );
            let (width, height) = png_dimensions(&path);
            assert!(
                width == WAIT_FRAME_EDGE && height == WAIT_FRAME_EDGE,
                "wait frame {} is {width}×{height}, expected {WAIT_FRAME_EDGE}×{WAIT_FRAME_EDGE}",
                path.display()
            );
            total_bytes += fs::metadata(&path)
                .unwrap_or_else(|err| panic!("failed to stat {}: {err}", path.display()))
                .len() as usize;
            out.push_str(&format!("            {},\n", include_expr(&path)));
        }
        out.push_str("        ],\n");
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");
    assert!(
        total_bytes <= EMBEDDED_LIMIT_BYTES,
        "embedded assets total {total_bytes} bytes, limit is {EMBEDDED_LIMIT_BYTES} bytes (1 MiB)"
    );
    out.push_str(&format!(
        "pub const EMBEDDED_TOTAL_BYTES: usize = {total_bytes};\n"
    ));

    let out_path = out_dir.join("embedded_assets.rs");
    fs::write(&out_path, out).expect("failed to write embedded_assets.rs");
}
