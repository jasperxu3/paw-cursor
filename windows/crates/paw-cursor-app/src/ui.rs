//! Pure UI state, logical layout rectangles and interaction math (330 px wide,
//! fixed height across Main <-> Settings so there is zero height jitter).

use paw_cursor_core::{tr, Config, Language, SessionState, UpdateChannel};

pub const WINDOW_WIDTH: f32 = 330.0;
pub const HEADER_HEIGHT: f32 = 56.0;
pub const BODY_HEIGHT: f32 = 466.0;
pub const FOOTER_HEIGHT: f32 = 48.0;
pub const WINDOW_HEIGHT: f32 = HEADER_HEIGHT + BODY_HEIGHT + FOOTER_HEIGHT;

/// Outer panel corner radius (24 logical px, same as the old
/// `CreateRoundRectRgn` ellipse diameter of 48 logical px).
pub const PANEL_RADIUS_LOGICAL: f32 = 24.0;
/// Transparent padding around the card that hosts the soft drop shadow.
pub const SHADOW_MARGIN_LOGICAL: f32 = 16.0;
/// Furthest extent of the shadow outside the card.
pub const SHADOW_SPREAD_LOGICAL: f32 = 12.0;
/// Slight downward offset of the shadow.
pub const SHADOW_OFFSET_Y_LOGICAL: f32 = 2.0;
/// Number of stacked translucent shadow layers.
pub const SHADOW_LAYERS: usize = 12;
/// Combined opacity of all shadow layers right at the card edge.
pub const SHADOW_PEAK_ALPHA: f32 = 0.26;

fn valid_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Transparent shadow margin in device pixels for a given UI scale.
pub fn shadow_margin_px(scale: f32) -> i32 {
    (SHADOW_MARGIN_LOGICAL * valid_scale(scale)).round().max(1.0) as i32
}

/// Panel corner radius in device pixels. Matches the previous
/// `CreateRoundRectRgn(..., (48.0 * scale).round(), ...)` ellipse diameter,
/// whose corner radius is half the ellipse size.
pub fn panel_corner_radius_px(scale: f32) -> f32 {
    let ellipse_px = (PANEL_RADIUS_LOGICAL * 2.0 * valid_scale(scale)).round();
    (ellipse_px / 2.0).max(0.0)
}

/// Per-layer alpha so the stacked shadow layers reach `SHADOW_PEAK_ALPHA` at
/// full overlap.
pub fn shadow_layer_alpha() -> f32 {
    let layers = SHADOW_LAYERS.max(1) as f32;
    1.0 - (1.0 - SHADOW_PEAK_ALPHA).powf(1.0 / layers)
}

/// Anti-aliased coverage (0..=1) of a rounded rectangle for a pixel whose
/// center is at `(px, py)` in card-local logical/device coordinates.
pub fn panel_corner_coverage(px: f32, py: f32, width: f32, height: f32, radius: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    let radius = radius.clamp(0.0, width.min(height) / 2.0);
    let qx = (px - width / 2.0).abs() - (width / 2.0 - radius);
    let qy = (py - height / 2.0).abs() - (height / 2.0 - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let signed_distance = outside + qx.max(qy).min(0.0) - radius;
    (0.5 - signed_distance).clamp(0.0, 1.0)
}

/// Full panel geometry in device pixels: the card position is clamped to
/// `rcWork` exactly as before, and the layered window adds the shadow margin
/// around it without moving the visible card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelGeometry {
    pub card_x: i32,
    pub card_y: i32,
    pub card_w: i32,
    pub card_h: i32,
    pub win_x: i32,
    pub win_y: i32,
    pub win_w: i32,
    pub win_h: i32,
    pub margin: i32,
    pub scale: f32,
    pub radius_px: f32,
}

pub fn panel_geometry_for(
    icon_rect: Option<(i32, i32, i32, i32)>,
    cursor: (i32, i32),
    work: (i32, i32, i32, i32),
    scale: f32,
) -> PanelGeometry {
    let scale = valid_scale(scale);
    let card_w = (WINDOW_WIDTH * scale).round() as i32;
    let card_h = (WINDOW_HEIGHT * scale).round() as i32;
    let (work_left, work_top, work_right, work_bottom) = work;
    let mut x = if let Some((_, _, right, _)) = icon_rect {
        right - card_w
    } else {
        cursor.0 - card_w
    };
    let mut y = if let Some((_, top, _, _)) = icon_rect {
        top - card_h - 8
    } else {
        cursor.1 - card_h - 8
    };
    let min_x = work_left + 8;
    let max_x = (work_right - card_w - 8).max(min_x);
    let min_y = work_top + 8;
    let max_y = (work_bottom - card_h - 8).max(min_y);
    x = x.clamp(min_x, max_x);
    y = y.clamp(min_y, max_y);
    let margin = shadow_margin_px(scale);
    PanelGeometry {
        card_x: x,
        card_y: y,
        card_w,
        card_h,
        win_x: x - margin,
        win_y: y - margin,
        win_w: card_w + margin * 2,
        win_h: card_h + margin * 2,
        margin,
        scale,
        radius_px: panel_corner_radius_px(scale),
    }
}

pub const BODY_PAD_X: f32 = 14.0;
pub const BODY_PAD_TOP: f32 = 2.0;
pub const BODY_PAD_BOTTOM: f32 = 14.0;
pub const SETTINGS_SCROLLBAR_W: f32 = 6.0;

pub const STAGE_CARD_H: f32 = 210.0;
pub const STAGE_VIEW_H: f32 = 128.0;
pub const STAGE_PILL_H: f32 = 26.0;
pub const TILE_H: f32 = 68.0;
pub const TILE_GAP: f32 = 8.0;
pub const SIZE_CARD_H: f32 = 72.0;

pub const SLIDER_MIN_PT: u32 = 16;
pub const SLIDER_MAX_PT: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Main,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewState {
    Arrow,
    Link,
    Text,
    Grab,
    Wait,
    Disabled,
}

impl PreviewState {
    pub const ALL: [PreviewState; 6] = [
        Self::Arrow,
        Self::Link,
        Self::Text,
        Self::Grab,
        Self::Wait,
        Self::Disabled,
    ];

    /// Stable key matching core preview states.
    pub fn key(self) -> &'static str {
        match self {
            Self::Arrow => "arrow",
            Self::Link => "link",
            Self::Text => "text",
            Self::Grab => "grab-open",
            Self::Wait => "wait",
            Self::Disabled => "not-allowed",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Arrow => "cursor.arrow",
            Self::Link => "cursor.link",
            Self::Text => "cursor.text",
            Self::Grab => "cursor.grab",
            Self::Wait => "cursor.wait",
            Self::Disabled => "cursor.disabled",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Arrow)
    }
}

/// Whether the preview-stage animation timer should be running. Hiding or
/// collapsing the panel, leaving the Main view, switching away from `wait`,
/// restoring the system cursor (`paw_active == false`), or having no decoded
/// wait frames all stop it. `paw_active` is the positive `SessionState.active`
/// sense: true while the paw theme replaces the system cursor.
pub fn should_run_preview_animation(
    panel_visible: bool,
    view: View,
    preview: PreviewState,
    paw_active: bool,
    has_wait_animation: bool,
) -> bool {
    panel_visible
        && view == View::Main
        && paw_active
        && preview == PreviewState::Wait
        && has_wait_animation
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateUi {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    None,
    Slider,
    SettingsScroll,
    Button,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiState {
    pub view: View,
    pub preview: PreviewState,
    pub settings_scroll: f32,
    pub grid_scroll: f32,
    pub dragging_slider: bool,
    pub popper_visible: bool,
    pub toast: Option<String>,
    pub banner_error: Option<String>,
    pub update: UpdateUi,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            view: View::Main,
            preview: PreviewState::Arrow,
            settings_scroll: 0.0,
            grid_scroll: 0.0,
            dragging_slider: false,
            popper_visible: false,
            toast: None,
            banner_error: None,
            update: UpdateUi::Idle,
        }
    }
}

impl UiState {
    /// Available update payload, only present after a check confirms a newer
    /// release. The footer update icon is shown strictly when this is `Some`.
    pub fn available_update(&self) -> Option<(&str, &str)> {
        match &self.update {
            UpdateUi::Available { version, url } => Some((version.as_str(), url.as_str())),
            _ => None,
        }
    }

    /// The footer update icon participates in layout and hit-testing only when
    /// an update is available; otherwise the footer shows only Settings.
    pub fn update_icon_visible(&self) -> bool {
        self.available_update().is_some()
    }

    /// Switching update channel clears any previously confirmed update so the
    /// footer icon hides until the silent re-check confirms one again.
    pub fn on_update_channel_changed(&mut self) {
        self.update = UpdateUi::Idle;
    }

    pub fn toggle_settings(&mut self) -> View {
        self.view = match self.view {
            View::Main => View::Settings,
            View::Settings => View::Main,
        };
        self.view
    }

    pub fn open_settings(&mut self) {
        self.view = View::Settings;
        self.settings_scroll = 0.0;
    }

    pub fn select_preview(&mut self, preview: PreviewState, system_active: bool) -> bool {
        if system_active {
            return false;
        }
        self.preview = preview;
        true
    }

    pub fn set_scroll(&mut self, scroll: f32) {
        self.settings_scroll = clamp_settings_scroll(scroll);
    }

    pub fn scroll_by(&mut self, delta: f32) {
        self.set_scroll(self.settings_scroll + delta);
    }

    pub fn set_grid_scroll(&mut self, scroll: f32, theme_count: usize) {
        let max = grid_max_scroll(theme_count);
        self.grid_scroll = scroll.clamp(0.0, max);
    }

    pub fn hide_system_caches(&mut self) {
        self.dragging_slider = false;
        self.popper_visible = false;
        self.grid_scroll = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: (self.w - dx * 2.0).max(0.0),
            h: (self.h - dy * 2.0).max(0.0),
        }
    }

    pub fn translate_y(&self, dy: f32) -> Self {
        Self {
            y: self.y + dy,
            ..*self
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

// Prototype `.restore-btn` (variant-a.html): height 28, padding 0 10px 0 8px,
// 11px icon, 4px gap, bold 10.5px label, right margin 14.
pub const RESTORE_PAD_LEFT: f32 = 8.0;
pub const RESTORE_ICON: f32 = 11.0;
pub const RESTORE_GAP: f32 = 4.0;
pub const RESTORE_PAD_RIGHT: f32 = 10.0;
pub const RESTORE_HEIGHT: f32 = 28.0;
pub const RESTORE_RIGHT_MARGIN: f32 = 14.0;
pub const RESTORE_TEXT_X: f32 = RESTORE_PAD_LEFT + RESTORE_ICON + RESTORE_GAP;
pub const RESTORE_CONTENT_RIGHT: f32 = RESTORE_PAD_RIGHT;
/// Prototype buttons use `box-sizing: border-box`; the 1 px border on each
/// side is part of the outer width.
pub const BUTTON_BORDER_X: f32 = 2.0;

/// Width of the header restore button from its measured label width.
pub fn restore_width(text_width: f32) -> f32 {
    let measured = if text_width.is_finite() && text_width > 0.0 {
        text_width
    } else {
        0.0
    };
    (RESTORE_PAD_LEFT + RESTORE_ICON + RESTORE_GAP + measured + RESTORE_PAD_RIGHT + BUTTON_BORDER_X)
        .ceil()
}

#[derive(Debug, Clone, Copy)]
pub struct HeaderLayout {
    pub rect: Rect,
    pub restore: Rect,
    pub brand: Rect,
    pub subtitle: Rect,
}

/// Pure-layout fallback metrics used by tests/default callers; the Win32
/// renderer always computes measured metrics from the current label + language.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiMetrics {
    pub restore_w: f32,
    pub footer_settings_w: f32,
    pub check_update_w: f32,
    pub size_reset_w: f32,
}

impl Default for UiMetrics {
    fn default() -> Self {
        Self {
            restore_w: restore_width(62.0),
            footer_settings_w: footer_settings_width(21.0),
            check_update_w: check_update_width(42.0),
            size_reset_w: size_reset_width(24.0),
        }
    }
}

pub fn header_layout() -> HeaderLayout {
    header_layout_for(UiMetrics::default().restore_w)
}

pub fn header_layout_for(restore_width: f32) -> HeaderLayout {
    let restore_w = if restore_width.is_finite() && restore_width > 0.0 {
        restore_width
    } else {
        UiMetrics::default().restore_w
    };
    HeaderLayout {
        rect: Rect::new(0.0, 0.0, WINDOW_WIDTH, HEADER_HEIGHT),
        restore: Rect::new(
            WINDOW_WIDTH - RESTORE_RIGHT_MARGIN - restore_w,
            15.0,
            restore_w,
            RESTORE_HEIGHT,
        ),
        brand: Rect::new(14.0, 13.0, 180.0, 18.0),
        subtitle: Rect::new(14.0, 33.0, 200.0, 14.0),
    }
}

#[derive(Debug, Clone)]
pub struct MainLayout {
    pub stage_card: Rect,
    pub stage_meta: Rect,
    pub stage_view: Rect,
    pub preview_box: Rect,
    pub pills: Vec<Rect>,
    pub tiles: Vec<Rect>,
    pub grid_viewport: Rect,
    pub size_card: Rect,
    pub size_reset: Rect,
    pub slider_track: Rect,
    pub slider_shell: Rect,
}

pub fn theme_count_grid_rows(count: usize) -> usize {
    let count = count.max(8);
    (count + 3) / 4
}

pub fn grid_viewport_height() -> f32 {
    TILE_H * 2.0 + TILE_GAP
}

pub fn grid_content_height(count: usize) -> f32 {
    let rows = theme_count_grid_rows(count) as f32;
    rows * TILE_H + (rows - 1.0).max(0.0) * TILE_GAP
}

pub fn grid_max_scroll(count: usize) -> f32 {
    (grid_content_height(count) - grid_viewport_height()).max(0.0)
}

pub fn main_layout(theme_count: usize, grid_scroll: f32) -> MainLayout {
    main_layout_for(theme_count, grid_scroll, UiMetrics::default().size_reset_w)
}

pub fn main_layout_for(theme_count: usize, grid_scroll: f32, size_reset_width: f32) -> MainLayout {
    let size_reset_w = if size_reset_width.is_finite() && size_reset_width > 0.0 {
        size_reset_width
    } else {
        UiMetrics::default().size_reset_w
    };
    let body_y = HEADER_HEIGHT;
    let card_w = WINDOW_WIDTH - BODY_PAD_X * 2.0;
    let stage_card = Rect::new(BODY_PAD_X, body_y + BODY_PAD_TOP, card_w, STAGE_CARD_H);
    let stage_meta = Rect::new(stage_card.x + 13.0, stage_card.y + 10.0, card_w - 26.0, 18.0);
    let stage_view = Rect::new(stage_card.x + 10.0, stage_card.y + 36.0, card_w - 20.0, STAGE_VIEW_H);
    let fixed_preview = 67.0_f32;
    let preview_box = Rect::new(
        stage_view.x + (stage_view.w - fixed_preview) / 2.0,
        stage_view.y + (stage_view.h - fixed_preview) / 2.0,
        fixed_preview,
        fixed_preview,
    );
    let pill_gap = 5.0;
    let pills_y = stage_view.y + stage_view.h + 9.0;
    let pill_w = (stage_view.w - pill_gap * 5.0) / 6.0;
    let pills = (0..6)
        .map(|i| Rect::new(stage_view.x + i as f32 * (pill_w + pill_gap), pills_y, pill_w, STAGE_PILL_H))
        .collect();

    let grid_viewport = Rect::new(
        BODY_PAD_X,
        stage_card.bottom() + 12.0,
        card_w,
        grid_viewport_height(),
    );
    let tile_w = (card_w - TILE_GAP * 3.0) / 4.0;
    let mut tiles = Vec::new();
    let rows = theme_count_grid_rows(theme_count);
    for row in 0..rows {
        for col in 0..4 {
            let idx = row * 4 + col;
            if idx >= theme_count {
                break;
            }
            let y = grid_viewport.y - grid_scroll + row as f32 * (TILE_H + TILE_GAP);
            tiles.push(Rect::new(
                BODY_PAD_X + col as f32 * (tile_w + TILE_GAP),
                y,
                tile_w,
                TILE_H,
            ));
        }
    }

    let size_card = Rect::new(
        BODY_PAD_X,
        grid_viewport.bottom() + 12.0,
        card_w,
        SIZE_CARD_H,
    );
    let size_reset = Rect::new(
        size_card.right() - 12.0 - size_reset_w,
        size_card.y + 9.0,
        size_reset_w,
        24.0,
    );
    let slider_y = size_card.y + 42.0;
    let scale_end_w = 30.0;
    let track_x = size_card.x + 12.0 + scale_end_w + 8.0;
    let track_w = size_card.w - 24.0 - scale_end_w * 2.0 - 16.0;
    let slider_shell = Rect::new(track_x, slider_y, track_w, 18.0);
    let slider_track = Rect::new(track_x + 8.0, slider_y + 7.0, track_w - 16.0, 4.0);

    MainLayout {
        stage_card,
        stage_meta,
        stage_view,
        preview_box,
        pills,
        tiles,
        grid_viewport,
        size_card,
        size_reset,
        slider_track,
        slider_shell,
    }
}

pub fn pt_from_scale(scale: f64) -> u32 {
    ((scale * 32.0).round() as i64).clamp(SLIDER_MIN_PT as i64, SLIDER_MAX_PT as i64) as u32
}

pub fn scale_from_pt(pt: u32) -> f64 {
    pt.clamp(SLIDER_MIN_PT, SLIDER_MAX_PT) as f64 / 32.0
}

pub fn pt_from_slider_x(x: f32, track: Rect) -> u32 {
    let t = ((x - track.x) / track.w.max(1.0)).clamp(0.0, 1.0);
    let pt = SLIDER_MIN_PT as f32 + t * (SLIDER_MAX_PT - SLIDER_MIN_PT) as f32;
    pt.round() as u32
}

pub fn slider_x_for_pt(pt: u32, track: Rect) -> f32 {
    let t = (pt.clamp(SLIDER_MIN_PT, SLIDER_MAX_PT) - SLIDER_MIN_PT) as f32
        / (SLIDER_MAX_PT - SLIDER_MIN_PT) as f32;
    track.x + t * track.w
}

pub fn format_multiplier(pt: u32) -> String {
    let mut s = format!("{:.2}", pt as f64 / 32.0);
    if s.ends_with('0') {
        s.pop();
    }
    format!("{s}×")
}

pub fn format_popper(pt: u32) -> String {
    format!("{} · {} pt", format_multiplier(pt), pt)
}

pub fn format_effective_pt(scale: f64) -> u32 {
    pt_from_scale(scale)
}

/// Localized label for the settings page "check update" action, matching the
/// update state currently shown by the UI.
pub fn update_button_label(lang: Language, update: &UpdateUi) -> &'static str {
    let key = match update {
        UpdateUi::Idle => "update.check.btn",
        UpdateUi::Checking => "update.checking.btn",
        UpdateUi::UpToDate => "update.uptodate.btn",
        UpdateUi::Available { .. } => "update.found.btn",
        UpdateUi::Failed => "update.failed.btn",
    };
    tr(lang, key)
}

/// Label rendered in the main page size-reset pill (same for measuring and
/// drawing so the adaptive width matches the painted text).
pub fn size_reset_label(lang: Language) -> String {
    if lang == Language::En {
        format!("{} {}", tr(lang, "size.reset.word"), tr(lang, "size.reset.pt"))
    } else {
        tr(lang, "size.reset.pt").to_string()
    }
}

// ---------------- Settings layout (scrollable, fixed viewport height) ----------------

/// Reused inter-group spacing (card bottom -> next group/card top = 24 px).
pub const SETTINGS_GROUP_GAP: f32 = 24.0;
/// Windows settings-page quit button reuses the old footer quit button size.
pub const SETTINGS_QUIT_W: f32 = 66.0;
pub const SETTINGS_QUIT_H: f32 = 28.0;
pub const SETTINGS_CONTENT_HEIGHT: f32 = 910.0;

pub fn settings_max_scroll() -> f32 {
    (SETTINGS_CONTENT_HEIGHT - BODY_HEIGHT).max(0.0)
}

pub fn clamp_settings_scroll(scroll: f32) -> f32 {
    scroll.clamp(0.0, settings_max_scroll())
}

pub fn settings_content_x() -> f32 {
    BODY_PAD_X
}

pub fn settings_content_w() -> f32 {
    WINDOW_WIDTH - BODY_PAD_X * 2.0 - SETTINGS_SCROLLBAR_W
}

#[derive(Debug, Clone)]
pub struct SettingsLayout {
    pub body: Rect,
    pub content: Rect,
    pub scrollbar_track: Rect,
    pub scrollbar_thumb: Rect,
    pub launch_row: Rect,
    pub launch_switch: Rect,
    pub keep_row: Rect,
    pub keep_switch: Rect,
    pub appearance_card: Rect,
    pub theme_light: Rect,
    pub theme_dark: Rect,
    pub language_card: Rect,
    pub lang_zh: Rect,
    pub lang_en: Rect,
    pub dir_card: Rect,
    pub open_dir: Rect,
    pub update_card: Rect,
    pub channel_stable: Rect,
    pub channel_beta: Rect,
    pub check_update: Rect,
    pub feedback_card: Rect,
    pub email_feedback: Rect,
    pub copy_email: Rect,
    pub settings_quit: Rect,
    pub brand: Rect,
}

fn vrect(x: f32, virtual_y: f32, w: f32, h: f32, scroll: f32) -> Rect {
    Rect::new(x, HEADER_HEIGHT + virtual_y - scroll, w, h)
}

pub fn settings_layout(scroll: f32) -> SettingsLayout {
    settings_layout_for(scroll, UiMetrics::default().check_update_w)
}

pub fn settings_layout_for(scroll: f32, check_update_width: f32) -> SettingsLayout {
    let scroll = clamp_settings_scroll(scroll);
    let x = settings_content_x();
    let w = settings_content_w();
    let body = Rect::new(0.0, HEADER_HEIGHT, WINDOW_WIDTH, BODY_HEIGHT);
    let content = Rect::new(x, HEADER_HEIGHT - scroll, w, SETTINGS_CONTENT_HEIGHT);
    let max_scroll = settings_max_scroll().max(1.0);
    let track_h = BODY_HEIGHT - 16.0;
    let thumb_h = (BODY_HEIGHT / SETTINGS_CONTENT_HEIGHT * track_h).max(28.0);
    let thumb_y = HEADER_HEIGHT + 8.0 + (scroll / max_scroll) * (track_h - thumb_h);
    let scrollbar_track = Rect::new(WINDOW_WIDTH - 10.0, HEADER_HEIGHT + 8.0, 4.0, track_h);
    let scrollbar_thumb = Rect::new(scrollbar_track.x, thumb_y, 4.0, thumb_h);

    // Behavior group: virtual y 18..122, two 52px rows.
    let launch_row = vrect(x, 18.0, w, 52.0, scroll);
    let launch_switch = vrect(x + w - 12.0 - 34.0, 18.0 + 16.0, 34.0, 20.0, scroll);
    let keep_row = vrect(x, 70.0, w, 52.0, scroll);
    let keep_switch = vrect(x + w - 12.0 - 34.0, 70.0 + 16.0, 34.0, 20.0, scroll);

    // Appearance card: y 146..232 (set-stack: title, seg 30px).
    let appearance_card = vrect(x, 146.0, w, 86.0, scroll);
    let seg_w = w - 24.0;
    let seg_x = x + 12.0;
    let seg_y = 146.0 + 48.0;
    let half = (seg_w - 4.0) / 2.0;
    let theme_light = vrect(seg_x + 2.0, seg_y, half, 28.0, scroll);
    let theme_dark = vrect(seg_x + 2.0 + half, seg_y, half, 28.0, scroll);

    // Language card: y 256..342.
    let language_card = vrect(x, 256.0, w, 86.0, scroll);
    let lang_zh = vrect(seg_x + 2.0, 256.0 + 48.0, half, 28.0, scroll);
    let lang_en = vrect(seg_x + 2.0 + half, 256.0 + 48.0, half, 28.0, scroll);

    // Directory card: y 366..454, action button at bottom.
    let dir_card = vrect(x, 366.0, w, 88.0, scroll);
    let open_dir = vrect(x + 12.0, 366.0 + 50.0, w - 24.0, 28.0, scroll);

    // Update card: y 478..602, channel row 52, update row 72 (contains button).
    let update_card = vrect(x, 478.0, w, 124.0, scroll);
    let channel_w = 94.0;
    let ch_half = (channel_w - 4.0) / 2.0;
    let ch_x = x + w - 12.0 - channel_w;
    let channel_stable = vrect(ch_x + 2.0, 478.0 + 12.0, ch_half, 26.0, scroll);
    let channel_beta = vrect(ch_x + 2.0 + ch_half, 478.0 + 12.0, ch_half, 26.0, scroll);
    let check_update_w = if check_update_width.is_finite() && check_update_width > 0.0 {
        check_update_width
    } else {
        UiMetrics::default().check_update_w
    };
    let check_update = vrect(x + w - 12.0 - check_update_w, 478.0 + 78.0, check_update_w, 28.0, scroll);

    // Feedback card: y 626..722.
    let feedback_card = vrect(x, 626.0, w, 96.0, scroll);
    let fw = (w - 24.0 - 6.0) / 2.0;
    let email_feedback = vrect(x + 12.0, 626.0 + 56.0, fw, 29.0, scroll);
    let copy_email = vrect(x + 12.0 + fw + 6.0, 626.0 + 56.0, fw, 29.0, scroll);

    // Quit button (Windows-only placement) above the centered brand card,
    // reusing the existing 24 px inter-group gap above and below.
    let quit_y = 722.0 + SETTINGS_GROUP_GAP;
    let settings_quit = vrect(
        x + (w - SETTINGS_QUIT_W) / 2.0,
        quit_y,
        SETTINGS_QUIT_W,
        SETTINGS_QUIT_H,
        scroll,
    );
    // Brand block: shifted down to leave room for the quit button.
    let brand_y = quit_y + SETTINGS_QUIT_H + SETTINGS_GROUP_GAP;
    let brand = vrect(x, brand_y, w, 110.0, scroll);

    SettingsLayout {
        body,
        content,
        scrollbar_track,
        scrollbar_thumb,
        launch_row,
        launch_switch,
        keep_row,
        keep_switch,
        appearance_card,
        theme_light,
        theme_dark,
        language_card,
        lang_zh,
        lang_en,
        dir_card,
        open_dir,
        update_card,
        channel_stable,
        channel_beta,
        check_update,
        feedback_card,
        email_feedback,
        copy_email,
        settings_quit,
        brand,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FooterLayout {
    pub rect: Rect,
    pub update: Option<Rect>,
    pub settings: Rect,
}

/// Non-modal error banner shown at the top of the body; close button on the right.
pub fn error_banner_layout() -> (Rect, Rect) {
    let banner = Rect::new(10.0, HEADER_HEIGHT + 6.0, WINDOW_WIDTH - 20.0, 42.0);
    let close = Rect::new(banner.right() - 30.0, banner.y + 10.0, 24.0, 24.0);
    (banner, close)
}

// Prototype `.foot-btn` (variant-a.html): height 29, min-width 29, padding
// 0 7px, 13px icon, 4px gap, 10.5px label.
pub const FOOTER_SETTINGS_PAD_X: f32 = 7.0;
pub const FOOTER_SETTINGS_ICON: f32 = 13.0;
pub const FOOTER_SETTINGS_GAP: f32 = 4.0;
pub const FOOTER_SETTINGS_MIN_W: f32 = 29.0;
pub const FOOTER_SETTINGS_TEXT_X: f32 =
    FOOTER_SETTINGS_PAD_X + FOOTER_SETTINGS_ICON + FOOTER_SETTINGS_GAP;
// Prototype `.primary-btn` (check update / email feedback): padding 0 11px.
pub const CHECK_UPDATE_PAD_X: f32 = 11.0;
// Prototype `.size-reset`: padding 0 7px.
pub const SIZE_RESET_PAD_X: f32 = 7.0;
// Accepted Chinese pill width; English `Reset 1.0×` grows from this floor.
pub const SIZE_RESET_MIN_W: f32 = 58.0;

/// Width of the footer Settings button from its measured label width using
/// the prototype formula: 7 left pad + 13 icon + 4 gap + text + 7 right pad
/// + 2 px border (border-box).
pub fn footer_settings_width(text_width: f32) -> f32 {
    let measured = if text_width.is_finite() && text_width > 0.0 {
        text_width
    } else {
        0.0
    };
    (FOOTER_SETTINGS_PAD_X + FOOTER_SETTINGS_ICON + FOOTER_SETTINGS_GAP + measured
        + FOOTER_SETTINGS_PAD_X
        + BUTTON_BORDER_X)
        .ceil()
        .max(FOOTER_SETTINGS_MIN_W)
}

/// Width of the settings-page check-update button from its measured label
/// width: prototype `.primary-btn` has 11px horizontal padding, a 2 px
/// border-box border, and no fixed minimum/floor.
pub fn check_update_width(text_width: f32) -> f32 {
    let measured = if text_width.is_finite() && text_width > 0.0 {
        text_width
    } else {
        0.0
    };
    (measured + CHECK_UPDATE_PAD_X * 2.0 + BUTTON_BORDER_X).ceil()
}

/// Width of the main page size-reset button from its measured label width:
/// `max(58, text + 14 padding + 2 border)`, keeping the accepted Chinese width
/// while letting the English `Reset 1.0×` label grow the pill.
pub fn size_reset_width(text_width: f32) -> f32 {
    let measured = if text_width.is_finite() && text_width > 0.0 {
        text_width
    } else {
        0.0
    };
    (measured + SIZE_RESET_PAD_X * 2.0 + BUTTON_BORDER_X)
        .ceil()
        .max(SIZE_RESET_MIN_W)
}

pub fn footer_layout(show_update: bool) -> FooterLayout {
    footer_layout_for(show_update, UiMetrics::default().footer_settings_w)
}

pub fn footer_layout_for(show_update: bool, settings_width: f32) -> FooterLayout {
    let y = HEADER_HEIGHT + BODY_HEIGHT;
    let settings_w = if settings_width.is_finite() && settings_width > 0.0 {
        settings_width.max(FOOTER_SETTINGS_MIN_W)
    } else {
        UiMetrics::default().footer_settings_w
    };
    let settings = Rect::new(WINDOW_WIDTH - 10.0 - settings_w, y + 9.5, settings_w, 29.0);
    let update = if show_update {
        Some(Rect::new(settings.x - 10.0 - 29.0, y + 9.5, 29.0, 29.0))
    } else {
        None
    };
    FooterLayout {
        rect: Rect::new(0.0, y, WINDOW_WIDTH, FOOTER_HEIGHT),
        update,
        settings,
    }
}

/// Footer Settings button label key for the current view (gear + Settings on
/// the main page, chevron + Back on the settings page).
pub fn footer_settings_label_key(view: View) -> &'static str {
    match view {
        View::Main => "foot.settings.label",
        View::Settings => "foot.settings.back.label",
    }
}

// ---------------- Hit-testing enums ----------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    None,
    RestoreButton,
    StageView,
    Pill(usize),
    Tile(usize),
    SizeReset,
    Slider,
    FooterUpdate,
    FooterSettings,
    SettingsQuit,
    LaunchSwitch,
    KeepSwitch,
    ThemeLight,
    ThemeDark,
    LangZh,
    LangEn,
    OpenDir,
    ChannelStable,
    ChannelBeta,
    CheckUpdate,
    EmailFeedback,
    CopyEmail,
    ErrorBannerClose,
    SettingsScrollbar,
}

pub fn hover_hit(view: View, x: f32, y: f32, theme_count: usize, ui: &UiState) -> Hit {
    hover_hit_with_metrics(view, x, y, theme_count, ui, UiMetrics::default())
}

/// Localized hit-testing using the same measured widths as the renderer.
pub fn hover_hit_for(
    view: View,
    x: f32,
    y: f32,
    theme_count: usize,
    ui: &UiState,
    footer_settings_width: f32,
    check_update_width: f32,
) -> Hit {
    let metrics = UiMetrics {
        footer_settings_w: footer_settings_width,
        check_update_w: check_update_width,
        ..UiMetrics::default()
    };
    hover_hit_with_metrics(view, x, y, theme_count, ui, metrics)
}

/// Hit-testing with the exact measured button widths shared with rendering.
pub fn hover_hit_with_metrics(
    view: View,
    x: f32,
    y: f32,
    theme_count: usize,
    ui: &UiState,
    metrics: UiMetrics,
) -> Hit {
    if ui.banner_error.is_some() {
        let (banner, close) = error_banner_layout();
        if close.contains(x, y) {
            return Hit::ErrorBannerClose;
        }
        if banner.contains(x, y) {
            return Hit::None;
        }
    }
    let header = header_layout_for(metrics.restore_w);
    if header.restore.contains(x, y) {
        return Hit::RestoreButton;
    }
    if header.rect.contains(x, y) {
        return Hit::None;
    }
    let footer = footer_layout_for(ui.update_icon_visible(), metrics.footer_settings_w);
    if let Some(update) = footer.update {
        if update.contains(x, y) {
            return Hit::FooterUpdate;
        }
    }
    if footer.settings.contains(x, y) {
        return Hit::FooterSettings;
    }
    match view {
        View::Main => {
            let layout = main_layout_for(theme_count, ui.grid_scroll, metrics.size_reset_w);
            if layout.grid_viewport.contains(x, y) {
                for (idx, tile) in layout.tiles.iter().enumerate() {
                    if tile.contains(x, y) {
                        return Hit::Tile(idx);
                    }
                }
            }
            for (idx, pill) in layout.pills.iter().enumerate() {
                if pill.contains(x, y) {
                    return Hit::Pill(idx);
                }
            }
            if layout.size_reset.contains(x, y) {
                return Hit::SizeReset;
            }
            if layout.slider_shell.contains(x, y) {
                return Hit::Slider;
            }
            if layout.stage_view.contains(x, y) {
                return Hit::StageView;
            }
            Hit::None
        }
        View::Settings => {
            if y < HEADER_HEIGHT || y > HEADER_HEIGHT + BODY_HEIGHT {
                return Hit::None;
            }
            let l = settings_layout_for(ui.settings_scroll, metrics.check_update_w);
            if l.scrollbar_track.contains(x, y) {
                return Hit::SettingsScrollbar;
            }
            for (hit, rect) in [
                (Hit::LaunchSwitch, Rect::new(l.launch_switch.x - 8.0, l.launch_row.y, l.launch_switch.w + 20.0, l.launch_row.h)),
                (Hit::KeepSwitch, Rect::new(l.keep_switch.x - 8.0, l.keep_row.y, l.keep_switch.w + 20.0, l.keep_row.h)),
                (Hit::ThemeLight, l.theme_light),
                (Hit::ThemeDark, l.theme_dark),
                (Hit::LangZh, l.lang_zh),
                (Hit::LangEn, l.lang_en),
                (Hit::OpenDir, l.open_dir),
                (Hit::ChannelStable, l.channel_stable),
                (Hit::ChannelBeta, l.channel_beta),
                (Hit::CheckUpdate, l.check_update),
                (Hit::EmailFeedback, l.email_feedback),
                (Hit::CopyEmail, l.copy_email),
                (Hit::SettingsQuit, l.settings_quit),
            ] {
                if rect.contains(x, y) {
                    return hit;
                }
            }
            Hit::None
        }
    }
}

/// Clicking a tile/checkbox while on system cursor saves the preference and
/// must not apply a paw (rule 5); clicking a paw tile does apply.
pub fn preference_click_keeps_system(session: &SessionState) -> bool {
    !session.active
}

/// Trim transparent rows? Not needed; kept for tests around fixed height.
pub fn window_height_for_view(_view: View) -> f32 {
    WINDOW_HEIGHT
}

pub fn config_language(config: &Config) -> Language {
    config.language
}

pub fn config_channel(config: &Config) -> UpdateChannel {
    config.update_channel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_and_settings_share_exact_window_height_and_chrome() {
        assert_eq!(WINDOW_WIDTH, 330.0);
        assert_eq!(window_height_for_view(View::Main), window_height_for_view(View::Settings));
        assert_eq!(WINDOW_HEIGHT, 570.0);
        let header = header_layout();
        let footer = footer_layout(true);
        let update = footer.update.expect("update button visible when available");
        assert_eq!(header.rect.h, 56.0);
        assert_eq!(footer.rect.h, 48.0);
        assert_eq!(footer.rect.y, header.rect.h + BODY_HEIGHT);
        assert_eq!(footer.rect.bottom(), WINDOW_HEIGHT);
        // Footer buttons keep a 10 px gap and independent outlined hit boxes.
        assert!((footer.settings.x - update.right() - 10.0).abs() < 0.01);
        for rect in [header.restore, update, footer.settings] {
            assert!(rect.x >= 0.0 && rect.right() <= WINDOW_WIDTH);
            assert!(rect.y >= 0.0 && rect.bottom() <= WINDOW_HEIGHT);
        }
        // Without an available update the update button is omitted from layout
        // entirely while Settings stays anchored at the bottom-right.
        let hidden = footer_layout(false);
        assert!(hidden.update.is_none());
        assert_eq!(hidden.settings, footer.settings);
    }

    #[test]
    fn main_view_layout_fits_fixed_body_with_eight_cells() {
        assert_eq!(BODY_HEIGHT, 466.0);
        let layout = main_layout(8, 0.0);
        assert_eq!(layout.tiles.len(), 8);
        assert!(layout.stage_card.y >= HEADER_HEIGHT);
        assert!(layout.size_card.bottom() <= HEADER_HEIGHT + BODY_HEIGHT);
        // Four columns × two rows with 8 px gaps.
        assert!((layout.tiles[1].x - layout.tiles[0].right() - 8.0).abs() < 0.01);
        assert!((layout.tiles[4].y - layout.tiles[0].bottom() - 8.0).abs() < 0.01);
        assert_eq!(layout.pills.len(), 6);
        for pill in &layout.pills {
            assert!(pill.bottom() <= layout.stage_card.bottom());
        }
        // Preview box stays fixed in the stage (optically centered content via offset).
        let center_x = layout.preview_box.x + layout.preview_box.w / 2.0;
        let stage_center_x = layout.stage_view.x + layout.stage_view.w / 2.0;
        assert!((center_x - stage_center_x).abs() < 0.01);
        assert_eq!(grid_max_scroll(8), 0.0);
        assert!(grid_max_scroll(12) > 0.0);
        // Custom themes beyond 8 scroll inside the fixed 2-row viewport.
        let scrolled = main_layout(10, grid_max_scroll(10));
        assert_eq!(scrolled.tiles.len(), 10);
        assert!(scrolled.tiles[8].y < layout.grid_viewport.bottom());
        assert!(scrolled.tiles[8].y >= layout.grid_viewport.y);
    }

    #[test]
    fn settings_scroll_is_clamped_and_controls_move_with_scroll() {
        assert_eq!(settings_max_scroll(), SETTINGS_CONTENT_HEIGHT - BODY_HEIGHT);
        assert_eq!(clamp_settings_scroll(-50.0), 0.0);
        assert_eq!(clamp_settings_scroll(9999.0), settings_max_scroll());
        let top = settings_layout(0.0);
        let moved = settings_layout(100.0);
        assert!((moved.launch_row.y - top.launch_row.y + 100.0).abs() < 0.01);
        assert!(top.launch_switch.x >= top.content.x);
        assert!(top.open_dir.right() <= settings_content_x() + settings_content_w());
        assert!(top.check_update.right() <= settings_content_x() + settings_content_w());
        assert!(top.email_feedback.right() < top.copy_email.x);
        // Windows quit moved above the brand card, centered, with the existing
        // 24 px inter-group gap above and below.
        assert!(
            (top.settings_quit.x + top.settings_quit.w / 2.0
                - (top.brand.x + top.brand.w / 2.0))
                .abs()
                < 0.01
        );
        assert!(
            (top.settings_quit.y - top.feedback_card.bottom() - SETTINGS_GROUP_GAP).abs() < 0.01
        );
        assert!(
            (top.brand.y - top.settings_quit.bottom() - SETTINGS_GROUP_GAP).abs() < 0.01
        );
        // Brand block is reachable at max scroll.
        let bottom = settings_layout(settings_max_scroll());
        assert!(bottom.settings_quit.y >= HEADER_HEIGHT);
        assert!(bottom.brand.bottom() <= HEADER_HEIGHT + BODY_HEIGHT + 14.0);
        let mut ui = UiState::default();
        ui.scroll_by(1000.0);
        assert_eq!(ui.settings_scroll, settings_max_scroll());
    }

    #[test]
    fn slider_math_is_integer_pt_and_formats_popper() {
        assert_eq!(SLIDER_MIN_PT, 16);
        assert_eq!(SLIDER_MAX_PT, 32);
        assert_eq!(pt_from_scale(0.5), 16);
        assert_eq!(pt_from_scale(0.75), 24);
        assert_eq!(pt_from_scale(1.0), 32);
        assert_eq!(scale_from_pt(24), 0.75);
        assert_eq!(format_multiplier(16), "0.5×");
        assert_eq!(format_multiplier(24), "0.75×");
        assert_eq!(format_multiplier(32), "1.0×");
        assert_eq!(format_popper(24), "0.75× · 24 pt");
        let layout = main_layout(8, 0.0);
        assert_eq!(pt_from_slider_x(layout.slider_track.x, layout.slider_track), 16);
        assert_eq!(
            pt_from_slider_x(layout.slider_track.x + layout.slider_track.w, layout.slider_track),
            32
        );
        let mid = layout.slider_track.x + layout.slider_track.w / 2.0;
        assert_eq!(pt_from_slider_x(mid, layout.slider_track), 24);
        let x24 = slider_x_for_pt(24, layout.slider_track);
        assert!((x24 - mid).abs() < 0.01);
    }

    #[test]
    fn ui_state_rules_for_preview_settings_and_system_mode() {
        let mut ui = UiState::default();
        assert_eq!(ui.view, View::Main);
        assert!(ui.select_preview(PreviewState::Link, false));
        assert_eq!(ui.preview, PreviewState::Link);
        // System cursor state: six preview pills stay grayed/disabled.
        assert!(!ui.select_preview(PreviewState::Wait, true));
        assert_eq!(ui.preview, PreviewState::Link);
        assert_eq!(ui.toggle_settings(), View::Settings);
        assert_eq!(ui.toggle_settings(), View::Main);
        ui.open_settings();
        assert_eq!(ui.view, View::Settings);
        assert_eq!(ui.settings_scroll, 0.0);
        assert_eq!(PreviewState::ALL.len(), 6);
        assert_eq!(PreviewState::from_index(4), PreviewState::Wait);
        assert_eq!(PreviewState::Link.key(), "link");
        assert_eq!(PreviewState::Grab.key(), "grab-open");
        assert_eq!(PreviewState::Disabled.key(), "not-allowed");
        for (idx, state) in PreviewState::ALL.iter().enumerate() {
            assert_eq!(state.index(), idx);
            assert!(!paw_cursor_core::tr(Language::Zh, state.label_key()).is_empty());
            assert!(!paw_cursor_core::tr(Language::En, state.label_key()).is_empty());
        }
    }

    #[test]
    fn hit_testing_finds_every_primary_control() {
        let ui = UiState::default();
        let header = header_layout();
        let restore_center = (header.restore.x + 10.0, header.restore.y + 10.0);
        assert_eq!(hover_hit(View::Main, restore_center.0, restore_center.1, 8, &ui), Hit::RestoreButton);
        let footer = footer_layout(false);
        let mut with_update = UiState::default();
        with_update.update = UpdateUi::Available {
            version: "9.9.9".into(),
            url: "https://example.invalid".into(),
        };
        let footer_with_update = footer_layout(with_update.update_icon_visible());
        let update_rect = footer_with_update.update.expect("available update shows footer button");
        assert_eq!(
            hover_hit(View::Main, update_rect.x + 5.0, update_rect.y + 5.0, 8, &with_update),
            Hit::FooterUpdate
        );
        assert_eq!(hover_hit(View::Main, footer.settings.x + 5.0, footer.settings.y + 5.0, 8, &ui), Hit::FooterSettings);
        // The old bottom-left quit location no longer responds on either view.
        let old_quit = (footer.rect.x + 40.0, footer.rect.y + 24.0);
        assert_eq!(hover_hit(View::Main, old_quit.0, old_quit.1, 8, &ui), Hit::None);
        assert_eq!(hover_hit(View::Settings, old_quit.0, old_quit.1, 8, &ui), Hit::None);
        let main = main_layout(8, 0.0);
        let tile0 = main.tiles[0];
        assert_eq!(hover_hit(View::Main, tile0.x + 5.0, tile0.y + 5.0, 8, &ui), Hit::Tile(0));
        let pill = main.pills[2];
        assert_eq!(hover_hit(View::Main, pill.x + 5.0, pill.y + 5.0, 8, &ui), Hit::Pill(2));
        assert_eq!(
            hover_hit(View::Main, main.size_reset.x + 3.0, main.size_reset.y + 3.0, 8, &ui),
            Hit::SizeReset
        );
        let settings = settings_layout(0.0);
        for (hit, rect) in [
            (Hit::ThemeDark, settings.theme_dark),
            (Hit::LangEn, settings.lang_en),
            (Hit::OpenDir, settings.open_dir),
        ] {
            assert_eq!(hover_hit(View::Settings, rect.x + 2.0, rect.y + 2.0, 8, &ui), hit);
        }
        let mut scrolled = ui.clone();
        scrolled.settings_scroll = 320.0;
        let lower = settings_layout(320.0);
        for (hit, rect) in [
            (Hit::ChannelBeta, lower.channel_beta),
            (Hit::CheckUpdate, lower.check_update),
            (Hit::EmailFeedback, lower.email_feedback),
            (Hit::CopyEmail, lower.copy_email),
            (Hit::SettingsQuit, lower.settings_quit),
        ] {
            assert!(rect.y >= HEADER_HEIGHT && rect.y < HEADER_HEIGHT + BODY_HEIGHT);
            assert_eq!(hover_hit(View::Settings, rect.x + 2.0, rect.y + 2.0, 8, &scrolled), hit);
        }
        // Settings-only quit does not trigger on the main page at the same spot
        // (that area belongs to the main view's own controls).
        assert_ne!(
            hover_hit(
                View::Main,
                lower.settings_quit.x + 2.0,
                lower.settings_quit.y + 2.0,
                8,
                &scrolled,
            ),
            Hit::SettingsQuit
        );
    }

    #[test]
    fn footer_update_button_hidden_without_available_update_and_spaced_when_shown() {
        let mut ui = UiState::default();
        assert!(ui.available_update().is_none());
        assert!(!ui.update_icon_visible());
        let visible_rect = footer_layout(true).update.expect("update rect");
        for state in [
            UpdateUi::Idle,
            UpdateUi::Checking,
            UpdateUi::UpToDate,
            UpdateUi::Failed,
        ] {
            ui.update = state;
            assert!(ui.available_update().is_none());
            assert!(!ui.update_icon_visible());
            let footer = footer_layout(ui.update_icon_visible());
            assert!(footer.update.is_none());
            // Old update-button location no longer participates in hit testing.
            assert_eq!(
                hover_hit(View::Main, visible_rect.x + 5.0, visible_rect.y + 5.0, 8, &ui),
                Hit::None
            );
            // Settings remains clickable at the bottom-right.
            assert_eq!(
                hover_hit(
                    View::Main,
                    footer.settings.x + footer.settings.w - 5.0,
                    footer.settings.y + 5.0,
                    8,
                    &ui,
                ),
                Hit::FooterSettings
            );
        }
        ui.update = UpdateUi::Available {
            version: "9.9.9".into(),
            url: "https://example.invalid".into(),
        };
        assert!(ui.available_update().is_some());
        assert!(ui.update_icon_visible());
        let footer = footer_layout(ui.update_icon_visible());
        let update = footer.update.expect("update button visible when available");
        assert!((footer.settings.x - update.right() - 10.0).abs() < 0.01);
        assert_eq!(
            hover_hit(View::Main, update.x + 5.0, update.y + 5.0, 8, &ui),
            Hit::FooterUpdate
        );
    }

    #[test]
    fn footer_settings_width_adapts_to_measured_label_and_keeps_chinese_width() {
        // Prototype .foot-btn: 7 left pad + 13 icon + 4 gap + text + 7 right pad
        // + 2 px border = 33 + text (no 70 px floor from round 1).
        assert_eq!(footer_settings_width(21.0), 54.0);
        assert_eq!(footer_settings_width(0.0), 33.0);
        assert_eq!(
            FOOTER_SETTINGS_PAD_X + FOOTER_SETTINGS_ICON + FOOTER_SETTINGS_GAP + FOOTER_SETTINGS_PAD_X,
            31.0
        );
        assert_eq!(BUTTON_BORDER_X, 2.0);
        assert_eq!(FOOTER_SETTINGS_TEXT_X, 24.0);
        // English "Settings" (~40 px) grows to 33 + 40.4 = 73.4 -> 74 px.
        let english_w = footer_settings_width(40.4);
        assert_eq!(english_w, 74.0);
        assert_eq!(footer_settings_width(43.0), 76.0);

        let default = footer_layout_for(false, footer_settings_width(21.0));
        let english = footer_layout_for(false, english_w);
        assert_eq!(english.settings.x + english.settings.w, WINDOW_WIDTH - 10.0);
        assert_eq!(english.settings.w, english_w);
        assert_eq!(default.settings.w, 54.0);
        // The update icon keeps its 10 px gap and shifts left with the wider
        // Settings button.
        let with_update = footer_layout_for(true, english_w);
        let update = with_update.update.expect("update rect");
        assert!((with_update.settings.x - update.right() - 10.0).abs() < 0.01);
        assert!(default.settings.x > english.settings.x);

        let ui = UiState::default();
        let default_check_w = UiMetrics::default().check_update_w;
        assert_eq!(
            hover_hit_for(
                View::Main,
                english.settings.x + 2.0,
                english.settings.y + 2.0,
                8,
                &ui,
                english_w,
                default_check_w,
            ),
            Hit::FooterSettings
        );
        // The widened button's left boundary moved left; just outside it is empty.
        assert_eq!(
            hover_hit_for(
                View::Main,
                english.settings.x - 2.0,
                default.settings.y + 2.0,
                8,
                &ui,
                english_w,
                default_check_w,
            ),
            Hit::None
        );
    }

    #[test]
    fn check_update_button_width_adapts_without_squeezing_update_text() {
        // Prototype .primary-btn: 11px left pad + text + 11px right pad + 2px border.
        assert_eq!(check_update_width(42.0), 66.0);
        assert_eq!(check_update_width(0.0), 24.0);
        let long_w = check_update_width(86.0);
        assert_eq!(long_w, 110.0);
        let default_layout = settings_layout(0.0);
        let wide_layout = settings_layout_for(0.0, long_w);
        assert_eq!(default_layout.check_update.w, 66.0);
        assert_eq!(wide_layout.check_update.w, long_w);
        assert_eq!(
            wide_layout.check_update.right(),
            settings_content_x() + settings_content_w() - 12.0
        );
        // Update name/description keep at least 4 px before the wider button.
        let text_w = wide_layout.update_card.w - 28.0 - wide_layout.check_update.w;
        assert!(text_w > 0.0);
        assert!(
            wide_layout.update_card.x + 12.0 + text_w + 4.0 <= wide_layout.check_update.x
        );
        let scrolled = {
            let mut ui = UiState::default();
            ui.settings_scroll = 320.0;
            ui
        };
        let lower = settings_layout_for(320.0, long_w);
        let default_footer_w = UiMetrics::default().footer_settings_w;
        assert_eq!(
            hover_hit_for(
                View::Settings,
                lower.check_update.x + 2.0,
                lower.check_update.y + 2.0,
                8,
                &scrolled,
                default_footer_w,
                long_w,
            ),
            Hit::CheckUpdate
        );
        assert_eq!(
            hover_hit_for(
                View::Settings,
                lower.check_update.x + 2.0,
                lower.check_update.y + 2.0,
                8,
                &scrolled,
                default_footer_w,
                default_layout.check_update.w,
            ),
            Hit::None
        );
        assert_eq!(
            update_button_label(Language::En, &UpdateUi::Available {
                version: "1.5.0".into(),
                url: "https://example.invalid".into(),
            }),
            "Download Update"
        );
        assert_eq!(update_button_label(Language::Zh, &UpdateUi::Failed), "重试");
    }

    #[test]
    fn restore_btn_width_matches_prototype_formula_and_uses_same_hit_rect() {
        // Prototype .restore-btn: 8 left pad + 11 icon + 4 gap + bold 10.5 text
        // + 10 right pad + 2 border = 35 + text; right margin stays 14, height 28.
        assert_eq!(restore_width(62.0), 97.0);
        assert_eq!(restore_width(0.0), 35.0);
        assert_eq!(RESTORE_TEXT_X, 23.0);
        let layout = header_layout_for(restore_width(62.0));
        assert_eq!(layout.restore.w, 97.0);
        assert_eq!(layout.restore.h, 28.0);
        assert_eq!(layout.restore.right(), WINDOW_WIDTH - 14.0);
        // English "Restore System" longer than Chinese -> wider box anchored right.
        let wider = header_layout_for(restore_width(80.0));
        assert_eq!(wider.restore.w, 115.0);
        assert_eq!(wider.restore.right(), WINDOW_WIDTH - 14.0);
        assert!(wider.restore.x < layout.restore.x);

        let ui = UiState::default();
        let metrics = UiMetrics {
            restore_w: wider.restore.w,
            ..UiMetrics::default()
        };
        let inside_left = (wider.restore.x + 2.0, wider.restore.y + 10.0);
        assert_eq!(
            hover_hit_with_metrics(View::Main, inside_left.0, inside_left.1, 8, &ui, metrics),
            Hit::RestoreButton
        );
        // Just left of the wider button is outside (would have been inside 106 px? check).
        let outside_left = wider.restore.x - 2.0;
        assert_eq!(
            hover_hit_with_metrics(View::Main, outside_left, wider.restore.y + 10.0, 8, &ui, metrics),
            Hit::None
        );
    }

    #[test]
    fn size_reset_width_adapts_to_label_and_keeps_right_alignment() {
        // max(58, text + 14 padding + 2 border): Chinese keeps the accepted
        // 58 px pill, English "Reset 1.0×" grows past it.
        assert_eq!(size_reset_width(24.0), 58.0);
        assert_eq!(size_reset_width(42.0), 58.0);
        assert_eq!(size_reset_width(0.0), 58.0);
        assert_eq!(size_reset_width(55.0), 71.0);
        let layout = main_layout_for(8, 0.0, 58.0);
        assert_eq!(layout.size_reset.w, 58.0);
        assert_eq!(layout.size_reset.h, 24.0);
        assert_eq!(layout.size_reset.right(), layout.size_card.right() - 12.0);
        let english = main_layout_for(8, 0.0, size_reset_width(55.0));
        assert_eq!(english.size_reset.w, 71.0);
        assert_eq!(layout.size_reset.right(), english.size_reset.right());

        let ui = UiState::default();
        let metrics = UiMetrics {
            size_reset_w: 71.0,
            ..UiMetrics::default()
        };
        let p = (english.size_reset.x + 2.0, english.size_reset.y + 4.0);
        assert_eq!(
            hover_hit_with_metrics(View::Main, p.0, p.1, 8, &ui, metrics),
            Hit::SizeReset
        );
    }

    #[test]
    fn switching_update_channel_resets_update_icon_visibility() {
        let mut ui = UiState::default();
        ui.update = UpdateUi::Available {
            version: "9.9.9".into(),
            url: "https://example.invalid".into(),
        };
        assert!(ui.update_icon_visible());
        let old_update = footer_layout(ui.update_icon_visible()).update.expect("update rect");
        ui.on_update_channel_changed();
        assert_eq!(ui.update, UpdateUi::Idle);
        assert!(ui.available_update().is_none());
        assert!(!ui.update_icon_visible());
        let footer = footer_layout(ui.update_icon_visible());
        assert!(footer.update.is_none());
        assert_eq!(
            hover_hit(View::Main, old_update.x + 5.0, old_update.y + 5.0, 8, &ui),
            Hit::None
        );
    }

    #[test]
    fn preview_animation_timer_runs_only_while_wait_is_visible_in_main_view() {
        assert!(should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Wait,
            true,
            true
        ));
        // Hidden/collapsed panel releases the wait cache and stops the timer.
        assert!(!should_run_preview_animation(
            false,
            View::Main,
            PreviewState::Wait,
            true,
            true
        ));
        // Settings view, another preview state, system mode, or no frames stop it.
        assert!(!should_run_preview_animation(
            true,
            View::Settings,
            PreviewState::Wait,
            true,
            true
        ));
        assert!(!should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Link,
            true,
            true
        ));
        assert!(!should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Wait,
            false,
            true
        ));
        assert!(!should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Wait,
            true,
            false
        ));
    }

    #[test]
    fn preview_animation_runs_when_session_active_and_stops_for_system_cursor() {
        let paw_session = SessionState::new(true, Some("orange".into()), false);
        let system_session = SessionState::new(false, None, false);
        // Regression: the call site must pass `session.active` directly (paw
        // active) rather than inverting it into the old `system_active` sense.
        assert!(should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Wait,
            paw_session.active,
            true
        ));
        assert!(!should_run_preview_animation(
            true,
            View::Main,
            PreviewState::Wait,
            system_session.active,
            true
        ));
    }

    #[test]
    fn footer_settings_label_switches_between_settings_and_back() {
        assert_eq!(footer_settings_label_key(View::Main), "foot.settings.label");
        assert_eq!(
            footer_settings_label_key(View::Settings),
            "foot.settings.back.label"
        );
        assert_eq!(tr(Language::Zh, footer_settings_label_key(View::Main)), "设置");
        assert_eq!(tr(Language::En, footer_settings_label_key(View::Main)), "Settings");
        assert_eq!(tr(Language::Zh, footer_settings_label_key(View::Settings)), "返回");
        assert_eq!(tr(Language::En, footer_settings_label_key(View::Settings)), "Back");
        // Same prototype formula with the 13 px icon slot for both labels.
        let zh_back = footer_settings_width(21.0);
        let en_back = footer_settings_width(25.0);
        assert_eq!(zh_back, 54.0);
        assert_eq!(en_back, 58.0);
        assert!(footer_settings_width(0.0) >= FOOTER_SETTINGS_MIN_W);
    }

    #[test]
    fn layered_panel_geometry_keeps_card_position_and_clamps_to_work_area() {
        let work = (0, 0, 3840, 2160);
        let icon = Some((3700, 2100, 3740, 2130));
        for &scale in &[1.0_f32, 1.25, 1.5, 2.0] {
            let geo = panel_geometry_for(icon, (0, 0), work, scale);
            assert_eq!(geo.win_x, geo.card_x - geo.margin);
            assert_eq!(geo.win_y, geo.card_y - geo.margin);
            assert_eq!(geo.win_w, geo.card_w + geo.margin * 2);
            assert_eq!(geo.win_h, geo.card_h + geo.margin * 2);
            assert_eq!(geo.card_w, (WINDOW_WIDTH * scale).round() as i32);
            assert_eq!(geo.card_h, (WINDOW_HEIGHT * scale).round() as i32);
            // Card stays clamped inside rcWork exactly like before.
            assert!(geo.card_x >= work.0 + 8);
            assert!(geo.card_x + geo.card_w <= work.2 - 8);
            assert!(geo.card_y >= work.1 + 8);
            assert!(geo.card_y + geo.card_h <= work.3 - 8);
            // Shadow margin covers the full offset shadow extent.
            let needed =
                ((SHADOW_SPREAD_LOGICAL + SHADOW_OFFSET_Y_LOGICAL) * scale).ceil() as i32;
            assert!(geo.margin >= needed, "scale {scale}: {} < {needed}", geo.margin);
            // Radius follows the old 48*scale ellipse diameter (24 logical radius).
            assert!((geo.radius_px - (48.0 * scale).round() / 2.0).abs() < 1e-4);
        }
        // Near the tray icon the card's right edge aligns with the icon center/edge anchor.
        let geo = panel_geometry_for(Some((1700, 900, 1740, 930)), (0, 0), work, 1.0);
        assert_eq!(geo.card_x, 1740 - 330);
        assert_eq!(geo.card_y, 900 - 570 - 8);
    }

    #[test]
    fn shadow_layers_and_rounded_corner_mask_are_soft_and_transparent_outside() {
        let layer_alpha = shadow_layer_alpha();
        let combined = 1.0 - (1.0 - layer_alpha).powi(SHADOW_LAYERS as i32);
        assert!((combined - SHADOW_PEAK_ALPHA).abs() < 1e-4);
        assert!(layer_alpha > 0.0 && layer_alpha < 0.05);

        let (w, h) = (WINDOW_WIDTH, WINDOW_HEIGHT);
        let r = PANEL_RADIUS_LOGICAL;
        // Extreme corner is fully transparent.
        assert_eq!(panel_corner_coverage(0.5, 0.5, w, h, r), 0.0);
        // Straight edges and interior are fully covered.
        assert_eq!(panel_corner_coverage(1.0, 300.0, w, h, r), 1.0);
        assert_eq!(panel_corner_coverage(165.0, 285.0, w, h, r), 1.0);
        assert_eq!(panel_corner_coverage(329.0, 300.0, w, h, r), 1.0);
        // Corner arc has anti-aliased partial coverage (no hard jaggy edge).
        let mut partial = 0;
        for y in 0..((r.ceil() as usize) + 1) {
            for x in 0..((r.ceil() as usize) + 1) {
                let cov = panel_corner_coverage(
                    x as f32 + 0.5,
                    y as f32 + 0.5,
                    w,
                    h,
                    r,
                );
                if cov > 0.0 && cov < 1.0 {
                    partial += 1;
                }
            }
        }
        assert!(partial > 0, "expected anti-aliased corner coverage");
    }
}
