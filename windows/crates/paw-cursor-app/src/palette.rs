//! Soft-clay light / warm-charcoal dark palette (ui-redesign-v1 §3 + variant-a).

use paw_cursor_core::AppearanceMode;

/// 0xAARRGGBB, matching GDI+ ARGB.
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> u32 {
    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u32;
    (alpha << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: u32,
    pub stage_card: u32,
    pub stage: u32,
    pub panel: u32,
    pub group_bg: u32,
    pub footer: u32,
    pub card: u32,
    pub soft: u32,
    pub border: u32,
    pub border_strong: u32,
    pub border_hover: u32,
    pub divider: u32,
    pub text: u32,
    pub text2: u32,
    pub text3: u32,
    pub accent: u32,
    pub accent_soft: u32,
    pub accent_border: u32,
    pub accent_text: u32,
    pub accent_ring: u32,
    pub green: u32,
    pub green_soft: u32,
    pub track: u32,
    pub thumb: u32,
    pub thumb_border: u32,
    pub seg_bg: u32,
    pub seg_active: u32,
    pub switch_off: u32,
    pub primary_bg: u32,
    pub primary_fg: u32,
    pub primary_hover: u32,
    pub danger: u32,
    pub danger_soft: u32,
    pub danger_border: u32,
    pub toast_bg: u32,
    pub toast_fg: u32,
    pub popper_bg: u32,
    pub popper_fg: u32,
    pub white: u32,
    pub foot_btn_bg: u32,
    pub foot_btn_hover: u32,
    pub foot_btn_border: u32,
    pub disc_hi: u32,
    pub disc_bg: u32,
    pub stage_glow: u32,
    pub stage_dot: u32,
    pub inset_hi: u32,
    pub selected_tile: u32,
    pub is_dark: bool,
}

impl Palette {
    pub fn for_mode(mode: AppearanceMode) -> Self {
        match mode {
            AppearanceMode::Light => Self::light(),
            AppearanceMode::Dark => Self::dark(),
        }
    }

    pub const fn light() -> Self {
        Self {
            bg: rgb(0xFF, 0xFF, 0xFF),
            stage_card: rgb(0xFA, 0xF9, 0xF7),
            stage: rgb(0xF5, 0xF3, 0xF0),
            panel: rgb(0xFA, 0xFA, 0xF9),
            group_bg: rgb(0xF7, 0xF7, 0xF6),
            footer: rgb(0xF4, 0xF4, 0xF5),
            card: rgb(0xFF, 0xFF, 0xFF),
            soft: rgb(0xF3, 0xF2, 0xF0),
            border: rgba(0, 0, 0, 0.06),
            border_strong: rgba(0, 0, 0, 0.09),
            border_hover: rgba(0, 0, 0, 0.16),
            divider: rgba(0, 0, 0, 0.055),
            text: rgb(0x1D, 0x1D, 0x22),
            text2: rgb(0x5A, 0x5D, 0x6C),
            text3: rgb(0x8A, 0x8D, 0x9C),
            accent: rgb(0xEA, 0x7A, 0x24),
            accent_soft: rgb(0xFF, 0xF4, 0xEA),
            accent_border: rgba(234, 122, 36, 0.42),
            accent_text: rgb(0x9C, 0x48, 0x10),
            accent_ring: rgba(234, 122, 36, 0.12),
            green: rgb(0x22, 0xC5, 0x5E),
            green_soft: rgba(34, 197, 94, 0.10),
            track: rgb(0xE8, 0xE5, 0xE0),
            thumb: rgb(0xFF, 0xFF, 0xFF),
            thumb_border: rgba(0, 0, 0, 0.12),
            seg_bg: rgb(0xEC, 0xEB, 0xE8),
            seg_active: rgb(0xFF, 0xFF, 0xFF),
            switch_off: rgb(0xDC, 0xDA, 0xD6),
            primary_bg: rgb(0x2E, 0x2A, 0x2E),
            primary_fg: rgb(0xFF, 0xFF, 0xFF),
            primary_hover: rgb(0x3B, 0x34, 0x39),
            danger: rgb(0xC2, 0x41, 0x2D),
            danger_soft: rgba(194, 65, 45, 0.07),
            danger_border: rgba(194, 65, 45, 0.22),
            toast_bg: rgb(0x2E, 0x2A, 0x2E),
            toast_fg: rgb(0xFF, 0xFF, 0xFF),
            popper_bg: rgb(0x2B, 0x29, 0x2E),
            popper_fg: rgb(0xFF, 0xFF, 0xFF),
            white: rgb(0xFF, 0xFF, 0xFF),
            foot_btn_bg: rgb(0xFF, 0xFF, 0xFF),
            foot_btn_hover: rgb(0xFF, 0xFF, 0xFF),
            foot_btn_border: rgba(0, 0, 0, 0.09),
            disc_hi: rgb(0xFF, 0xFF, 0xFF),
            disc_bg: rgb(0xFB, 0xF9, 0xF6),
            stage_glow: rgba(255, 255, 255, 0.98),
            stage_dot: rgba(40, 30, 20, 0.075),
            inset_hi: rgba(255, 255, 255, 0.86),
            selected_tile: rgb(0xFF, 0xFD, 0xFB),
            is_dark: false,
        }
    }

    pub const fn dark() -> Self {
        Self {
            bg: rgb(0x24, 0x21, 0x1E),
            stage_card: rgb(0x24, 0x21, 0x1E),
            stage: rgb(0x2F, 0x2B, 0x27),
            panel: rgb(0x2A, 0x26, 0x23),
            group_bg: rgb(0x2F, 0x2B, 0x27),
            footer: rgb(0x1E, 0x1B, 0x18),
            card: rgb(0x2F, 0x2B, 0x27),
            soft: rgb(0x1E, 0x1B, 0x18),
            border: rgba(255, 246, 235, 0.11),
            border_strong: rgba(255, 246, 235, 0.18),
            border_hover: rgba(255, 246, 235, 0.28),
            divider: rgba(255, 246, 235, 0.09),
            text: rgb(0xF7, 0xF2, 0xEA),
            text2: rgb(0xCF, 0xC7, 0xBC),
            text3: rgb(0xA6, 0x9D, 0x90),
            accent: rgb(0xF5, 0x93, 0x42),
            accent_soft: rgba(245, 147, 66, 0.16),
            accent_border: rgba(245, 147, 66, 0.65),
            accent_text: rgb(0xFF, 0xC0, 0x8A),
            accent_ring: rgba(245, 147, 66, 0.24),
            green: rgb(0x32, 0xD3, 0x6B),
            green_soft: rgba(50, 211, 107, 0.14),
            track: rgba(255, 246, 235, 0.18),
            thumb: rgb(0xFA, 0xF6, 0xF0),
            thumb_border: rgba(33, 30, 27, 0.28),
            seg_bg: rgb(0x1E, 0x1B, 0x18),
            seg_active: rgb(0x37, 0x32, 0x2D),
            switch_off: rgba(255, 246, 235, 0.22),
            primary_bg: rgb(0xF6, 0xF1, 0xE9),
            primary_fg: rgb(0x21, 0x1E, 0x1B),
            primary_hover: rgb(0xFF, 0xFF, 0xFF),
            danger: rgb(0xF2, 0x9A, 0x8A),
            danger_soft: rgba(242, 154, 138, 0.12),
            danger_border: rgba(242, 154, 138, 0.32),
            toast_bg: rgb(0xF6, 0xF1, 0xE9),
            toast_fg: rgb(0x21, 0x1E, 0x1B),
            popper_bg: rgb(0xF6, 0xF1, 0xE9),
            popper_fg: rgb(0x21, 0x1E, 0x1B),
            white: rgb(0xFF, 0xFF, 0xFF),
            foot_btn_bg: rgb(0x37, 0x32, 0x2D),
            foot_btn_hover: rgb(0x42, 0x3C, 0x36),
            foot_btn_border: rgba(255, 246, 235, 0.18),
            disc_hi: rgb(0x3A, 0x35, 0x30),
            disc_bg: rgb(0x2F, 0x2B, 0x27),
            stage_glow: rgba(255, 246, 235, 0.09),
            stage_dot: rgba(255, 246, 235, 0.12),
            inset_hi: rgba(255, 246, 235, 0.07),
            selected_tile: rgba(245, 147, 66, 0.16),
            is_dark: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_palettes_match_spec() {
        let light = Palette::light();
        assert_eq!(light.bg, 0xFFFF_FFFF);
        assert_eq!(light.text, 0xFF1D_1D22);
        assert_eq!(light.accent, 0xFFEA_7A24);
        assert_eq!(light.footer, 0xFFF4_F4F5);
        assert_eq!(light.green, 0xFF22_C55E);
        assert!(!light.is_dark);

        let dark = Palette::dark();
        assert_eq!(dark.bg, 0xFF24_211E);
        assert_eq!(dark.stage, 0xFF2F_2B27);
        assert_eq!(dark.footer, 0xFF1E_1B18);
        assert_eq!(dark.text, 0xFFF7_F2EA);
        assert_eq!(dark.text2, 0xFFCF_C7BC);
        assert_eq!(dark.accent, 0xFFF5_9342);
        assert_eq!(dark.popper_bg, 0xFFF6_F1E9);
        assert_eq!(dark.popper_fg, 0xFF21_1E1B);
        assert!(dark.is_dark);

        assert_eq!(Palette::for_mode(AppearanceMode::Light), light);
        assert_eq!(Palette::for_mode(AppearanceMode::Dark), dark);
    }

    #[test]
    fn rgba_helper_encodes_alpha_correctly() {
        assert_eq!(rgba(0, 0, 0, 0.5), 0x8000_0000);
        assert_eq!(rgba(234, 122, 36, 0.42), 0x6BEA_7A24);
        assert_eq!(rgb(0x12, 0x34, 0x56), 0xFF12_3456);
    }
}
