pub const CURSORS_SUBKEY: &str = "Control Panel\\Cursors";
pub const SCHEME_SOURCE_VALUE: &str = "Scheme Source";
/// In the registry this is the unnamed default value, shown as `(Default)`.
pub const DEFAULT_VALUE_NAME: &str = "";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotDef {
    /// Registry value name under `HKCU\Control Panel\Cursors`.
    pub role: &'static str,
    /// Logical state exported from a theme.
    pub state: &'static str,
    /// File exported for that state.
    pub file: &'static str,
}

/// Strict order copied from `tools/build_assets.py::WINDOWS_SCHEME_ROLES`.
pub const SLOT_DEFS: [SlotDef; 17] = [
    SlotDef { role: "Arrow", state: "arrow", file: "arrow.cur" },
    SlotDef { role: "Help", state: "help", file: "help.cur" },
    SlotDef { role: "AppStarting", state: "wait", file: "wait.ani" },
    SlotDef { role: "Wait", state: "wait", file: "wait.ani" },
    SlotDef { role: "crosshair", state: "crosshair", file: "crosshair.cur" },
    SlotDef { role: "IBeam", state: "text", file: "text.cur" },
    SlotDef { role: "NWPen", state: "text", file: "text.cur" },
    SlotDef { role: "No", state: "not-allowed", file: "not-allowed.cur" },
    SlotDef { role: "SizeNS", state: "resize-ns", file: "resize-ns.cur" },
    SlotDef { role: "SizeWE", state: "resize-ew", file: "resize-ew.cur" },
    SlotDef { role: "SizeNWSE", state: "resize-nwse", file: "resize-nwse.cur" },
    SlotDef { role: "SizeNESW", state: "resize-nesw", file: "resize-nesw.cur" },
    SlotDef { role: "SizeAll", state: "grab-open", file: "grab-open.cur" },
    SlotDef { role: "UpArrow", state: "arrow", file: "arrow.cur" },
    SlotDef { role: "Hand", state: "link", file: "link.cur" },
    SlotDef { role: "Pin", state: "arrow", file: "arrow.cur" },
    SlotDef { role: "Person", state: "arrow", file: "arrow.cur" },
];

// ---------------------------------------------------------------------------
// SetSystemCursor fallback mapping
// ---------------------------------------------------------------------------
//
// `SetSystemCursor(hcur, OCR_*)` system cursor IDs. Values follow the Win32
// `OCR_*` constants in windows-sys; `OCR_PEN`, `OCR_PIN` and `OCR_PERSON` are
// not exported by windows-sys 0.59, so their documented numeric values are
// defined here directly.
pub const OCR_NORMAL: u32 = 32512;
pub const OCR_IBEAM: u32 = 32513;
pub const OCR_WAIT: u32 = 32514;
pub const OCR_CROSS: u32 = 32515;
pub const OCR_UP: u32 = 32516;
pub const OCR_PEN: u32 = 32631;
pub const OCR_SIZENWSE: u32 = 32642;
pub const OCR_SIZENESW: u32 = 32643;
pub const OCR_SIZEWE: u32 = 32644;
pub const OCR_SIZENS: u32 = 32645;
pub const OCR_SIZEALL: u32 = 32646;
pub const OCR_NO: u32 = 32648;
pub const OCR_HAND: u32 = 32649;
pub const OCR_APPSTARTING: u32 = 32650;
pub const OCR_HELP: u32 = 32651;
pub const OCR_PIN: u32 = 32671;
pub const OCR_PERSON: u32 = 32672;

/// Fallback target for each of the 17 cursor slots: the `SetSystemCursor` OCR
/// id and the Windows default `%SystemRoot%\Cursors\aero_*.cur/.ani` file
/// used when the restored registry value is absent/empty (system default).
///
/// Default file table (all relative to `%SystemRoot%\Cursors\`):
/// - Arrow      -> aero_arrow.cur
/// - Help       -> aero_helpsel.cur
/// - AppStarting-> aero_working.ani
/// - Wait       -> aero_busy.ani
/// - crosshair  -> (none; built-in system cursor, registry value is empty)
/// - IBeam      -> (none; built-in system cursor, registry value is empty)
/// - NWPen      -> aero_pen.cur
/// - No         -> aero_unavail.cur
/// - SizeNS     -> aero_ns.cur
/// - SizeWE     -> aero_ew.cur
/// - SizeNWSE   -> aero_nwse.cur
/// - SizeNESW   -> aero_nesw.cur
/// - SizeAll    -> aero_move.cur
/// - UpArrow    -> aero_up.cur
/// - Hand       -> aero_link.cur
/// - Pin        -> aero_pin.cur
/// - Person     -> aero_person.cur
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotCursorTarget {
    pub role: &'static str,
    pub ocr: u32,
    pub default_file: Option<&'static str>,
}

pub const SLOT_CURSOR_TARGETS: [SlotCursorTarget; 17] = [
    SlotCursorTarget { role: "Arrow", ocr: OCR_NORMAL, default_file: Some("aero_arrow.cur") },
    SlotCursorTarget { role: "Help", ocr: OCR_HELP, default_file: Some("aero_helpsel.cur") },
    SlotCursorTarget { role: "AppStarting", ocr: OCR_APPSTARTING, default_file: Some("aero_working.ani") },
    SlotCursorTarget { role: "Wait", ocr: OCR_WAIT, default_file: Some("aero_busy.ani") },
    SlotCursorTarget { role: "crosshair", ocr: OCR_CROSS, default_file: None },
    SlotCursorTarget { role: "IBeam", ocr: OCR_IBEAM, default_file: None },
    SlotCursorTarget { role: "NWPen", ocr: OCR_PEN, default_file: Some("aero_pen.cur") },
    SlotCursorTarget { role: "No", ocr: OCR_NO, default_file: Some("aero_unavail.cur") },
    SlotCursorTarget { role: "SizeNS", ocr: OCR_SIZENS, default_file: Some("aero_ns.cur") },
    SlotCursorTarget { role: "SizeWE", ocr: OCR_SIZEWE, default_file: Some("aero_ew.cur") },
    SlotCursorTarget { role: "SizeNWSE", ocr: OCR_SIZENWSE, default_file: Some("aero_nwse.cur") },
    SlotCursorTarget { role: "SizeNESW", ocr: OCR_SIZENESW, default_file: Some("aero_nesw.cur") },
    SlotCursorTarget { role: "SizeAll", ocr: OCR_SIZEALL, default_file: Some("aero_move.cur") },
    SlotCursorTarget { role: "UpArrow", ocr: OCR_UP, default_file: Some("aero_up.cur") },
    SlotCursorTarget { role: "Hand", ocr: OCR_HAND, default_file: Some("aero_link.cur") },
    SlotCursorTarget { role: "Pin", ocr: OCR_PIN, default_file: Some("aero_pin.cur") },
    SlotCursorTarget { role: "Person", ocr: OCR_PERSON, default_file: Some("aero_person.cur") },
];

pub fn cursor_target_for_role(role: &str) -> Option<&'static SlotCursorTarget> {
    SLOT_CURSOR_TARGETS
        .iter()
        .find(|target| ascii_eq_ignore_case(target.role, role))
}

/// Pure helper for the default file path table, useful in tests.
pub fn default_system_cursor_path_with_root(role: &str, system_root: &str) -> Option<String> {
    let target = cursor_target_for_role(role)?;
    let default_file = target.default_file?;
    let root = system_root.trim_end_matches(['\\', '/']);
    Some(format!("{root}\\Cursors\\{default_file}"))
}

/// Resolve the system-default cursor file under `%SystemRoot%\Cursors\`.
pub fn default_system_cursor_path(role: &str) -> Option<std::path::PathBuf> {
    let root = std::env::var("SystemRoot")
        .or_else(|_| std::env::var("SYSTEMROOT"))
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| r"C:\Windows".to_string());
    default_system_cursor_path_with_root(role, &root).map(std::path::PathBuf::from)
}

/// ASCII-only case-insensitive comparison, as Windows value names behave.
pub fn ascii_eq_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Case-insensitive slot lookup by registry role name.
pub fn find_slot_def(role: &str) -> Option<&'static SlotDef> {
    SLOT_DEFS
        .iter()
        .find(|slot| ascii_eq_ignore_case(slot.role, role))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_roles_match_tools_build_assets_order() {
        let roles: Vec<&str> = SLOT_DEFS.iter().map(|s| s.role).collect();
        assert_eq!(
            roles,
            vec![
                "Arrow",
                "Help",
                "AppStarting",
                "Wait",
                "crosshair",
                "IBeam",
                "NWPen",
                "No",
                "SizeNS",
                "SizeWE",
                "SizeNWSE",
                "SizeNESW",
                "SizeAll",
                "UpArrow",
                "Hand",
                "Pin",
                "Person",
            ]
        );
        assert_eq!(SLOT_DEFS.len(), 17);
    }

    #[test]
    fn slot_lookup_is_ascii_case_insensitive() {
        assert_eq!(find_slot_def("arrow").unwrap().role, "Arrow");
        assert_eq!(find_slot_def("ARROW").unwrap().role, "Arrow");
        assert_eq!(find_slot_def("crosshair").unwrap().state, "crosshair");
        assert_eq!(find_slot_def("CROSSHAIR").unwrap().role, "crosshair");
        assert_eq!(find_slot_def("appstarting").unwrap().file, "wait.ani");
        assert!(find_slot_def("does-not-exist").is_none());
    }

    #[test]
    fn all_slot_files_are_exported_states() {
        for slot in SLOT_DEFS {
            assert!(slot.file.ends_with(".cur") || slot.file.ends_with(".ani"));
        }
        assert_eq!(
            SLOT_DEFS.iter().filter(|s| s.state == "wait").count(),
            2
        );
        assert_eq!(
            SLOT_DEFS.iter().filter(|s| s.file == "arrow.cur").count(),
            4
        );
    }

    #[test]
    fn cursor_targets_cover_all_17_slots_with_expected_ocr_ids_and_defaults() {
        assert_eq!(SLOT_CURSOR_TARGETS.len(), 17);
        for slot in SLOT_DEFS {
            let target = cursor_target_for_role(slot.role)
                .unwrap_or_else(|| panic!("missing fallback target for {}", slot.role));
            assert_eq!(target.role, slot.role);
            if let Some(file) = target.default_file {
                assert!(file.ends_with(".cur") || file.ends_with(".ani"));
            }
        }
        let expected = [
            ("Arrow", 32512u32, Some("aero_arrow.cur")),
            ("Help", 32651, Some("aero_helpsel.cur")),
            ("AppStarting", 32650, Some("aero_working.ani")),
            ("Wait", 32514, Some("aero_busy.ani")),
            ("crosshair", 32515, None),
            ("IBeam", 32513, None),
            ("NWPen", 32631, Some("aero_pen.cur")),
            ("No", 32648, Some("aero_unavail.cur")),
            ("SizeNS", 32645, Some("aero_ns.cur")),
            ("SizeWE", 32644, Some("aero_ew.cur")),
            ("SizeNWSE", 32642, Some("aero_nwse.cur")),
            ("SizeNESW", 32643, Some("aero_nesw.cur")),
            ("SizeAll", 32646, Some("aero_move.cur")),
            ("UpArrow", 32516, Some("aero_up.cur")),
            ("Hand", 32649, Some("aero_link.cur")),
            ("Pin", 32671, Some("aero_pin.cur")),
            ("Person", 32672, Some("aero_person.cur")),
        ];
        assert_eq!(expected.len(), SLOT_CURSOR_TARGETS.len());
        for (role, ocr, file) in expected {
            let target = cursor_target_for_role(role).unwrap();
            assert_eq!(target.ocr, ocr, "OCR id for {role}");
            assert_eq!(target.default_file, file, "default file for {role}");
        }
        assert_eq!(
            default_system_cursor_path_with_root("Wait", r"C:\Windows\"),
            Some(r"C:\Windows\Cursors\aero_busy.ani".to_string())
        );
        assert_eq!(
            default_system_cursor_path_with_root("SizeWE", r"C:\Windows\"),
            Some(r"C:\Windows\Cursors\aero_ew.cur".to_string())
        );
        assert_eq!(default_system_cursor_path_with_root("IBeam", r"C:\Windows"), None);
        assert_eq!(default_system_cursor_path_with_root("crosshair", r"C:\Windows"), None);
    }
}
