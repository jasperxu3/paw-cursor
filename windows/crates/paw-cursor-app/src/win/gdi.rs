//! Thin GDI+ helper layer: anti-aliased double-buffered drawing primitives,
//! RGBA image blitting, text, and runtime scheme-3 tray icon rendering.

use paw_cursor_core::{encode_icon_dib, RgbaImage};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::HDC;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, LR_DEFAULTCOLOR,
};

const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn init_gdiplus() -> usize {
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        DebugEventCallback: 0,
        SuppressBackgroundThread: 0,
        SuppressExternalCodecs: 0,
    };
    let mut token = 0usize;
    unsafe {
        let status = GdiplusStartup(&mut token, &input, null_mut());
        if status != 0 {
            return 0;
        }
    }
    token
}

pub fn shutdown_gdiplus(token: usize) {
    if token != 0 {
        unsafe {
            GdiplusShutdown(token);
        }
    }
}

/// Measure a single line of text with the same GDI+ font/style used by
/// [`Painter::text`], including the same DPI scale factor, and return the
/// result in logical pixels. Falls back to the heuristic estimate if GDI+
/// cannot create the temporary measuring surface.
pub fn measure_text_width(
    text: &str,
    size_px: f32,
    bold: bool,
    font_name: &str,
    scale: f32,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let family_w = wide(font_name);
    let mut family: *mut GpFontFamily = null_mut();
    let mut status = unsafe {
        GdipCreateFontFamilyFromName(family_w.as_ptr(), null_mut(), &mut family)
    };
    if status != 0 || family.is_null() {
        let fallback = wide("Segoe UI");
        status = unsafe {
            GdipCreateFontFamilyFromName(fallback.as_ptr(), null_mut(), &mut family)
        };
        if status != 0 || family.is_null() {
            return text_width_estimate(text, size_px);
        }
    }
    let mut font: *mut GpFont = null_mut();
    let style = if bold { FontStyleBold } else { FontStyleRegular };
    let status =
        unsafe { GdipCreateFont(family, size_px * scale, style, UnitPixel, &mut font) };
    if status != 0 || font.is_null() {
        unsafe {
            GdipDeleteFontFamily(family);
        }
        return text_width_estimate(text, size_px);
    }
    let pixels = [0u8; 4];
    let mut bitmap: *mut GpBitmap = null_mut();
    let mut width = text_width_estimate(text, size_px);
    let bitmap_status = unsafe {
        GdipCreateBitmapFromScan0(
            1,
            1,
            4,
            PIXEL_FORMAT_32BPP_PARGB,
            pixels.as_ptr(),
            &mut bitmap,
        )
    };
    if bitmap_status == 0 && !bitmap.is_null() {
        let mut graphics: *mut GpGraphics = null_mut();
        if unsafe { GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut graphics) } == 0
            && !graphics.is_null()
        {
            unsafe {
                GdipSetPageUnit(graphics, UnitPixel);
            }
            let mut format: *mut GpStringFormat = null_mut();
            let mut format_ok =
                unsafe { GdipStringFormatGetGenericTypographic(&mut format) == 0 };
            if !format_ok || format.is_null() {
                format_ok =
                    unsafe { GdipCreateStringFormat(0, 0x0409, &mut format) == 0 };
            }
            if format_ok && !format.is_null() {
                unsafe {
                    GdipSetStringFormatAlign(format, StringAlignmentNear);
                    GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
                    GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
                    GdipSetStringFormatFlags(format, StringFormatFlagsNoWrap);
                }
                let wide_text: Vec<u16> = text.encode_utf16().collect();
                let layout = RectF {
                    X: 0.0,
                    Y: 0.0,
                    Width: 4096.0 * scale,
                    Height: 128.0 * scale,
                };
                let mut bounds = RectF {
                    X: 0.0,
                    Y: 0.0,
                    Width: 0.0,
                    Height: 0.0,
                };
                let measure_status = unsafe {
                    GdipMeasureString(
                        graphics,
                        wide_text.as_ptr(),
                        wide_text.len() as i32,
                        font,
                        &layout,
                        format,
                        &mut bounds,
                        null_mut(),
                        null_mut(),
                    )
                };
                if measure_status == 0 && bounds.Width.is_finite() && bounds.Width > 0.0 {
                    width = bounds.Width / scale;
                }
            }
            if !format.is_null() {
                unsafe {
                    GdipDeleteStringFormat(format);
                }
            }
            unsafe {
                GdipDeleteGraphics(graphics);
            }
        }
        unsafe {
            GdipDisposeImage(bitmap as *mut GpImage);
        }
    }
    unsafe {
        GdipDeleteFont(font);
        GdipDeleteFontFamily(family);
    }
    width
}

pub fn text_width_estimate(text: &str, size_px: f32) -> f32 {
    // Rough measure used only as a fallback for small pill widths; CJK glyphs
    // are ~1em.
    let mut w = 0.0;
    for ch in text.chars() {
        w += if ch.is_ascii() {
            if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
                size_px * 0.62
            } else {
                size_px * 0.52
            }
        } else {
            size_px * 1.0
        };
    }
    w
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Painter {
    pub g: *mut GpGraphics,
    pub scale: f32,
    origin_x: f32,
    origin_y: f32,
    owned_bitmap: *mut GpBitmap,
}

impl Painter {
    pub fn from_hdc(hdc: HDC, scale: f32) -> Option<Self> {
        let g = Self::graphics_from_hdc(hdc)?;
        Some(Self {
            g,
            scale,
            origin_x: 0.0,
            origin_y: 0.0,
            owned_bitmap: null_mut(),
        })
    }

    /// Wrap a premultiplied 32-bpp BGRA pixel buffer (e.g. DIB section bits)
    /// directly as a GDI+ drawing surface. The buffer must stay alive while
    /// the painter exists.
    pub fn from_pixels(
        width: i32,
        height: i32,
        pixels: &mut [u8],
        scale: f32,
        origin_x: f32,
        origin_y: f32,
    ) -> Option<Self> {
        if width <= 0
            || height <= 0
            || pixels.len() < width as usize * height as usize * 4
        {
            return None;
        }
        let mut bitmap: *mut GpBitmap = null_mut();
        let status = unsafe {
            GdipCreateBitmapFromScan0(
                width,
                height,
                width * 4,
                PIXEL_FORMAT_32BPP_PARGB,
                pixels.as_mut_ptr(),
                &mut bitmap,
            )
        };
        if status != 0 || bitmap.is_null() {
            return None;
        }
        let mut g: *mut GpGraphics = null_mut();
        if unsafe { GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut g) } != 0
            || g.is_null()
        {
            unsafe {
                GdipDisposeImage(bitmap as *mut GpImage);
            }
            return None;
        }
        unsafe {
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            GdipSetPageUnit(g, UnitPixel);
        }
        Some(Self {
            g,
            scale,
            origin_x,
            origin_y,
            owned_bitmap: bitmap,
        })
    }

    fn graphics_from_hdc(hdc: HDC) -> Option<*mut GpGraphics> {
        let mut g: *mut GpGraphics = null_mut();
        let status = unsafe { GdipCreateFromHDC(hdc, &mut g) };
        if status != 0 || g.is_null() {
            return None;
        }
        unsafe {
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHighQuality);
            GdipSetPageUnit(g, UnitPixel);
        }
        Some(g)
    }

    fn tx(&self, x: f32) -> f32 {
        x * self.scale + self.origin_x
    }

    fn ty(&self, y: f32) -> f32 {
        y * self.scale + self.origin_y
    }

    pub fn clear(&self, color: u32) {
        unsafe {
            GdipGraphicsClear(self.g, color);
        }
    }

    pub fn set_clip_rect(&self, x: f32, y: f32, w: f32, h: f32) {
        let px = self.tx(x);
        let py = self.ty(y);
        unsafe {
            GdipSetClipRect(self.g, px, py, w * self.scale, h * self.scale, CombineModeReplace);
        }
    }

    pub fn reset_clip(&self) {
        unsafe {
            GdipResetClip(self.g);
        }
    }

    fn solid_brush(color: u32) -> *mut GpSolidFill {
        let mut brush: *mut GpSolidFill = null_mut();
        unsafe {
            if GdipCreateSolidFill(color, &mut brush) != 0 {
                null_mut()
            } else {
                brush
            }
        }
    }

    fn pen(color: u32, width_px: f32) -> *mut GpPen {
        let mut pen: *mut GpPen = null_mut();
        unsafe {
            if GdipCreatePen1(color, width_px.max(0.5), UnitPixel, &mut pen) != 0 {
                return null_mut();
            }
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
            pen
        }
    }

    fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
        let mut path: *mut GpPath = null_mut();
        unsafe {
            if GdipCreatePath(FillModeAlternate, &mut path) != 0 {
                return null_mut();
            }
            let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
            if r <= 0.0 {
                GdipAddPathLine2(
                    path,
                    [
                        PointF { X: x, Y: y },
                        PointF { X: x + w, Y: y },
                        PointF { X: x + w, Y: y + h },
                        PointF { X: x, Y: y + h },
                    ]
                    .as_ptr(),
                    4,
                );
                GdipClosePathFigure(path);
                return path;
            }
            let d = r * 2.0;
            let pi = std::f32::consts::PI;
            // Top-left, top-right, bottom-right, bottom-left arcs (degrees, clockwise).
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            let _ = pi;
            GdipClosePathFigure(path);
            path
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32) {
        let s = self.scale;
        let path = Self::round_rect_path(self.tx(x), self.ty(y), w * s, h * s, r * s);
        if path.is_null() {
            return;
        }
        let brush = Self::solid_brush(color);
        unsafe {
            if !brush.is_null() {
                GdipFillPath(self.g, brush as *mut GpBrush, path);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn stroke_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: u32, width: f32) {
        let s = self.scale;
        let path = Self::round_rect_path(self.tx(x), self.ty(y), w * s, h * s, r * s);
        if path.is_null() {
            return;
        }
        let pen = Self::pen(color, width * s);
        unsafe {
            if !pen.is_null() {
                GdipDrawPath(self.g, pen, path);
                GdipDeletePen(pen);
            }
            GdipDeletePath(path);
        }
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let s = self.scale;
        let brush = Self::solid_brush(color);
        unsafe {
            if !brush.is_null() {
                GdipFillRectangle(
                    self.g,
                    brush as *mut GpBrush,
                    self.tx(x),
                    self.ty(y),
                    w * s,
                    h * s,
                );
                GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: u32) {
        let s = self.scale;
        let brush = Self::solid_brush(color);
        unsafe {
            if !brush.is_null() {
                GdipFillEllipse(
                    self.g,
                    brush as *mut GpBrush,
                    self.tx(cx - radius),
                    self.ty(cy - radius),
                    radius * 2.0 * s,
                    radius * 2.0 * s,
                );
                GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, color: u32, width: f32) {
        let s = self.scale;
        let pen = Self::pen(color, width * s);
        unsafe {
            if !pen.is_null() {
                GdipDrawEllipse(
                    self.g,
                    pen,
                    self.tx(cx - radius),
                    self.ty(cy - radius),
                    radius * 2.0 * s,
                    radius * 2.0 * s,
                );
                GdipDeletePen(pen);
            }
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        let s = self.scale;
        let pen = Self::pen(color, width * s);
        unsafe {
            if !pen.is_null() {
                GdipDrawLine(self.g, pen, self.tx(x1), self.ty(y1), self.tx(x2), self.ty(y2));
                GdipDeletePen(pen);
            }
        }
    }

    pub fn arc(&self, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32, color: u32, width: f32) {
        let s = self.scale;
        let pen = Self::pen(color, width * s);
        unsafe {
            if !pen.is_null() {
                GdipDrawArc(self.g, pen, self.tx(x), self.ty(y), w * s, h * s, start, sweep);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn fill_polygon(&self, pts: &[(f32, f32)], color: u32) {
        if pts.len() < 3 {
            return;
        }
        let mut path: *mut GpPath = null_mut();
        unsafe {
            if GdipCreatePath(FillModeAlternate, &mut path) != 0 || path.is_null() {
                return;
            }
            GdipStartPathFigure(path);
            for (i, (x, y)) in pts.iter().enumerate() {
                if i == 0 {
                    GdipAddPathLine(path, self.tx(*x), self.ty(*y), self.tx(*x), self.ty(*y));
                } else {
                    let (px, py) = pts[i - 1];
                    GdipAddPathLine(
                        path,
                        self.tx(px),
                        self.ty(py),
                        self.tx(*x),
                        self.ty(*y),
                    );
                }
            }
            GdipClosePathFigure(path);
            let brush = Self::solid_brush(color);
            if !brush.is_null() {
                GdipFillPath(self.g, brush as *mut GpBrush, path);
                GdipDeleteBrush(brush as *mut GpBrush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn text(
        &self,
        text: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size_px: f32,
        color: u32,
        bold: bool,
        align: Align,
        font_name: &str,
    ) {
        if text.is_empty() {
            return;
        }
        let s = self.scale;
        let family_w = wide(font_name);
        let mut family: *mut GpFontFamily = null_mut();
        let mut status = unsafe {
            GdipCreateFontFamilyFromName(family_w.as_ptr(), null_mut(), &mut family)
        };
        if status != 0 || family.is_null() {
            let fallback = wide("Segoe UI");
            status = unsafe {
                GdipCreateFontFamilyFromName(fallback.as_ptr(), null_mut(), &mut family)
            };
            if status != 0 || family.is_null() {
                return;
            }
        }
        let mut font: *mut GpFont = null_mut();
        let style = if bold { FontStyleBold } else { FontStyleRegular };
        let status = unsafe {
            GdipCreateFont(family, size_px * s, style, UnitPixel, &mut font)
        };
        if status != 0 || font.is_null() {
            unsafe {
                GdipDeleteFontFamily(family);
            }
            return;
        }
        let mut format: *mut GpStringFormat = null_mut();
        let mut format_ok = unsafe { GdipStringFormatGetGenericTypographic(&mut format) == 0 };
        if !format_ok || format.is_null() {
            format_ok = unsafe { GdipCreateStringFormat(0, 0x0409, &mut format) == 0 };
        }
        if format_ok && !format.is_null() {
            let alignment = match align {
                Align::Left => StringAlignmentNear,
                Align::Center => StringAlignmentCenter,
                Align::Right => StringAlignmentFar,
            };
            unsafe {
                GdipSetStringFormatAlign(format, alignment);
                GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
                GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
                GdipSetStringFormatFlags(format, StringFormatFlagsNoWrap);
            }
            let wide_text: Vec<u16> = text.encode_utf16().collect();
            let rect = RectF {
                X: self.tx(x),
                Y: self.ty(y),
                Width: w * s,
                Height: h * s,
            };
            let brush = Self::solid_brush(color);
            if !brush.is_null() {
                unsafe {
                    GdipDrawString(
                        self.g,
                        wide_text.as_ptr(),
                        wide_text.len() as i32,
                        font,
                        &rect,
                        format,
                        brush as *mut GpBrush,
                    );
                    GdipDeleteBrush(brush as *mut GpBrush);
                }
            }
            unsafe {
                GdipDeleteStringFormat(format);
            }
        }
        unsafe {
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }

    pub fn text_width_estimate(text: &str, size_px: f32) -> f32 {
        text_width_estimate(text, size_px)
    }

    /// Draw straight-alpha RGBA pixels into a logical destination rectangle.
    pub fn draw_rgba(&self, width: u32, height: u32, pixels: &[u8], dest: (f32, f32, f32, f32)) {
        if width == 0 || height == 0 || pixels.len() != (width * height * 4) as usize {
            return;
        }
        // GDI+ 32bpp PARGB in memory is premultiplied BGRA.
        let mut bgra = vec![0u8; pixels.len()];
        for (src, dst) in pixels.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
            let a = src[3] as u32;
            dst[0] = ((src[2] as u32 * a + 127) / 255) as u8;
            dst[1] = ((src[1] as u32 * a + 127) / 255) as u8;
            dst[2] = ((src[0] as u32 * a + 127) / 255) as u8;
            dst[3] = src[3];
        }
        let mut bitmap: *mut GpBitmap = null_mut();
        let status = unsafe {
            GdipCreateBitmapFromScan0(
                width as i32,
                height as i32,
                (width * 4) as i32,
                PIXEL_FORMAT_32BPP_PARGB,
                bgra.as_mut_ptr(),
                &mut bitmap,
            )
        };
        if status != 0 || bitmap.is_null() {
            return;
        }
        let s = self.scale;
        let x = (dest.0 * s).round() as i32 + self.origin_x.round() as i32;
        let y = (dest.1 * s).round() as i32 + self.origin_y.round() as i32;
        let dw = (dest.2 * s).round().max(1.0) as i32;
        let dh = (dest.3 * s).round().max(1.0) as i32;
        unsafe {
            GdipDrawImageRectRectI(
                self.g,
                bitmap as *mut GpImage,
                x,
                y,
                dw,
                dh,
                0,
                0,
                width as i32,
                height as i32,
                UnitPixel,
                null_mut(),
                0,
                null_mut(),
            );
            GdipDisposeImage(bitmap as *mut GpImage);
        }
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        if !self.g.is_null() {
            unsafe {
                GdipDeleteGraphics(self.g);
            }
        }
        if !self.owned_bitmap.is_null() {
            unsafe {
                GdipDisposeImage(self.owned_bitmap as *mut GpImage);
            }
        }
    }
}

/// Create an HICON from straight RGBA via the core 32-bit DIB + AND-mask encoder.
pub fn hicon_from_rgba(image: &RgbaImage) -> HICON {
    let dib = match encode_icon_dib(image) {
        std::result::Result::Ok(dib) => dib,
        std::result::Result::Err(_) => return null_mut(),
    };
    unsafe {
        CreateIconFromResourceEx(
            dib.as_ptr(),
            dib.len() as u32,
            1,
            0x0003_0000,
            image.width as i32,
            image.height as i32,
            LR_DEFAULTCOLOR,
        )
    }
}

pub fn destroy_icon(icon: HICON) {
    if !icon.is_null() {
        unsafe {
            DestroyIcon(icon);
        }
    }
}

/// Render the tray `HICON` from the embedded orange paw artwork.
/// `active`: colorful orange paw; restored: gray ~60% opacity.
pub fn render_tray_icon(active: bool, size: u32) -> HICON {
    match crate::tray_icon::render_tray_image(active, size) {
        std::result::Result::Ok(image) => hicon_from_rgba(&image),
        std::result::Result::Err(_) => null_mut(),
    }
}
