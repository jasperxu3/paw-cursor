//! Build-time artifacts for PawCursor.exe:
//! - pure-Rust flat white-background paw `.ico` (reusing core 32-bit DIB encoder)
//! - Per-Monitor V2 DPI aware application manifest
//! - Windows resource script compiled with rc.exe when the host is Windows

use paw_cursor_core::{encode_ico_from_rgba, RgbaImage};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const ICON_SOURCE_SIZE: u32 = 256;
const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.4.0.0" processorArchitecture="*" name="PawCursor" type="win32"/>
  <description>Paw Cursor</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
    </application>
  </compatibility>
</assembly>
"#;

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------- Minimal SVG-path flattening + rasterizer for the flat app logo ----------

type Poly = Vec<(f64, f64)>;

fn cubic(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), steps: usize, out: &mut Poly) {
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
}

#[derive(Clone, Copy)]
enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

fn parse_path(d: &str) -> Vec<Seg> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in d.chars() {
        match ch {
            'M' | 'm' | 'L' | 'l' | 'C' | 'c' | 'Z' | 'z' => {
                if !current.trim().is_empty() {
                    tokens.push(current.trim().to_string());
                    current.clear();
                }
                tokens.push(ch.to_string());
            }
            ' ' | ',' | '\n' | '\t' | '\r' => {
                if !current.trim().is_empty() {
                    tokens.push(current.trim().to_string());
                    current.clear();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        tokens.push(current.trim().to_string());
    }
    let mut segs = Vec::new();
    let mut i = 0;
    let mut cmd = 'M';
    let nums = |i: &mut usize, n: usize| -> Vec<f64> {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(tokens[*i].parse::<f64>().unwrap());
            *i += 1;
        }
        v
    };
    while i < tokens.len() {
        let token = &tokens[i];
        if token.len() == 1 && token.chars().next().unwrap().is_ascii_alphabetic() {
            cmd = token.chars().next().unwrap();
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                segs.push(Seg::Close);
            }
            continue;
        }
        match cmd {
            'M' => {
                let v = nums(&mut i, 2);
                segs.push(Seg::Move(v[0], v[1]));
                cmd = 'L';
            }
            'm' => {
                let v = nums(&mut i, 2);
                segs.push(Seg::Move(v[0], v[1]));
                cmd = 'l';
            }
            'L' => {
                let v = nums(&mut i, 2);
                segs.push(Seg::Line(v[0], v[1]));
            }
            'l' => {
                let v = nums(&mut i, 2);
                segs.push(Seg::Line(v[0], v[1]));
            }
            'C' => {
                let v = nums(&mut i, 6);
                segs.push(Seg::Cubic(v[0], v[1], v[2], v[3], v[4], v[5]));
            }
            'c' => {
                let v = nums(&mut i, 6);
                segs.push(Seg::Cubic(v[0], v[1], v[2], v[3], v[4], v[5]));
            }
            _ => {
                i += 1;
            }
        }
    }
    segs
}

fn flatten_path(d: &str, steps: usize) -> Vec<Poly> {
    let mut polys: Vec<Poly> = Vec::new();
    let mut current: Poly = Vec::new();
    let mut cursor = (0.0, 0.0);
    let mut start = (0.0, 0.0);
    for seg in parse_path(d) {
        match seg {
            Seg::Move(x, y) => {
                if !current.is_empty() {
                    polys.push(std::mem::take(&mut current));
                }
                current.push((x, y));
                cursor = (x, y);
                start = (x, y);
            }
            Seg::Line(x, y) => {
                current.push((x, y));
                cursor = (x, y);
            }
            Seg::Cubic(x1, y1, x2, y2, x, y) => {
                cubic(cursor, (x1, y1), (x2, y2), (x, y), steps, &mut current);
                cursor = (x, y);
            }
            Seg::Close => {
                if !current.is_empty() {
                    current.push(start);
                    polys.push(std::mem::take(&mut current));
                }
                cursor = start;
            }
        }
    }
    if !current.is_empty() {
        polys.push(current);
    }
    polys
}

fn point_in_poly(polys: &[Poly], x: f64, y: f64) -> bool {
    let mut inside = false;
    for poly in polys {
        if poly.len() < 3 {
            continue;
        }
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            if ((yi > y) != (yj > y))
                && (x < (xj - xi) * (y - yi) / (yj - yi) + xi)
            {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

fn dist_to_segment(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= 1e-12 {
        0.0
    } else {
        (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0)
    };
    let cx = a.0 + t * dx;
    let cy = a.1 + t * dy;
    ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt()
}

fn near_polys(polys: &[Poly], x: f64, y: f64, radius: f64) -> bool {
    for poly in polys {
        if poly.len() < 2 {
            continue;
        }
        for w in poly.windows(2) {
            if dist_to_segment(x, y, w[0], w[1]) <= radius {
                return true;
            }
        }
    }
    false
}

fn rounded_rect_sdf(x: f64, y: f64, cx: f64, cy: f64, half: f64, radius: f64) -> f64 {
    let qx = (x - cx).abs() - (half - radius);
    let qy = (y - cy).abs() - (half - radius);
    let outside = ((qx.max(0.0)).powi(2) + (qy.max(0.0)).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

fn render_app_icon(size: u32) -> RgbaImage {
    // Exact paths from docs/plans/ui-redesign-v1.md / variant-a logo symbol.
    let silhouette = "M 7.55 18.85 C 4.50 18.10, 2.15 15.90, 2.25 13.30 C 2.35 10.60, 4.00 9.50, 5.05 9.30 C 4.75 6.80, 6.50 4.00, 9.35 3.90 C 10.45 3.88, 11.15 4.00, 11.65 4.20 C 12.60 2.30, 14.35 1.65, 15.95 1.70 C 17.95 1.75, 19.45 3.05, 19.95 4.70 C 21.85 4.55, 24.55 5.65, 25.30 8.40 C 25.70 9.95, 25.35 11.40, 25.20 12.35 C 25.15 14.25, 27.00 16.75, 28.70 19.25 C 30.55 21.95, 30.65 24.95, 28.45 27.35 C 25.95 30.05, 20.55 30.55, 16.50 29.05 C 13.15 27.80, 10.15 24.10, 7.95 19.65 C 7.75 19.25, 7.65 19.00, 7.55 18.85 Z";
    let stripe1 = "M 27.50 13.60 C 24.30 15.10, 20.60 17.20, 18.10 19.10 C 17.10 19.85, 17.35 21.00, 18.85 20.90 C 21.40 20.70, 26.20 18.50, 30.50 16.70 L 30.50 13.20 Z";
    let stripe2 = "M 31.20 19.30 C 27.50 20.75, 23.40 22.90, 20.15 24.70 C 19.15 25.25, 19.40 26.45, 20.95 26.35 C 23.70 26.15, 28.10 24.40, 31.20 22.80 Z";
    let cream = "M 0 0 L 32 0 L 32 11.80 C 26.50 11.35, 23.50 12.75, 20.00 13.80 C 16.50 14.85, 13.80 18.70, 10.30 19.15 C 8.80 19.35, 7.50 18.90, 6.50 18.50 L 0 18.50 Z";
    let toe1 = "M 5.05 9.30 C 6.60 9.45, 7.95 10.15, 8.95 11.30";
    let toe2 = "M 11.65 4.20 C 13.05 4.90, 14.10 6.35, 14.80 8.15";
    let toe3 = "M 19.95 4.70 C 20.25 5.50, 20.35 6.40, 20.30 7.25";

    let silhouette_polys = flatten_path(silhouette, 12);
    let stripe1_polys = flatten_path(stripe1, 10);
    let stripe2_polys = flatten_path(stripe2, 10);
    let cream_polys = flatten_path(cream, 10);
    let toe1_polys = flatten_path(toe1, 10);
    let toe2_polys = flatten_path(toe2, 10);
    let toe3_polys = flatten_path(toe3, 10);

    // Fit the 32-grid paw into 64-unit icon with ~20% whitespace per side.
    let grid_scale = 1.33;
    let center_grid = (16.45, 16.10);

    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let mut acc_r = 0.0f64;
            let mut acc_g = 0.0f64;
            let mut acc_b = 0.0f64;
            let mut acc_a = 0.0f64;
            for sy in 0..2 {
                for sx in 0..2 {
                    let x = px as f64 + 0.25 + sx as f64 * 0.5;
                    let y = py as f64 + 0.25 + sy as f64 * 0.5;
                    let x64 = x / size as f64 * 64.0;
                    let y64 = y / size as f64 * 64.0;
                    let sdf = rounded_rect_sdf(x64, y64, 32.0, 32.0, 29.0, 12.5);
                    if sdf > 0.0 {
                        continue;
                    }
                    // Opaque white squircle with a faint hairline border.
                    let mut r = 255.0;
                    let mut g = 255.0;
                    let mut b = 255.0;
                    if (-sdf) < 0.9 {
                        r = 237.0;
                        g = 237.0;
                        b = 237.0;
                    }
                    let gx = (x64 - 32.0) / grid_scale + center_grid.0;
                    let gy = (y64 - 32.0) / grid_scale + center_grid.1;
                    if point_in_poly(&silhouette_polys, gx, gy) {
                        if point_in_poly(&cream_polys, gx, gy) {
                            r = 0xFD as f64;
                            g = 0xE7 as f64;
                            b = 0xD3 as f64;
                        } else if point_in_poly(&stripe1_polys, gx, gy)
                            || point_in_poly(&stripe2_polys, gx, gy)
                        {
                            r = 0xEA as f64;
                            g = 0x75 as f64;
                            b = 0x19 as f64;
                        } else {
                            r = 0xFE as f64;
                            g = 0xA8 as f64;
                            b = 0x46 as f64;
                        }
                        let outline = near_polys(&silhouette_polys, gx, gy, 1.32 * 0.5);
                        let toes = near_polys(&toe1_polys, gx, gy, 1.16 * 0.5)
                            || near_polys(&toe2_polys, gx, gy, 1.16 * 0.5)
                            || near_polys(&toe3_polys, gx, gy, 1.16 * 0.5);
                        if outline || toes {
                            r = 0x61 as f64;
                            g = 0x2E as f64;
                            b = 0x0A as f64;
                        }
                    } else if near_polys(&silhouette_polys, gx, gy, 1.32 * 0.5) {
                        // Outer half of the outline stroke sits outside the fill clip.
                        r = 0x61 as f64;
                        g = 0x2E as f64;
                        b = 0x0A as f64;
                    }
                    acc_r += r;
                    acc_g += g;
                    acc_b += b;
                    acc_a += 255.0;
                }
            }
            let idx = ((py * size + px) * 4) as usize;
            if acc_a > 0.0 {
                // Straight-alpha average across the 4 coverage samples.
                let samples = acc_a / 255.0;
                pixels[idx] = (acc_r / samples).round().clamp(0.0, 255.0) as u8;
                pixels[idx + 1] = (acc_g / samples).round().clamp(0.0, 255.0) as u8;
                pixels[idx + 2] = (acc_b / samples).round().clamp(0.0, 255.0) as u8;
                pixels[idx + 3] = (acc_a / 4.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    RgbaImage::new(size, size, pixels).expect("icon buffer")
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(rc) = env::var("RC") {
        let path = PathBuf::from(rc);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(sdk) = env::var("WindowsSdkDir") {
        let version = env::var("WindowsSDKVersion").unwrap_or_default();
        let version = version.trim_end_matches('\\');
        let candidate = PathBuf::from(&sdk)
            .join("bin")
            .join(version)
            .join("x64")
            .join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let pf86 = env::var("ProgramFiles(x86)")
        .or_else(|_| env::var("ProgramFiles"))
        .unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());
    let kits = PathBuf::from(pf86).join("Windows Kits").join("10").join("bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(&kits)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    for version in versions.into_iter().rev() {
        for arch in ["x64", "x86", "arm64"] {
            let candidate = version.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));

    // 0) Colorful orange paw (`arrow@10x.png`) embedded for the Windows tray icon.
    let orange_paw = manifest_dir.join("../../../art/orange/arrow@10x.png");
    println!("cargo:rerun-if-changed={}", orange_paw.display());
    let orange_bytes = fs::read(&orange_paw).expect("read embedded orange paw");
    fs::write(out_dir.join("orange_paw_arrow_10x.png"), &orange_bytes)
        .expect("write embedded orange paw");

    // 1) Flat colorful app icon + multi-size ICO.
    let icon = render_app_icon(ICON_SOURCE_SIZE);
    let ico_bytes = encode_ico_from_rgba(&icon, ICON_SIZES).expect("encode app ico");
    let ico_path = out_dir.join("paw-cursor.ico");
    fs::write(&ico_path, &ico_bytes).expect("write ico");

    // Small 48 px RGBA fallback for window icons if the .rc resource was not linked.
    let icon48 = render_app_icon(48);
    fs::write(out_dir.join("app_icon_48.rgba"), &icon48.pixels).expect("write fallback icon");
    let icon32 = render_app_icon(32);
    fs::write(out_dir.join("app_icon_32.rgba"), &icon32.pixels).expect("write 32 icon");

    // 2) Manifest + resource script.
    let manifest_path = out_dir.join("PawCursor.exe.manifest");
    fs::write(&manifest_path, MANIFEST).expect("write manifest");
    let rc_path = out_dir.join("paw-cursor.rc");
    // rc.exe interprets backslashes in quoted paths as escapes (\t, \r, \b),
    // so always write forward-slash paths into the .rc script.
    let ico_for_rc = ico_path.to_string_lossy().replace('\\', "/");
    let manifest_for_rc = manifest_path.to_string_lossy().replace('\\', "/");
    let rc = format!(
        "1 ICON \"{ico_for_rc}\"\r\n1 24 \"{manifest_for_rc}\"\r\n"
    );
    fs::write(&rc_path, rc).expect("write rc");

    // 3) Compile resources only when the build host is Windows (rc.exe exists).
    // Cross-checking from macOS still validates all Rust/Win32 code.
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let _ = wide;
    let _ = manifest_dir;
    if target_os == "windows" && cfg!(target_os = "windows") {
        let rc_exe = find_rc_exe().unwrap_or_else(|| {
            panic!(
                "rc.exe not found; cannot embed icon/PerMonitorV2 manifest into PawCursor.exe"
            )
        });
        let res_path = out_dir.join("paw-cursor.res");
        let status = Command::new(&rc_exe)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status();
        match status {
            Ok(s) if s.success() && res_path.is_file() => {
                println!("cargo:rustc-link-arg-bin=PawCursor={}", res_path.display());
            }
            Ok(s) => {
                panic!("rc.exe failed with {s}; icon/manifest resource not linked");
            }
            Err(err) => {
                panic!("failed to run rc.exe: {err}");
            }
        }
    }
}
