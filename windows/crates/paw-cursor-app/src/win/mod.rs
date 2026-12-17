#![allow(clippy::missing_safety_doc)]

pub mod gdi;
pub mod http;
pub mod render;
pub mod worker;

use crate::ui::{
    footer_settings_label_key, hover_hit_with_metrics, main_layout_for, panel_geometry_for,
    pt_from_scale, pt_from_slider_x, scale_from_pt, settings_layout_for, shadow_margin_px, Hit,
    PanelGeometry, Pressed, PreviewState, UiMetrics, UiState, UpdateUi, View, WINDOW_HEIGHT,
    WINDOW_WIDTH,
};
use crate::op_events::{ApplyResult, PendingOps, RestoreResult};
use crate::palette::Palette;
use crate::repaint::RepaintGate;
use crate::shadow_cache::{ShadowCache, ShadowCacheKey};
use crate::tray_icon::tray_icon_size_for_metric;
use crate::tray_retry::{TrayRetryState, TRAY_RETRY_INTERVAL_MS};
use gdi::{destroy_icon, hicon_from_rgba, init_gdiplus, render_tray_icon, shutdown_gdiplus, wide};
use paw_cursor_core::windows_registry::WindowsCursorRegistry;
use paw_cursor_core::{
    format_cursor_failure, load_backup, read_autostart_command, run_command_matches,
    should_show_tray_hint, strip_verbatim_prefix, tr, Config, CursorScale, Language,
    ScaleDebouncer, SessionState, Theme, ThemeCatalog, UpdateChannel, UpdateDecision,
};
use core::ffi::c_void;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use worker::{AppEvent, WorkerCmd, WorkerHandle, WM_APP_EVENT, WM_APP_SHOW, WM_APP_TRAY};

const WINDOW_CLASS_TRAY: &str = "PawCursorTrayHost";
const WINDOW_CLASS_PANEL: &str = "PawCursorPanel";
const MUTEX_NAME: &str = "Local\\PawCursorSingleInstance";
const TIMER_ID: usize = 1;
const ANIM_TIMER_ID: usize = 2;
const TRAY_RETRY_TIMER_ID: usize = 3;
const WM_APP_PRESENT: u32 = WM_APP + 4;
const TRAY_ID: u32 = 1;
const MENU_OPEN: usize = 1001;
const MENU_RESTORE: usize = 1002;
const MENU_QUIT: usize = 1003;

pub static APP_ICON_48: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_icon_48.rgba"));
static APP_ICON_32: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_icon_32.rgba"));
static APP_PTR: AtomicPtr<RefCell<App>> = AtomicPtr::new(null_mut());

struct PanelSurface {
    card: Vec<u8>,
    card_w: i32,
    card_h: i32,
    layer_dc: HDC,
    layer_bmp: HBITMAP,
    layer_old: HGDIOBJ,
    layer_bits: *mut u8,
    win_w: i32,
    win_h: i32,
    margin: i32,
    scale: f32,
}

enum MouseUpAction {
    None,
    ReleaseCapture,
    Click(Hit),
}

impl Drop for PanelSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.layer_old.is_null() {
                SelectObject(self.layer_dc, self.layer_old);
            }
            if !self.layer_bmp.is_null() {
                DeleteObject(self.layer_bmp);
            }
            if !self.layer_dc.is_null() {
                DeleteDC(self.layer_dc);
            }
        }
    }
}

impl PanelSurface {
    fn new(card_w: i32, card_h: i32, scale: f32) -> Option<Self> {
        let margin = shadow_margin_px(scale);
        let win_w = card_w + margin * 2;
        let win_h = card_h + margin * 2;
        let layer_dc = unsafe { CreateCompatibleDC(null_mut()) };
        if layer_dc.is_null() {
            return None;
        }
        let mut bmi: BITMAPINFO = unsafe { zeroed() };
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = win_w;
        bmi.bmiHeader.biHeight = -win_h; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let layer_bmp = unsafe {
            CreateDIBSection(layer_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0)
        };
        if layer_bmp.is_null() || bits.is_null() {
            unsafe {
                DeleteDC(layer_dc);
            }
            return None;
        }
        let layer_old = unsafe { SelectObject(layer_dc, layer_bmp) };
        Some(Self {
            card: vec![0u8; card_w as usize * card_h as usize * 4],
            card_w,
            card_h,
            layer_dc,
            layer_bmp,
            layer_old,
            layer_bits: bits as *mut u8,
            win_w,
            win_h,
            margin,
            scale,
        })
    }
}

/// Opt the panel out of DWM open/close transitions so it appears instantly.
fn disable_dwm_transitions(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    let disabled: i32 = 1;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            &disabled as *const i32 as *const core::ffi::c_void,
            size_of::<i32>() as u32,
        );
    }
}

pub struct App {
    pub hinstance: HINSTANCE,
    pub host_hwnd: HWND,
    pub panel_hwnd: HWND,
    mutex: HANDLE,
    gdiplus_token: usize,
    taskbar_created_msg: u32,
    pub tray_icon: HICON,
    tray_added: bool,
    app_icon_fallback: Option<HICON>,
    pub scale: f32,
    pub config: Config,
    config_path: PathBuf,
    data_root: PathBuf,
    pub themes_root: PathBuf,
    pub catalog: ThemeCatalog,
    pub session: SessionState,
    pub ui: UiState,
    pub scale_pt: u32,
    pub metrics: UiMetrics,
    debouncer: ScaleDebouncer,
    press: Option<Pressed>,
    down_hit: Hit,
    pub hover: Hit,
    last_mouse: (f32, f32),
    scroll_drag_start_y: f32,
    scroll_drag_start_scroll: f32,
    popper_hide_at: Option<Instant>,
    toast_until: Option<Instant>,
    blur_guard_until: Option<Instant>,
    last_auto_hide_at: Option<Instant>,
    op_gen: Arc<AtomicU64>,
    worker: Option<WorkerHandle>,
    events: Arc<Mutex<Vec<AppEvent>>>,
    pub autostart: bool,
    pub preview: Option<paw_cursor_core::PreviewImage>,
    /// Looping `wait` frames for the preview stage (only loaded while "wait" is selected).
    pub wait_anim: Option<paw_cursor_core::WaitAnimation>,
    wait_anim_started: Instant,
    pub tiles: Vec<Option<paw_cursor_core::PreviewImage>>,
    pub active_theme_name: String,
    surface: Option<PanelSurface>,
    /// Shadow underlay kept across hide/show so reopening the panel does not
    /// recompute it unless its size, DPI scale, margin or light/dark mode changes.
    shadow: ShadowCache,
    repaint: RepaintGate,
    panel_margin_px: i32,
    tray_retry: TrayRetryState,
    tray_retry_timer_active: bool,
    tick_timer_active: bool,
    anim_timer_active: bool,
    anim_timer_interval_ms: u32,
    pending_ops: PendingOps,
    update_inflight: bool,
    update_seq: u64,
    exiting: bool,
}

fn data_root() -> PathBuf {
    if let Ok(value) = std::env::var("LOCALAPPDATA") {
        if !value.trim().is_empty() {
            return PathBuf::from(value).join("PawCursor");
        }
    }
    std::env::temp_dir().join("PawCursor")
}

fn current_exe_clean() -> String {
    std::env::current_exe()
        .map(|path| strip_verbatim_prefix(&path.to_string_lossy()))
        .unwrap_or_default()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ui_font_name(lang: Language) -> &'static str {
    match lang {
        Language::Zh => "Microsoft YaHei UI",
        Language::En => "Segoe UI",
    }
}

fn measure_ui_metrics(
    lang: Language,
    update: &UpdateUi,
    paw_active: bool,
    scale: f32,
    view: View,
) -> UiMetrics {
    let font = ui_font_name(lang);
    let restore_label = if paw_active {
        tr(lang, "restore.label")
    } else {
        tr(lang, "restore.active")
    };
    let restore_text_w = gdi::measure_text_width(restore_label, 10.5, true, font, scale);
    // Always measure the Settings label with Bold (the wider weight) so the
    // button never clips and its width does not jump when active toggles
    // between Regular and Bold.
    let settings_text_w = gdi::measure_text_width(
        tr(lang, footer_settings_label_key(view)),
        10.5,
        true,
        font,
        scale,
    );
    let update_label = crate::ui::update_button_label(lang, update);
    let update_text_w = gdi::measure_text_width(update_label, 10.5, true, font, scale);
    let size_reset_label = crate::ui::size_reset_label(lang);
    let size_reset_text_w =
        gdi::measure_text_width(&size_reset_label, 9.2, true, "Consolas", scale);
    UiMetrics {
        restore_w: crate::ui::restore_width(restore_text_w),
        footer_settings_w: crate::ui::footer_settings_width(settings_text_w),
        check_update_w: crate::ui::check_update_width(update_text_w),
        size_reset_w: crate::ui::size_reset_width(size_reset_text_w),
    }
}

fn run_key_state() -> Option<String> {
    let registry = WindowsCursorRegistry::new();
    read_autostart_command(&registry).ok().flatten()
}

fn app_cell() -> Option<&'static RefCell<App>> {
    let ptr = APP_PTR.load(Ordering::SeqCst);
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &*ptr })
    }
}

fn load_app_icon(hinstance: HINSTANCE) -> (HICON, Option<HICON>) {
    unsafe {
        let resource = LoadIconW(hinstance, 1usize as *const u16);
        if !resource.is_null() {
            return (resource, None);
        }
    }
    let pixels = APP_ICON_32.to_vec();
    if let Ok(image) = paw_cursor_core::RgbaImage::new(32, 32, pixels) {
        let icon = hicon_from_rgba(&image);
        if !icon.is_null() {
            return (icon, Some(icon));
        }
    }
    (null_mut(), None)
}

impl App {
    fn new(
        hinstance: HINSTANCE,
        host_hwnd: HWND,
        panel_hwnd: HWND,
        mutex: HANDLE,
        gdiplus_token: usize,
        app_icon_fallback: Option<HICON>,
    ) -> Self {
        let root = data_root();
        let config_path = Config::path_in(&root);
        let mut config = Config::load(&config_path);
        let backup_active = load_backup(&root)
            .ok()
            .flatten()
            .map(|backup| backup.active)
            .unwrap_or(false);
        let active_name = load_backup(&root)
            .ok()
            .flatten()
            .map(|backup| backup.active_theme_name)
            .unwrap_or_default();
        if !backup_active && config.selected_theme_id.is_some() {
            config.selected_theme_id = None;
            let _ = config.save(&config_path);
        }
        let session = SessionState::from_config(&config, backup_active);
        let scale_pt = pt_from_scale(config.cursor_scale);
        let autostart = run_key_state().is_some();
        let themes_root = root.join("Themes");
        let ui = UiState::default();
        let metrics = measure_ui_metrics(
            config.language,
            &ui.update,
            session.active,
            1.0,
            ui.view,
        );
        App {
            hinstance,
            host_hwnd,
            panel_hwnd,
            mutex,
            gdiplus_token,
            taskbar_created_msg: 0,
            tray_icon: null_mut(),
            tray_added: false,
            app_icon_fallback,
            scale: 1.0,
            config,
            config_path,
            data_root: root,
            themes_root,
            catalog: ThemeCatalog::builtin(),
            session,
            ui,
            scale_pt,
            metrics,
            debouncer: ScaleDebouncer::with_default_delay(),
            press: None,
            down_hit: Hit::None,
            hover: Hit::None,
            last_mouse: (0.0, 0.0),
            scroll_drag_start_y: 0.0,
            scroll_drag_start_scroll: 0.0,
            popper_hide_at: None,
            toast_until: None,
            blur_guard_until: None,
            last_auto_hide_at: None,
            op_gen: Arc::new(AtomicU64::new(0)),
            worker: None,
            events: Arc::new(Mutex::new(Vec::new())),
            autostart,
            preview: None,
            wait_anim: None,
            wait_anim_started: Instant::now(),
            tiles: Vec::new(),
            active_theme_name: active_name,
            surface: None,
            shadow: ShadowCache::new(),
            repaint: RepaintGate::new(),
            panel_margin_px: shadow_margin_px(1.0),
            tray_retry: TrayRetryState::new(),
            tray_retry_timer_active: false,
            tick_timer_active: false,
            anim_timer_active: false,
            anim_timer_interval_ms: 0,
            pending_ops: PendingOps::default(),
            update_inflight: false,
            update_seq: 0,
            exiting: false,
        }
    }

    fn lang(&self) -> Language {
        self.config.language
    }

    /// Milliseconds since the wait preview loop (re)started.
    pub fn wait_anim_elapsed_ms(&self) -> u64 {
        self.wait_anim_started.elapsed().as_millis() as u64
    }

    /// Request a repaint. Layered windows updated via `UpdateLayeredWindow`
    /// are not guaranteed to receive `WM_PAINT`, so post a custom message
    /// instead; `RepaintGate` merges bursts into at most one queued message.
    fn invalidate(&mut self) {
        if self.panel_hwnd.is_null() || !self.panel_visible() {
            return;
        }
        if !self.repaint.request() {
            return;
        }
        let posted = unsafe { PostMessageW(self.panel_hwnd, WM_APP_PRESENT, 0, 0) };
        if posted == 0 {
            self.repaint.cancel();
        }
    }

    fn panel_visible(&self) -> bool {
        !self.panel_hwnd.is_null() && unsafe { IsWindowVisible(self.panel_hwnd) } != 0
    }

    fn start_tick_timer(&mut self) {
        if self.tick_timer_active || self.host_hwnd.is_null() {
            return;
        }
        if unsafe { SetTimer(self.host_hwnd, TIMER_ID, 30, None) } != 0 {
            self.tick_timer_active = true;
        }
    }

    fn sync_animation_timer(&mut self) {
        let should_run = crate::ui::should_run_preview_animation(
            self.panel_visible(),
            self.ui.view,
            self.ui.preview,
            self.session.active, // paw_active: true while paw theme is enabled
            self.wait_anim.is_some(),
        );
        if should_run {
            let interval_ms = self
                .wait_anim
                .as_ref()
                .map(|animation| animation.timer_interval_ms())
                .unwrap_or(52);
            if self.anim_timer_active && self.anim_timer_interval_ms != interval_ms {
                if !self.host_hwnd.is_null() {
                    unsafe {
                        KillTimer(self.host_hwnd, ANIM_TIMER_ID);
                    }
                }
                self.anim_timer_active = false;
                self.anim_timer_interval_ms = 0;
            }
            if !self.anim_timer_active {
                if self.host_hwnd.is_null() {
                    return;
                }
                if unsafe { SetTimer(self.host_hwnd, ANIM_TIMER_ID, interval_ms, None) } != 0 {
                    self.anim_timer_active = true;
                    self.anim_timer_interval_ms = interval_ms;
                }
            }
        } else if !should_run && self.anim_timer_active {
            if !self.host_hwnd.is_null() {
                unsafe {
                    KillTimer(self.host_hwnd, ANIM_TIMER_ID);
                }
            }
            self.anim_timer_active = false;
            self.anim_timer_interval_ms = 0;
        }
    }

    fn stop_timers(&mut self) {
        if !self.host_hwnd.is_null() {
            unsafe {
                KillTimer(self.host_hwnd, TIMER_ID);
                KillTimer(self.host_hwnd, ANIM_TIMER_ID);
            }
        }
        self.tick_timer_active = false;
        self.anim_timer_active = false;
        self.anim_timer_interval_ms = 0;
    }

    fn set_toast(&mut self, message: String) {
        self.ui.toast = Some(message);
        self.toast_until = Some(Instant::now() + Duration::from_millis(2200));
        self.invalidate();
    }

    fn set_error(&mut self, message: String) {
        let lang = self.config.language;
        self.ui.banner_error = Some(format!("{}{}", tr(lang, "error.prefix"), message));
        self.invalidate();
    }

    fn set_error_raw(&mut self, message: String) {
        self.ui.banner_error = Some(message);
        self.invalidate();
    }

    fn save_config(&self) {
        if let Err(err) = self.config.save(&self.config_path) {
            // Non-modal: caller may also show this, but config failures are rare.
            eprintln!("PawCursor config save failed: {err}");
        }
    }

    fn resolve_theme(&self, id: &str) -> Option<Theme> {
        if let Some(theme) = self.catalog.find(id) {
            return Some(theme.clone());
        }
        let fresh = ThemeCatalog::load(Some(&self.themes_root));
        fresh.find(id).cloned()
    }

    fn refresh_catalog(&mut self) {
        self.catalog = ThemeCatalog::load(Some(&self.themes_root));
        self.tiles = self
            .catalog
            .themes
            .iter()
            .map(|theme| paw_cursor_core::load_theme_preview(theme, "arrow", 48).ok())
            .collect();
    }

    fn refresh_preview(&mut self) {
        self.preview = None;
        self.wait_anim = None;
        self.sync_animation_timer();
        if !self.session.active {
            return;
        }
        let Some(id) = self.session.selected_theme_id.clone() else {
            return;
        };
        if let Some(theme) = self.catalog.find(&id).cloned() {
            let state = self.ui.preview.key();
            self.preview = paw_cursor_core::load_theme_preview(&theme, state, 128).ok();
            if self.ui.preview == PreviewState::Wait {
                self.wait_anim = paw_cursor_core::load_theme_wait_animation(&theme, 128)
                    .ok()
                    .flatten();
                if let Some(animation) = self.wait_anim.as_mut() {
                    crate::preview_center::apply_union_optical_offset(&mut animation.frames);
                }
                self.wait_anim_started = Instant::now();
            }
        }
        self.sync_animation_timer();
    }

    fn submit_scale_apply(&mut self, value: f64) {
        self.config.cursor_scale = value;
        self.save_config();
        if !self.session.active {
            return;
        }
        let Some(id) = self.session.selected_theme_id.clone() else {
            return;
        };
        let Some(theme) = self.resolve_theme(&id) else {
            return;
        };
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(worker) = &self.worker {
            worker.send(WorkerCmd::Apply {
                ticket,
                theme: Box::new(theme),
                scale: CursorScale::new_clamped(value),
            });
        }
    }

    fn flush_pending_debounce(&mut self) {
        if let Some(value) = self.debouncer.flush_now() {
            self.submit_scale_apply(value);
        }
    }

    fn sync_autostart_on_open(&mut self) {
        let Some(existing) = run_key_state() else {
            self.autostart = false;
            return;
        };
        self.autostart = true;
        let exe = current_exe_clean();
        if exe.is_empty() {
            return;
        }
        let quoted = existing.trim().starts_with('"');
        if !run_command_matches(&existing, &exe) || !quoted {
            if let Some(worker) = &self.worker {
                worker.send(WorkerCmd::SetAutostart {
                    enable: true,
                    exe_path: exe,
                });
            }
        }
    }

    fn compute_hit(&self, x: f32, y: f32) -> Hit {
        hover_hit_with_metrics(
            self.ui.view,
            x,
            y,
            self.catalog.themes.len(),
            &self.ui,
            self.metrics,
        )
    }

    fn refresh_text_metrics(&mut self) {
        self.metrics = measure_ui_metrics(
            self.config.language,
            &self.ui.update,
            self.session.active,
            self.scale,
            self.ui.view,
        );
    }

    fn client_to_logical(&self, x_px: i32, y_px: i32) -> (f32, f32) {
        let margin = self.panel_margin_px as f32;
        (
            (x_px as f32 - margin) / self.scale,
            (y_px as f32 - margin) / self.scale,
        )
    }

    /// Render the current UI into the cached card buffer, compose the shadow +
    /// anti-aliased rounded card into the layered bitmap and push it with
    /// `UpdateLayeredWindow`. Bitmaps are only reallocated when the card size
    /// or DPI scale changes; the shadow underlay (owned by `App`) is reused
    /// across hide/show unless its size, DPI, margin or light/dark mode changes.
    ///
    /// `force` allows the synchronous pre-show submit while the panel window is
    /// still hidden; normal repaint messages only present when it is visible.
    fn present_panel(&mut self, window_pos: Option<(i32, i32)>, force: bool) {
        if self.panel_hwnd.is_null() || (!force && !self.panel_visible()) {
            return;
        }
        let scale = self.scale;
        let card_w = (WINDOW_WIDTH * scale).round() as i32;
        let card_h = (WINDOW_HEIGHT * scale).round() as i32;
        let margin = shadow_margin_px(scale);
        let need_new = match &self.surface {
            Some(surface) => {
                surface.card_w != card_w
                    || surface.card_h != card_h
                    || surface.margin != margin
                    || (surface.scale - scale).abs() > 1e-6
            }
            None => true,
        };
        if need_new {
            self.surface = PanelSurface::new(card_w, card_h, scale);
        }
        let Some(mut surface) = self.surface.take() else {
            return;
        };
        let dark = Palette::for_mode(self.config.appearance_mode).is_dark;
        let shadow_key = ShadowCacheKey::new(
            surface.win_w,
            surface.win_h,
            surface.scale,
            surface.margin,
            dark,
        );
        self.shadow.ensure(shadow_key);
        render::render_panel(self, &mut surface.card, surface.card_w, surface.card_h);
        render::render_layered(
            self,
            &surface.card,
            surface.card_w,
            surface.card_h,
            self.shadow.pixels(),
            surface.layer_bits,
            surface.win_w,
            surface.win_h,
            surface.margin,
        );
        let (win_x, win_y) = if let Some(pos) = window_pos {
            pos
        } else {
            let mut rect: RECT = unsafe { zeroed() };
            unsafe {
                GetWindowRect(self.panel_hwnd, &mut rect);
            }
            (rect.left, rect.top)
        };
        let screen_dc = unsafe { GetDC(null_mut()) };
        if !screen_dc.is_null() {
            let dst = POINT { x: win_x, y: win_y };
            let size = SIZE {
                cx: surface.win_w,
                cy: surface.win_h,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            unsafe {
                UpdateLayeredWindow(
                    self.panel_hwnd,
                    screen_dc,
                    &dst,
                    &size,
                    surface.layer_dc,
                    &src,
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                ReleaseDC(null_mut(), screen_dc);
            }
        }
        self.surface = Some(surface);
    }

    /// Re-derive the active theme display name after a failed operation rolled
    /// the session/config back, so the title fallback stays in sync too.
    fn resync_active_theme_name(&mut self) {
        self.active_theme_name = self
            .session
            .selected_theme_id
            .as_deref()
            .and_then(|id| self.catalog.find(id).map(|theme| theme.name.clone()))
            .or_else(|| {
                load_backup(&self.data_root)
                    .ok()
                    .flatten()
                    .filter(|backup| backup.active)
                    .map(|backup| backup.active_theme_name)
            })
            .unwrap_or_default();
    }

    fn select_theme_inner(&mut self, theme: Theme) -> bool {
        self.debouncer.cancel();
        let previous_config = self.config.clone();
        let previous_session = self.session.clone();
        let scale = scale_from_pt(self.scale_pt);
        self.config.selected_theme_id = Some(theme.id.clone());
        self.config.cursor_scale = scale;
        if let Err(err) = self.config.save(&self.config_path) {
            self.set_error(err.to_string());
            return false;
        }
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.pending_ops
            .begin_select(ticket, previous_config, previous_session);
        let effect = self.session.select_theme(&theme.id, scale);
        self.session.keep_cursor_on_quit = self.config.keep_cursor_on_quit;
        self.active_theme_name = theme.name.clone();
        if let paw_cursor_core::ScaleEffect::ApplyActive { .. } = effect {
            if let Some(worker) = &self.worker {
                worker.send(WorkerCmd::Apply {
                    ticket,
                    theme: Box::new(theme),
                    scale: CursorScale::new_clamped(scale),
                });
            }
        }
        self.refresh_text_metrics();
        self.refresh_preview();
        self.invalidate();
        true
    }

    fn restore_system_inner(&mut self) -> bool {
        self.debouncer.cancel();
        if !self.session.active {
            self.set_toast(tr(self.lang(), "toast.alreadySystem").to_string());
            return false;
        }
        let previous_config = self.config.clone();
        let previous_session = self.session.clone();
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.pending_ops
            .begin_restore(ticket, previous_config, previous_session);
        self.session.restore_system();
        self.config.selected_theme_id = None;
        self.config.cursor_scale = scale_from_pt(self.scale_pt);
        self.save_config();
        self.active_theme_name.clear();
        self.preview = None;
        self.wait_anim = None;
        self.refresh_text_metrics();
        self.sync_animation_timer();
        if let Some(worker) = &self.worker {
            worker.send(WorkerCmd::Restore { ticket });
        }
        self.invalidate();
        true
    }

    fn apply_scale_now(&mut self) {
        self.debouncer.cancel();
        self.config.cursor_scale = scale_from_pt(self.scale_pt);
        self.save_config();
        if !self.session.active {
            return;
        }
        let Some(id) = self.session.selected_theme_id.clone() else {
            return;
        };
        let Some(theme) = self.resolve_theme(&id) else {
            return;
        };
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let scale = scale_from_pt(self.scale_pt);
        if let Some(worker) = &self.worker {
            worker.send(WorkerCmd::Apply {
                ticket,
                theme: Box::new(theme),
                scale: CursorScale::new_clamped(scale),
            });
        }
    }

    fn update_slider_from_x(&mut self, x: f32) {
        let layout = main_layout_for(
            self.catalog.themes.len(),
            self.ui.grid_scroll,
            self.metrics.size_reset_w,
        );
        let pt = pt_from_slider_x(x, layout.slider_track);
        if pt != self.scale_pt {
            self.scale_pt = pt;
            let scale = scale_from_pt(pt);
            self.config.cursor_scale = scale;
            self.debouncer.on_change(scale, now_ms());
            self.ui.popper_visible = true;
            self.popper_hide_at = None;
            self.invalidate();
        }
    }

    fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.last_mouse = (x, y);
        if self.ui.dragging_slider {
            self.update_slider_from_x(x);
            return;
        }
        if self.press == Some(Pressed::SettingsScroll) && self.ui.view == View::Settings {
            let dy = y - self.scroll_drag_start_y;
            self.ui.set_scroll(self.scroll_drag_start_scroll - dy);
            self.invalidate();
            return;
        }
        let hit = self.compute_hit(x, y);
        if hit != self.hover {
            self.hover = hit;
            self.invalidate();
        }
    }

    fn on_mouse_down(&mut self, x: f32, y: f32) -> bool {
        let hit = self.compute_hit(x, y);
        self.last_mouse = (x, y);
        if hit == Hit::Slider && self.ui.view == View::Main {
            self.press = Some(Pressed::Slider);
            self.down_hit = Hit::Slider;
            self.ui.dragging_slider = true;
            self.ui.popper_visible = true;
            self.popper_hide_at = None;
            self.update_slider_from_x(x);
            self.invalidate();
            return true;
        }
        if self.ui.view == View::Settings && y >= 56.0 && y <= 56.0 + crate::ui::BODY_HEIGHT {
            let l = settings_layout_for(self.ui.settings_scroll, self.metrics.check_update_w);
            if hit == Hit::SettingsScrollbar {
                let t = ((y - l.scrollbar_track.y) / l.scrollbar_track.h.max(1.0)).clamp(0.0, 1.0);
                self.ui.set_scroll(t * crate::ui::settings_max_scroll());
                self.invalidate();
                return false;
            }
            if hit == Hit::None {
                self.press = Some(Pressed::SettingsScroll);
                self.down_hit = Hit::None;
                self.scroll_drag_start_y = y;
                self.scroll_drag_start_scroll = self.ui.settings_scroll;
                return true;
            }
        }
        self.press = Some(Pressed::Button);
        self.down_hit = hit;
        false
    }

    fn on_mouse_up(&mut self, x: f32, y: f32) -> MouseUpAction {
        match self.press {
            Some(Pressed::Slider) => {
                self.press = None;
                self.down_hit = Hit::None;
                self.ui.dragging_slider = false;
                self.popper_hide_at = Some(Instant::now() + Duration::from_millis(420));
                self.invalidate();
                MouseUpAction::ReleaseCapture
            }
            Some(Pressed::SettingsScroll) => {
                self.press = None;
                self.down_hit = Hit::None;
                MouseUpAction::ReleaseCapture
            }
            Some(Pressed::Button) => {
                let hit = self.compute_hit(x, y);
                let down = self.down_hit;
                self.press = None;
                self.down_hit = Hit::None;
                if hit == down && hit != Hit::None {
                    MouseUpAction::Click(hit)
                } else {
                    MouseUpAction::None
                }
            }
            _ => MouseUpAction::None,
        }
    }

    fn on_mouse_wheel(&mut self, steps: f32) {
        match self.ui.view {
            View::Settings => {
                self.ui.scroll_by(-steps * 48.0);
                self.invalidate();
            }
            View::Main => {
                let layout = main_layout_for(
                    self.catalog.themes.len(),
                    self.ui.grid_scroll,
                    self.metrics.size_reset_w,
                );
                if layout.grid_viewport.contains(self.last_mouse.0, self.last_mouse.1) {
                    self.ui.set_grid_scroll(
                        self.ui.grid_scroll - steps * 34.0,
                        self.catalog.themes.len(),
                    );
                    self.invalidate();
                }
            }
        }
    }

    fn on_timer(&mut self) {
        let now = now_ms();
        if let Some(value) = self.debouncer.poll(now) {
            self.submit_scale_apply(value);
        }
        let mut repaint = false;
        if let Some(at) = self.popper_hide_at {
            if Instant::now() >= at {
                self.popper_hide_at = None;
                if self.ui.popper_visible {
                    self.ui.popper_visible = false;
                    repaint = true;
                }
            }
        }
        if let Some(until) = self.toast_until {
            if Instant::now() >= until {
                self.toast_until = None;
                self.ui.toast = None;
                repaint = true;
            }
        }
        if repaint {
            self.invalidate();
        }
    }

    fn on_animation_timer(&mut self) {
        self.sync_animation_timer();
        if self.anim_timer_active {
            self.invalidate();
        }
    }

    fn handle_session_end(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        let keep = self.config.keep_cursor_on_quit;
        if let Some(value) = self.debouncer.flush_now() {
            self.config.cursor_scale = value;
        }
        self.debouncer.cancel();
        let (reply_tx, reply_rx) = mpsc::channel();
        if keep {
            if let Some(worker) = &self.worker {
                worker.send(WorkerCmd::Shutdown {
                    restore: false,
                    reply: reply_tx,
                });
            }
            let _ = reply_rx.recv_timeout(Duration::from_secs(1));
        } else {
            self.op_gen.fetch_add(1, Ordering::SeqCst);
            self.config.selected_theme_id = None;
            self.save_config();
            if let Some(worker) = &self.worker {
                worker.send(WorkerCmd::Shutdown {
                    restore: true,
                    reply: reply_tx,
                });
            }
            let _ = reply_rx.recv_timeout(Duration::from_secs(2));
        }
    }

    fn cleanup(&mut self) {
        self.stop_timers();
        stop_tray_retry_timer(self);
        unsafe {
            if self.tray_added {
                let mut nid: NOTIFYICONDATAW = zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.host_hwnd;
                nid.uID = TRAY_ID;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                self.tray_added = false;
            }
        }
        if !self.tray_icon.is_null() {
            destroy_icon(self.tray_icon);
            self.tray_icon = null_mut();
        }
        if let Some(worker) = self.worker.take() {
            let (tx, rx) = mpsc::channel();
            let _ = worker.tx.send(WorkerCmd::Shutdown {
                restore: false,
                reply: tx,
            });
            let _ = rx.recv_timeout(Duration::from_secs(2));
            drop(worker.tx);
            if let Some(join) = worker.join {
                let _ = join.join();
            }
        }
        self.surface = None;
        if let Some(icon) = self.app_icon_fallback.take() {
            destroy_icon(icon);
        }
        unsafe {
            if !self.panel_hwnd.is_null() {
                DestroyWindow(self.panel_hwnd);
                self.panel_hwnd = null_mut();
            }
            if !self.host_hwnd.is_null() {
                DestroyWindow(self.host_hwnd);
                self.host_hwnd = null_mut();
            }
            if !self.mutex.is_null() {
                CloseHandle(self.mutex);
                self.mutex = null_mut();
            }
        }
        shutdown_gdiplus(self.gdiplus_token);
    }
}

struct PanelPlacement {
    panel_hwnd: HWND,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
    margin: i32,
}

fn compute_placement(host_hwnd: HWND, panel_hwnd: HWND) -> PanelPlacement {
    let mut icon_rect: RECT = unsafe { zeroed() };
    let mut ident: NOTIFYICONIDENTIFIER = unsafe { zeroed() };
    ident.cbSize = size_of::<NOTIFYICONIDENTIFIER>() as u32;
    ident.hWnd = host_hwnd;
    ident.uID = TRAY_ID;
    let hr = unsafe { Shell_NotifyIconGetRect(&ident, &mut icon_rect) };
    let mut cursor_pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut cursor_pt);
    }
    let anchor = if hr == 0 && icon_rect.right > icon_rect.left {
        POINT {
            x: (icon_rect.left + icon_rect.right) / 2,
            y: (icon_rect.top + icon_rect.bottom) / 2,
        }
    } else {
        cursor_pt
    };
    let monitor = unsafe { MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST) };
    let mut info: MONITORINFO = unsafe { zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    unsafe {
        GetMonitorInfoW(monitor, &mut info);
    }
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let dpi_ok = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } == 0
        && dpi_x >= 72;
    if !dpi_ok {
        dpi_x = unsafe { GetDpiForSystem() }.max(96);
    }
    let scale = (dpi_x as f32 / 96.0).clamp(0.75, 3.0);
    let work = info.rcWork;
    let has_icon = hr == 0 && icon_rect.right > icon_rect.left;
    let geometry: PanelGeometry = panel_geometry_for(
        if has_icon {
            Some((icon_rect.left, icon_rect.top, icon_rect.right, icon_rect.bottom))
        } else {
            None
        },
        (cursor_pt.x, cursor_pt.y),
        (work.left, work.top, work.right, work.bottom),
        scale,
    );
    PanelPlacement {
        panel_hwnd,
        x: geometry.win_x,
        y: geometry.win_y,
        w: geometry.win_w,
        h: geometry.win_h,
        scale,
        margin: geometry.margin,
    }
}

fn apply_placement(placement: &PanelPlacement) {
    unsafe {
        if !placement.panel_hwnd.is_null() {
            SetWindowPos(
                placement.panel_hwnd,
                HWND_TOPMOST,
                placement.x,
                placement.y,
                placement.w,
                placement.h,
                SWP_NOACTIVATE,
            );
        }
    }
}

fn update_tray_icon(cell: &RefCell<App>) {
    let (size, active) = {
        let app = cell.borrow();
        let sm = unsafe { GetSystemMetrics(SM_CXSMICON) };
        (tray_icon_size_for_metric(sm), app.session.active)
    };
    let new_icon = render_tray_icon(active, size);
    if new_icon.is_null() {
        return;
    }
    let (host_hwnd, tray_added, old_icon) = {
        let mut app = cell.borrow_mut();
        let old = app.tray_icon;
        app.tray_icon = new_icon;
        (app.host_hwnd, app.tray_added, old)
    };
    if !old_icon.is_null() && old_icon != new_icon {
        destroy_icon(old_icon);
    }
    if tray_added {
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = host_hwnd;
        nid.uID = TRAY_ID;
        nid.uFlags = NIF_ICON;
        nid.hIcon = new_icon;
        let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
        if ok == 0 {
            cell.borrow_mut().tray_added = false;
            add_tray(cell);
        }
    }
}

fn copy_wide_fixed(dst: &mut [u16], src: &str) {
    let max = dst.len().saturating_sub(1);
    for (slot, unit) in dst
        .iter_mut()
        .take(max)
        .zip(src.encode_utf16().take(max))
    {
        *slot = unit;
    }
    if let Some(last) = dst.last_mut() {
        *last = 0;
    }
}

fn maybe_show_tray_hint(cell: &RefCell<App>) {
    let (should_show, host_hwnd, lang) = {
        let app = cell.borrow();
        (
            should_show_tray_hint(app.tray_added, app.config.tray_hint_shown),
            app.host_hwnd,
            app.config.language,
        )
    };
    if !should_show || host_hwnd.is_null() {
        return;
    }
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = host_hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    copy_wide_fixed(&mut nid.szInfoTitle, tr(lang, "tray.hint.title"));
    copy_wide_fixed(&mut nid.szInfo, tr(lang, "tray.hint.body"));
    let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
    if ok != 0 {
        let mut app = cell.borrow_mut();
        app.config.tray_hint_shown = true;
        app.save_config();
    }
}

fn stop_tray_retry_timer(app: &mut App) {
    if app.tray_retry_timer_active && !app.host_hwnd.is_null() {
        unsafe {
            KillTimer(app.host_hwnd, TRAY_RETRY_TIMER_ID);
        }
    }
    app.tray_retry_timer_active = false;
}

fn schedule_tray_retry(cell: &RefCell<App>) {
    let mut app = cell.borrow_mut();
    if app.tray_added
        || app.tray_retry_timer_active
        || app.host_hwnd.is_null()
        || !app.tray_retry.can_schedule()
    {
        return;
    }
    if unsafe { SetTimer(app.host_hwnd, TRAY_RETRY_TIMER_ID, TRAY_RETRY_INTERVAL_MS, None) } != 0 {
        app.tray_retry_timer_active = true;
    }
}

fn add_tray(cell: &RefCell<App>) {
    let need_icon = {
        let app = cell.borrow();
        !app.tray_added && !app.host_hwnd.is_null() && app.tray_icon.is_null()
    };
    if need_icon {
        update_tray_icon(cell);
    }
    let (host_hwnd, icon) = {
        let app = cell.borrow();
        if app.tray_added || app.host_hwnd.is_null() || app.tray_icon.is_null() {
            return;
        }
        (app.host_hwnd, app.tray_icon)
    };
    let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = host_hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = icon;
    let tip: Vec<u16> = "Paw Cursor".encode_utf16().collect();
    for (dst, src) in nid.szTip.iter_mut().zip(tip.iter()) {
        *dst = *src;
    }
    let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
    if ok != 0 {
        {
            let mut app = cell.borrow_mut();
            app.tray_added = true;
            app.tray_retry.reset();
            stop_tray_retry_timer(&mut app);
        }
        maybe_show_tray_hint(cell);
    } else {
        schedule_tray_retry(cell);
    }
}

fn re_add_tray(cell: &RefCell<App>) {
    {
        let mut app = cell.borrow_mut();
        stop_tray_retry_timer(&mut app);
        app.tray_retry.reset();
    }
    let old = {
        let mut app = cell.borrow_mut();
        app.tray_added = false;
        let old = app.tray_icon;
        app.tray_icon = null_mut();
        old
    };
    if !old.is_null() {
        destroy_icon(old);
    }
    update_tray_icon(cell);
    add_tray(cell);
}

fn show_panel(cell: &RefCell<App>) {
    let (host_hwnd, panel_hwnd) = {
        let mut app = cell.borrow_mut();
        app.refresh_catalog();
        app.sync_autostart_on_open();
        app.refresh_preview();
        app.ui.banner_error = None;
        (app.host_hwnd, app.panel_hwnd)
    };
    let placement = compute_placement(host_hwnd, panel_hwnd);
    {
        let mut app = cell.borrow_mut();
        app.scale = placement.scale;
        app.panel_margin_px = placement.margin;
        app.refresh_text_metrics();
        app.blur_guard_until = Some(Instant::now() + Duration::from_millis(200));
        app.last_auto_hide_at = None;
    };
    apply_placement(&placement);
    let panel_hwnd = placement.panel_hwnd;
    disable_dwm_transitions(panel_hwnd);
    // Submit the current bitmap synchronously before showing the window so the
    // first visible frame is never the stale layered bitmap the system retains
    // from the previous show (or empty on first creation).
    {
        let mut app = cell.borrow_mut();
        app.present_panel(Some((placement.x, placement.y)), true);
    }
    unsafe {
        ShowWindow(panel_hwnd, SW_SHOW);
        UpdateWindow(panel_hwnd);
        SetForegroundWindow(panel_hwnd);
    }
    {
        let mut app = cell.borrow_mut();
        app.start_tick_timer();
        app.sync_animation_timer();
        app.invalidate();
    }
    update_tray_icon(cell);
}

fn hide_panel(cell: &RefCell<App>, auto: bool) {
    let (panel_hwnd, release_capture) = {
        let mut app = cell.borrow_mut();
        let hwnd = app.panel_hwnd;
        let release = app.press.is_some();
        app.flush_pending_debounce();
        app.stop_timers();
        app.press = None;
        app.down_hit = Hit::None;
        app.ui.hide_system_caches();
        app.ui.toast = None;
        app.toast_until = None;
        app.ui.banner_error = None;
        app.surface = None;
        app.preview = None;
        app.wait_anim = None;
        app.tiles.clear();
        app.catalog = ThemeCatalog {
            themes: Vec::new(),
            failures: Vec::new(),
        };
        app.popper_hide_at = None;
        if auto {
            app.last_auto_hide_at = Some(Instant::now());
        }
        (hwnd, release)
    };
    if !panel_hwnd.is_null() {
        unsafe {
            ShowWindow(panel_hwnd, SW_HIDE);
        }
    }
    if release_capture {
        unsafe {
            ReleaseCapture();
        }
    }
}

fn toggle_panel(cell: &RefCell<App>) {
    let panel_hwnd = cell.borrow().panel_hwnd;
    let visible = unsafe { IsWindowVisible(panel_hwnd) } != 0;
    if visible {
        hide_panel(cell, false);
        cell.borrow_mut().last_auto_hide_at = Some(Instant::now());
    } else {
        let recent = matches!(
            cell.borrow().last_auto_hide_at,
            Some(at) if at.elapsed() < Duration::from_millis(200)
        );
        if recent {
            cell.borrow_mut().last_auto_hide_at = None;
            return;
        }
        show_panel(cell);
    }
}

fn on_panel_deactivated(cell: &RefCell<App>) {
    let panel_hwnd = cell.borrow().panel_hwnd;
    if panel_hwnd.is_null() {
        return;
    }
    let visible = unsafe { IsWindowVisible(panel_hwnd) } != 0;
    if !visible {
        return;
    }
    let now = Instant::now();
    let should_hide = {
        let app = cell.borrow();
        match app.blur_guard_until {
            Some(guard) if now < guard => false,
            _ => true,
        }
    };
    if should_hide {
        hide_panel(cell, true);
    }
}

fn show_tray_menu(cell: &RefCell<App>, host_hwnd: HWND) {
    let (lang, active) = {
        let app = cell.borrow();
        (app.config.language, app.session.active)
    };
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }
    let open = wide(tr(lang, "ctx.open"));
    let restore = wide(tr(lang, "ctx.restore"));
    let quit = wide(tr(lang, "ctx.quit"));
    let flags = MF_STRING | if active { 0 } else { MF_GRAYED };
    let mut pt = POINT { x: 0, y: 0 };
    let cmd = unsafe {
        AppendMenuW(menu, MF_STRING, MENU_OPEN, open.as_ptr());
        AppendMenuW(menu, flags, MENU_RESTORE, restore.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
        GetCursorPos(&mut pt);
        SetForegroundWindow(host_hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            host_hwnd,
            null_mut(),
        );
        PostMessageW(host_hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        cmd
    };
    match cmd as usize {
        MENU_OPEN => show_panel(cell),
        MENU_RESTORE => {
            if cell.borrow().session.active {
                restore_system(cell);
            } else {
                cell.borrow_mut()
                    .set_toast(tr(lang, "toast.alreadySystem").to_string());
            }
        }
        MENU_QUIT => quit_app(cell),
        _ => {}
    }
}

fn select_theme(cell: &RefCell<App>, theme: Theme) {
    let changed = cell.borrow_mut().select_theme_inner(theme);
    if changed {
        update_tray_icon(cell);
    }
}

fn restore_system(cell: &RefCell<App>) {
    let changed = cell.borrow_mut().restore_system_inner();
    if changed {
        update_tray_icon(cell);
    }
}

fn open_url(cell: &RefCell<App>, url: &str) {
    let panel_hwnd = cell.borrow().panel_hwnd;
    let op = wide("open");
    let target = wide(url);
    let result = unsafe {
        ShellExecuteW(
            panel_hwnd,
            op.as_ptr(),
            target.as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) <= 32 {
        cell.borrow_mut()
            .set_error(format!("ShellExecuteW failed for {url}"));
    }
}

fn open_themes_dir(cell: &RefCell<App>) {
    let themes_root = cell.borrow().themes_root.clone();
    if let Err(err) = std::fs::create_dir_all(&themes_root) {
        cell.borrow_mut().set_error(err.to_string());
        return;
    }
    let panel_hwnd = cell.borrow().panel_hwnd;
    let path = strip_verbatim_prefix(&themes_root.to_string_lossy());
    let op = wide("explore");
    let target = wide(&path);
    let result = unsafe {
        ShellExecuteW(
            panel_hwnd,
            op.as_ptr(),
            target.as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        )
    };
    if (result as isize) <= 32 {
        let op_open = wide("open");
        let fallback = unsafe {
            ShellExecuteW(
                panel_hwnd,
                op_open.as_ptr(),
                target.as_ptr(),
                null_mut(),
                null_mut(),
                SW_SHOWNORMAL,
            )
        };
        if (fallback as isize) <= 32 {
            cell.borrow_mut()
                .set_error("failed to open themes folder".into());
            return;
        }
    }
    let lang = cell.borrow().config.language;
    cell.borrow_mut()
        .set_toast(tr(lang, "toast.dirOpen").to_string());
}

fn open_email(cell: &RefCell<App>) {
    let url = "mailto:jasperxu3@gmail.com?subject=Paw%20Cursor%20Feedback";
    open_url(cell, url);
    let lang = cell.borrow().config.language;
    cell.borrow_mut()
        .set_toast(tr(lang, "toast.emailOpen").to_string());
}

fn copy_email(cell: &RefCell<App>) {
    let text: Vec<u16> = "jasperxu3@gmail.com"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let bytes = text.len() * 2;
    const CF_UNICODETEXT: u32 = 13;
    let panel_hwnd = cell.borrow().panel_hwnd;
    let mut open_failed = false;
    unsafe {
        if OpenClipboard(panel_hwnd) == 0 {
            open_failed = true;
        } else {
            EmptyClipboard();
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !handle.is_null() {
                let ptr = GlobalLock(handle);
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(
                        text.as_ptr() as *const u8,
                        ptr as *mut u8,
                        bytes,
                    );
                    GlobalUnlock(handle);
                    SetClipboardData(CF_UNICODETEXT, handle);
                }
            }
            CloseClipboard();
        }
    }
    if open_failed {
        cell.borrow_mut().set_error("OpenClipboard failed".into());
        return;
    }
    let lang = cell.borrow().config.language;
    cell.borrow_mut()
        .set_toast(tr(lang, "toast.emailCopied").to_string());
}

enum UpdateAction {
    Open(String),
    Check,
}

fn start_update_check(cell: &RefCell<App>, silent: bool) {
    let (host_hwnd, events, channel, seq) = {
        let mut app = cell.borrow_mut();
        app.update_seq = app.update_seq.wrapping_add(1);
        let seq = app.update_seq;
        app.update_inflight = true;
        if !silent {
            app.ui.update = UpdateUi::Checking;
            app.refresh_text_metrics();
            app.invalidate();
        }
        (app.host_hwnd, app.events.clone(), app.config.update_channel, seq)
    };
    if host_hwnd.is_null() {
        cell.borrow_mut().update_inflight = false;
        return;
    }
    worker::spawn_update_check(host_hwnd as isize, events, channel, seq, silent);
}

fn trigger_update_action(cell: &RefCell<App>) {
    let action = {
        let app = cell.borrow();
        if let Some((_, url)) = app.ui.available_update() {
            UpdateAction::Open(url.to_string())
        } else if app.update_inflight {
            return;
        } else {
            UpdateAction::Check
        }
    };
    match action {
        UpdateAction::Open(url) => open_url(cell, &url),
        UpdateAction::Check => start_update_check(cell, false),
    }
}

fn set_update_channel(cell: &RefCell<App>, channel: UpdateChannel) {
    {
        let mut app = cell.borrow_mut();
        if app.config.update_channel == channel {
            return;
        }
        app.config.update_channel = channel;
        app.save_config();
        app.ui.on_update_channel_changed();
        app.refresh_text_metrics();
        if app.hover == Hit::FooterUpdate {
            app.hover = Hit::None;
        }
        app.invalidate();
    }
    start_update_check(cell, true);
}

fn execute_click(cell: &RefCell<App>, hit: Hit) {
    match hit {
        Hit::RestoreButton => {
            if cell.borrow().session.active {
                restore_system(cell);
            } else {
                let lang = cell.borrow().config.language;
                cell.borrow_mut()
                    .set_toast(tr(lang, "toast.alreadySystem").to_string());
            }
        }
        Hit::Pill(idx) => {
            let mut app = cell.borrow_mut();
            let state = PreviewState::from_index(idx);
            let system = !app.session.active;
            if app.ui.select_preview(state, system) {
                app.refresh_preview();
                app.invalidate();
            }
        }
        Hit::Tile(idx) => {
            let theme = cell.borrow().catalog.themes.get(idx).cloned();
            if let Some(theme) = theme {
                select_theme(cell, theme);
            }
        }
        Hit::SizeReset => {
            let mut app = cell.borrow_mut();
            let lang = app.config.language;
            if app.scale_pt == 32 {
                app.set_toast(tr(lang, "toast.sizeAlready").to_string());
            } else {
                app.scale_pt = 32;
                app.config.cursor_scale = 1.0;
                app.apply_scale_now();
                app.set_toast(tr(lang, "toast.sizeReset").to_string());
            }
        }
        Hit::SettingsQuit => quit_app(cell),
        Hit::FooterUpdate => trigger_update_action(cell),
        Hit::FooterSettings => {
            let mut app = cell.borrow_mut();
            app.ui.toggle_settings();
            app.refresh_text_metrics();
            app.sync_animation_timer();
            app.invalidate();
        }
        Hit::LaunchSwitch => {
            let mut app = cell.borrow_mut();
            let enable = !app.autostart;
            app.autostart = enable;
            let exe = current_exe_clean();
            if let Some(worker) = &app.worker {
                worker.send(WorkerCmd::SetAutostart {
                    enable,
                    exe_path: exe,
                });
            }
            app.invalidate();
        }
        Hit::KeepSwitch => {
            let mut app = cell.borrow_mut();
            let lang = app.config.language;
            app.config.keep_cursor_on_quit = !app.config.keep_cursor_on_quit;
            app.session.keep_cursor_on_quit = app.config.keep_cursor_on_quit;
            app.save_config();
            app.set_toast(tr(lang, "toast.keepSaved").to_string());
        }
        Hit::ThemeLight => {
            let mut app = cell.borrow_mut();
            app.config.appearance_mode = paw_cursor_core::AppearanceMode::Light;
            app.save_config();
            app.invalidate();
        }
        Hit::ThemeDark => {
            let mut app = cell.borrow_mut();
            app.config.appearance_mode = paw_cursor_core::AppearanceMode::Dark;
            app.save_config();
            app.invalidate();
        }
        Hit::LangZh => {
            let mut app = cell.borrow_mut();
            app.config.language = Language::Zh;
            app.save_config();
            app.refresh_text_metrics();
            app.invalidate();
        }
        Hit::LangEn => {
            let mut app = cell.borrow_mut();
            app.config.language = Language::En;
            app.save_config();
            app.refresh_text_metrics();
            app.invalidate();
        }
        Hit::OpenDir => open_themes_dir(cell),
        Hit::ChannelStable => set_update_channel(cell, UpdateChannel::Stable),
        Hit::ChannelBeta => set_update_channel(cell, UpdateChannel::Beta),
        Hit::CheckUpdate => trigger_update_action(cell),
        Hit::EmailFeedback => open_email(cell),
        Hit::CopyEmail => copy_email(cell),
        Hit::ErrorBannerClose => {
            let mut app = cell.borrow_mut();
            app.ui.banner_error = None;
            app.invalidate();
        }
        Hit::SettingsScrollbar => {}
        _ => {}
    }
}

fn on_dpi_changed(cell: &RefCell<App>, dpi: u32) {
    let (panel_hwnd, new_x, new_y, new_w, new_h, visible) = {
        let mut app = cell.borrow_mut();
        let new_scale = (dpi.max(96) as f32 / 96.0).clamp(0.75, 3.0);
        let old_margin = app.panel_margin_px;
        let mut old_rect: RECT = unsafe { zeroed() };
        if !app.panel_hwnd.is_null() {
            unsafe {
                GetWindowRect(app.panel_hwnd, &mut old_rect);
            }
        }
        let card_x = old_rect.left + old_margin;
        let card_y = old_rect.top + old_margin;
        app.scale = new_scale;
        let card_w = (WINDOW_WIDTH * new_scale).round() as i32;
        let card_h = (WINDOW_HEIGHT * new_scale).round() as i32;
        let new_margin = shadow_margin_px(new_scale);
        app.panel_margin_px = new_margin;
        let visible = app.panel_visible();
        (
            app.panel_hwnd,
            card_x - new_margin,
            card_y - new_margin,
            card_w + new_margin * 2,
            card_h + new_margin * 2,
            visible,
        )
    };
    unsafe {
        if !panel_hwnd.is_null() {
            SetWindowPos(
                panel_hwnd,
                HWND_TOPMOST,
                new_x,
                new_y,
                new_w,
                new_h,
                SWP_NOACTIVATE,
            );
        }
    }
    {
        let mut app = cell.borrow_mut();
        app.refresh_text_metrics();
        app.surface = None;
        if visible {
            app.invalidate();
        }
    }
    update_tray_icon(cell);
}

fn drain_events(cell: &RefCell<App>) {
    let drained: Vec<AppEvent> = {
        let events = cell.borrow().events.clone();
        let mut queue = match events.lock() {
            Ok(queue) => queue,
            Err(_) => return,
        };
        queue.drain(..).collect()
    };
    for event in drained {
        match event {
            AppEvent::ApplyDone {
                ticket,
                theme_id,
                error,
                ..
            } => {
                let mut need_tray = false;
                {
                    let mut app = cell.borrow_mut();
                    let current_gen = app.op_gen.load(Ordering::SeqCst);
                    let failed = error.is_some();
                    match app
                        .pending_ops
                        .apply_result(current_gen, ticket, !failed)
                    {
                        ApplyResult::Stale => continue,
                        ApplyResult::Ok => {
                            app.active_theme_name = app
                                .catalog
                                .find(&theme_id)
                                .map(|theme| theme.name.clone())
                                .unwrap_or_else(|| theme_id.clone());
                            need_tray = true;
                        }
                        ApplyResult::Failed { reverted } => {
                            if let Some((old_config, old_session)) = reverted {
                                app.config = old_config;
                                app.session = old_session;
                                app.scale_pt = pt_from_scale(app.config.cursor_scale);
                                app.save_config();
                                app.resync_active_theme_name();
                                app.refresh_text_metrics();
                                app.refresh_preview();
                                need_tray = true;
                            }
                            if let Some(failure) = error {
                                let lang = app.config.language;
                                let message = format_cursor_failure(
                                    lang,
                                    false,
                                    failure.code,
                                    &failure.message,
                                );
                                app.set_error_raw(message);
                            }
                        }
                    }
                }
                if need_tray {
                    update_tray_icon(cell);
                }
            }
            AppEvent::RestoreDone { ticket, error } => {
                let mut need_tray = false;
                {
                    let mut app = cell.borrow_mut();
                    let current_gen = app.op_gen.load(Ordering::SeqCst);
                    let failed = error.is_some();
                    match app
                        .pending_ops
                        .restore_result(current_gen, ticket, !failed)
                    {
                        RestoreResult::Stale => continue,
                        RestoreResult::Ok => {
                            let lang = app.config.language;
                            app.set_toast(tr(lang, "toast.restored").to_string());
                            need_tray = true;
                        }
                        RestoreResult::Failed { reverted } => {
                            if let Some((old_config, old_session)) = reverted {
                                app.config = old_config;
                                app.session = old_session;
                                app.scale_pt = pt_from_scale(app.config.cursor_scale);
                                app.save_config();
                                app.resync_active_theme_name();
                                app.refresh_text_metrics();
                                app.refresh_preview();
                                need_tray = true;
                            }
                            if let Some(failure) = error {
                                let lang = app.config.language;
                                let message = format_cursor_failure(
                                    lang,
                                    true,
                                    failure.code,
                                    &failure.message,
                                );
                                app.set_error_raw(message);
                            }
                        }
                    }
                }
                if need_tray {
                    update_tray_icon(cell);
                }
            }
            AppEvent::AutostartDone { enable, error } => {
                let mut app = cell.borrow_mut();
                if let Some(message) = error {
                    app.autostart = !enable;
                    let lang = app.config.language;
                    app.set_error(format!("{}: {message}", tr(lang, "toast.launchFailed")));
                } else {
                    app.autostart = enable;
                    app.invalidate();
                }
            }
            AppEvent::UpdateChecked { seq, silent, result } => {
                let mut app = cell.borrow_mut();
                if seq != app.update_seq {
                    continue;
                }
                app.update_inflight = false;
                let lang = app.config.language;
                match result {
                    Ok(UpdateDecision::Available { version, url }) => {
                        app.ui.update = UpdateUi::Available {
                            version: version.clone(),
                            url,
                        };
                        if !silent {
                            app.set_toast(format!("{} {}", tr(lang, "toast.newVersion"), version));
                        }
                    }
                    Ok(UpdateDecision::UpToDate) => {
                        app.ui.update = UpdateUi::UpToDate;
                        if !silent {
                            app.set_toast(tr(lang, "toast.latest").to_string());
                        }
                    }
                    Err(_) => {
                        app.ui.update = UpdateUi::Failed;
                        if !silent {
                            app.set_toast(tr(lang, "toast.updateFailed").to_string());
                        }
                    }
                }
                if app.hover == Hit::FooterUpdate && !app.ui.update_icon_visible() {
                    app.hover = Hit::None;
                }
                app.refresh_text_metrics();
                app.invalidate();
            }
        }
    }
    cell.borrow_mut().invalidate();
}

fn quit_app(cell: &RefCell<App>) {
    let (reply_rx, timeout) = {
        let mut app = cell.borrow_mut();
        if app.exiting {
            return;
        }
        app.exiting = true;
        let pending_value = app.debouncer.flush_now();
        if let Some(value) = pending_value {
            app.config.cursor_scale = value;
        }
        app.config.cursor_scale = scale_from_pt(app.scale_pt);
        let plan = app.session.plan_quit(pending_value.is_some());
        let (reply_tx, reply_rx) = mpsc::channel();
        let timeout = match plan {
            paw_cursor_core::QuitPlan::KeepCursor {
                flush_pending_scale,
            } => {
                app.save_config();
                if flush_pending_scale {
                    if let Some(id) = app.session.selected_theme_id.clone() {
                        if let Some(theme) = app.resolve_theme(&id) {
                            let ticket = app.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
                            if let Some(worker) = &app.worker {
                                worker.send(WorkerCmd::Apply {
                                    ticket,
                                    theme: Box::new(theme),
                                    scale: CursorScale::new_clamped(scale_from_pt(app.scale_pt)),
                                });
                            }
                        }
                    }
                }
                if let Some(worker) = &app.worker {
                    worker.send(WorkerCmd::Shutdown {
                        restore: false,
                        reply: reply_tx,
                    });
                }
                Duration::from_secs(4)
            }
            paw_cursor_core::QuitPlan::RestoreAndClearSelection => {
                app.op_gen.fetch_add(1, Ordering::SeqCst);
                app.config.selected_theme_id = None;
                app.save_config();
                if let Some(worker) = &app.worker {
                    worker.send(WorkerCmd::Shutdown {
                        restore: true,
                        reply: reply_tx,
                    });
                }
                Duration::from_secs(4)
            }
        };
        (reply_rx, timeout)
    };
    let _ = reply_rx.recv_timeout(timeout);
    unsafe {
        PostQuitMessage(0);
    }
}

fn signal_existing_instance() -> bool {
    let class = wide(WINDOW_CLASS_TRAY);
    for _ in 0..30 {
        let hwnd = unsafe { FindWindowW(class.as_ptr(), null_mut()) };
        if !hwnd.is_null() {
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    AllowSetForegroundWindow(pid);
                }
                PostMessageW(hwnd, WM_APP_SHOW, 0, 0);
            }
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

unsafe extern "system" fn host_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(cell) = app_cell() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let taskbar_msg = {
        let Ok(app) = cell.try_borrow_mut() else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        app.taskbar_created_msg
    };
    if msg != 0 && msg == taskbar_msg {
        re_add_tray(cell);
        return 0;
    }
    match msg {
        WM_APP_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                toggle_panel(cell);
            } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                show_tray_menu(cell, hwnd);
            }
            0
        }
        WM_APP_SHOW => {
            show_panel(cell);
            0
        }
        WM_APP_EVENT => {
            drain_events(cell);
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ID {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                app.on_timer();
            } else if wparam == ANIM_TIMER_ID {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                app.on_animation_timer();
            } else if wparam == TRAY_RETRY_TIMER_ID {
                let (try_now, exhausted) = {
                    let Ok(mut app) = cell.try_borrow_mut() else {
                        return DefWindowProcW(hwnd, msg, wparam, lparam);
                    };
                    let try_now = app.tray_retry.on_timer_tick();
                    (try_now, !app.tray_retry.can_schedule())
                };
                if try_now {
                    add_tray(cell);
                }
                if exhausted || !try_now {
                    let mut app = cell.borrow_mut();
                    if !app.tray_added {
                        stop_tray_retry_timer(&mut app);
                    }
                }
            }
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wparam != 0 {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                app.handle_session_end();
            }
            0
        }
        WM_SETTINGCHANGE => {
            update_tray_icon(cell);
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn panel_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(cell) = app_cell() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    if msg == WM_APP_PRESENT {
        let Ok(mut app) = cell.try_borrow_mut() else {
            unsafe {
                PostMessageW(hwnd, msg, wparam, lparam);
            }
            return 0;
        };
        app.repaint.clear();
        app.present_panel(None, false);
        return 0;
    }
    if cell.try_borrow_mut().is_err() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { zeroed() };
            let _hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    unsafe {
                        EndPaint(hwnd, &ps);
                    }
                    return 0;
                };
                app.present_panel(None, false);
            }
            unsafe {
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                on_panel_deactivated(cell);
            }
            0
        }
        WM_KEYDOWN => {
            if wparam as u32 == VK_ESCAPE as u32 {
                hide_panel(cell, false);
            }
            0
        }
        WM_MOUSEMOVE => {
            let Ok(mut app) = cell.try_borrow_mut() else {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            };
            let (x, y) = app.client_to_logical(
                (lparam & 0xFFFF) as i16 as i32,
                ((lparam >> 16) & 0xFFFF) as i16 as i32,
            );
            app.on_mouse_move(x, y);
            0
        }
        WM_LBUTTONDOWN => {
            let (capture, outside_card) = {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                let (x, y) = app.client_to_logical(
                    (lparam & 0xFFFF) as i16 as i32,
                    ((lparam >> 16) & 0xFFFF) as i16 as i32,
                );
                let outside = x < 0.0 || x > WINDOW_WIDTH || y < 0.0 || y > WINDOW_HEIGHT;
                if outside {
                    (false, true)
                } else {
                    (app.on_mouse_down(x, y), false)
                }
            };
            if outside_card {
                hide_panel(cell, true);
                return 0;
            }
            if capture {
                unsafe {
                    SetCapture(hwnd);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            let action = {
                let Ok(mut app) = cell.try_borrow_mut() else {
                    return DefWindowProcW(hwnd, msg, wparam, lparam);
                };
                let (x, y) = app.client_to_logical(
                    (lparam & 0xFFFF) as i16 as i32,
                    ((lparam >> 16) & 0xFFFF) as i16 as i32,
                );
                app.on_mouse_up(x, y)
            };
            match action {
                MouseUpAction::ReleaseCapture => unsafe {
                    ReleaseCapture();
                },
                MouseUpAction::Click(hit) => execute_click(cell, hit),
                MouseUpAction::None => {}
            }
            0
        }
        WM_MOUSEWHEEL => {
            let Ok(mut app) = cell.try_borrow_mut() else {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            };
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            app.on_mouse_wheel(delta);
            0
        }
        WM_DPICHANGED => {
            let dpi = ((wparam >> 16) & 0xFFFF) as u32;
            on_dpi_changed(cell, dpi);
            0
        }
        WM_CLOSE => {
            hide_panel(cell, false);
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn register_classes(hinstance: HINSTANCE, app_icon: HICON) -> bool {
    let cursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
    let host_class = wide(WINDOW_CLASS_TRAY);
    let panel_class = wide(WINDOW_CLASS_PANEL);
    unsafe {
        let host = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(host_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: cursor,
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: host_class.as_ptr(),
            hIconSm: null_mut(),
        };
        if RegisterClassExW(&host) == 0 {
            return false;
        }
        let panel = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(panel_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: app_icon,
            hCursor: cursor,
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: panel_class.as_ptr(),
            hIconSm: app_icon,
        };
        RegisterClassExW(&panel) != 0
    }
}

pub fn run() {
    let gdiplus_token = init_gdiplus();
    let hinstance = unsafe { GetModuleHandleW(null_mut()) };
    // Single instance named mutex.
    let mutex_name = wide(MUTEX_NAME);
    let mutex = unsafe { CreateMutexW(null_mut(), 1, mutex_name.as_ptr()) };
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already || mutex.is_null() {
        if !mutex.is_null() {
            unsafe {
                CloseHandle(mutex);
            }
        }
        signal_existing_instance();
        shutdown_gdiplus(gdiplus_token);
        return;
    }

    let (app_icon, app_icon_fallback) = load_app_icon(hinstance);
    if !register_classes(hinstance, app_icon) {
        unsafe {
            CloseHandle(mutex);
        }
        if let Some(icon) = app_icon_fallback {
            destroy_icon(icon);
        }
        shutdown_gdiplus(gdiplus_token);
        return;
    }
    let host_class = wide(WINDOW_CLASS_TRAY);
    let host_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            host_class.as_ptr(),
            null_mut(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        )
    };
    let panel_class = wide(WINDOW_CLASS_PANEL);
    let panel_title = wide("Paw Cursor");
    let panel_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
            panel_class.as_ptr(),
            panel_title.as_ptr(),
            WS_POPUP,
            0,
            0,
            WINDOW_WIDTH as i32,
            WINDOW_HEIGHT as i32,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        )
    };
    disable_dwm_transitions(panel_hwnd);
    if host_hwnd.is_null() || panel_hwnd.is_null() {
        unsafe {
            if !panel_hwnd.is_null() {
                DestroyWindow(panel_hwnd);
            }
            if !host_hwnd.is_null() {
                DestroyWindow(host_hwnd);
            }
            CloseHandle(mutex);
        }
        if let Some(icon) = app_icon_fallback {
            destroy_icon(icon);
        }
        shutdown_gdiplus(gdiplus_token);
        return;
    }

    let taskbar_msg = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    let mut app = App::new(
        hinstance,
        host_hwnd,
        panel_hwnd,
        mutex,
        gdiplus_token,
        app_icon_fallback,
    );
    app.taskbar_created_msg = taskbar_msg;
    // Transfer ownership into the global RefCell cell exactly once; run()
    // keeps no Box handle so cleanup reclaims it with a single Box::from_raw.
    let app_ptr = Box::into_raw(Box::new(RefCell::new(app)));
    APP_PTR.store(app_ptr, Ordering::SeqCst);
    let cell = unsafe { &*app_ptr };

    let (data_root, op_gen, events) = {
        let app = cell.borrow();
        (app.data_root.clone(), app.op_gen.clone(), app.events.clone())
    };
    let worker = worker::spawn_worker(data_root, host_hwnd as isize, op_gen, events);
    cell.borrow_mut().worker = Some(worker);
    update_tray_icon(cell);
    add_tray(cell);
    // Silent background check once on startup: only a confirmed newer version
    // will surface the footer update icon; no toast/banner on up-to-date/fail.
    start_update_check(cell, true);
    let mut msg: MSG = unsafe { zeroed() };
    loop {
        let get = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
        if get <= 0 {
            break;
        }
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    // Reclaim and clean up.
    APP_PTR.store(null_mut(), Ordering::SeqCst);
    unsafe {
        let cell = *Box::from_raw(app_ptr);
        let mut owned = cell.into_inner();
        owned.cleanup();
    }
}
