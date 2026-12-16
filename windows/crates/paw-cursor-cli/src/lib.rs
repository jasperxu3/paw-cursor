use paw_cursor_core::{
    backup_path, export_theme_to_dir, load_backup, validate_theme, Config, CoreError, CursorScale,
    Theme, ThemeCatalog,
};
#[cfg(windows)]
use paw_cursor_core::{apply_theme, restore_theme, ApplyOptions};
use std::env;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
paw-cursor-cli - Windows paw cursor export/apply tool

USAGE:
  paw-cursor-cli list [--themes-dir <dir>]
  paw-cursor-cli validate <dir>
  paw-cursor-cli export <theme_or_dir> [--scale <0.5..1.0>] --out <dir>
  paw-cursor-cli apply <theme_or_dir> [--scale <0.5..1.0>]
  paw-cursor-cli restore
  paw-cursor-cli status
  paw-cursor-cli --help

NOTES:
  --scale accepts only finite numbers in 0.5..=1.0; invalid values fail with
  a non-zero exit code instead of being silently clamped.
  On Windows: apply/restore write HKCU\\Control Panel\\Cursors and call
  SystemParametersInfoW(SPI_SETCURSORS). Data lives in %LOCALAPPDATA%\\PawCursor.
  Set PAW_CURSOR_DATA_DIR to override the data root (used by tests).
";

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    List {
        themes_dir: Option<PathBuf>,
    },
    Validate {
        dir: PathBuf,
    },
    Export {
        target: String,
        scale: CursorScale,
        out: PathBuf,
    },
    Apply {
        target: String,
        scale: CursorScale,
    },
    Restore,
    Status,
    Help,
}

fn take_value(
    args: &[String],
    index: &mut usize,
    arg: &str,
    flag: &str,
) -> Result<String, CoreError> {
    if let Some(value) = arg.strip_prefix(&format!("{flag}=")) {
        if value.is_empty() {
            return Err(CoreError::new(format!("{flag} requires a non-empty value")));
        }
        return Ok(value.to_string());
    }
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| CoreError::new(format!("{flag} requires a value")))
}

pub fn parse_command(args: &[String]) -> Result<Command, CoreError> {
    let Some(subcommand) = args.first().map(|s| s.as_str()) else {
        return Err(CoreError::new("missing subcommand (try --help)"));
    };
    let rest = &args[1..];
    match subcommand {
        "--help" | "-h" | "help" => Ok(Command::Help),
        "list" => {
            let mut themes_dir = None;
            let mut i = 0;
            while i < rest.len() {
                let arg = &rest[i];
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                } else if arg == "--themes-dir" || arg.starts_with("--themes-dir=") {
                    if themes_dir.is_some() {
                        return Err(CoreError::new("--themes-dir specified more than once"));
                    }
                    let value = take_value(rest, &mut i, arg, "--themes-dir")?;
                    themes_dir = Some(PathBuf::from(value));
                } else {
                    return Err(CoreError::new(format!(
                        "unexpected argument for list: `{arg}`"
                    )));
                }
                i += 1;
            }
            Ok(Command::List { themes_dir })
        }
        "validate" => {
            let mut dir: Option<PathBuf> = None;
            for arg in rest {
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                }
                if arg.starts_with('-') {
                    return Err(CoreError::new(format!(
                        "unknown option for validate: `{arg}`"
                    )));
                }
                if dir.is_some() {
                    return Err(CoreError::new("validate accepts exactly one directory"));
                }
                dir = Some(PathBuf::from(arg));
            }
            let dir = dir.ok_or_else(|| CoreError::new("validate requires <dir>"))?;
            Ok(Command::Validate { dir })
        }
        "export" => {
            let mut target: Option<String> = None;
            let mut scale = CursorScale::default();
            let mut scale_seen = false;
            let mut out: Option<PathBuf> = None;
            let mut i = 0;
            while i < rest.len() {
                let arg = &rest[i];
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                } else if arg == "--scale" || arg.starts_with("--scale=") {
                    if scale_seen {
                        return Err(CoreError::new("--scale specified more than once"));
                    }
                    let raw = take_value(rest, &mut i, arg, "--scale")?;
                    scale = CursorScale::parse_strict(&raw)
                        .map_err(|err| CoreError::new(err.to_string()))?;
                    scale_seen = true;
                } else if arg == "--out" || arg.starts_with("--out=") {
                    if out.is_some() {
                        return Err(CoreError::new("--out specified more than once"));
                    }
                    let raw = take_value(rest, &mut i, arg, "--out")?;
                    if raw.trim().is_empty() {
                        return Err(CoreError::new("--out requires a directory"));
                    }
                    out = Some(PathBuf::from(raw));
                } else if arg.starts_with('-') {
                    return Err(CoreError::new(format!(
                        "unknown option for export: `{arg}`"
                    )));
                } else if target.is_none() {
                    target = Some(arg.clone());
                } else {
                    return Err(CoreError::new(format!(
                        "unexpected argument for export: `{arg}`"
                    )));
                }
                i += 1;
            }
            let target =
                target.ok_or_else(|| CoreError::new("export requires <theme_or_dir>"))?;
            let out = out.ok_or_else(|| CoreError::new("export requires --out <dir>"))?;
            Ok(Command::Export {
                target,
                scale,
                out,
            })
        }
        "apply" => {
            let mut target: Option<String> = None;
            let mut scale = CursorScale::default();
            let mut scale_seen = false;
            let mut i = 0;
            while i < rest.len() {
                let arg = &rest[i];
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                } else if arg == "--scale" || arg.starts_with("--scale=") {
                    if scale_seen {
                        return Err(CoreError::new("--scale specified more than once"));
                    }
                    let raw = take_value(rest, &mut i, arg, "--scale")?;
                    scale = CursorScale::parse_strict(&raw)
                        .map_err(|err| CoreError::new(err.to_string()))?;
                    scale_seen = true;
                } else if arg.starts_with('-') {
                    return Err(CoreError::new(format!(
                        "unknown option for apply: `{arg}`"
                    )));
                } else if target.is_none() {
                    target = Some(arg.clone());
                } else {
                    return Err(CoreError::new(format!(
                        "unexpected argument for apply: `{arg}`"
                    )));
                }
                i += 1;
            }
            let target = target.ok_or_else(|| CoreError::new("apply requires <theme_or_dir>"))?;
            Ok(Command::Apply { target, scale })
        }
        "restore" => {
            if let Some(arg) = rest.first() {
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                }
                return Err(CoreError::new(format!(
                    "restore accepts no arguments (found `{arg}`)"
                )));
            }
            Ok(Command::Restore)
        }
        "status" => {
            if let Some(arg) = rest.first() {
                if arg == "--help" || arg == "-h" {
                    return Ok(Command::Help);
                }
                return Err(CoreError::new(format!(
                    "status accepts no arguments (found `{arg}`)"
                )));
            }
            Ok(Command::Status)
        }
        other => Err(CoreError::new(format!(
            "unknown subcommand `{other}` (try --help)"
        ))),
    }
}

pub fn data_root() -> PathBuf {
    if let Ok(value) = env::var("PAW_CURSOR_DATA_DIR") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    if let Ok(value) = env::var("LOCALAPPDATA") {
        if !value.trim().is_empty() {
            return PathBuf::from(value).join("PawCursor");
        }
    }
    env::temp_dir().join("PawCursor")
}

fn resolve_theme(spec: &str, themes_root: &Path) -> Result<Theme, CoreError> {
    let path = Path::new(spec);
    if path.is_dir() {
        return Theme::load_dir(path).map_err(|err| CoreError::new(err.to_string()));
    }
    let catalog = ThemeCatalog::load(Some(themes_root));
    catalog
        .find(spec)
        .cloned()
        .ok_or_else(|| CoreError::new(format!("unknown theme id or directory: `{spec}`")))
}

fn run_list(themes_dir: Option<PathBuf>) -> Result<(), CoreError> {
    let root = themes_dir.unwrap_or_else(|| data_root().join("Themes"));
    let catalog = ThemeCatalog::load(Some(&root));
    for theme in &catalog.themes {
        println!("{}\t{}\t{}", theme.id, theme.name, theme.source.label());
    }
    for (id, err) in &catalog.failures {
        eprintln!("warning: skipped theme `{id}`: {err}");
    }
    Ok(())
}

fn run_validate(dir: &Path) -> Result<(), CoreError> {
    let theme = Theme::load_dir(dir).map_err(|err| CoreError::new(err.to_string()))?;
    validate_theme(&theme, CursorScale::default()).map_err(|err| CoreError::new(err.to_string()))?;
    println!(
        "OK: {} ({}) - 12 states verified (11 .cur + wait.ani)",
        theme.id, theme.name
    );
    Ok(())
}

fn run_export(target: &str, scale: CursorScale, out: &Path) -> Result<(), CoreError> {
    let themes_root = data_root().join("Themes");
    let theme = resolve_theme(target, &themes_root)?;
    let files = export_theme_to_dir(&theme, scale, out)
        .map_err(|err| CoreError::new(err.to_string()))?;
    println!(
        "Exported {} files for {} ({}) at scale {} to {}",
        files.len(),
        theme.id,
        theme.name,
        scale.value(),
        out.display()
    );
    for file in &files {
        println!("  {} ({} bytes)", file.name, file.size);
    }
    Ok(())
}

#[cfg(windows)]
fn run_apply(target: &str, scale: CursorScale) -> Result<(), CoreError> {
    let root = data_root();
    let themes_root = root.join("Themes");
    let theme = resolve_theme(target, &themes_root)?;
    let mut registry =
        paw_cursor_core::windows_registry::WindowsCursorRegistry::with_data_root(&root);
    let outcome = apply_theme(&theme, scale, &root, &mut registry, ApplyOptions::default())
        .map_err(|err| CoreError::new(err.to_string()))?;
    let config_path = Config::path_in(&root);
    let mut config = Config::load(&config_path);
    config.selected_theme_id = Some(theme.id.clone());
    config.cursor_scale = scale.value();
    config
        .save(&config_path)
        .map_err(|err| CoreError::new(err.to_string()))?;
    println!(
        "Applied {} ({}) at scale {}",
        outcome.theme_id, outcome.theme_name, outcome.scale
    );
    println!("Generation directory: {}", outcome.gen_dir.display());
    println!("Backup: {}", outcome.backup_path.display());
    Ok(())
}

#[cfg(not(windows))]
fn run_apply(_target: &str, _scale: CursorScale) -> Result<(), CoreError> {
    Err(CoreError::new(
        "apply is only supported on Windows 10/11; no registry or system cursors were changed",
    ))
}

#[cfg(windows)]
fn run_restore() -> Result<(), CoreError> {
    let root = data_root();
    let mut registry =
        paw_cursor_core::windows_registry::WindowsCursorRegistry::with_data_root(&root);
    let outcome =
        restore_theme(&root, &mut registry).map_err(|err| CoreError::new(err.to_string()))?;
    println!(
        "Restored system cursors (previous theme: {} ({})) from {}",
        outcome.restored_theme_name,
        outcome.restored_theme_id,
        outcome.backup_path.display()
    );
    Ok(())
}

#[cfg(not(windows))]
fn run_restore() -> Result<(), CoreError> {
    Err(CoreError::new(
        "restore is only supported on Windows 10/11; no registry or system cursors were changed",
    ))
}

fn run_status() -> Result<(), CoreError> {
    let root = data_root();
    let config_path = Config::path_in(&root);
    let config = Config::load(&config_path);
    let backup = load_backup(&root).map_err(|err| CoreError::new(err.to_string()))?;
    println!("Data dir: {}", root.display());
    println!(
        "Config: selected_theme={} cursor_scale={} keep_cursor_on_quit={}",
        config.selected_theme_id.as_deref().unwrap_or("(none)"),
        config.cursor_scale,
        config.keep_cursor_on_quit
    );
    match backup {
        Some(backup) if backup.active => {
            println!("Backup: active ({})", backup_path(&root).display());
            println!(
                "Active theme: {} ({})",
                backup.active_theme_name, backup.active_theme_id
            );
            println!("Active scale: {}", backup.active_scale);
            println!("Generation dir: {}", backup.active_gen_dir);
        }
        Some(backup) => {
            println!("Backup: inactive ({})", backup_path(&root).display());
            println!("Active theme: none");
            println!(
                "Last theme: {} ({})",
                backup.active_theme_name, backup.active_theme_id
            );
            println!("Active scale: none");
            println!("Generation dir: none");
        }
        None => {
            println!("Backup: none ({})", backup_path(&root).display());
            println!("Active theme: none");
            println!("Active scale: none");
            println!("Generation dir: none");
        }
    }
    Ok(())
}

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("error: {err}");
            1
        }
    }
}

fn run_inner(args: &[String]) -> Result<(), CoreError> {
    let command = parse_command(args)?;
    match command {
        Command::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Command::List { themes_dir } => run_list(themes_dir),
        Command::Validate { dir } => run_validate(&dir),
        Command::Export {
            target,
            scale,
            out,
        } => run_export(&target, scale, &out),
        Command::Apply { target, scale } => run_apply(&target, scale),
        Command::Restore => run_restore(),
        Command::Status => run_status(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_all_subcommands_and_defaults() {
        assert_eq!(parse_command(&strings(&["--help"])).unwrap(), Command::Help);
        assert_eq!(
            parse_command(&strings(&["list"])).unwrap(),
            Command::List { themes_dir: None }
        );
        assert_eq!(
            parse_command(&strings(&["list", "--themes-dir", "/tmp/themes"])).unwrap(),
            Command::List {
                themes_dir: Some(PathBuf::from("/tmp/themes"))
            }
        );
        assert_eq!(
            parse_command(&strings(&["validate", "art/orange"])).unwrap(),
            Command::Validate {
                dir: PathBuf::from("art/orange")
            }
        );
        assert_eq!(
            parse_command(&strings(&["export", "orange", "--out", "out"])).unwrap(),
            Command::Export {
                target: "orange".into(),
                scale: CursorScale::default(),
                out: PathBuf::from("out"),
            }
        );
        assert_eq!(
            parse_command(&strings(&[
                "export",
                "orange",
                "--scale=0.75",
                "--out",
                "out"
            ]))
            .unwrap(),
            Command::Export {
                target: "orange".into(),
                scale: CursorScale::new_clamped(0.75),
                out: PathBuf::from("out"),
            }
        );
        assert_eq!(
            parse_command(&strings(&["apply", "black", "--scale", "0.5"])).unwrap(),
            Command::Apply {
                target: "black".into(),
                scale: CursorScale::new_clamped(0.5),
            }
        );
        assert_eq!(
            parse_command(&strings(&["restore"])).unwrap(),
            Command::Restore
        );
        assert_eq!(
            parse_command(&strings(&["status"])).unwrap(),
            Command::Status
        );
    }

    #[test]
    fn rejects_invalid_scale_and_missing_arguments() {
        for bad in ["abc", "NaN", "inf", "-inf", "0.49", "1.01", "2", "-1"] {
            let result = parse_command(&strings(&[
                "export", "orange", "--scale", bad, "--out", "out",
            ]));
            assert!(result.is_err(), "expected scale `{bad}` to be rejected");
            let result = parse_command(&strings(&["apply", "orange", "--scale", bad]));
            assert!(result.is_err(), "expected apply scale `{bad}` to be rejected");
        }
        assert!(parse_command(&strings(&[])).is_err());
        assert!(parse_command(&strings(&["nope"])).is_err());
        assert!(parse_command(&strings(&["validate"])).is_err());
        assert!(parse_command(&strings(&["validate", "a", "b"])).is_err());
        assert!(parse_command(&strings(&["export", "orange", "--out"])).is_err());
        assert!(parse_command(&strings(&["export", "orange", "--scale", "0.5"])).is_err());
        assert!(parse_command(&strings(&["export", "--out", "out"])).is_err());
        assert!(parse_command(&strings(&["apply"])).is_err());
        assert!(parse_command(&strings(&["restore", "extra"])).is_err());
    }
}
