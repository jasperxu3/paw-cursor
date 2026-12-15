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

const WAIT_FRAMES: u32 = 24;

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
    out.push_str("pub static EMBEDDED_SKINS: &[EmbeddedSkin] = &[\n");

    let mut total_bytes: usize = 0;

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

        out.push_str("        wait_frames: &[\n");
        for frame in 1..=WAIT_FRAMES {
            let path = skin_dir.join(format!("wait-{frame:02}@2x.png"));
            println!("cargo:rerun-if-changed={}", path.display());
            let bytes = fs::metadata(&path).unwrap_or_else(|err| {
                panic!("failed to stat embedded asset {}: {err}", path.display())
            });
            total_bytes += bytes.len() as usize;
            out.push_str(&format!("            {},\n", include_expr(&path)));
        }
        out.push_str("        ],\n");
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");
    out.push_str(&format!(
        "pub const EMBEDDED_TOTAL_BYTES: usize = {total_bytes};\n"
    ));

    let out_path = out_dir.join("embedded_assets.rs");
    fs::write(&out_path, out).expect("failed to write embedded_assets.rs");
}
