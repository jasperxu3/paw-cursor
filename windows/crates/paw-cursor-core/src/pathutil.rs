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

/// Expand Windows-style `%VAR%` environment references in registry cursor
/// paths. Unknown variables are left untouched like ExpandEnvironmentStringsW.
pub fn expand_env_vars(input: &str) -> String {
    expand_env_vars_with(input, |name| std::env::var(name).ok())
}

pub fn expand_env_vars_with<F>(input: &str, lookup: F) -> String
where
    F: Fn(&str) -> Option<String>,
{
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push('%');
            rest = after;
            continue;
        };
        let name = &after[..end];
        if !name.is_empty() {
            if let Some(value) = lookup(name) {
                out.push_str(&value);
                rest = &after[end + 1..];
                continue;
            }
        }
        // Keep the original `%NAME%` token when the variable is unknown.
        out.push('%');
        out.push_str(name);
        out.push('%');
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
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

    #[test]
    fn expands_known_env_vars_and_preserves_unknown_tokens() {
        let expanded = expand_env_vars_with(
            r"%SystemRoot%\Cursors\aero_arrow.cur;%UNKNOWN%\x",
            |name| match name {
                "SystemRoot" => Some(r"C:\Windows".to_string()),
                _ => None,
            },
        );
        assert_eq!(
            expanded,
            r"C:\Windows\Cursors\aero_arrow.cur;%UNKNOWN%\x"
        );
        assert_eq!(
            expand_env_vars_with("no vars", |_| Some("x".into())),
            "no vars"
        );
    }
}
