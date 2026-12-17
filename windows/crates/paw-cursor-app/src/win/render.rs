//! GDI+ double-buffered painting for the 330 px logical popover.

use super::gdi::{Align, Painter};
use super::{App, APP_ICON_48};
use crate::palette::{rgba, Palette};
use crate::ui::{
    error_banner_layout, footer_layout_for, format_popper, header_layout_for, main_layout_for,
    footer_settings_label_key, panel_corner_coverage, panel_corner_radius_px, settings_layout_for,
    size_reset_label, slider_x_for_pt, update_button_label, Rect, UpdateUi, View,
    FOOTER_SETTINGS_ICON, FOOTER_SETTINGS_PAD_X, FOOTER_SETTINGS_TEXT_X, RESTORE_PAD_RIGHT,
    RESTORE_TEXT_X,
};
use paw_cursor_core::{theme_display_name, tr, Language};

fn palette(app: &App) -> Palette {
    Palette::for_mode(app.config.appearance_mode)
}

fn font_for(lang: Language) -> &'static str {
    match lang {
        Language::Zh => "Microsoft YaHei UI",
        Language::En => "Segoe UI",
    }
}

fn display_font(lang: Language) -> &'static str {
    match lang {
        Language::Zh => "Microsoft YaHei UI",
        Language::En => "Segoe UI",
    }
}

fn mono_font() -> &'static str {
    "Consolas"
}

pub fn render_panel(app: &App, pixels: &mut [u8], width_px: i32, height_px: i32) {
    let Some(painter) = Painter::from_pixels(width_px, height_px, pixels, app.scale, 0.0, 0.0)
    else {
        return;
    };
    let pal = palette(app);
    let lang = app.config.language;
    let font = font_for(lang);
    let d_font = display_font(lang);
    painter.clear(pal.bg);

    draw_header(app, &painter, &pal, lang, font, d_font);

    match app.ui.view {
        View::Main => draw_main(app, &painter, &pal, lang, font, d_font),
        View::Settings => draw_settings(app, &painter, &pal, lang, font, d_font),
    }

    draw_footer(app, &painter, &pal, lang, font);
    draw_error_banner(app, &painter, &pal, lang, font);
    draw_toast(app, &painter, &pal, lang, font);
}

/// Compose the soft shadow and the anti-aliased rounded card into the
/// premultiplied BGRA layered-window bitmap.
pub fn render_layered(
    app: &App,
    card: &[u8],
    card_w: i32,
    card_h: i32,
    shadow: &[u8],
    layer_bits: *mut u8,
    win_w: i32,
    win_h: i32,
    margin: i32,
) {
    if layer_bits.is_null() || win_w <= 0 || win_h <= 0 {
        return;
    }
    let byte_len = win_w as usize * win_h as usize * 4;
    let layer_slice = unsafe { std::slice::from_raw_parts_mut(layer_bits, byte_len) };
    if shadow.len() == byte_len {
        layer_slice.copy_from_slice(shadow);
    } else {
        layer_slice.fill(0);
    }
    composite_card(
        card,
        card_w,
        card_h,
        layer_bits,
        win_w,
        margin,
        panel_corner_radius_px(app.scale),
    );
}

fn copy_span_opaque(src: &[u8], dst: *mut u8) {
    if src.is_empty() {
        return;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst, src.len());
        let out = std::slice::from_raw_parts_mut(dst, src.len());
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }
}

fn blend_card_pixel(src: &[u8], dst: *mut u8, coverage: f32) {
    if coverage <= 0.0 {
        return;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(dst, 4) };
    if coverage >= 0.999_999 {
        out[0] = src[0];
        out[1] = src[1];
        out[2] = src[2];
        out[3] = 255;
        return;
    }
    let inv = 1.0 - coverage;
    for channel in 0..3 {
        out[channel] = (src[channel] as f32 * coverage + out[channel] as f32 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    out[3] = (255.0 * coverage + out[3] as f32 * inv)
        .round()
        .clamp(0.0, 255.0) as u8;
}

fn composite_card(
    card: &[u8],
    card_w: i32,
    card_h: i32,
    dst: *mut u8,
    win_w: i32,
    margin: i32,
    radius_px: f32,
) {
    if card.is_empty() || card_w <= 0 || card_h <= 0 || dst.is_null() {
        return;
    }
    let cw = card_w as usize;
    let ch = card_h as usize;
    if card.len() < cw * ch * 4 {
        return;
    }
    let stride = win_w as usize * 4;
    let margin = margin.max(0) as usize;
    let radius = radius_px.max(0.0);
    let corner_px = radius.ceil().max(0.0) as usize;
    let card_wf = card_w as f32;
    let card_hf = card_h as f32;
    for y in 0..ch {
        let src_row = &card[y * cw * 4..(y + 1) * cw * 4];
        let dst_row = unsafe { dst.add((y + margin) * stride + margin * 4) };
        let yf = y as f32 + 0.5;
        let corner_band = yf < radius || yf > card_hf - radius;
        if !corner_band {
            copy_span_opaque(src_row, dst_row);
            continue;
        }
        let left_end = corner_px.min(cw);
        let right_start = cw.saturating_sub(corner_px).max(left_end);
        if left_end < right_start {
            copy_span_opaque(
                &src_row[left_end * 4..right_start * 4],
                unsafe { dst_row.add(left_end * 4) },
            );
        }
        for x in 0..left_end {
            let cov = panel_corner_coverage(
                x as f32 + 0.5,
                yf,
                card_wf,
                card_hf,
                radius,
            );
            blend_card_pixel(
                &src_row[x * 4..x * 4 + 4],
                unsafe { dst_row.add(x * 4) },
                cov,
            );
        }
        for x in right_start..cw {
            let cov = panel_corner_coverage(
                x as f32 + 0.5,
                yf,
                card_wf,
                card_hf,
                radius,
            );
            blend_card_pixel(
                &src_row[x * 4..x * 4 + 4],
                unsafe { dst_row.add(x * 4) },
                cov,
            );
        }
    }
}

fn draw_header(app: &App, p: &Painter, pal: &Palette, lang: Language, font: &str, d_font: &str) {
    let h = header_layout_for(app.metrics.restore_w);
    p.fill_rect(0.0, 0.0, 330.0, h.rect.h, pal.bg);
    p.text("Paw Cursor", h.brand.x, h.brand.y, h.brand.w, h.brand.h, 14.0, pal.text, true, Align::Left, d_font);

    match app.ui.view {
        View::Main => {
            let (dot, text) = if app.session.active {
                (Some(pal.green), tr(lang, "head.active"))
            } else {
                (Some(pal.text3), tr(lang, "head.system"))
            };
            let mut tx = h.subtitle.x;
            if let Some(dot) = dot {
                p.fill_circle(h.subtitle.x + 2.5, h.subtitle.y + 7.0, 2.5, dot);
                p.fill_circle(h.subtitle.x + 2.5, h.subtitle.y + 7.0, 4.5, pal.green_soft);
                tx += 10.0;
            }
            p.text(text, tx, h.subtitle.y, h.subtitle.w - 10.0, h.subtitle.h, 10.2, pal.text2, true, Align::Left, font);
        }
        View::Settings => {
            p.text(tr(lang, "head.settings"), h.subtitle.x, h.subtitle.y, h.subtitle.w, h.subtitle.h, 10.2, pal.text3, false, Align::Left, font);
        }
    }

    // Restore system mouse pill.
    let r = h.restore;
    let (fill, border, fg, label) = if app.session.active {
        (pal.card, pal.border_strong, pal.text, tr(lang, "restore.label"))
    } else {
        (pal.soft, pal.border, pal.text3, tr(lang, "restore.active"))
    };
    p.fill_round_rect(r.x, r.y, r.w, r.h, r.h / 2.0, fill);
    p.stroke_round_rect(r.x, r.y, r.w, r.h, r.h / 2.0, border, 1.0);
    // Small 11px reset icon, laid out in the prototype content flow:
    // 8px left pad -> 11px icon -> 4px gap -> 10.5px bold text -> 10px right pad.
    let ix = r.x + 8.0;
    let iy = r.y + 9.5;
    p.arc(ix, iy, 9.0, 9.0, 30.0, 290.0, fg, 1.5);
    p.line(ix + 8.8, iy + 0.4, ix + 8.8, iy + 4.2, fg, 1.5);
    p.line(ix + 8.8, iy + 0.4, ix + 5.2, iy + 0.4, fg, 1.5);
    p.text(
        label,
        r.x + RESTORE_TEXT_X,
        r.y,
        (r.w - RESTORE_TEXT_X - RESTORE_PAD_RIGHT).max(0.0),
        r.h,
        10.5,
        fg,
        true,
        Align::Left,
        font,
    );
}

fn draw_main(app: &App, p: &Painter, pal: &Palette, lang: Language, font: &str, d_font: &str) {
    let layout = main_layout_for(
        app.catalog.themes.len(),
        app.ui.grid_scroll,
        app.metrics.size_reset_w,
    );
    let system = !app.session.active;
    let lang_name = |id: &str, manifest_name: &str| -> String {
        theme_display_name(id, manifest_name, lang).to_string()
    };

    // --- Stage card ---
    let sc = layout.stage_card;
    p.fill_round_rect(sc.x, sc.y, sc.w, sc.h, 20.0, pal.stage_card);
    p.stroke_round_rect(sc.x, sc.y, sc.w, sc.h, 20.0, pal.border, 1.0);

    let stage_title = if system {
        tr(lang, "stage.system").to_string()
    } else if let Some(id) = app.session.selected_theme_id.as_deref() {
        match app.catalog.find(id) {
            Some(theme) => lang_name(id, &theme.name),
            None if !app.active_theme_name.is_empty() => app.active_theme_name.clone(),
            None => id.to_string(),
        }
    } else {
        tr(lang, "stage.system").to_string()
    };
    let meta = layout.stage_meta;
    p.text(&stage_title, meta.x, meta.y, meta.w * 0.6, meta.h, 13.5, pal.text, true, Align::Left, d_font);
    let state_label = if system {
        tr(lang, "stage.system.arrow").to_string()
    } else {
        tr(lang, app.ui.preview.label_key()).to_string()
    };
    let pt = app.scale_pt;
    let meta_right = format!("{} · {} pt", state_label, pt);
    p.text(&meta_right, meta.x + meta.w * 0.4, meta.y, meta.w * 0.6, meta.h, 9.5, pal.text3, false, Align::Right, font);

    // Stage viewport with subtle radial disc + dot grid.
    let sv = layout.stage_view;
    p.fill_round_rect(sv.x, sv.y, sv.w, sv.h, 16.0, pal.stage);
    p.stroke_round_rect(sv.x, sv.y, sv.w, sv.h, 16.0, pal.border, 1.0);
    p.set_clip_rect(sv.x + 1.0, sv.y + 1.0, sv.w - 2.0, sv.h - 2.0);
    let mut dy = sv.y + 6.0;
    while dy < sv.y + sv.h {
        let mut dx = sv.x + 6.0;
        while dx < sv.x + sv.w {
            p.fill_circle(dx, dy, 0.8, pal.stage_dot);
            dx += 12.0;
        }
        dy += 12.0;
    }
    let disc_cx = sv.x + sv.w / 2.0;
    let disc_cy = sv.y + sv.h / 2.0;
    p.fill_circle(disc_cx, disc_cy, 54.0, pal.disc_bg);
    p.stroke_circle(disc_cx, disc_cy, 54.0, pal.border, 1.0);
    let preview_px = (pt as f32 * 2.8).clamp(20.0, 120.0);
    if system {
        draw_windows_logo(p, disc_cx, disc_cy, pal);
    } else if let Some(preview) = app
        .wait_anim
        .as_ref()
        .filter(|_| app.ui.preview == crate::ui::PreviewState::Wait)
        .map(|anim| anim.frame_at(app.wait_anim_elapsed_ms()))
        .or(app.preview.as_ref())
    {
        let (dx, dy) = preview.optical.translate_px(preview_px, preview_px);
        let dest_x = disc_cx - preview_px / 2.0 + dx;
        let dest_y = disc_cy - preview_px / 2.0 + dy;
        p.draw_rgba(
            preview.width,
            preview.height,
            &preview.pixels,
            (dest_x, dest_y, preview_px, preview_px),
        );
    }
    p.reset_clip();

    // 6 state pills.
    for (idx, pill) in layout.pills.iter().enumerate() {
        let state = crate::ui::PreviewState::from_index(idx);
        let active = !system && app.ui.preview == state;
        let blocked = system;
        let (bg, border, fg, bold) = if blocked {
            (pal.soft, pal.border, pal.text3, false)
        } else if active {
            (pal.accent_soft, pal.accent_border, pal.accent_text, true)
        } else {
            (pal.card, pal.border, pal.text2, false)
        };
        p.fill_round_rect(pill.x, pill.y, pill.w, pill.h, pill.h / 2.0, bg);
        p.stroke_round_rect(pill.x, pill.y, pill.w, pill.h, pill.h / 2.0, border, 1.0);
        p.text(
            tr(lang, state.label_key()),
            pill.x,
            pill.y,
            pill.w,
            pill.h,
            if lang == Language::En { 9.3 } else { 9.8 },
            fg,
            bold,
            Align::Center,
            font,
        );
    }

    // --- 4×2 paw grid (custom themes scroll inside the fixed viewport) ---
    let grid = layout.grid_viewport;
    p.set_clip_rect(grid.x, grid.y, grid.w, grid.h);
    for (idx, tile) in layout.tiles.iter().enumerate() {
        let Some(theme) = app.catalog.themes.get(idx) else {
            break;
        };
        let selected = !system
            && app.session.selected_theme_id.as_deref() == Some(theme.id.as_str());
        let (bg, border, border_w) = if selected {
            (pal.selected_tile, pal.accent_border, 1.4)
        } else {
            (pal.card, pal.border, 1.0)
        };
        p.fill_round_rect(tile.x, tile.y, tile.w, tile.h, 16.0, bg);
        p.stroke_round_rect(tile.x, tile.y, tile.w, tile.h, 16.0, border, border_w);
        if selected {
            p.stroke_round_rect(
                tile.x - 1.0,
                tile.y - 1.0,
                tile.w + 2.0,
                tile.h + 2.0,
                17.0,
                pal.accent_ring,
                2.0,
            );
        }
        if let Some(Some(thumb)) = app.tiles.get(idx) {
            let (odx, ody) = thumb.optical.translate_px(34.0, 34.0);
            p.draw_rgba(
                thumb.width,
                thumb.height,
                &thumb.pixels,
                (
                    tile.x + (tile.w - 34.0) / 2.0 + odx,
                    tile.y + 8.0 + ody,
                    34.0,
                    34.0,
                ),
            );
        }
        let name = lang_name(&theme.id, &theme.name);
        let name_color = if selected { pal.text } else { pal.text2 };
        p.text(
            &name,
            tile.x + 2.0,
            tile.y + 44.0,
            tile.w - 4.0,
            16.0,
            if lang == Language::En { 9.0 } else { 9.6 },
            name_color,
            selected,
            Align::Center,
            d_font,
        );
        if selected {
            let cx = tile.x + tile.w - 12.0;
            let cy = tile.y + 12.0;
            p.fill_circle(cx, cy, 7.0, pal.accent);
            p.line(cx - 3.0, cy, cx - 0.7, cy + 2.3, pal.white, 1.6);
            p.line(cx - 0.7, cy + 2.3, cx + 3.3, cy - 2.2, pal.white, 1.6);
        }
    }
    p.reset_clip();

    // --- Size control card ---
    let card = layout.size_card;
    p.fill_round_rect(card.x, card.y, card.w, card.h, 18.0, pal.panel);
    p.stroke_round_rect(card.x, card.y, card.w, card.h, 18.0, pal.border, 1.0);
    p.text(
        tr(lang, "size.label"),
        card.x + 12.0,
        card.y + 9.0,
        140.0,
        24.0,
        11.0,
        pal.text,
        true,
        Align::Left,
        font,
    );
    let rr = layout.size_reset;
    p.fill_round_rect(rr.x, rr.y, rr.w, rr.h, 8.0, pal.card);
    p.stroke_round_rect(rr.x, rr.y, rr.w, rr.h, 8.0, pal.border_strong, 1.0);
    let reset_label = size_reset_label(lang);
    p.text(&reset_label, rr.x, rr.y, rr.w, rr.h, 9.2, pal.text2, true, Align::Center, mono_font());

    let track = layout.slider_track;
    p.text("0.5×", card.x + 12.0, layout.slider_shell.y, 30.0, 18.0, 10.5, pal.text2, true, Align::Left, font);
    p.text("1.0×", card.right() - 12.0 - 30.0, layout.slider_shell.y, 30.0, 18.0, 10.5, pal.text2, true, Align::Right, font);
    p.fill_round_rect(track.x, track.y, track.w, track.h, track.h / 2.0, pal.track);
    let thumb_x = slider_x_for_pt(app.scale_pt, track);
    let fill_w = (thumb_x - track.x).max(0.0);
    if fill_w > 0.5 {
        p.fill_round_rect(track.x, track.y, fill_w, track.h, track.h / 2.0, pal.accent);
    }
    p.fill_circle(thumb_x, track.y + track.h / 2.0, 8.0, pal.thumb);
    p.stroke_circle(thumb_x, track.y + track.h / 2.0, 8.0, pal.thumb_border, 1.0);

    // Slider popper bubble.
    if app.ui.popper_visible {
        let text = format_popper(app.scale_pt);
        let w = (Painter::text_width_estimate(&text, 9.8) + 20.0).max(66.0);
        let h = 22.0;
        let mut x = (thumb_x - w / 2.0).clamp(card.x + 6.0, card.right() - 6.0 - w);
        let y = layout.slider_shell.y - 30.0;
        if y < card.y - 4.0 {
            x = x.max(card.x + 6.0);
        }
        p.fill_round_rect(x, y, w, h, 11.0, pal.popper_bg);
        p.text(&text, x, y, w, h, 9.8, pal.popper_fg, true, Align::Center, mono_font());
    }
}

/// Device-pixel layout for the 2×2 Windows four-pane mark.
#[derive(Debug, Clone, Copy)]
struct WindowsLogoGeometry {
    /// Pane rects in logical px (x, y, w, h): TL, TR, BL, BR.
    panes: [(f32, f32, f32, f32); 4],
    left_px: i32,
    top_px: i32,
    total_px: i32,
    gap_px: i32,
    pane_px: i32,
}

fn windows_logo_geometry(cx: f32, cy: f32, scale: f32) -> WindowsLogoGeometry {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    // ~40% of the 108 px disc (≈43 logical px), snapped to an even device-pixel
    // side so the 2×2 grid can be centred on whole pixels.
    let total_px = (((43.0 * s) / 2.0).round() as i32 * 2).max(4);
    // Cross gap ≈3–3.5 logical px; keep it even in device pixels so both panes
    // stay identical and every edge lands on a whole pixel.
    let mut gap_px = ((3.2 * s).round() as i32).max(1);
    if gap_px % 2 != 0 {
        gap_px += 1;
    }
    let max_gap_px = ((total_px / 3) & !1).max(2);
    let gap_px = gap_px.min(max_gap_px);
    let pane_px = (total_px - gap_px) / 2;
    let center_x_px = (cx * s).round() as i32;
    let center_y_px = (cy * s).round() as i32;
    let left_px = center_x_px - total_px / 2;
    let top_px = center_y_px - total_px / 2;
    let right_x_px = left_px + pane_px + gap_px;
    let bottom_y_px = top_px + pane_px + gap_px;
    let pane = pane_px as f32 / s;
    let pane_rect = |x: i32, y: i32| -> (f32, f32, f32, f32) {
        (x as f32 / s, y as f32 / s, pane, pane)
    };
    WindowsLogoGeometry {
        panes: [
            pane_rect(left_px, top_px),
            pane_rect(right_x_px, top_px),
            pane_rect(left_px, bottom_y_px),
            pane_rect(right_x_px, bottom_y_px),
        ],
        left_px,
        top_px,
        total_px,
        gap_px,
        pane_px,
    }
}

fn draw_windows_logo(p: &Painter, cx: f32, cy: f32, pal: &Palette) {
    let s = if p.scale.is_finite() && p.scale > 0.0 {
        p.scale
    } else {
        1.0
    };
    let geo = windows_logo_geometry(cx, cy, s);

    // Very soft warm shadow: four stacked low-alpha projections give a gentle
    // falloff while keeping the icon edges themselves perfectly crisp.
    let base_alpha: f32 = if pal.is_dark { 0.40 } else { 0.16 };
    let layer_alpha = 1.0 - (1.0 - base_alpha).powf(0.25);
    let shadow = if pal.is_dark {
        rgba(0, 0, 0, layer_alpha)
    } else {
        rgba(30, 22, 14, layer_alpha)
    };
    let y_off_px = (3.0 * s).round() as i32;
    for layer in (1..=4).rev() {
        let spread_px = (layer as f32 * s).round() as i32;
        let x = (geo.left_px - spread_px) as f32 / s;
        let y = (geo.top_px - spread_px + y_off_px) as f32 / s;
        let size = (geo.total_px + spread_px * 2) as f32 / s;
        p.fill_rect(x, y, size, size, shadow);
    }

    // Restore the cross gap over the shadow (the preview disc is a flat fill).
    let gap_x = (geo.left_px + geo.pane_px) as f32 / s;
    let gap_y = (geo.top_px + geo.pane_px) as f32 / s;
    let gap = geo.gap_px as f32 / s;
    let full = geo.total_px as f32 / s;
    p.fill_rect(gap_x, geo.top_px as f32 / s, gap, full, pal.disc_bg);
    p.fill_rect(geo.left_px as f32 / s, gap_y, full, gap, pal.disc_bg);

    for (x, y, w, h) in geo.panes {
        p.fill_rect(x, y, w, h, pal.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_logo_is_equal_pixel_snapped_and_centered() {
        for &scale in &[1.0_f32, 1.25, 1.5, 2.0] {
            let geo = windows_logo_geometry(165.0, 158.0, scale);
            let (_, _, w0, h0) = geo.panes[0];
            for &(_, _, w, h) in &geo.panes {
                assert!((w - w0).abs() < 1e-4, "scale {scale}: unequal widths");
                assert!((h - h0).abs() < 1e-4, "scale {scale}: unequal heights");
                assert!((w - h).abs() < 1e-4, "scale {scale}: not square");
            }
            let side = geo.panes[1].0 + geo.panes[1].2 - geo.panes[0].0;
            let gap = geo.panes[1].0 - (geo.panes[0].0 + geo.panes[0].2);
            assert!(
                side >= 108.0 * 0.38 && side <= 108.0 * 0.42,
                "scale {scale}: side {}",
                side
            );
            assert!(
                gap >= 2.7 && gap <= 4.05,
                "scale {scale}: gap {}",
                gap
            );
            let min_x = geo.panes[0].0;
            let max_x = geo.panes[1].0 + geo.panes[1].2;
            let min_y = geo.panes[0].1;
            let max_y = geo.panes[2].1 + geo.panes[2].3;
            let cx_px = ((min_x + max_x) / 2.0 - 165.0) * scale;
            let cy_px = ((min_y + max_y) / 2.0 - 158.0) * scale;
            assert!(cx_px.abs() <= 0.5, "scale {scale}: center x offset {cx_px}");
            assert!(cy_px.abs() <= 0.5, "scale {scale}: center y offset {cy_px}");
        }
    }
}

fn draw_footer(app: &App, p: &Painter, pal: &Palette, lang: Language, font: &str) {
    let f = footer_layout_for(app.ui.update_icon_visible(), app.metrics.footer_settings_w);
    p.fill_rect(f.rect.x, f.rect.y, f.rect.w, f.rect.h, pal.footer);
    p.line(f.rect.x, f.rect.y + 0.5, f.rect.right(), f.rect.y + 0.5, pal.border, 1.0);

    // Update icon button: rendered only when a newer version is available.
    if let Some(u) = f.update {
        let u_hover = app.hover == crate::ui::Hit::FooterUpdate;
        p.fill_round_rect(u.x, u.y, u.w, u.h, 9.0, pal.foot_btn_bg);
        p.stroke_round_rect(
            u.x,
            u.y,
            u.w,
            u.h,
            9.0,
            if u_hover { pal.border_hover } else { pal.foot_btn_border },
            1.0,
        );
        let ic = pal.text;
        let cx = u.x + u.w / 2.0;
        let cy = u.y + u.h / 2.0;
        p.line(cx, cy - 5.0, cx, cy + 2.0, ic, 1.6);
        p.line(cx, cy + 2.0, cx - 3.0, cy - 1.0, ic, 1.6);
        p.line(cx, cy + 2.0, cx + 3.0, cy - 1.0, ic, 1.6);
        p.line(cx - 5.0, cy + 5.0, cx + 5.0, cy + 5.0, ic, 1.6);
        p.fill_circle(u.right() - 5.0, u.y + 5.0, 2.6, pal.accent);
        // Hover tooltip for the update button.
        if u_hover {
            let tip = tr(lang, "foot.update.tip");
            let tw = Painter::text_width_estimate(tip, 10.0) + 18.0;
            let tx = (u.right() - tw + 4.0).clamp(6.0, 330.0 - tw - 6.0);
            let ty = u.y - 32.0;
            p.fill_round_rect(tx, ty, tw, 24.0, 8.0, pal.toast_bg);
            p.text(tip, tx, ty, tw, 24.0, 10.0, pal.toast_fg, true, Align::Center, font);
        }
    }

    // Settings button.
    let s = f.settings;
    let active = app.ui.view == View::Settings;
    let s_hover = app.hover == crate::ui::Hit::FooterSettings;
    let (bg, border, fg) = if active {
        (pal.primary_bg, pal.primary_bg, pal.primary_fg)
    } else if pal.is_dark {
        (pal.foot_btn_bg, if s_hover { pal.border_hover } else { pal.foot_btn_border }, pal.text)
    } else {
        (pal.white, if s_hover { pal.border_hover } else { pal.foot_btn_border }, pal.text)
    };
    p.fill_round_rect(s.x, s.y, s.w, s.h, 9.0, bg);
    p.stroke_round_rect(s.x, s.y, s.w, s.h, 9.0, border, 1.0);
    let gx = s.x + FOOTER_SETTINGS_PAD_X + FOOTER_SETTINGS_ICON / 2.0;
    let gy = s.y + s.h / 2.0;
    if active {
        // Small left-pointing chevron in the same 13 px icon slot.
        p.line(gx + 2.2, gy - 4.5, gx - 2.2, gy, fg, 1.7);
        p.line(gx - 2.2, gy, gx + 2.2, gy + 4.5, fg, 1.7);
    } else {
        p.stroke_circle(gx, gy, 3.4, fg, 1.5);
        p.fill_circle(gx, gy, 1.2, fg);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::PI / 4.0;
            p.line(
                gx + a.cos() * 4.6,
                gy + a.sin() * 4.6,
                gx + a.cos() * 6.0,
                gy + a.sin() * 6.0,
                fg,
                1.4,
            );
        }
    }
    p.text(
        tr(lang, footer_settings_label_key(app.ui.view)),
        s.x + FOOTER_SETTINGS_TEXT_X,
        s.y,
        (s.w - FOOTER_SETTINGS_TEXT_X - FOOTER_SETTINGS_PAD_X).max(0.0),
        s.h,
        10.5,
        fg,
        // Keep the accepted look: Regular when inactive, Bold when active.
        // Width is always measured with Bold so toggling active never jumps.
        active,
        Align::Left,
        font,
    );

}

fn draw_settings(app: &App, p: &Painter, pal: &Palette, lang: Language, font: &str, d_font: &str) {
    let l = settings_layout_for(app.ui.settings_scroll, app.metrics.check_update_w);
    p.set_clip_rect(0.0, 56.0, 330.0, crate::ui::BODY_HEIGHT);

    let group_label = |key: &str, card_top: f32| {
        p.text(
            tr(lang, key),
            l.content.x + 4.0,
            card_top - 16.0,
            l.content.w - 8.0,
            14.0,
            9.5,
            pal.text3,
            true,
            Align::Left,
            font,
        );
    };

    // Behavior group.
    let behavior_top = l.launch_row.y;
    let behavior_h = l.keep_row.bottom() - behavior_top;
    group_label("group.behavior", behavior_top);
    p.fill_round_rect(l.content.x, behavior_top, l.content.w, behavior_h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.content.x, behavior_top, l.content.w, behavior_h, 16.0, pal.border, 1.0);
    p.line(l.keep_row.x, l.keep_row.y, l.keep_row.right(), l.keep_row.y, pal.divider, 1.0);
    draw_setting_row(p, pal, lang, font, l.launch_row, &l.launch_switch, "set.launch.name", "set.launch.desc", app.autostart);
    draw_setting_row(p, pal, lang, font, l.keep_row, &l.keep_switch, "set.keep.name", "set.keep.desc", app.config.keep_cursor_on_quit);

    // Appearance group.
    group_label("group.appearance", l.appearance_card.y);
    p.fill_round_rect(l.appearance_card.x, l.appearance_card.y, l.appearance_card.w, l.appearance_card.h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.appearance_card.x, l.appearance_card.y, l.appearance_card.w, l.appearance_card.h, 16.0, pal.border, 1.0);
    p.text(tr(lang, "set.appearance.name"), l.appearance_card.x + 12.0, l.appearance_card.y + 11.0, l.appearance_card.w - 24.0, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    p.text(tr(lang, "set.appearance.desc"), l.appearance_card.x + 12.0, l.appearance_card.y + 27.0, l.appearance_card.w - 24.0, 14.0, 9.8, pal.text2, false, Align::Left, font);
    draw_segmented_pair(
        p, pal, font,
        l.theme_light, l.theme_dark,
        tr(lang, "theme.light"), tr(lang, "theme.dark"),
        app.config.appearance_mode == paw_cursor_core::AppearanceMode::Light,
    );

    // Language group.
    group_label("group.language", l.language_card.y);
    p.fill_round_rect(l.language_card.x, l.language_card.y, l.language_card.w, l.language_card.h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.language_card.x, l.language_card.y, l.language_card.w, l.language_card.h, 16.0, pal.border, 1.0);
    p.text(tr(lang, "set.language.name"), l.language_card.x + 12.0, l.language_card.y + 11.0, l.language_card.w - 24.0, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    p.text(tr(lang, "set.language.desc"), l.language_card.x + 12.0, l.language_card.y + 27.0, l.language_card.w - 24.0, 14.0, 9.8, pal.text2, false, Align::Left, font);
    draw_segmented_pair(
        p, pal, font,
        l.lang_zh, l.lang_en,
        "中文", "English",
        app.config.language == Language::Zh,
    );

    // Directory group.
    group_label("group.directory", l.dir_card.y);
    p.fill_round_rect(l.dir_card.x, l.dir_card.y, l.dir_card.w, l.dir_card.h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.dir_card.x, l.dir_card.y, l.dir_card.w, l.dir_card.h, 16.0, pal.border, 1.0);
    p.text(tr(lang, "set.themeDir.name"), l.dir_card.x + 12.0, l.dir_card.y + 11.0, l.dir_card.w - 24.0, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    let path_text = app.themes_root.display().to_string();
    p.text(&path_text, l.dir_card.x + 12.0, l.dir_card.y + 29.0, l.dir_card.w - 24.0, 14.0, 9.3, pal.text2, false, Align::Left, mono_font());
    let b = l.open_dir;
    p.fill_round_rect(b.x, b.y, b.w, b.h, 9.0, pal.card);
    p.stroke_round_rect(b.x, b.y, b.w, b.h, 9.0, pal.border_strong, 1.0);
    p.text(tr(lang, "themeDir.open"), b.x, b.y, b.w, b.h, 10.5, pal.text2, true, Align::Center, font);

    // Update group.
    group_label("group.update", l.update_card.y);
    p.fill_round_rect(l.update_card.x, l.update_card.y, l.update_card.w, l.update_card.h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.update_card.x, l.update_card.y, l.update_card.w, l.update_card.h, 16.0, pal.border, 1.0);
    p.line(l.update_card.x, l.update_card.y + 52.0, l.update_card.right(), l.update_card.y + 52.0, pal.divider, 1.0);
    p.text(tr(lang, "set.channel.name"), l.update_card.x + 12.0, l.update_card.y + 11.0, l.update_card.w - 24.0, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    let channel_desc = match app.config.update_channel {
        paw_cursor_core::UpdateChannel::Stable => tr(lang, "channel.stable.desc"),
        paw_cursor_core::UpdateChannel::Beta => tr(lang, "channel.beta.desc"),
    };
    p.text(channel_desc, l.update_card.x + 12.0, l.update_card.y + 27.0, l.update_card.w - 120.0, 14.0, 9.8, pal.text2, false, Align::Left, font);
    draw_segmented_pair(
        p, pal, font,
        l.channel_stable, l.channel_beta,
        tr(lang, "channel.stable"), tr(lang, "channel.beta"),
        app.config.update_channel == paw_cursor_core::UpdateChannel::Stable,
    );

    let (u_name, u_desc, btn_disabled) = match &app.ui.update {
        UpdateUi::Idle | UpdateUi::UpToDate => {
            let name = if app.ui.update == UpdateUi::UpToDate {
                tr(lang, "update.uptodate.name")
            } else {
                tr(lang, "update.check.name")
            };
            let channel_name = match app.config.update_channel {
                paw_cursor_core::UpdateChannel::Stable => tr(lang, "channel.stable"),
                paw_cursor_core::UpdateChannel::Beta => tr(lang, "channel.beta"),
            };
            let desc = format!(
                "{}{} · {}",
                tr(lang, "update.current"),
                crate::APP_VERSION,
                channel_name
            );
            (name.to_string(), desc, false)
        }
        UpdateUi::Checking => (
            tr(lang, "update.checking.name").to_string(),
            tr(lang, "update.checking.desc").to_string(),
            true,
        ),
        UpdateUi::Available { version, .. } => (
            format!("{} {}", tr(lang, "update.found.name"), version),
            format!(
                "{}{} · {}",
                tr(lang, "update.current"),
                crate::APP_VERSION,
                version
            ),
            false,
        ),
        UpdateUi::Failed => (
            tr(lang, "update.failed.name").to_string(),
            tr(lang, "update.failed.desc").to_string(),
            false,
        ),
    };
    let u_btn = update_button_label(lang, &app.ui.update).to_string();
    let update_row_y = l.update_card.y + 52.0;
    let update_text_w = (l.update_card.w - 28.0 - l.check_update.w).max(0.0);
    p.text(&u_name, l.update_card.x + 12.0, update_row_y + 11.0, update_text_w, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    p.text(&u_desc, l.update_card.x + 12.0, update_row_y + 29.0, update_text_w, 14.0, 9.8, pal.text2, false, Align::Left, font);
    let cu = l.check_update;
    let (btn_bg, btn_fg) = if btn_disabled {
        (pal.soft, pal.text3)
    } else {
        (pal.primary_bg, pal.primary_fg)
    };
    p.fill_round_rect(cu.x, cu.y, cu.w, cu.h, 8.0, btn_bg);
    p.text(&u_btn, cu.x, cu.y, cu.w, cu.h, 10.5, btn_fg, true, Align::Center, font);

    // Feedback group.
    group_label("group.feedback", l.feedback_card.y);
    p.fill_round_rect(l.feedback_card.x, l.feedback_card.y, l.feedback_card.w, l.feedback_card.h, 16.0, pal.group_bg);
    p.stroke_round_rect(l.feedback_card.x, l.feedback_card.y, l.feedback_card.w, l.feedback_card.h, 16.0, pal.border, 1.0);
    p.text(tr(lang, "set.feedback.name"), l.feedback_card.x + 12.0, l.feedback_card.y + 11.0, l.feedback_card.w - 24.0, 16.0, 11.5, pal.text, true, Align::Left, d_font);
    p.text("jasperxu3@gmail.com", l.feedback_card.x + 12.0, l.feedback_card.y + 29.0, l.feedback_card.w - 24.0, 14.0, 9.8, pal.text2, false, Align::Left, mono_font());
    let e = l.email_feedback;
    p.fill_round_rect(e.x, e.y, e.w, e.h, 8.0, pal.primary_bg);
    p.text(tr(lang, "feedback.email.btn"), e.x, e.y, e.w, e.h, 10.5, pal.primary_fg, true, Align::Center, font);
    let c = l.copy_email;
    p.fill_round_rect(c.x, c.y, c.w, c.h, 8.0, pal.card);
    p.stroke_round_rect(c.x, c.y, c.w, c.h, 8.0, pal.border_strong, 1.0);
    p.text(tr(lang, "feedback.copy.btn"), c.x, c.y, c.w, c.h, 10.5, pal.text2, true, Align::Center, font);

    // Windows-only quit button above the centered brand card, reusing the old
    // footer quit style (subtle secondary text, slight hover lift).
    let q = l.settings_quit;
    let quit_hover = app.hover == crate::ui::Hit::SettingsQuit;
    let quit_color = if quit_hover { pal.text2 } else { pal.text3 };
    p.text(
        tr(lang, "foot.quit"),
        q.x,
        q.y,
        q.w,
        q.h,
        10.5,
        quit_color,
        false,
        Align::Center,
        font,
    );

    // Brand signature at bottom.
    let br = l.brand;
    let logo_size = 48.0;
    let logo_x = br.x + (br.w - logo_size) / 2.0;
    p.draw_rgba(48, 48, APP_ICON_48, (logo_x, br.y + 8.0, logo_size, logo_size));
    p.text("Paw Cursor", br.x, br.y + 60.0, br.w, 16.0, 10.5, pal.text2, true, Align::Center, d_font);
    p.text("by Meowhile", br.x, br.y + 76.0, br.w, 14.0, 9.5, pal.text3, false, Align::Center, font);
    p.text(crate::APP_VERSION, br.x, br.y + 91.0, br.w, 12.0, 9.0, pal.text3, false, Align::Center, mono_font());

    p.reset_clip();

    // Scrollbar.
    if crate::ui::settings_max_scroll() > 0.0 {
        p.fill_round_rect(
            l.scrollbar_track.x,
            l.scrollbar_track.y,
            l.scrollbar_track.w,
            l.scrollbar_track.h,
            2.0,
            if pal.is_dark { crate::palette::rgba(255, 255, 255, 0.06) } else { crate::palette::rgba(0, 0, 0, 0.04) },
        );
        p.fill_round_rect(
            l.scrollbar_thumb.x,
            l.scrollbar_thumb.y,
            l.scrollbar_thumb.w,
            l.scrollbar_thumb.h,
            2.0,
            pal.text3,
        );
    }
}

fn draw_setting_row(
    p: &Painter,
    pal: &Palette,
    lang: Language,
    font: &str,
    row: Rect,
    switch: &Rect,
    name_key: &str,
    desc_key: &str,
    on: bool,
) {
    p.text(
        tr(lang, name_key),
        row.x + 12.0,
        row.y + 9.0,
        row.w - 60.0,
        16.0,
        11.5,
        pal.text,
        true,
        Align::Left,
        font,
    );
    p.text(
        tr(lang, desc_key),
        row.x + 12.0,
        row.y + 27.0,
        row.w - 60.0,
        14.0,
        9.8,
        pal.text2,
        false,
        Align::Left,
        font,
    );
    let sw = *switch;
    p.fill_round_rect(sw.x, sw.y, sw.w, sw.h, sw.h / 2.0, if on { pal.green } else { pal.switch_off });
    let knob_r = sw.h / 2.0 - 2.0;
    let knob_x = if on { sw.right() - sw.h / 2.0 } else { sw.x + sw.h / 2.0 };
    p.fill_circle(knob_x, sw.y + sw.h / 2.0, knob_r, pal.white);
}

fn draw_segmented_pair(
    p: &Painter,
    pal: &Palette,
    font: &str,
    left: Rect,
    right: Rect,
    left_label: &str,
    right_label: &str,
    left_active: bool,
) {
    // Outer container spans both halves plus 2 px padding.
    let outer_x = left.x - 2.0;
    let outer_y = left.y - 2.0;
    let outer_w = right.right() - left.x + 4.0;
    let outer_h = left.h + 4.0;
    p.fill_round_rect(outer_x, outer_y, outer_w, outer_h, 11.0, pal.seg_bg);
    p.stroke_round_rect(outer_x, outer_y, outer_w, outer_h, 11.0, pal.border, 1.0);
    for (rect, label, active) in [
        (left, left_label, left_active),
        (right, right_label, !left_active),
    ] {
        if active {
            p.fill_round_rect(rect.x, rect.y, rect.w, rect.h, 9.0, pal.seg_active);
        }
        p.text(
            label,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            10.5,
            if active { pal.text } else { pal.text2 },
            active,
            Align::Center,
            font,
        );
    }
}

fn draw_error_banner(app: &App, p: &Painter, pal: &Palette, _lang: Language, font: &str) {
    let Some(message) = app.ui.banner_error.as_deref() else {
        return;
    };
    let (banner, close) = error_banner_layout();
    p.fill_round_rect(banner.x, banner.y, banner.w, banner.h, 12.0, pal.danger_soft);
    p.stroke_round_rect(banner.x, banner.y, banner.w, banner.h, 12.0, pal.danger_border, 1.0);
    p.text(message, banner.x + 10.0, banner.y, banner.w - 34.0, banner.h, 10.0, pal.danger, true, Align::Left, font);
    p.text("×", close.x, close.y, close.w, close.h, 13.0, pal.danger, false, Align::Center, font);
}

fn draw_toast(app: &App, p: &Painter, pal: &Palette, _lang: Language, font: &str) {
    let Some(message) = app.ui.toast.as_deref() else {
        return;
    };
    let w = (Painter::text_width_estimate(message, 10.2) + 26.0).min(294.0);
    let h = 28.0;
    let x = (330.0 - w) / 2.0;
    let y = 56.0 + crate::ui::BODY_HEIGHT - 14.0 - h - 6.0;
    p.fill_round_rect(x, y, w, h, 14.0, pal.toast_bg);
    p.text(message, x, y, w, h, 10.2, pal.toast_fg, true, Align::Center, font);
}
