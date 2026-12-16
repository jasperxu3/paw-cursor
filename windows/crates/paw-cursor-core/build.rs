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

/// The shared Windows wait relay chain lives in `art/wait-chain/`: 126 frames
/// of 64×64 `@2x` PNGs plus `meta.json`.
const WAIT_CHAIN_DIR: &str = "wait-chain";
const WAIT_FRAMES: u32 = 126;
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

fn json_number(json: &str, key: &str) -> f64 {
    let needle = format!("\"{key}\"");
    let start = json
        .find(&needle)
        .unwrap_or_else(|| panic!("wait-chain/meta.json is missing {needle}"))
        + needle.len();
    let rest = &json[start..];
    let colon = rest
        .find(':')
        .unwrap_or_else(|| panic!("wait-chain/meta.json has malformed {needle}"));
    let value = rest[colon + 1..].trim_start();
    let number: String = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    number
        .parse()
        .unwrap_or_else(|_| panic!("wait-chain/meta.json has invalid number for {needle}: {number:?}"))
}

fn json_number_array(json: &str, key: &str) -> Vec<f64> {
    let needle = format!("\"{key}\"");
    let start = json
        .find(&needle)
        .unwrap_or_else(|| panic!("wait-chain/meta.json is missing {needle}"))
        + needle.len();
    let rest = &json[start..];
    let open = rest
        .find('[')
        .unwrap_or_else(|| panic!("wait-chain/meta.json has malformed {needle}"));
    let close = rest[open + 1..]
        .find(']')
        .unwrap_or_else(|| panic!("wait-chain/meta.json has malformed {needle}"))
        + open
        + 1;
    rest[open + 1..close]
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f64>()
                .unwrap_or_else(|_| panic!("wait-chain/meta.json has invalid array for {needle}"))
        })
        .collect()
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

    // Windows keeps the finished 126-frame 6-cat relay wait animation, read
    // from the dedicated art/wait-chain/ directory and embedded exactly once.
    let chain_dir = art_dir.join(WAIT_CHAIN_DIR);
    println!("cargo:rerun-if-changed={}", chain_dir.display());
    let meta_path = chain_dir.join("meta.json");
    println!("cargo:rerun-if-changed={}", meta_path.display());
    let meta = fs::read_to_string(&meta_path).unwrap_or_else(|err| {
        panic!("failed to read {}: {err}", meta_path.display())
    });
    let meta_frame_count = json_number(&meta, "frameCount");
    let meta_frame_duration = json_number(&meta, "frameDuration");
    let meta_hot_spot = json_number_array(&meta, "hotSpot");
    assert!(
        meta_frame_count as u32 == WAIT_FRAMES,
        "wait-chain/meta.json frameCount is {meta_frame_count}, expected {WAIT_FRAMES}"
    );
    assert!(
        meta_frame_duration.is_finite() && meta_frame_duration > 0.0,
        "wait-chain/meta.json frameDuration is invalid"
    );
    assert!(
        meta_hot_spot.len() == 2,
        "wait-chain/meta.json hotSpot must have two coordinates"
    );
    out.push_str(&format!(
        "pub const EMBEDDED_WAIT_FRAME_COUNT: u32 = {};\n",
        WAIT_FRAMES
    ));
    out.push_str(&format!(
        "pub const EMBEDDED_WAIT_FRAME_DURATION: f64 = {meta_frame_duration};\n"
    ));
    out.push_str(&format!(
        "pub const EMBEDDED_WAIT_HOTSPOT_X: f64 = {:.1};\n",
        meta_hot_spot[0]
    ));
    out.push_str(&format!(
        "pub const EMBEDDED_WAIT_HOTSPOT_Y: f64 = {:.1};\n\n",
        meta_hot_spot[1]
    ));

    out.push_str("pub static SHARED_WAIT_FRAMES: &[&[u8]] = &[\n");
    for frame in 1..=WAIT_FRAMES {
        let path = chain_dir.join(format!("wait-{frame:02}@2x.png"));
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(
            path.is_file(),
            "missing wait-chain frame {}",
            path.display()
        );
        let (width, height) = png_dimensions(&path);
        assert!(
            width == WAIT_FRAME_EDGE && height == WAIT_FRAME_EDGE,
            "wait-chain frame {} is {width}×{height}, expected {WAIT_FRAME_EDGE}×{WAIT_FRAME_EDGE}",
            path.display()
        );
        total_bytes += fs::metadata(&path)
            .unwrap_or_else(|err| panic!("failed to stat {}: {err}", path.display()))
            .len() as usize;
        out.push_str(&format!("    {},\n", include_expr(&path)));
    }
    out.push_str("];\n\n");

    out.push_str("pub static EMBEDDED_SKINS: &[EmbeddedSkin] = &[\n");

    for skin in SKINS {
        let skin_dir = art_dir.join(skin);
        println!("cargo:rerun-if-changed={}", art_dir.join(skin).display());
        println!("cargo:rerun-if-changed={}", skin_dir.join("paw.json").display());

        let manifest_path = skin_dir.join("paw.json");
        let manifest_bytes = fs::read(&manifest_path).unwrap_or_else(|err| {
            panic!("failed to read embedded manifest {}: {err}", manifest_path.display())
        });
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

        out.push_str("        wait_frames: SHARED_WAIT_FRAMES,\n");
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
