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
}
