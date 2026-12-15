pub mod ani;
pub mod config;
pub mod cur;
pub mod embedded;
pub mod error;
pub mod export;
pub mod fsutil;
pub mod image;
pub mod manifest;
pub mod pathutil;
pub mod registry;
pub mod scale;
pub mod slots;
pub mod state;
pub mod theme;

#[cfg(windows)]
pub mod windows_registry;

pub use ani::{encode_ani_from_frames, frame_jiffies, verify_ani, AniInfo, DEFAULT_ANI_SIZES};
pub use config::Config;
pub use cur::{encode_cur_from_rgba, verify_cur, CurEntryInfo, CurInfo, DEFAULT_CUR_SIZES};
pub use error::{CoreError, Result};
pub use export::{
    encode_state_bytes, export_theme_bytes, export_theme_to_dir, file_name_for_state,
    validate_theme, ExportedFile,
};
pub use image::{decode_png, render_canvas, resize_premultiplied, RenderedCanvas, RgbaImage};
pub use manifest::{CursorSpec, HotSpot, PawManifest};
pub use pathutil::strip_verbatim_prefix;
pub use registry::{
    active_dir, apply_theme, backup_path, cleanup_generation_dirs, load_backup, next_gen_seq,
    restore_theme, save_backup, snapshot_registry, ApplyOptions, ApplyOutcome, Backup,
    CursorRegistry, MockRegistry, RegStringKind, RegStringValue, RestoreOutcome,
    SchemeSourceBackup, SlotBackup, StringBackup,
};
pub use scale::{effective_content_size, hotspot_for_canvas, CursorScale};
pub use slots::{
    find_slot_def, SlotDef, CURSORS_SUBKEY, DEFAULT_VALUE_NAME, SCHEME_SOURCE_VALUE, SLOT_DEFS,
};
pub use state::{
    format_run_command, op_is_current, quit_action, run_command_matches, should_restore_on_quit,
    unquote_executable, OpGen, QuitAction, ScaleDebouncer, SCALE_DEBOUNCE_MS,
};
pub use theme::{
    Theme, ThemeCatalog, ThemeSource, BUILTIN_ORDER, STATIC_STATES, WAIT_STATE, WINDOWS_STATES,
};
