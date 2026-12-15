import AppKit
import PawCursorCore
import SwiftUI

extension Color {
    init(hex: UInt32, opacity: Double = 1) {
        self.init(
            .sRGB,
            red: Double((hex >> 16) & 0xFF) / 255.0,
            green: Double((hex >> 8) & 0xFF) / 255.0,
            blue: Double(hex & 0xFF) / 255.0,
            opacity: opacity
        )
    }
}

enum PopoverMetrics {
    static let width: CGFloat = 330
    static let headerHeight: CGFloat = 56
    static let bodyHeight: CGFloat = 468
    static let footerHeight: CGFloat = 48
    static let totalHeight: CGFloat = headerHeight + bodyHeight + footerHeight
    static let horizontalPadding: CGFloat = 14
    static let stageHeight: CGFloat = 128
    static let tileHeight: CGFloat = 68
    static let gridHeight: CGFloat = 144
    static let scaleThumbSize: CGFloat = 16
}

/// Soft-clay light palette and the warm high-contrast dark palette from
/// sections 3 and 4 of the UI spec.
struct PopoverPalette {
    let background: Color
    let stageCard: Color
    let stage: Color
    let panel: Color
    let groupBg: Color
    let footer: Color
    let card: Color
    let soft: Color
    let border: Color
    let borderStrong: Color
    let borderHover: Color
    let divider: Color
    let text: Color
    let text2: Color
    let text3: Color
    let accent: Color
    let accentSoft: Color
    let accentBorder: Color
    let accentText: Color
    let accentRing: Color
    let green: Color
    let greenSoft: Color
    let primaryBg: Color
    let primaryFg: Color
    let primaryHover: Color
    let track: Color
    let thumb: Color
    let thumbBorder: Color
    let segBg: Color
    let segActive: Color
    let switchOff: Color
    let switchOn: Color
    let popperBg: Color
    let popperFg: Color
    let tileSelectedBg: Color
    let stageGlow: Color
    let stageDot: Color
    let discHi: Color
    let discBg: Color
    let discBorder: Color
    let danger: Color
    let dangerSoft: Color
    let footButtonBg: Color
    let footButtonBorder: Color
    let activeFootBg: Color
    let activeFootBorder: Color
    let activeFootFg: Color
    let tooltipBg: Color
    let tooltipFg: Color
    let rangeEnd: Color
    let isDark: Bool

    init(mode: AppearanceMode) {
        isDark = mode == .dark
        if mode == .light {
            background = Color(hex: 0xFFFFFF)
            stageCard = Color(hex: 0xF7F7F8)
            stage = Color(hex: 0xF2F2F4)
            panel = Color(hex: 0xF7F7F8)
            groupBg = Color(hex: 0xF7F7F8)
            footer = Color(hex: 0xF4F4F5)
            card = Color(hex: 0xFFFFFF)
            soft = Color(hex: 0xF4F4F5)
            border = Color.black.opacity(0.06)
            borderStrong = Color.black.opacity(0.09)
            borderHover = Color.black.opacity(0.16)
            divider = Color.black.opacity(0.055)
            text = Color(hex: 0x1D1D22)
            text2 = Color(hex: 0x5A5D6C)
            text3 = Color(hex: 0x8A8D9C)
            accent = Color(hex: 0xEA7A24)
            accentSoft = Color(hex: 0xFFF4EA)
            accentBorder = Color(red: 234.0 / 255.0, green: 122.0 / 255.0, blue: 36.0 / 255.0, opacity: 0.42)
            accentText = Color(hex: 0x9C4810)
            accentRing = Color(red: 234.0 / 255.0, green: 122.0 / 255.0, blue: 36.0 / 255.0, opacity: 0.14)
            green = Color(hex: 0x22C55E)
            greenSoft = Color(red: 34.0 / 255.0, green: 197.0 / 255.0, blue: 94.0 / 255.0, opacity: 0.10)
            primaryBg = Color(hex: 0x2E2A2E)
            primaryFg = Color(hex: 0xFFFFFF)
            primaryHover = Color(hex: 0x3B3439)
            track = Color(hex: 0xE8E5E0)
            thumb = Color(hex: 0xFFFFFF)
            thumbBorder = Color.black.opacity(0.12)
            segBg = Color(hex: 0xECEBE8)
            segActive = Color(hex: 0xFFFFFF)
            switchOff = Color(hex: 0xDCDAD6)
            switchOn = Color(hex: 0x22C55E)
            popperBg = Color(hex: 0x2B292E)
            popperFg = Color(hex: 0xFFFFFF)
            tileSelectedBg = Color(hex: 0xFFFDFB)
            stageGlow = Color.white.opacity(0.98)
            stageDot = Color(red: 40.0 / 255.0, green: 30.0 / 255.0, blue: 20.0 / 255.0, opacity: 0.075)
            discHi = Color(hex: 0xFFFFFF)
            discBg = Color(hex: 0xFBF9F6)
            discBorder = Color.black.opacity(0.045)
            danger = Color(hex: 0xC2412D)
            dangerSoft = Color(red: 194.0 / 255.0, green: 65.0 / 255.0, blue: 45.0 / 255.0, opacity: 0.07)
            footButtonBg = Color(hex: 0xFFFFFF)
            footButtonBorder = Color.black.opacity(0.09)
            activeFootBg = Color(hex: 0x2E2A2E)
            activeFootBorder = Color(hex: 0x2E2A2E)
            activeFootFg = Color(hex: 0xFFFFFF)
            tooltipBg = Color(hex: 0x2E2A2E)
            tooltipFg = Color(hex: 0xFFFFFF)
            rangeEnd = Color(hex: 0x4B4D5C)
        } else {
            background = Color(hex: 0x24211E)
            stageCard = Color(hex: 0x24211E)
            stage = Color(hex: 0x2F2B27)
            panel = Color(hex: 0x2F2B27)
            groupBg = Color(hex: 0x2F2B27)
            footer = Color(hex: 0x1E1B18)
            card = Color(hex: 0x2F2B27)
            soft = Color(hex: 0x1E1B18)
            border = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.11)
            borderStrong = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.18)
            borderHover = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.28)
            divider = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.09)
            text = Color(hex: 0xF7F2EA)
            text2 = Color(hex: 0xCFC7BC)
            text3 = Color(hex: 0xA69D90)
            accent = Color(hex: 0xF59342)
            accentSoft = Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.16)
            accentBorder = Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.65)
            accentText = Color(hex: 0xFFC08A)
            accentRing = Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.24)
            green = Color(hex: 0x32D36B)
            greenSoft = Color(red: 50.0 / 255.0, green: 211.0 / 255.0, blue: 107.0 / 255.0, opacity: 0.14)
            primaryBg = Color(hex: 0xF6F1E9)
            primaryFg = Color(hex: 0x211E1B)
            primaryHover = Color(hex: 0xFFFFFF)
            track = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.18)
            thumb = Color(hex: 0xFAF6F0)
            thumbBorder = Color(red: 33.0 / 255.0, green: 30.0 / 255.0, blue: 27.0 / 255.0, opacity: 0.28)
            segBg = Color(hex: 0x1E1B18)
            segActive = Color(hex: 0x37322D)
            switchOff = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.22)
            switchOn = Color(hex: 0xF59342)
            popperBg = Color(hex: 0xF6F1E9)
            popperFg = Color(hex: 0x211E1B)
            tileSelectedBg = Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.16)
            stageGlow = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.09)
            stageDot = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.12)
            discHi = Color(hex: 0x3A3530)
            discBg = Color(hex: 0x2F2B27)
            discBorder = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.11)
            danger = Color(hex: 0xF29A8A)
            dangerSoft = Color(red: 242.0 / 255.0, green: 154.0 / 255.0, blue: 138.0 / 255.0, opacity: 0.12)
            footButtonBg = Color(hex: 0x37322D)
            footButtonBorder = Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.18)
            activeFootBg = Color(hex: 0x37322D)
            activeFootBorder = Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.65)
            activeFootFg = Color(hex: 0xF7F2EA)
            tooltipBg = Color(hex: 0xF6F1E9)
            tooltipFg = Color(hex: 0x211E1B)
            rangeEnd = Color(hex: 0xCFC7BC)
        }
    }
}

/// Prefers Red Hat Display/Text/Mono and installed OPPO Sans families, then
/// falls back gracefully to SF Pro / PingFang SC (never bundles large fonts).
enum AppFont {
    private static let installedFamilies: Set<String> = Set(NSFontManager.shared.availableFontFamilies)

    private static func firstInstalled(_ names: [String]) -> String? {
        names.first { installedFamilies.contains($0) }
    }

    private static let displayFamily = firstInstalled([
        "Red Hat Display", "OPPO Sans 4.0", "OPPO Sans"
    ])
    private static let textFamily = firstInstalled([
        "Red Hat Text", "Red Hat Display", "OPPO Sans 4.0", "OPPO Sans"
    ])
    private static let monoFamily = firstInstalled([
        "Red Hat Mono", "SF Mono"
    ])

    static func display(_ size: CGFloat, _ weight: Font.Weight = .bold) -> Font {
        if let family = displayFamily {
            return .custom(family, size: size).weight(weight)
        }
        return .system(size: size, weight: weight)
    }

    static func text(_ size: CGFloat, _ weight: Font.Weight = .medium) -> Font {
        if let family = textFamily {
            return .custom(family, size: size).weight(weight)
        }
        return .system(size: size, weight: weight)
    }

    static func mono(_ size: CGFloat, _ weight: Font.Weight = .semibold) -> Font {
        if let family = monoFamily {
            return .custom(family, size: size).weight(weight)
        }
        return .system(size: size, weight: weight, design: .monospaced)
    }
}
