pub mod ani;
pub mod config;
pub mod cur;
pub mod diagnostics;
pub mod embedded;
pub mod error;
pub mod export;
pub mod fsutil;
pub mod i18n;
pub mod icon;
pub mod image;
pub mod manifest;
pub mod pathutil;
pub mod preview;
pub mod registry;
pub mod rules;
pub mod scale;
pub mod slots;
pub mod state;
pub mod theme;
pub mod update;

#[cfg(windows)]
pub mod windows_registry;

pub use ani::{encode_ani_from_frames, frame_jiffies, verify_ani, AniInfo, DEFAULT_ANI_SIZES};
pub use config::{
    AppearanceMode, Config, Language, UpdateChannel, CONFIG_FILE_NAME, DEFAULT_KEEP_CURSOR_ON_QUIT,
};
pub use cur::{encode_cur_from_rgba, verify_cur, CurEntryInfo, CurInfo, DEFAULT_CUR_SIZES};
pub use error::{CoreError, Result};
pub use export::{
    encode_state_bytes, export_theme_bytes, export_theme_to_dir, file_name_for_state,
    validate_theme, ExportedFile,
};
pub use i18n::{
    builtin_theme_name, builtin_theme_names, format_cursor_failure, theme_display_name, tr,
    BUILTIN_NAMES,
};
pub use icon::{encode_ico_from_rgba, encode_icon_dib};
pub use image::{decode_png, render_canvas, resize_premultiplied, RenderedCanvas, RgbaImage};
pub use preview::{
    alpha_bbox, decode_preview_png, load_theme_preview, load_theme_wait_animation,
    optical_center_offset, AlphaBoundingBox, OpticalOffset, PreviewImage, WaitAnimation,
    PREVIEW_STATES,
};
pub use manifest::{CursorSpec, HotSpot, PawManifest};
pub use pathutil::{expand_env_vars, expand_env_vars_with, strip_verbatim_prefix};
pub use registry::{
    active_dir, apply_theme, apply_theme_checked, backup_path, cleanup_generation_dirs,
    load_backup, next_gen_seq, restore_theme, save_backup, snapshot_registry, ApplyOptions,
    ApplyOutcome, Backup,
    CursorRegistry, MockRegistry, RegStringKind, RegStringValue, RestoreOutcome,
    SchemeSourceBackup, SlotBackup, StringBackup,
};
pub use rules::{
    PreferenceEffect, PreferenceKind, QuitPlan, ScaleEffect, SessionState, StartupState,
    GRID_CELLS, GRID_COLUMNS, GRID_ROWS,
};
pub use scale::{effective_content_size, hotspot_for_canvas, CursorScale};
pub use slots::{
    cursor_target_for_role, default_system_cursor_path, default_system_cursor_path_with_root,
    find_slot_def, SlotCursorTarget, SlotDef, CURSORS_SUBKEY, DEFAULT_VALUE_NAME,
    SCHEME_SOURCE_VALUE, SLOT_CURSOR_TARGETS, SLOT_DEFS,
};
pub use state::{
    format_run_command, op_is_current, quit_action, read_autostart_command, run_command_matches,
    should_restore_on_quit, should_show_tray_hint, unquote_executable, update_autostart, OpGen,
    QuitAction, ScaleDebouncer, RUN_SUBKEY, RUN_VALUE_NAME, SCALE_DEBOUNCE_MS,
};
pub use theme::{
    Theme, ThemeCatalog, ThemeSource, BUILTIN_ORDER, STATIC_STATES, WAIT_STATE, WINDOWS_STATES,
};
pub use update::{
    decide_update, is_update_available, parse_releases_json, ReleaseInfo, UpdateDecision, Version,
    CURRENT_VERSION, GITHUB_REPO, RELEASES_API_URL, RELEASES_PAGE_URL,
};
