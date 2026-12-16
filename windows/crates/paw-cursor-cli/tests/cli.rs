use paw_cursor_core::{
    verify_ani, verify_cur, BUILTIN_ORDER, STATIC_STATES, WINDOWS_STATES,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn temp_dir(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let seq = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "paw-cursor-cli-{name}-{}-{nonce}-{seq}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cli_command(data_root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_paw-cursor-cli"));
    cmd.env("PAW_CURSOR_DATA_DIR", data_root);
    cmd
}

fn output_text(output: &std::process::Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn list_prints_builtin_order_and_custom_themes() {
    let data_root = temp_dir("list-data");
    let themes_root = temp_dir("list-themes");
    let custom = themes_root.join("my-custom");
    fs::create_dir_all(&custom).unwrap();
    fs::copy(
        repo_root().join("art/placeholder/paw.json"),
        custom.join("paw.json"),
    )
    .unwrap();
    fs::copy(
        repo_root().join("art/placeholder/arrow@5x.png"),
        custom.join("arrow@5x.png"),
    )
    .unwrap();

    let output = cli_command(&data_root)
        .args(["list", "--themes-dir"])
        .arg(&themes_root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let (stdout, _) = output_text(&output);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 9, "stdout: {stdout}");
    for (index, id) in BUILTIN_ORDER.iter().enumerate() {
        let columns: Vec<&str> = lines[index].split('\t').collect();
        assert_eq!(columns[0], *id);
        assert!(!columns[1].is_empty());
        assert_eq!(columns[2], "built-in");
    }
    let custom_cols: Vec<&str> = lines[8].split('\t').collect();
    assert_eq!(custom_cols[0], "my-custom");
    assert_eq!(custom_cols[1], "栗色卡通手占位光标");
    assert!(custom_cols[2].starts_with("custom"));
    let _ = fs::remove_dir_all(data_root);
    let _ = fs::remove_dir_all(themes_root);
}

#[test]
fn validate_accepts_orange_placeholder_and_rejects_bad_dirs() {
    let data_root = temp_dir("validate-data");
    for skin in ["orange", "placeholder"] {
        let dir = repo_root().join("art").join(skin);
        let output = cli_command(&data_root)
            .args(["validate"])
            .arg(&dir)
            .output()
            .unwrap();
        let (stdout, stderr) = output_text(&output);
        assert!(
            output.status.success(),
            "validate {skin} failed: {stdout}\n{stderr}"
        );
        assert!(stdout.contains("OK:"), "{stdout}");
        assert!(stdout.contains("12 states verified"), "{stdout}");
    }

    let missing = cli_command(&data_root)
        .args(["validate", "does/not/exist"])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    let (_, stderr) = output_text(&missing);
    assert!(stderr.contains("error:"), "{stderr}");
    let _ = fs::remove_dir_all(data_root);
}

#[test]
fn export_rejects_invalid_scale_and_missing_out() {
    let data_root = temp_dir("bad-scale-data");
    let out_root = temp_dir("bad-scale-out");
    for bad in ["abc", "NaN", "inf", "-inf", "0.49", "1.01", "2"] {
        let out = out_root.join(format!("out-{bad}"));
        let output = cli_command(&data_root)
            .args(["export", "orange", "--scale", bad, "--out"])
            .arg(&out)
            .output()
            .unwrap();
        assert!(!output.status.success(), "scale `{bad}` should fail");
        let (_, stderr) = output_text(&output);
        assert!(
            stderr.contains("scale") || stderr.contains("--scale"),
            "unexpected stderr for `{bad}`: {stderr}"
        );
        assert!(!out.exists(), "no output should be created for `{bad}`");
    }

    for args in [
        vec!["export", "orange", "--out"],
        vec!["export", "orange", "--scale", "0.5"],
        vec!["export", "no-such-theme", "--out", "x"],
        vec!["export"],
        vec!["bogus"],
    ] {
        let output = cli_command(&data_root).args(&args).output().unwrap();
        assert!(!output.status.success(), "args {args:?} should fail");
    }
    let _ = fs::remove_dir_all(data_root);
    let _ = fs::remove_dir_all(out_root);
}

#[test]
fn export_writes_verified_files_for_all_eight_builtin_skins() {
    let data_root = temp_dir("export-data");
    let out_root = temp_dir("export-out");
    for skin in BUILTIN_ORDER {
        let out = out_root.join(skin);
        let output = cli_command(&data_root)
            .args(["export", skin, "--scale", "0.75", "--out"])
            .arg(&out)
            .output()
            .unwrap();
        let (stdout, stderr) = output_text(&output);
        assert!(
            output.status.success(),
            "export {skin} failed: {stdout}\n{stderr}"
        );
        assert!(stdout.contains("Exported 12 files"), "{stdout}");

        let mut names: Vec<String> = fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        let mut expected: Vec<String> = WINDOWS_STATES
            .iter()
            .map(|state| {
                if *state == "wait" {
                    "wait.ani".to_string()
                } else {
                    format!("{state}.cur")
                }
            })
            .collect();
        expected.sort();
        assert_eq!(names, expected, "skin {skin}");

        for state in STATIC_STATES {
            let bytes = fs::read(out.join(format!("{state}.cur"))).unwrap();
            let info = verify_cur(&bytes).unwrap();
            assert_eq!(info.entries.len(), 4, "{skin}/{state}");
            assert_eq!(
                info.entries.iter().map(|e| e.canvas).collect::<Vec<_>>(),
                vec![32, 48, 64, 96]
            );
        }
        let ani = verify_ani(&fs::read(out.join("wait.ani")).unwrap()).unwrap();
        assert_eq!(ani.frame_count, 126, "{skin}");
        assert_eq!(ani.default_rate, 2, "{skin}");
        assert_eq!(ani.frames[0].entries.len(), 3, "{skin}");
    }
    let _ = fs::remove_dir_all(data_root);
    let _ = fs::remove_dir_all(out_root);
}

#[test]
fn export_by_directory_supports_placeholder_fallbacks() {
    let data_root = temp_dir("placeholder-data");
    let out = temp_dir("placeholder-out");
    let placeholder = repo_root().join("art/placeholder");
    let output = cli_command(&data_root)
        .args(["export"])
        .arg(&placeholder)
        .args(["--scale=0.5", "--out"])
        .arg(&out)
        .output()
        .unwrap();
    let (stdout, stderr) = output_text(&output);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(fs::read_dir(&out).unwrap().count(), 12);
    let arrow = verify_cur(&fs::read(out.join("arrow.cur")).unwrap()).unwrap();
    assert_eq!(arrow.entries.len(), 4);
    let help = verify_cur(&fs::read(out.join("help.cur")).unwrap()).unwrap();
    assert_eq!(help.entries.len(), 4);
    let ani = verify_ani(&fs::read(out.join("wait.ani")).unwrap()).unwrap();
    assert_eq!(ani.frame_count, 1);
    let _ = fs::remove_dir_all(data_root);
    let _ = fs::remove_dir_all(out);
}

#[test]
fn status_reports_no_active_session_cleanly() {
    let data_root = temp_dir("status-data");
    let output = cli_command(&data_root)
        .args(["status"])
        .output()
        .unwrap();
    let (stdout, stderr) = output_text(&output);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("Backup: none"), "{stdout}");
    assert!(stdout.contains("Active theme: none"), "{stdout}");
    assert!(stdout.contains("Generation dir: none"), "{stdout}");
    let _ = fs::remove_dir_all(data_root);
}

#[cfg(not(windows))]
#[test]
fn apply_and_restore_return_explicit_windows_only_message() {
    let data_root = temp_dir("nonwindows-data");
    for args in [
        vec!["apply", "orange", "--scale", "0.75"],
        vec!["restore"],
    ] {
        let output = cli_command(&data_root).args(&args).output().unwrap();
        assert!(!output.status.success(), "args {args:?}");
        let (_, stderr) = output_text(&output);
        assert!(
            stderr.contains("only supported on Windows 10/11"),
            "unexpected stderr: {stderr}"
        );
    }
    let _ = fs::remove_dir_all(data_root);
}
