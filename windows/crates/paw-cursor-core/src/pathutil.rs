use std::path::Path;

/// Strip the Win32 verbatim prefix `\\?\` (and `\\?\UNC\`) so paths written to
/// the registry or a `Run` command never contain verbatim names.
pub fn strip_verbatim_prefix(input: &str) -> String {
    if let Some(rest) = input.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = input.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        input.to_string()
    }
}

pub fn strip_verbatim_prefix_path(path: &Path) -> String {
    strip_verbatim_prefix(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_drive_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\C:\Users\cat\AppData\Local\PawCursor\arrow.cur"),
            r"C:\Users\cat\AppData\Local\PawCursor\arrow.cur"
        );
    }

    #[test]
    fn strips_unc_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\server\share\paw\arrow.cur"),
            r"\\server\share\paw\arrow.cur"
        );
    }

    #[test]
    fn leaves_normal_paths_unchanged() {
        assert_eq!(strip_verbatim_prefix(r"C:\Windows\Cursors"), r"C:\Windows\Cursors");
        assert_eq!(strip_verbatim_prefix("relative/path.png"), "relative/path.png");
        assert_eq!(strip_verbatim_prefix(""), "");
    }
}
