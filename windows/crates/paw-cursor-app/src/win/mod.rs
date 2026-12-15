#![allow(clippy::missing_safety_doc)]

pub mod gdi;
pub mod http;
pub mod paw_paths;
pub mod render;
pub mod worker;

use crate::ui::{
    hover_hit, main_layout, pt_from_scale, pt_from_slider_x, scale_from_pt, settings_layout, Hit,
    Pressed, PreviewState, UiState, UpdateUi, View, WINDOW_HEIGHT, WINDOW_WIDTH,
};
use gdi::{destroy_icon, hicon_from_rgba, init_gdiplus, render_tray_icon, shutdown_gdiplus, wide};
use paw_cursor_core::windows_registry::WindowsCursorRegistry;
use paw_cursor_core::{
    load_backup, run_command_matches, strip_verbatim_prefix, tr, Config, CursorRegistry,
    CursorScale, Language, ScaleDebouncer, SessionState, Theme, ThemeCatalog, UpdateChannel,
    UpdateDecision, RUN_SUBKEY, RUN_VALUE_NAME,
};
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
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
const TRAY_ID: u32 = 1;
const MENU_OPEN: usize = 1001;
const MENU_RESTORE: usize = 1002;
const MENU_QUIT: usize = 1003;

pub static APP_ICON_48: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_icon_48.rgba"));
static APP_ICON_32: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_icon_32.rgba"));
static APP_PTR: AtomicPtr<App> = AtomicPtr::new(null_mut());

struct BackBuffer {
    hdc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    w: i32,
    h: i32,
}

impl Drop for BackBuffer {
    fn drop(&mut self) {
        unsafe {
            if !self.old.is_null() {
                SelectObject(self.hdc, self.old);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
            }
        }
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
    pub tiles: Vec<Option<paw_cursor_core::PreviewImage>>,
    pub active_theme_name: String,
    backbuffer: Option<BackBuffer>,
    pending_revert: Option<(u64, Config, SessionState)>,
    pending_restore_prev: Option<(Config, SessionState)>,
    update_inflight: bool,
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

fn system_uses_light_theme() -> bool {
    let registry = WindowsCursorRegistry::new();
    match registry.query_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "SystemUsesLightTheme",
    ) {
        Ok(Some(value)) => value != 0,
        _ => true,
    }
}

fn run_key_state() -> Option<String> {
    let registry = WindowsCursorRegistry::new();
    registry
        .query_string(RUN_SUBKEY, RUN_VALUE_NAME)
        .ok()
        .flatten()
        .map(|value| value.value)
}

fn app_ptr() -> *mut App {
    APP_PTR.load(Ordering::SeqCst)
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
            ui: UiState::default(),
            scale_pt,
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
            tiles: Vec::new(),
            active_theme_name: active_name,
            backbuffer: None,
            pending_revert: None,
            pending_restore_prev: None,
            update_inflight: false,
            exiting: false,
        }
    }

    fn lang(&self) -> Language {
        self.config.language
    }

    fn invalidate(&self) {
        if !self.panel_hwnd.is_null() {
            unsafe {
                InvalidateRect(self.panel_hwnd, null_mut(), 0);
            }
        }
    }

    fn set_toast(&mut self, message: String) {
        self.ui.toast = Some(message);
        self.toast_until = Some(Instant::now() + Duration::from_millis(2200));
        self.invalidate();
    }

    fn set_error(&mut self, message: String) {
        self.ui.banner_error = Some(message);
        self.invalidate();
    }

    fn save_config(&self) {
        if let Err(err) = self.config.save(&self.config_path) {
            // Non-modal: caller may also show this, but config failures are rare.
            eprintln!("PawCursor config save failed: {err}");
        }
    }

    fn add_tray(&mut self) {
        if self.tray_added || self.host_hwnd.is_null() {
            return;
        }
        if self.tray_icon.is_null() {
            self.update_tray_icon();
            if self.tray_icon.is_null() {
                return;
            }
        }
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.host_hwnd;
        nid.uID = TRAY_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = self.tray_icon;
        let tip: Vec<u16> = "Paw Cursor".encode_utf16().collect();
        for (dst, src) in nid.szTip.iter_mut().zip(tip.iter()) {
            *dst = *src;
        }
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        if ok != 0 {
            self.tray_added = true;
        }
    }

    fn update_tray_icon(&mut self) {
        let sm = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let size = if sm >= 25 {
            32
        } else if sm >= 20 {
            24
        } else {
            16
        };
        let dark_taskbar = !system_uses_light_theme();
        let new_icon = render_tray_icon(self.session.active, size, dark_taskbar);
        if new_icon.is_null() {
            return;
        }
        let old_icon = self.tray_icon;
        self.tray_icon = new_icon;
        if self.tray_added {
            let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.host_hwnd;
            nid.uID = TRAY_ID;
            nid.uFlags = NIF_ICON;
            nid.hIcon = self.tray_icon;
            let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
            if ok == 0 {
                self.tray_added = false;
                self.add_tray();
            }
        }
        if !old_icon.is_null() && old_icon != self.tray_icon {
            destroy_icon(old_icon);
        }
    }

    fn re_add_tray(&mut self) {
        self.tray_added = false;
        if !self.tray_icon.is_null() {
            let old = self.tray_icon;
            self.tray_icon = null_mut();
            destroy_icon(old);
        }
        self.update_tray_icon();
        self.add_tray();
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
        if !self.session.active {
            return;
        }
        let Some(id) = self.session.selected_theme_id.clone() else {
            return;
        };
        if let Some(theme) = self.catalog.find(&id).cloned() {
            let state = self.ui.preview.key();
            self.preview = paw_cursor_core::load_theme_preview(&theme, state, 128).ok();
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

    fn position_and_show(&mut self) {
        let mut icon_rect: RECT = unsafe { zeroed() };
        let mut ident: NOTIFYICONIDENTIFIER = unsafe { zeroed() };
        ident.cbSize = size_of::<NOTIFYICONIDENTIFIER>() as u32;
        ident.hWnd = self.host_hwnd;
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
        self.scale = (dpi_x as f32 / 96.0).clamp(0.75, 3.0);
        let w = (WINDOW_WIDTH * self.scale).round() as i32;
        let h = (WINDOW_HEIGHT * self.scale).round() as i32;
        let work = info.rcWork;
        let mut x = if hr == 0 && icon_rect.right > icon_rect.left {
            icon_rect.right - w
        } else {
            cursor_pt.x - w
        };
        let mut y = if hr == 0 && icon_rect.right > icon_rect.left {
            icon_rect.top - h - 8
        } else {
            cursor_pt.y - h - 8
        };
        let min_x = work.left + 8;
        let max_x = (work.right - w - 8).max(min_x);
        let min_y = work.top + 8;
        let max_y = (work.bottom - h - 8).max(min_y);
        x = x.clamp(min_x, max_x);
        y = y.clamp(min_y, max_y);
        // Rounded window region (24 logical radius).
        let radius = (48.0 * self.scale).round() as i32;
        let region = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, radius.max(4), radius.max(4)) };
        unsafe {
            if !region.is_null() {
                SetWindowRgn(self.panel_hwnd, region, 1);
            }
            SetWindowPos(
                self.panel_hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE,
            );
        }
        let _ = self.data_root;
    }

    fn show_panel(&mut self) {
        self.refresh_catalog();
        self.sync_autostart_on_open();
        self.refresh_preview();
        self.ui.banner_error = None;
        self.position_and_show();
        unsafe {
            ShowWindow(self.panel_hwnd, SW_SHOW);
            SetForegroundWindow(self.panel_hwnd);
        }
        self.blur_guard_until = Some(Instant::now() + Duration::from_millis(200));
        self.last_auto_hide_at = None;
        self.update_tray_icon();
        self.invalidate();
    }

    fn hide_panel(&mut self, auto: bool) {
        if !self.panel_hwnd.is_null() {
            unsafe {
                ShowWindow(self.panel_hwnd, SW_HIDE);
            }
        }
        if self.press.is_some() {
            unsafe {
                ReleaseCapture();
            }
        }
        self.press = None;
        self.down_hit = Hit::None;
        self.ui.hide_system_caches();
        self.ui.toast = None;
        self.toast_until = None;
        self.ui.banner_error = None;
        self.backbuffer = None;
        self.preview = None;
        self.tiles.clear();
        self.catalog = ThemeCatalog {
            themes: Vec::new(),
            failures: Vec::new(),
        };
        self.popper_hide_at = None;
        if auto {
            self.last_auto_hide_at = Some(Instant::now());
        }
    }

    fn toggle_panel(&mut self) {
        let visible = unsafe { IsWindowVisible(self.panel_hwnd) } != 0;
        if visible {
            self.hide_panel(false);
            self.last_auto_hide_at = Some(Instant::now());
        } else {
            if let Some(at) = self.last_auto_hide_at {
                if at.elapsed() < Duration::from_millis(200) {
                    self.last_auto_hide_at = None;
                    return;
                }
            }
            self.show_panel();
        }
    }

    fn on_panel_deactivated(&mut self) {
        let visible = unsafe { IsWindowVisible(self.panel_hwnd) } != 0;
        if !visible {
            return;
        }
        let now = Instant::now();
        if let Some(guard) = self.blur_guard_until {
            if now < guard {
                return;
            }
        }
        self.hide_panel(true);
    }

    fn show_tray_menu(&mut self) {
        let lang = self.config.language;
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let open = wide(tr(lang, "ctx.open"));
            AppendMenuW(menu, MF_STRING, MENU_OPEN, open.as_ptr());
            let restore = wide(tr(lang, "ctx.restore"));
            let flags = MF_STRING | if self.session.active { 0 } else { MF_GRAYED };
            AppendMenuW(menu, flags, MENU_RESTORE, restore.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
            let quit = wide(tr(lang, "ctx.quit"));
            AppendMenuW(menu, MF_STRING, MENU_QUIT, quit.as_ptr());
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.host_hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.host_hwnd,
                null_mut(),
            );
            PostMessageW(self.host_hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match cmd as usize {
                MENU_OPEN => self.show_panel(),
                MENU_RESTORE => {
                    if self.session.active {
                        self.restore_system();
                    } else {
                        self.set_toast(tr(lang, "toast.alreadySystem").to_string());
                    }
                }
                MENU_QUIT => self.quit_app(),
                _ => {}
            }
        }
    }

    fn compute_hit(&self, x: f32, y: f32) -> Hit {
        hover_hit(self.ui.view, x, y, self.catalog.themes.len(), &self.ui)
    }

    fn select_theme(&mut self, theme: Theme) {
        self.debouncer.cancel();
        let previous_config = self.config.clone();
        let previous_session = self.session.clone();
        let scale = scale_from_pt(self.scale_pt);
        self.config.selected_theme_id = Some(theme.id.clone());
        self.config.cursor_scale = scale;
        if let Err(err) = self.config.save(&self.config_path) {
            self.set_error(err.to_string());
            return;
        }
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.pending_revert = Some((ticket, previous_config, previous_session));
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
        self.refresh_preview();
        self.update_tray_icon();
        self.invalidate();
    }

    fn restore_system(&mut self) {
        self.debouncer.cancel();
        if !self.session.active {
            self.set_toast(tr(self.lang(), "toast.alreadySystem").to_string());
            return;
        }
        let previous_config = self.config.clone();
        let previous_session = self.session.clone();
        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.pending_restore_prev = Some((previous_config, previous_session));
        self.session.restore_system();
        self.config.selected_theme_id = None;
        self.config.cursor_scale = scale_from_pt(self.scale_pt);
        self.save_config();
        self.active_theme_name.clear();
        self.preview = None;
        self.pending_revert = None;
        if let Some(worker) = &self.worker {
            worker.send(WorkerCmd::Restore { ticket });
        }
        self.update_tray_icon();
        self.invalidate();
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
        let layout = main_layout(self.catalog.themes.len(), self.ui.grid_scroll);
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

    fn open_url(&mut self, url: &str) {
        let op = wide("open");
        let target = wide(url);
        let result = unsafe {
            ShellExecuteW(
                self.panel_hwnd,
                op.as_ptr(),
                target.as_ptr(),
                null_mut(),
                null_mut(),
                SW_SHOWNORMAL,
            )
        };
        if (result as isize) <= 32 {
            self.set_error(format!("ShellExecuteW failed for {url}"));
        }
    }

    fn open_themes_dir(&mut self) {
        if let Err(err) = std::fs::create_dir_all(&self.themes_root) {
            self.set_error(err.to_string());
            return;
        }
        let path = strip_verbatim_prefix(&self.themes_root.to_string_lossy());
        let op = wide("explore");
        let target = wide(&path);
        let result = unsafe {
            ShellExecuteW(
                self.panel_hwnd,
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
                    self.panel_hwnd,
                    op_open.as_ptr(),
                    target.as_ptr(),
                    null_mut(),
                    null_mut(),
                    SW_SHOWNORMAL,
                )
            };
            if (fallback as isize) <= 32 {
                self.set_error("failed to open themes folder".into());
                return;
            }
        }
        self.set_toast(tr(self.lang(), "toast.dirOpen").to_string());
    }

    fn open_email(&mut self) {
        let url = "mailto:jasperxu3@gmail.com?subject=Paw%20Cursor%20Feedback";
        self.open_url(url);
        self.set_toast(tr(self.lang(), "toast.emailOpen").to_string());
    }

    fn copy_email(&mut self) {
        let text: Vec<u16> = "jasperxu3@gmail.com"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let bytes = text.len() * 2;
        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            if OpenClipboard(self.panel_hwnd) == 0 {
                self.set_error("OpenClipboard failed".into());
                return;
            }
            EmptyClipboard();
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if !handle.is_null() {
                let ptr = GlobalLock(handle);
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(text.as_ptr() as *const u8, ptr as *mut u8, bytes);
                    GlobalUnlock(handle);
                    SetClipboardData(CF_UNICODETEXT, handle);
                }
            }
            CloseClipboard();
        }
        self.set_toast(tr(self.lang(), "toast.emailCopied").to_string());
    }

    fn trigger_update_action(&mut self) {
        match self.ui.update.clone() {
            UpdateUi::Available { url, .. } => {
                self.open_url(&url);
            }
            _ if self.update_inflight => {}
            _ => {
                self.update_inflight = true;
                self.ui.update = UpdateUi::Checking;
                if !self.host_hwnd.is_null() {
                    worker::spawn_update_check(
                        self.host_hwnd as isize,
                        self.events.clone(),
                        self.config.update_channel,
                    );
                }
                self.invalidate();
            }
        }
    }

    fn execute_click(&mut self, hit: Hit) {
        let lang = self.lang();
        match hit {
            Hit::RestoreButton => {
                if self.session.active {
                    self.restore_system();
                } else {
                    self.set_toast(tr(lang, "toast.alreadySystem").to_string());
                }
            }
            Hit::Pill(idx) => {
                let state = PreviewState::from_index(idx);
                let system = !self.session.active;
                if self.ui.select_preview(state, system) {
                    self.refresh_preview();
                    self.invalidate();
                }
            }
            Hit::Tile(idx) => {
                if let Some(theme) = self.catalog.themes.get(idx).cloned() {
                    self.select_theme(theme);
                }
            }
            Hit::SizeReset => {
                if self.scale_pt == 32 {
                    self.set_toast(tr(lang, "toast.sizeAlready").to_string());
                } else {
                    self.scale_pt = 32;
                    self.config.cursor_scale = 1.0;
                    self.apply_scale_now();
                    self.set_toast(tr(lang, "toast.sizeReset").to_string());
                }
            }
            Hit::FooterQuit => self.quit_app(),
            Hit::FooterUpdate => self.trigger_update_action(),
            Hit::FooterSettings => {
                self.ui.toggle_settings();
                self.invalidate();
            }
            Hit::LaunchSwitch => {
                let enable = !self.autostart;
                self.autostart = enable;
                let exe = current_exe_clean();
                if let Some(worker) = &self.worker {
                    worker.send(WorkerCmd::SetAutostart {
                        enable,
                        exe_path: exe,
                    });
                }
                self.invalidate();
            }
            Hit::KeepSwitch => {
                self.config.keep_cursor_on_quit = !self.config.keep_cursor_on_quit;
                self.session.keep_cursor_on_quit = self.config.keep_cursor_on_quit;
                self.save_config();
                self.set_toast(tr(lang, "toast.keepSaved").to_string());
            }
            Hit::ThemeLight => {
                self.config.appearance_mode = paw_cursor_core::AppearanceMode::Light;
                self.save_config();
                self.invalidate();
            }
            Hit::ThemeDark => {
                self.config.appearance_mode = paw_cursor_core::AppearanceMode::Dark;
                self.save_config();
                self.invalidate();
            }
            Hit::LangZh => {
                self.config.language = Language::Zh;
                self.save_config();
                self.invalidate();
            }
            Hit::LangEn => {
                self.config.language = Language::En;
                self.save_config();
                self.invalidate();
            }
            Hit::OpenDir => self.open_themes_dir(),
            Hit::ChannelStable => {
                self.config.update_channel = UpdateChannel::Stable;
                self.save_config();
                self.ui.update = UpdateUi::Idle;
                self.invalidate();
            }
            Hit::ChannelBeta => {
                self.config.update_channel = UpdateChannel::Beta;
                self.save_config();
                self.ui.update = UpdateUi::Idle;
                self.invalidate();
            }
            Hit::CheckUpdate => self.trigger_update_action(),
            Hit::EmailFeedback => self.open_email(),
            Hit::CopyEmail => self.copy_email(),
            Hit::ErrorBannerClose => {
                self.ui.banner_error = None;
                self.invalidate();
            }
            Hit::SettingsScrollbar => {}
            _ => {}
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

    fn on_mouse_down(&mut self, x: f32, y: f32) {
        let hit = self.compute_hit(x, y);
        self.last_mouse = (x, y);
        if hit == Hit::Slider && self.ui.view == View::Main {
            self.press = Some(Pressed::Slider);
            self.down_hit = Hit::Slider;
            self.ui.dragging_slider = true;
            self.ui.popper_visible = true;
            self.popper_hide_at = None;
            unsafe {
                SetCapture(self.panel_hwnd);
            }
            self.update_slider_from_x(x);
            self.invalidate();
            return;
        }
        if self.ui.view == View::Settings && y >= 56.0 && y <= 56.0 + crate::ui::BODY_HEIGHT {
            let l = settings_layout(self.ui.settings_scroll);
            if hit == Hit::SettingsScrollbar {
                let t = ((y - l.scrollbar_track.y) / l.scrollbar_track.h.max(1.0)).clamp(0.0, 1.0);
                self.ui.set_scroll(t * crate::ui::settings_max_scroll());
                self.invalidate();
                return;
            }
            if hit == Hit::None {
                self.press = Some(Pressed::SettingsScroll);
                self.down_hit = Hit::None;
                self.scroll_drag_start_y = y;
                self.scroll_drag_start_scroll = self.ui.settings_scroll;
                unsafe {
                    SetCapture(self.panel_hwnd);
                }
                return;
            }
        }
        self.press = Some(Pressed::Button);
        self.down_hit = hit;
    }

    fn on_mouse_up(&mut self, x: f32, y: f32) {
        match self.press {
            Some(Pressed::Slider) => {
                self.press = None;
                self.down_hit = Hit::None;
                self.ui.dragging_slider = false;
                unsafe {
                    ReleaseCapture();
                }
                self.popper_hide_at = Some(Instant::now() + Duration::from_millis(420));
                self.invalidate();
            }
            Some(Pressed::SettingsScroll) => {
                self.press = None;
                self.down_hit = Hit::None;
                unsafe {
                    ReleaseCapture();
                }
            }
            Some(Pressed::Button) => {
                let hit = self.compute_hit(x, y);
                let down = self.down_hit;
                self.press = None;
                self.down_hit = Hit::None;
                if hit == down && hit != Hit::None {
                    self.execute_click(hit);
                }
            }
            _ => {}
        }
    }

    fn on_mouse_wheel(&mut self, steps: f32) {
        match self.ui.view {
            View::Settings => {
                self.ui.scroll_by(-steps * 48.0);
                self.invalidate();
            }
            View::Main => {
                let layout = main_layout(self.catalog.themes.len(), self.ui.grid_scroll);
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

    fn on_dpi_changed(&mut self, dpi: u32) {
        self.scale = (dpi.max(96) as f32 / 96.0).clamp(0.75, 3.0);
        let w = (WINDOW_WIDTH * self.scale).round() as i32;
        let h = (WINDOW_HEIGHT * self.scale).round() as i32;
        let radius = (48.0 * self.scale).round() as i32;
        let region = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, radius.max(4), radius.max(4)) };
        unsafe {
            if !region.is_null() {
                SetWindowRgn(self.panel_hwnd, region, 1);
            }
            SetWindowPos(
                self.panel_hwnd,
                HWND_TOPMOST,
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_NOACTIVATE,
            );
        }
        self.backbuffer = None;
        self.invalidate();
    }

    fn on_timer(&mut self) {
        let now = now_ms();
        if let Some(value) = self.debouncer.poll(now) {
            self.config.cursor_scale = value;
            self.save_config();
            if self.session.active {
                if let Some(id) = self.session.selected_theme_id.clone() {
                    if let Some(theme) = self.resolve_theme(&id) {
                        let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
                        if let Some(worker) = &self.worker {
                            worker.send(WorkerCmd::Apply {
                                ticket,
                                theme: Box::new(theme),
                                scale: CursorScale::new_clamped(value),
                            });
                        }
                    }
                }
            }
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

    fn drain_events(&mut self) {
        let drained: Vec<AppEvent> = {
            let mut queue = match self.events.lock() {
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
                    if let Some(message) = error {
                        if let Some((pending_ticket, old_config, old_session)) = self.pending_revert.take() {
                            if pending_ticket == ticket {
                                self.config = old_config;
                                self.session = old_session;
                                self.scale_pt = pt_from_scale(self.config.cursor_scale);
                                self.save_config();
                                self.refresh_preview();
                                self.update_tray_icon();
                            }
                        }
                        self.set_error(message);
                    } else {
                        if let Some((pending_ticket, _, _)) = &self.pending_revert {
                            if *pending_ticket == ticket {
                                self.pending_revert = None;
                            }
                        }
                        self.active_theme_name = self
                            .catalog
                            .find(&theme_id)
                            .map(|theme| theme.name.clone())
                            .unwrap_or_else(|| theme_id.clone());
                        self.update_tray_icon();
                    }
                }
                AppEvent::RestoreDone { error } => {
                    if let Some(message) = error {
                        if let Some((old_config, old_session)) = self.pending_restore_prev.take() {
                            self.config = old_config;
                            self.session = old_session;
                            self.save_config();
                            self.refresh_preview();
                            self.update_tray_icon();
                        }
                        self.set_error(message);
                    } else {
                        self.pending_restore_prev = None;
                        self.set_toast(tr(self.lang(), "toast.restored").to_string());
                        self.update_tray_icon();
                    }
                }
                AppEvent::AutostartDone { enable, error } => {
                    if let Some(message) = error {
                        self.autostart = !enable;
                        self.set_error(format!("{}: {message}", tr(self.lang(), "toast.launchFailed")));
                    } else {
                        self.autostart = enable;
                        self.invalidate();
                    }
                }
                AppEvent::UpdateChecked { result } => {
                    self.update_inflight = false;
                    let lang = self.lang();
                    match result {
                        Ok(UpdateDecision::Available { version, url }) => {
                            self.ui.update = UpdateUi::Available {
                                version: version.clone(),
                                url,
                            };
                            self.set_toast(format!("{} {}", tr(lang, "toast.newVersion"), version));
                        }
                        Ok(UpdateDecision::UpToDate) => {
                            self.ui.update = UpdateUi::UpToDate;
                            self.set_toast(tr(lang, "toast.latest").to_string());
                        }
                        Err(_) => {
                            self.ui.update = UpdateUi::Failed;
                            self.set_toast(tr(lang, "toast.updateFailed").to_string());
                        }
                    }
                    self.invalidate();
                }
            }
        }
        self.invalidate();
    }

    fn quit_app(&mut self) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        let pending_value = self.debouncer.flush_now();
        if let Some(value) = pending_value {
            self.config.cursor_scale = value;
        }
        self.config.cursor_scale = scale_from_pt(self.scale_pt);
        let plan = self.session.plan_quit(pending_value.is_some());
        let (reply_tx, reply_rx) = mpsc::channel();
        match plan {
            paw_cursor_core::QuitPlan::KeepCursor {
                flush_pending_scale,
            } => {
                self.save_config();
                if flush_pending_scale {
                    if let Some(id) = self.session.selected_theme_id.clone() {
                        if let Some(theme) = self.resolve_theme(&id) {
                            let ticket = self.op_gen.fetch_add(1, Ordering::SeqCst) + 1;
                            if let Some(worker) = &self.worker {
                                worker.send(WorkerCmd::Apply {
                                    ticket,
                                    theme: Box::new(theme),
                                    scale: CursorScale::new_clamped(scale_from_pt(self.scale_pt)),
                                });
                            }
                        }
                    }
                }
                if let Some(worker) = &self.worker {
                    worker.send(WorkerCmd::Shutdown {
                        restore: false,
                        reply: reply_tx,
                    });
                }
                let _ = reply_rx.recv_timeout(Duration::from_secs(4));
            }
            paw_cursor_core::QuitPlan::RestoreAndClearSelection => {
                self.op_gen.fetch_add(1, Ordering::SeqCst);
                self.config.selected_theme_id = None;
                self.save_config();
                if let Some(worker) = &self.worker {
                    worker.send(WorkerCmd::Shutdown {
                        restore: true,
                        reply: reply_tx,
                    });
                }
                let _ = reply_rx.recv_timeout(Duration::from_secs(4));
            }
        }
        unsafe {
            PostQuitMessage(0);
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
        unsafe {
            if !self.host_hwnd.is_null() {
                KillTimer(self.host_hwnd, TIMER_ID);
            }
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
        self.backbuffer = None;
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
    let ptr = app_ptr();
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    if msg != 0 && msg == app.taskbar_created_msg {
        app.re_add_tray();
        return 0;
    }
    match msg {
        WM_APP_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                app.toggle_panel();
            } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                app.show_tray_menu();
            }
            0
        }
        WM_APP_SHOW => {
            app.show_panel();
            0
        }
        WM_APP_EVENT => {
            app.drain_events();
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ID {
                app.on_timer();
            }
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wparam != 0 {
                app.handle_session_end();
            }
            0
        }
        WM_SETTINGCHANGE => {
            app.update_tray_icon();
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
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
    let ptr = app_ptr();
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let w = (WINDOW_WIDTH * app.scale).round() as i32;
            let h = (WINDOW_HEIGHT * app.scale).round() as i32;
            let need_new = match &app.backbuffer {
                Some(bb) => bb.w != w || bb.h != h,
                None => true,
            };
            if need_new {
                app.backbuffer = None;
                let mem_dc = CreateCompatibleDC(hdc);
                if !mem_dc.is_null() {
                    let bmp = CreateCompatibleBitmap(hdc, w, h);
                    if !bmp.is_null() {
                        let old = SelectObject(mem_dc, bmp);
                        app.backbuffer = Some(BackBuffer {
                            hdc: mem_dc,
                            bmp,
                            old,
                            w,
                            h,
                        });
                    } else {
                        DeleteDC(mem_dc);
                    }
                }
            }
            if let Some(bb) = &app.backbuffer {
                render::render_panel(app, bb.hdc, w, h);
                BitBlt(hdc, 0, 0, w, h, bb.hdc, 0, 0, SRCCOPY);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                app.on_panel_deactivated();
            }
            0
        }
        WM_KEYDOWN => {
            if wparam as u32 == VK_ESCAPE as u32 {
                app.hide_panel(false);
            }
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as f32 / app.scale;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / app.scale;
            app.on_mouse_move(x, y);
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as f32 / app.scale;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / app.scale;
            app.on_mouse_down(x, y);
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as f32 / app.scale;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as f32 / app.scale;
            app.on_mouse_up(x, y);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as f32 / 120.0;
            app.on_mouse_wheel(delta);
            0
        }
        WM_DPICHANGED => {
            let dpi = ((wparam >> 16) & 0xFFFF) as u32;
            app.on_dpi_changed(dpi);
            0
        }
        WM_CLOSE => {
            app.hide_panel(false);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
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
            style: CS_DROPSHADOW,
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
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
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

    let mut app = Box::new(App::new(
        hinstance,
        host_hwnd,
        panel_hwnd,
        mutex,
        gdiplus_token,
        app_icon_fallback,
    ));
    let taskbar_msg = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    app.taskbar_created_msg = taskbar_msg;
    let app_ptr = &mut *app as *mut App;
    APP_PTR.store(app_ptr, Ordering::SeqCst);

    let worker = worker::spawn_worker(
        app.data_root.clone(),
        host_hwnd as isize,
        app.op_gen.clone(),
        app.events.clone(),
    );
    app.worker = Some(worker);
    app.update_tray_icon();
    app.add_tray();
    unsafe {
        SetTimer(host_hwnd, TIMER_ID, 30, None);
    }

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
        let mut boxed = Box::from_raw(app_ptr);
        boxed.cleanup();
    }
}
