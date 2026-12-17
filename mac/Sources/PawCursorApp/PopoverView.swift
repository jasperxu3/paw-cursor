import AppKit
import PawCursorCore
import SwiftUI

@MainActor
struct PopoverView: View {
    @ObservedObject var model: PopoverModel

    var body: some View {
        let palette = PopoverPalette(mode: model.appearanceMode)
        let strings = model.strings
        ZStack(alignment: .top) {
            VStack(spacing: 0) {
                HeaderView(model: model, palette: palette, strings: strings)
                    .frame(width: PopoverMetrics.width, height: PopoverMetrics.headerHeight)
                Group {
                    switch model.view {
                    case .main:
                        MainBodyView(model: model, palette: palette, strings: strings)
                    case .settings:
                        SettingsBodyView(model: model, palette: palette, strings: strings)
                    }
                }
                .frame(width: PopoverMetrics.width, height: PopoverMetrics.bodyHeight)
                FooterView(model: model, palette: palette, strings: strings)
                    .frame(width: PopoverMetrics.width, height: PopoverMetrics.footerHeight)
            }
            .background(palette.background)

            if let banner = model.bannerMessage {
                BannerView(
                    message: banner,
                    isError: model.bannerIsError,
                    palette: palette,
                    onDismiss: { model.dismissBanner() }
                )
                .padding(.horizontal, 10)
                .padding(.top, 8)
                .transition(.move(edge: .top).combined(with: .opacity))
            }

            if let toast = model.toastMessage {
                VStack {
                    Spacer(minLength: 0)
                    ToastView(message: toast, palette: palette)
                        .padding(.bottom, PopoverMetrics.footerHeight + 8)
                }
                .transition(.opacity)
            }
        }
        .frame(width: PopoverMetrics.width, height: PopoverMetrics.totalHeight)
        .background(palette.background)
        .preferredColorScheme(model.appearanceMode == .dark ? .dark : .light)
        .animation(.easeOut(duration: 0.2), value: model.bannerMessage)
        .animation(.easeOut(duration: 0.2), value: model.toastMessage)
        .animation(.easeInOut(duration: 0.2), value: model.view)
    }
}

// MARK: - Header

private struct HeaderView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var restoreHovered = false

    var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(Brand.productName)
                    .font(AppFont.display(14, .bold))
                    .tracking(-0.35)
                    .foregroundStyle(palette.text)
                    .frame(height: 18)
                statusLine
                    .frame(height: 14)
            }
            Spacer(minLength: 0)
            restoreButton
        }
        .padding(.horizontal, 14)
        .frame(width: PopoverMetrics.width, height: PopoverMetrics.headerHeight)
    }

    @ViewBuilder
    private var statusLine: some View {
        if model.view == .settings {
            Text(strings[.headerSettings])
                .font(AppFont.text(10, .semibold))
                .tracking(-0.05)
                .foregroundStyle(palette.text3)
                .lineLimit(1)
        } else {
            HStack(spacing: 5) {
                ZStack {
                    Circle()
                        .fill(model.isSystemState ? palette.text3.opacity(0.12) : palette.green.opacity(0.10))
                        .frame(width: 10, height: 10)
                    Circle()
                        .fill(model.isSystemState ? palette.text3 : palette.green)
                        .frame(width: 5, height: 5)
                }
                Text(model.isSystemState ? strings[.headerSystem] : strings[.headerActive])
                    .font(AppFont.text(10, .semibold))
                    .tracking(-0.05)
                    .foregroundStyle(palette.text2)
                    .lineLimit(1)
            }
        }
    }

    private var restoreButton: some View {
        let enabled = model.canRestore
        let background = enabled
            ? (restoreHovered ? palette.raisedHoverBg : palette.raisedBg)
            : (palette.isDark ? palette.panel : palette.soft)
        let border = enabled
            ? (restoreHovered ? palette.borderHover : palette.borderStrong)
            : palette.border
        let shadow = enabled
            ? (palette.isDark ? Color.black.opacity(0.28) : PopoverInk.ink.opacity(0.035))
            : Color.clear
        return Button {
            model.requestRestore()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "arrow.counterclockwise")
                    .font(.system(size: 11, weight: .semibold))
                    .opacity(enabled ? 0.78 : 0.5)
                Text(enabled ? strings[.restoreLabel] : strings[.restoreActive])
                    .font(AppFont.text(10.5, .bold))
                    .tracking(-0.05)
                    .lineLimit(1)
            }
            .foregroundStyle(enabled ? palette.text : palette.text3)
            .padding(.leading, 8)
            .padding(.trailing, 10)
            .frame(height: 28)
            .background(Capsule().fill(background))
            .topInnerStroke(Capsule(), color: enabled ? palette.insetHi : .clear)
            .overlay(Capsule().stroke(border, lineWidth: 1))
        }
        .buttonStyle(PressScaleButtonStyle(scale: 0.96, isEnabled: enabled))
        .shadow(color: shadow, radius: 2, x: 0, y: 1)
        .disabled(!enabled)
        .onHover { restoreHovered = $0 }
        .help(enabled ? strings[.restoreLabel] : strings[.restoreActive])
    }
}

// MARK: - Main body

private struct MainBodyView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            StageCardView(model: model, palette: palette, strings: strings)
            PawGridView(model: model, palette: palette, strings: strings)
                .frame(height: PopoverMetrics.gridHeight)
                .padding(.top, 12)
            SizeCardView(model: model, palette: palette, strings: strings)
                .padding(.top, 12)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, PopoverMetrics.horizontalPadding)
        .padding(.top, 2)
        .padding(.bottom, 14)
        .frame(width: PopoverMetrics.width, height: PopoverMetrics.bodyHeight, alignment: .top)
    }
}

private struct StageCardView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Text(model.activeName(strings))
                    .font(AppFont.display(13.5, .bold))
                    .tracking(-0.1)
                    .foregroundStyle(palette.isDark ? palette.text : Color(hex: 0x1D1D22))
                    .lineLimit(1)
                Spacer(minLength: 0)
                HStack(spacing: 4) {
                    Text(stateLabel)
                        .font(AppFont.text(9.5, .semibold))
                        .foregroundStyle(palette.text3)
                    Text("·")
                        .font(AppFont.text(9.5, .semibold))
                        .foregroundStyle(palette.text3.opacity(0.5))
                    Text("\(CursorScale.scaledPointLength(for: model.cursorScale)) pt")
                        .font(AppFont.mono(9.2, .semibold))
                        .foregroundStyle(palette.text2)
                }
                .lineLimit(1)
            }
            .padding(.horizontal, 3)
            .frame(height: 18)
            .padding(.bottom, 8)

            StagePreviewView(model: model, palette: palette)
                .frame(height: PopoverMetrics.stageHeight)

            StatePillRow(model: model, palette: palette, strings: strings)
                .padding(.top, 9)
        }
        .padding(10)
        .background(RoundedRectangle(cornerRadius: 20).fill(palette.stageCard))
        .topInnerStroke(RoundedRectangle(cornerRadius: 20), color: palette.insetHi)
        .overlay(RoundedRectangle(cornerRadius: 20).stroke(palette.border, lineWidth: 1))
        .shadow(color: PopoverInk.ink.opacity(0.025), radius: 2, x: 0, y: 1)
    }

    private var stateLabel: String {
        if model.isSystemState { return strings[.stageSystemArrow] }
        return strings[model.previewState.copyKey]
    }
}

private struct StagePreviewView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette

    private var previewLength: CGFloat {
        CGFloat(CursorScale.scaledPointLength(for: model.cursorScale)) * 2.8
    }

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 16)
                .fill(palette.stage)
            StageGlowCanvas(color: palette.stageGlow)
            DotGridCanvas(dotColor: palette.stageDot)
            Circle()
                .fill(
                    RadialGradient(
                        colors: [palette.discHi, palette.discBg],
                        center: UnitPoint(x: 0.5, y: 0.32),
                        startRadius: 0,
                        endRadius: 42
                    )
                )
                .frame(width: 108, height: 108)
                .topInnerStroke(Circle(), color: palette.insetHi)
                .overlay(Circle().stroke(palette.discBorder, lineWidth: 1))
                .shadow(
                    color: palette.isDark ? Color.black.opacity(0.62) : PopoverInk.disc.opacity(0.30),
                    radius: 12,
                    x: 0,
                    y: 12
                )
                .shadow(
                    color: palette.isDark ? Color.black.opacity(0.25) : PopoverInk.disc.opacity(0.05),
                    radius: 3,
                    x: 0,
                    y: 2
                )

            if model.isSystemState {
                // 44 pt keeps the platform mark ~41% of the 108 pt preview disc.
                SystemPlatformIconView(size: 44, color: palette.text, isDark: palette.isDark)
            } else if model.previewState == .wait, let animation = model.waitAnimation, animation.frames.count > 1 {
                TimelineView(.animation) { timeline in
                    let index = CursorPreviewAnimation.frameIndex(
                        elapsed: timeline.date.timeIntervalSinceReferenceDate,
                        frameDuration: animation.frameDuration,
                        frameCount: animation.frames.count
                    )
                    previewImageView(animation.frames[index])
                }
            } else if let loaded = model.previewImages[model.previewState] ?? model.previewImages[.arrow] {
                previewImageView(loaded)
            } else {
                Image(systemName: "pawprint.fill")
                    .font(.system(size: previewLength * 0.5))
                    .foregroundStyle(palette.text3)
            }
        }
        .frame(maxWidth: .infinity)
        .clipShape(RoundedRectangle(cornerRadius: 16))
        .topInnerStroke(
            RoundedRectangle(cornerRadius: 16),
            color: PopoverInk.arrow.opacity(palette.isDark ? 0.10 : 0.045),
            lineWidth: 1.5
        )
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border, lineWidth: 1))
        .shadow(color: palette.insetHi, radius: 0, x: 0, y: 1)
    }

    private func previewImageView(_ loaded: LoadedPreviewImage) -> some View {
        Image(nsImage: loaded.image)
            .resizable()
            .interpolation(.high)
            .aspectRatio(contentMode: .fit)
            .frame(width: previewLength, height: previewLength)
            .offset(
                x: CGFloat(loaded.offset.compensationX) * previewLength,
                y: CGFloat(loaded.offset.compensationY) * previewLength
            )
            .shadow(
                color: palette.isDark ? Color.black.opacity(0.4) : PopoverInk.preview.opacity(0.18),
                radius: 9,
                x: 0,
                y: 9
            )
    }
}

/// Elliptical radial glow: 72% × 86% at (0.5, 0.42), fading out at 68%.
private struct StageGlowCanvas: View {
    let color: Color

    var body: some View {
        Canvas { context, size in
            context.translateBy(x: size.width * 0.5, y: size.height * 0.42)
            context.scaleBy(x: size.width * 0.72, y: size.height * 0.86)
            let gradient = Gradient(stops: [
                .init(color: color, location: 0),
                .init(color: color.opacity(0), location: 0.68)
            ])
            context.fill(
                Path(ellipseIn: CGRect(x: -1, y: -1, width: 2, height: 2)),
                with: .radialGradient(gradient, center: .zero, startRadius: 0, endRadius: 1)
            )
        }
        .allowsHitTesting(false)
    }
}

private struct DotGridCanvas: View {
    let dotColor: Color

    var body: some View {
        Canvas { context, size in
            let spacing: CGFloat = 12
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            let maxRadius = hypot(size.width / 2, size.height / 2)
            let columns = Int(size.width / spacing) + 2
            let rows = Int(size.height / spacing) + 2
            let startX = (size.width - CGFloat(columns - 1) * spacing) / 2
            let startY = (size.height - CGFloat(rows - 1) * spacing) / 2
            for row in 0..<rows {
                for column in 0..<columns {
                    let point = CGPoint(
                        x: startX + CGFloat(column) * spacing,
                        y: startY + CGFloat(row) * spacing
                    )
                    let distance = hypot(point.x - center.x, point.y - center.y) / max(maxRadius, 1)
                    let mask: CGFloat
                    if distance < 0.44 {
                        mask = 1 - 0.5 * (distance / 0.44)
                    } else if distance < 0.76 {
                        mask = 0.5 * (1 - (distance - 0.44) / (0.76 - 0.44))
                    } else {
                        continue
                    }
                    let dot = CGRect(x: point.x - 0.8, y: point.y - 0.8, width: 1.6, height: 1.6)
                    context.fill(Path(ellipseIn: dot), with: .color(dotColor.opacity(mask)))
                }
            }
        }
        .allowsHitTesting(false)
    }
}

private struct StatePillRow: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings

    var body: some View {
        HStack(spacing: 5) {
            ForEach(CursorPreviewState.allCases) { state in
                StatePillButton(
                    title: strings[state.copyKey],
                    active: !model.isSystemState && model.previewState == state,
                    disabled: model.isSystemState,
                    isEnglish: strings.language == .en,
                    palette: palette,
                    onTap: { model.selectPreviewState(state) }
                )
            }
        }
        .frame(height: 26)
    }
}

private struct StatePillButton: View {
    let title: String
    let active: Bool
    let disabled: Bool
    let isEnglish: Bool
    let palette: PopoverPalette
    let onTap: () -> Void
    @State private var hovered = false

    private var foreground: Color {
        if active { return palette.accentText }
        if disabled { return palette.text3 }
        return hovered ? palette.text : palette.text2
    }

    var body: some View {
        Button(action: onTap) {
            Text(title)
                .font(AppFont.text(isEnglish ? 9.5 : 10, active ? .bold : .semibold))
                .tracking(isEnglish ? -0.05 : 0)
                .foregroundStyle(foreground)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .frame(maxWidth: .infinity)
                .frame(height: 26)
                .background(
                    Capsule().fill(
                        active ? palette.accentSoft : (disabled ? palette.soft : palette.card)
                    )
                )
                .topInnerStroke(Capsule(), color: active ? Color.white.opacity(0.55) : .clear)
                .overlay(
                    Capsule().stroke(
                        active
                            ? palette.accentBorder
                            : ((hovered && !disabled) ? palette.borderHover : palette.border),
                        lineWidth: 1
                    )
                )
                .opacity(disabled ? 0.6 : 1)
                .contentShape(Capsule())
        }
        .buttonStyle(PressScaleButtonStyle(scale: 0.96, isEnabled: !disabled))
        .shadow(
            color: active
                ? Color(red: 234.0 / 255.0, green: 122.0 / 255.0, blue: 36.0 / 255.0, opacity: 0.30)
                : (disabled ? .clear : PopoverInk.ink.opacity(0.02)),
            radius: active ? 4 : 2,
            x: 0,
            y: active ? 2 : 1
        )
        .disabled(disabled)
        .onHover { hovered = $0 }
    }
}

private struct PawGridView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings

    private let columns = Array(repeating: GridItem(.flexible(), spacing: 8), count: 4)

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            LazyVGrid(columns: columns, spacing: 8) {
                ForEach(model.items) { item in
                    PawTileView(
                        item: item,
                        selected: !model.isSystemState && model.activeEntryID == item.id,
                        name: model.itemName(item, strings: strings),
                        isEnglish: strings.language == .en,
                        palette: palette,
                        onTap: { model.selectTheme(item.id) }
                    )
                }
            }
            // Room for the tiles' border, 2pt selection ring, hover lift and shadows,
            // which the ScrollView would otherwise clip.
            .padding(Self.bleed)
        }
        // The ScrollView grows by the same amount on every side, so the tiles
        // stay exactly where they were and the grid keeps its height.
        .frame(height: PopoverMetrics.gridHeight + Self.bleed * 2)
        .padding(-Self.bleed)
    }

    private static let bleed: CGFloat = 10
}

/// Tile press feedback: hover lifts 2pt; pressing settles to -0.5pt with scale .975.
private struct TileButtonStyle: ButtonStyle {
    let hovered: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.975 : 1)
            .offset(y: configuration.isPressed ? -0.5 : (hovered ? -2 : 0))
            .animation(.easeOut(duration: 0.2), value: configuration.isPressed)
            .animation(.easeOut(duration: 0.2), value: hovered)
    }
}

private struct PawTileView: View {
    let item: PopoverModel.ThemeItem
    let selected: Bool
    let name: String
    let isEnglish: Bool
    let palette: PopoverPalette
    let onTap: () -> Void
    @State private var hovered = false

    private var thumbnailScale: CGFloat {
        if hovered { return selected ? 1.07 : 1.055 }
        return selected ? 1.035 : 1
    }

    private var thumbnailRotation: Double {
        guard hovered else { return 0 }
        return selected ? -1 : -2
    }

    private var primaryShadowColor: Color {
        if selected {
            return palette.isDark
                ? Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.44)
                : Color(red: 234.0 / 255.0, green: 122.0 / 255.0, blue: 36.0 / 255.0, opacity: 0.36)
        }
        if hovered { return PopoverInk.brown.opacity(0.24) }
        return PopoverInk.ink.opacity(0.032)
    }

    private var primaryShadowRadius: CGFloat {
        selected ? 6 : (hovered ? 6 : 2)
    }

    private var primaryShadowY: CGFloat {
        selected ? 4 : (hovered ? 4 : 1)
    }

    var body: some View {
        Button(action: onTap) {
            ZStack(alignment: .topTrailing) {
                VStack(spacing: 3) {
                    Group {
                        if let image = item.image {
                            Image(nsImage: image)
                                .resizable()
                                .interpolation(.high)
                                .aspectRatio(contentMode: .fit)
                                .frame(width: 34, height: 34)
                                .offset(
                                    x: CGFloat(item.offset.compensationX) * 34,
                                    y: CGFloat(item.offset.compensationY) * 34
                                )
                        } else {
                            Image(systemName: "pawprint.fill")
                                .resizable()
                                .aspectRatio(contentMode: .fit)
                                .frame(width: 28, height: 28)
                                .foregroundStyle(palette.text3)
                        }
                    }
                    .frame(width: 34, height: 34)
                    .shadow(color: PopoverInk.brown.opacity(0.12), radius: 3, x: 0, y: 3)
                    .scaleEffect(thumbnailScale)
                    .rotationEffect(.degrees(thumbnailRotation))
                    .animation(.easeOut(duration: 0.22), value: hovered)

                    Text(name)
                        .font(AppFont.display(isEnglish ? 9.2 : 9.8, selected ? .bold : .semibold))
                        .tracking(isEnglish ? -0.14 : -0.10)
                        .foregroundStyle(selected ? palette.text : palette.text2)
                        .lineLimit(1)
                        .minimumScaleFactor(0.68)
                        .padding(.horizontal, 2)
                }
                .padding(.vertical, 5)
                .padding(.horizontal, 3)
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if selected {
                    ZStack {
                        Circle()
                            .fill(palette.accent)
                            .frame(width: 14, height: 14)
                            .topInnerStroke(Circle(), color: Color.white.opacity(0.32))
                        Image(systemName: "checkmark")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundStyle(.white)
                    }
                    .shadow(
                        color: Color(red: 234.0 / 255.0, green: 122.0 / 255.0, blue: 36.0 / 255.0, opacity: 0.46),
                        radius: 4,
                        x: 0,
                        y: 2
                    )
                    .padding(.top, 5)
                    .padding(.trailing, 5)
                }
            }
            .frame(maxWidth: .infinity)
            .frame(height: PopoverMetrics.tileHeight)
            .background(
                RoundedRectangle(cornerRadius: 16)
                    .fill(selected ? palette.tileSelectedBg : palette.card)
            )
            .topInnerStroke(RoundedRectangle(cornerRadius: 16), color: palette.insetHi)
            .overlay(
                RoundedRectangle(cornerRadius: 16)
                    .stroke(
                        selected ? palette.accentBorder : (hovered ? palette.borderHover : palette.border),
                        lineWidth: 1
                    )
            )
            .overlay {
                if selected {
                    RoundedRectangle(cornerRadius: 17)
                        .stroke(palette.accentRing, lineWidth: 2)
                        .padding(-1)
                }
            }
            .shadow(color: primaryShadowColor, radius: primaryShadowRadius, x: 0, y: primaryShadowY)
            .shadow(
                color: selected ? .clear : (hovered ? PopoverInk.ink.opacity(0.04) : .clear),
                radius: 3,
                x: 0,
                y: 2
            )
            .contentShape(RoundedRectangle(cornerRadius: 16))
        }
        .buttonStyle(TileButtonStyle(hovered: hovered))
        .animation(.easeOut(duration: 0.2), value: hovered)
        .onHover { hovered = $0 }
        .help(name)
    }
}

private struct SizeCardView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var resetHovered = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Text(strings[.sizeLabel])
                    .font(AppFont.text(11, .bold))
                    .tracking(-0.05)
                    .foregroundStyle(palette.text)
                Spacer(minLength: 0)
                Button {
                    model.resetScale()
                } label: {
                    HStack(spacing: 3) {
                        Image(systemName: "arrow.counterclockwise")
                            .font(.system(size: 10, weight: .semibold))
                            .opacity(palette.isDark ? 0.9 : 0.65)
                        if strings.language == .en {
                            Text(strings[.sizeResetWord])
                                .font(AppFont.text(9.2, .semibold))
                        }
                        Text("1.0×")
                            .font(AppFont.mono(9.2, .semibold))
                    }
                    .foregroundStyle(resetHovered ? palette.text : (palette.isDark ? palette.text : palette.text2))
                    .padding(.horizontal, 7)
                    .frame(height: 24)
                    .background(
                        RoundedRectangle(cornerRadius: 8)
                            .fill(resetHovered ? palette.raisedHoverBg : palette.raisedBg)
                    )
                    .topInnerStroke(RoundedRectangle(cornerRadius: 8), color: palette.insetHi)
                    .overlay(
                        RoundedRectangle(cornerRadius: 8)
                            .stroke(resetHovered ? palette.borderHover : palette.borderStrong, lineWidth: 1)
                    )
                }
                .buttonStyle(PressScaleButtonStyle(scale: 0.96))
                .shadow(
                    color: palette.isDark ? Color.black.opacity(0.28) : PopoverInk.ink.opacity(0.03),
                    radius: 2,
                    x: 0,
                    y: 1
                )
                .onHover { resetHovered = $0 }
                .help(strings.language == .en ? "Reset to 1.0× (32 pt)" : "复位到 1.0×（32 pt）")
            }
            .frame(height: 24)
            ScaleSliderView(model: model, palette: palette)
                .padding(.top, 5)
                .frame(height: 18)
        }
        .padding(.top, 10)
        .padding(.bottom, 9)
        .padding(.horizontal, 12)
        .background(RoundedRectangle(cornerRadius: 18).fill(palette.panel))
        .topInnerStroke(RoundedRectangle(cornerRadius: 18), color: palette.insetHi)
        .overlay(RoundedRectangle(cornerRadius: 18).stroke(palette.border, lineWidth: 1))
        .shadow(color: PopoverInk.ink.opacity(0.025), radius: 2, x: 0, y: 1)
    }
}

private struct PopperWidthKey: PreferenceKey {
    static let defaultValue: CGFloat = 0

    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}

private struct ScalePopperBubble: View {
    let text: String
    let palette: PopoverPalette
    let anchorX: CGFloat
    let containerWidth: CGFloat
    @State private var bubbleWidth: CGFloat = 86

    private var bubbleX: CGFloat {
        min(max(2, anchorX - bubbleWidth / 2), max(2, containerWidth - bubbleWidth - 2))
    }

    private var tailOffset: CGFloat {
        min(max(anchorX - bubbleX, 11), max(11, bubbleWidth - 11)) - bubbleWidth / 2
    }

    var body: some View {
        ZStack(alignment: .bottom) {
            RoundedRectangle(cornerRadius: 1.5)
                .fill(palette.popperBg)
                .frame(width: 7, height: 7)
                .rotationEffect(.degrees(45))
                .offset(x: tailOffset, y: 1.5)
            Text(text)
                .font(AppFont.mono(9.8, .bold))
                .tracking(-0.10)
                .foregroundStyle(palette.popperFg)
                .lineLimit(1)
                .fixedSize()
                .padding(.horizontal, 9)
                .frame(height: 22)
                .background(Capsule().fill(palette.popperBg))
                .topInnerStroke(
                    Capsule(),
                    color: palette.isDark ? Color.white.opacity(0.65) : Color.white.opacity(0.10)
                )
                .shadow(
                    color: palette.isDark ? Color.black.opacity(0.55) : PopoverInk.deep.opacity(0.48),
                    radius: 8,
                    x: 0,
                    y: 6
                )
                .shadow(
                    color: palette.isDark ? Color.black.opacity(0.24) : PopoverInk.deep.opacity(0.18),
                    radius: 2,
                    x: 0,
                    y: 1
                )
        }
        .background(
            GeometryReader { proxy in
                Color.clear.preference(key: PopperWidthKey.self, value: proxy.size.width)
            }
        )
        .onPreferenceChange(PopperWidthKey.self) { newWidth in
            if abs(newWidth - bubbleWidth) > 0.1 {
                bubbleWidth = newWidth
            }
        }
        .offset(x: bubbleX, y: -30)
        .allowsHitTesting(false)
    }
}

private struct ScaleSliderView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    @State private var isDragging = false
    @State private var thumbHovered = false
    @State private var showPopper = false
    @State private var hideTask: Task<Void, Never>?

    private var pointLength: Int {
        CursorScale.scaledPointLength(for: model.cursorScale)
    }

    private var popperText: String {
        let formatted = String(format: "%.2f", Double(pointLength) / 32.0)
        let trimmed = formatted.hasSuffix("0") ? String(formatted.dropLast()) : formatted
        return "\(trimmed)× · \(pointLength) pt"
    }

    var body: some View {
        HStack(spacing: 8) {
            Text("0.5×")
                .font(AppFont.mono(10.5, .semibold))
                .tracking(-0.21)
                .foregroundStyle(palette.rangeEnd)
                .frame(width: 30, alignment: .leading)

            GeometryReader { geometry in
                let width = max(geometry.size.width, 1)
                let thumb = PopoverMetrics.scaleThumbSize
                let usable = max(width - thumb, 1)
                let ratio = CGFloat((CursorScale.clamped(model.cursorScale) - CursorScale.range.lowerBound) / (CursorScale.range.upperBound - CursorScale.range.lowerBound))
                let centerX = thumb / 2 + ratio * usable

                ZStack(alignment: .leading) {
                    Capsule()
                        .fill(palette.track)
                        .frame(width: width, height: 4)
                    Capsule()
                        .fill(palette.accent)
                        .frame(width: max(0, centerX), height: 4)
                    Circle()
                        .fill(palette.thumb)
                        .topInnerStroke(
                            Circle(),
                            color: palette.isDark ? Color.white.opacity(0.92) : Color.white.opacity(0.9)
                        )
                        .overlay(Circle().stroke(palette.thumbBorder, lineWidth: 1))
                        .overlay {
                            if isDragging {
                                Circle()
                                    .stroke(palette.accentRing, lineWidth: 4)
                                    .padding(-2)
                            }
                        }
                        .frame(width: thumb, height: thumb)
                        .shadow(
                            color: palette.isDark ? Color.black.opacity(0.48) : PopoverInk.thumb.opacity(0.20),
                            radius: palette.isDark ? 5 : 4,
                            x: 0,
                            y: 2
                        )
                        .shadow(
                            color: palette.isDark ? Color.black.opacity(0.30) : .clear,
                            radius: 1.5,
                            x: 0,
                            y: 1
                        )
                        .scaleEffect(isDragging ? 1.02 : (thumbHovered ? 1.08 : 1))
                        .offset(x: centerX - thumb / 2)
                        .onHover { thumbHovered = $0 }
                        .animation(.easeOut(duration: 0.15), value: isDragging)
                        .animation(.easeOut(duration: 0.15), value: thumbHovered)
                }
                .frame(width: width, height: 18)
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { value in
                            hideTask?.cancel()
                            isDragging = true
                            if !showPopper {
                                withAnimation(.easeOut(duration: 0.12)) { showPopper = true }
                            }
                            let x = min(max(value.location.x, thumb / 2), thumb / 2 + usable)
                            let fraction = Double((x - thumb / 2) / usable)
                            model.updateScale(CursorScale.range.lowerBound + fraction * (CursorScale.range.upperBound - CursorScale.range.lowerBound))
                        }
                        .onEnded { _ in
                            isDragging = false
                            hideTask?.cancel()
                            hideTask = Task { @MainActor in
                                try? await Task.sleep(nanoseconds: 160_000_000)
                                guard !Task.isCancelled else { return }
                                withAnimation(.easeOut(duration: 0.18)) { showPopper = false }
                            }
                        }
                )
                .overlay(alignment: .topLeading) {
                    if showPopper {
                        ScalePopperBubble(
                            text: popperText,
                            palette: palette,
                            anchorX: centerX,
                            containerWidth: width
                        )
                        .transition(.opacity)
                    }
                }
            }
            .frame(height: 18)

            Text("1.0×")
                .font(AppFont.mono(10.5, .semibold))
                .tracking(-0.21)
                .foregroundStyle(palette.rangeEnd)
                .frame(width: 30, alignment: .trailing)
        }
    }
}

// MARK: - Settings body

private struct SettingsBodyView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var openDirHovered = false
    @State private var emailHovered = false
    @State private var copyHovered = false

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: 0) {
                behaviorSection
                appearanceSection
                languageSection
                directorySection
                updateSection
                feedbackSection
                brandSignature
            }
            .padding(.leading, PopoverMetrics.horizontalPadding)
            .padding(.trailing, 9)
            .padding(.top, 2)
            .padding(.bottom, 14)
        }
        .frame(width: PopoverMetrics.width, height: PopoverMetrics.bodyHeight)
    }

    private var behaviorSection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupBehavior], topPadding: 2, palette: palette)
            SettingsCard(palette: palette) {
                VStack(spacing: 0) {
                    SettingRow(title: strings[.launchName], desc: strings[.launchDesc], palette: palette) {
                        SoftSwitch(
                            isOn: Binding(
                                get: { model.startupEnabled },
                                set: { model.setStartup($0) }
                            ),
                            palette: palette
                        )
                    }
                    SettingsDivider(palette: palette)
                    SettingRow(title: strings[.keepName], desc: strings[.keepDesc], palette: palette) {
                        SoftSwitch(
                            isOn: Binding(
                                get: { model.keepCursorOnQuit },
                                set: { model.setKeep($0) }
                            ),
                            palette: palette
                        )
                    }
                }
            }
        }
    }

    private var appearanceSection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupAppearance], palette: palette)
            SettingsCard(palette: palette) {
                VStack(alignment: .leading, spacing: 9) {
                    SettingCopy(title: strings[.appearanceName], desc: strings[.appearanceDesc], palette: palette)
                    SoftSegmentedControl(
                        options: [
                            SegmentedOption(value: AppearanceMode.light, title: strings[.themeLight], icon: "sun.max"),
                            SegmentedOption(value: AppearanceMode.dark, title: strings[.themeDark], icon: "moon")
                        ],
                        selection: model.appearanceMode,
                        palette: palette,
                        compact: false,
                        onSelect: { model.setAppearance($0) }
                    )
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 11)
            }
        }
    }

    private var languageSection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupLanguage], palette: palette)
            SettingsCard(palette: palette) {
                VStack(alignment: .leading, spacing: 9) {
                    SettingCopy(title: strings[.languageName], desc: strings[.languageDesc], palette: palette)
                    SoftSegmentedControl(
                        options: [
                            SegmentedOption(value: AppLanguage.zhHans, title: strings[.langZh], icon: nil),
                            SegmentedOption(value: AppLanguage.en, title: strings[.langEn], icon: nil)
                        ],
                        selection: model.language,
                        palette: palette,
                        compact: false,
                        onSelect: { model.setLanguage($0) }
                    )
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 11)
            }
        }
    }

    private var directorySection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupDirectory], palette: palette)
            SettingsCard(palette: palette) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(strings[.themeDirName])
                        .font(AppFont.text(11.5, .bold))
                        .tracking(-0.06)
                        .foregroundStyle(palette.text)
                    Text(model.userPawsPath)
                        .font(AppFont.mono(9.3, .medium))
                        .tracking(-0.23)
                        .lineSpacing(1)
                        .foregroundStyle(palette.text2)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .padding(.top, 4)
                        .help(model.userPawsPath)
                    Button {
                        model.openDirectory()
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "folder")
                                .font(.system(size: 12, weight: .semibold))
                                .opacity(0.72)
                            Text(strings[.themeDirOpen])
                                .font(AppFont.text(10.5, .semibold))
                        }
                        .foregroundStyle(openDirHovered ? palette.text : palette.text2)
                        .frame(maxWidth: .infinity)
                        .frame(height: 28)
                        .background(RoundedRectangle(cornerRadius: 9).fill(palette.card))
                        .topInnerStroke(RoundedRectangle(cornerRadius: 9), color: palette.insetHi)
                        .overlay(
                            RoundedRectangle(cornerRadius: 9)
                                .stroke(openDirHovered ? palette.borderHover : palette.borderStrong, lineWidth: 1)
                        )
                    }
                    .buttonStyle(PressScaleButtonStyle(scale: 0.98))
                    .shadow(color: PopoverInk.ink.opacity(0.035), radius: 2, x: 0, y: 1)
                    .onHover { openDirHovered = $0 }
                    .padding(.top, 9)
                }
                .padding(.horizontal, 12)
                .padding(.top, 11)
                .padding(.bottom, 12)
            }
        }
    }

    private var updateSection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupUpdates], palette: palette)
            SettingsCard(palette: palette) {
                SettingRow(
                    title: strings[.channelName],
                    desc: model.updateChannel == .stable ? strings[.channelStableDesc] : strings[.channelBetaDesc],
                    palette: palette
                ) {
                    SoftSegmentedControl(
                        options: [
                            SegmentedOption(value: UpdateChannel.stable, title: strings[.channelStable], icon: nil),
                            SegmentedOption(value: UpdateChannel.beta, title: strings[.channelBeta], icon: nil)
                        ],
                        selection: model.updateChannel,
                        palette: palette,
                        compact: true,
                        onSelect: { model.setUpdateChannel($0) }
                    )
                    .frame(width: 94)
                }
            }
        }
    }

    private var feedbackSection: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsGroupLabel(text: strings[.groupFeedback], palette: palette)
            SettingsCard(palette: palette) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(strings[.feedbackName])
                        .font(AppFont.text(11.5, .bold))
                        .tracking(-0.06)
                        .foregroundStyle(palette.text)
                    Text(Brand.feedbackEmail)
                        .font(AppFont.mono(9.6, .medium))
                        .tracking(-0.19)
                        .foregroundStyle(palette.text2)
                        .padding(.top, 3)
                    HStack(spacing: 6) {
                        Button {
                            model.emailFeedback()
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "envelope")
                                    .font(.system(size: 11, weight: .semibold))
                                Text(strings[.feedbackEmailAction])
                                    .font(AppFont.text(10.5, .bold))
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.75)
                            }
                            .foregroundStyle(palette.primaryFg)
                            .frame(maxWidth: .infinity)
                            .frame(height: 29)
                            .background(
                                RoundedRectangle(cornerRadius: 8)
                                    .fill(emailHovered ? palette.primaryHover : palette.primaryBg)
                            )
                            .topInnerStroke(
                                RoundedRectangle(cornerRadius: 8),
                                color: Color.white.opacity(palette.isDark ? 0.55 : 0.14)
                            )
                        }
                        .buttonStyle(PressScaleButtonStyle(scale: 0.98, pressedOffsetY: 1))
                        .shadow(
                            color: palette.isDark
                                ? Color.black.opacity(0.40)
                                : Color(red: 30.0 / 255.0, green: 24.0 / 255.0, blue: 20.0 / 255.0, opacity: 0.32),
                            radius: 4,
                            x: 0,
                            y: 2
                        )
                        .onHover { emailHovered = $0 }

                        Button {
                            model.copyEmail()
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "doc.on.doc")
                                    .font(.system(size: 11, weight: .semibold))
                                    .opacity(0.72)
                                Text(strings[.feedbackCopyAction])
                                    .font(AppFont.text(10.5, .semibold))
                                    .lineLimit(1)
                                    .minimumScaleFactor(0.75)
                            }
                            .foregroundStyle(copyHovered ? palette.text : palette.text2)
                            .frame(maxWidth: .infinity)
                            .frame(height: 29)
                            .background(RoundedRectangle(cornerRadius: 8).fill(palette.card))
                            .topInnerStroke(RoundedRectangle(cornerRadius: 8), color: palette.insetHi)
                            .overlay(
                                RoundedRectangle(cornerRadius: 8)
                                    .stroke(copyHovered ? palette.borderHover : palette.borderStrong, lineWidth: 1)
                            )
                        }
                        .buttonStyle(PressScaleButtonStyle(scale: 0.98))
                        .shadow(color: PopoverInk.ink.opacity(0.03), radius: 2, x: 0, y: 1)
                        .onHover { copyHovered = $0 }
                    }
                    .padding(.top, 9)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 11)
            }
        }
    }

    private var brandSignature: some View {
        VStack(spacing: 2) {
            PawLogoView(size: 38)
                .padding(.bottom, 4)
            Text(Brand.productName)
                .font(AppFont.display(10.5, .bold))
                .tracking(-0.05)
                .foregroundStyle(palette.text2)
            Text(Brand.author)
                .font(AppFont.text(9.5, .medium))
                .foregroundStyle(palette.text3)
            Text(Brand.versionDisplay)
                .font(AppFont.mono(9, .semibold))
                .foregroundStyle(palette.text3.opacity(0.8))
                .padding(.top, 2)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 22)
        .padding(.bottom, 4)
    }
}

private struct SettingsGroupLabel: View {
    let text: String
    var topPadding: CGFloat = 11
    let palette: PopoverPalette

    var body: some View {
        Text(text)
            .font(AppFont.text(9.5, .bold))
            .tracking(0.57)
            .foregroundStyle(palette.text3)
            .padding(.horizontal, 4)
            .padding(.top, topPadding)
            .padding(.bottom, 6)
    }
}

private struct SettingsCard<Content: View>: View {
    let palette: PopoverPalette
    @ViewBuilder let content: () -> Content

    var body: some View {
        content()
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: 16).fill(palette.groupBg))
            .topInnerStroke(RoundedRectangle(cornerRadius: 16), color: palette.insetHi)
            .overlay(RoundedRectangle(cornerRadius: 16).stroke(palette.border, lineWidth: 1))
            .shadow(color: PopoverInk.ink.opacity(0.02), radius: 2, x: 0, y: 1)
    }
}

private struct SettingsDivider: View {
    let palette: PopoverPalette

    var body: some View {
        Rectangle()
            .fill(palette.divider)
            .frame(height: 1)
    }
}

private struct SettingCopy: View {
    let title: String
    let desc: String
    let palette: PopoverPalette

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
                .font(AppFont.text(11.5, .bold))
                .tracking(-0.06)
                .foregroundStyle(palette.text)
            Text(desc)
                .font(AppFont.text(9.8, .medium))
                .foregroundStyle(palette.text2)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct SettingRow<Trailing: View>: View {
    let title: String
    let desc: String
    let palette: PopoverPalette
    @ViewBuilder let trailing: () -> Trailing

    var body: some View {
        HStack(spacing: 12) {
            SettingCopy(title: title, desc: desc, palette: palette)
            trailing()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 11)
    }
}

private struct SoftSwitch: View {
    @Binding var isOn: Bool
    let palette: PopoverPalette

    var body: some View {
        Button {
            isOn.toggle()
        } label: {
            ZStack(alignment: .leading) {
                Capsule()
                    .fill(isOn ? palette.switchOn : palette.switchOff)
                    .frame(width: 34, height: 20)
                    .topInnerStroke(
                        Capsule(),
                        color: Color.black.opacity(
                            palette.isDark ? (isOn ? 0.16 : 0.28) : (isOn ? 0.06 : 0.08)
                        )
                    )
                    .shadow(
                        color: isOn ? palette.switchOn.opacity(palette.isDark ? 0.55 : 0.46) : .clear,
                        radius: palette.isDark ? 5 : 4,
                        x: 0,
                        y: 2
                    )
                Circle()
                    .fill(palette.isDark ? Color(hex: 0xFAF6F0) : Color.white)
                    .frame(width: 16, height: 16)
                    .overlay(
                        Circle()
                            .stroke(
                                Color.black.opacity(palette.isDark ? 0.12 : 0.04),
                                lineWidth: 0.5
                            )
                    )
                    .shadow(
                        color: Color.black.opacity(palette.isDark ? 0.42 : 0.22),
                        radius: 2,
                        x: 0,
                        y: 1
                    )
                    .offset(x: isOn ? 16 : 2)
            }
            .frame(width: 34, height: 20)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressScaleButtonStyle(scale: 0.96))
        .animation(.easeInOut(duration: 0.24), value: isOn)
    }
}

private struct SegmentedOption<Value: Hashable> {
    let value: Value
    let title: String
    let icon: String?
}

private struct SoftSegmentedControl<Value: Hashable>: View {
    let options: [SegmentedOption<Value>]
    let selection: Value
    let palette: PopoverPalette
    let compact: Bool
    let onSelect: (Value) -> Void
    @State private var hoveredIndex: Int?

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { index, option in
                let active = option.value == selection
                Button {
                    onSelect(option.value)
                } label: {
                    HStack(spacing: 5) {
                        if let icon = option.icon {
                            Image(systemName: icon)
                                .font(.system(size: compact ? 10 : 12, weight: .medium))
                                .opacity(active ? 1 : 0.8)
                        }
                        Text(option.title)
                            .font(AppFont.text(compact ? 9.6 : 10.5, active ? .bold : .semibold))
                            .tracking(compact ? -0.10 : 0)
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                    }
                    .foregroundStyle(
                        active ? palette.text : (hoveredIndex == index ? palette.text : palette.text2)
                    )
                    .padding(.horizontal, compact ? 4 : 6)
                    .frame(maxWidth: .infinity)
                    .frame(height: compact ? 24 : 26)
                    .background(RoundedRectangle(cornerRadius: 9).fill(active ? palette.segActive : Color.clear))
                    .topInnerStroke(
                        RoundedRectangle(cornerRadius: 9),
                        color: active && palette.isDark
                            ? Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.10)
                            : .clear
                    )
                    .overlay {
                        if active && !palette.isDark {
                            RoundedRectangle(cornerRadius: 9)
                                .stroke(Color.black.opacity(0.04), lineWidth: 0.5)
                        }
                    }
                    .shadow(
                        color: active ? Color.black.opacity(palette.isDark ? 0.35 : 0.10) : .clear,
                        radius: active ? (palette.isDark ? 3 : 2) : 0,
                        x: 0,
                        y: 1
                    )
                    .contentShape(RoundedRectangle(cornerRadius: 9))
                }
                .buttonStyle(PressScaleButtonStyle(scale: 0.985))
                .onHover { hovering in
                    if hovering {
                        hoveredIndex = index
                    } else if hoveredIndex == index {
                        hoveredIndex = nil
                    }
                }
            }
        }
        .padding(2)
        .background(RoundedRectangle(cornerRadius: 11).fill(palette.segBg))
        .overlay(RoundedRectangle(cornerRadius: 11).stroke(palette.border, lineWidth: 1))
    }
}

// MARK: - Footer

private struct FooterView: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var quitHovered = false

    var body: some View {
        HStack(spacing: 14) {
            Button {
                model.requestQuit()
            } label: {
                Text(strings[.footerQuit])
                    .font(AppFont.text(10.5, .semibold))
                    .tracking(-0.05)
                    .foregroundStyle(quitHovered ? palette.text2 : palette.text3)
                    .padding(.horizontal, 7)
                    .frame(height: 28)
                    .background(
                        RoundedRectangle(cornerRadius: 8)
                            .fill(
                                quitHovered
                                    ? (palette.isDark ? Color.white.opacity(0.08) : Color.black.opacity(0.038))
                                    : Color.clear
                            )
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 8)
                            .stroke(
                                quitHovered
                                    ? (palette.isDark ? Color.white.opacity(0.08) : Color.black.opacity(0.04))
                                    : Color.clear,
                                lineWidth: 1
                            )
                    )
            }
            .buttonStyle(PressScaleButtonStyle(scale: 0.97))
            .onHover { quitHovered = $0 }
            .help(strings[.footerQuit])
            .padding(.leading, -6)

            Spacer(minLength: 0)

            HStack(spacing: 10) {
                if model.showsUpdateIcon {
                    UpdateIconButton(model: model, palette: palette, strings: strings)
                }
                SettingsFooterButton(model: model, palette: palette, strings: strings)
            }
        }
        .padding(.leading, 14)
        .padding(.trailing, 10)
        .frame(width: PopoverMetrics.width, height: PopoverMetrics.footerHeight)
        .background(palette.footer)
        .overlay(alignment: .top) {
            Rectangle()
                .fill(palette.border)
                .frame(height: 1)
        }
    }
}

private struct UpdateIconButton: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var hovered = false

    var body: some View {
        Button {
            model.checkUpdates()
        } label: {
            Group {
                if model.isCheckingUpdates {
                    ProgressView()
                        .controlSize(.mini)
                        .scaleEffect(0.72)
                } else {
                    Image(systemName: "arrow.down.to.line")
                        .font(.system(size: 14, weight: .semibold))
                        .opacity(hovered ? 1 : 0.8)
                }
            }
            .foregroundStyle(palette.text)
            .frame(width: 29, height: 29)
            .background(
                RoundedRectangle(cornerRadius: 9)
                    .fill(hovered ? palette.raisedHoverBg : palette.raisedBg)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 9)
                    .stroke(hovered ? palette.borderHover : palette.footButtonBorder, lineWidth: 1)
            )
            .overlay(alignment: .topTrailing) {
                if model.updateAvailableVersion != nil {
                    Circle()
                        .fill(palette.accent)
                        .frame(width: 5, height: 5)
                        .overlay(
                            Circle()
                                .stroke(palette.isDark ? Color(hex: 0x37322D) : Color.white, lineWidth: 2)
                                .frame(width: 7, height: 7)
                        )
                        .overlay(
                            Circle()
                                .stroke(palette.accentRing, lineWidth: 1)
                                .frame(width: 10, height: 10)
                        )
                        .offset(x: -4, y: 4)
                }
            }
            .contentShape(RoundedRectangle(cornerRadius: 9))
        }
        .buttonStyle(PressScaleButtonStyle(scale: 0.96, isEnabled: !model.isCheckingUpdates))
        .shadow(
            color: palette.isDark
                ? Color.black.opacity(hovered ? 0.34 : 0.28)
                : Color.black.opacity(hovered ? 0.06 : 0.04),
            radius: hovered ? 3 : 2,
            x: 0,
            y: hovered ? 2 : 1
        )
        .disabled(model.isCheckingUpdates)
        .onHover { hovered = $0 }
        .overlay(alignment: .bottomTrailing) {
            if hovered {
                UpdateTipView(text: strings[.footerUpdateTip], palette: palette)
                    .offset(x: 4, y: -38)
                    .allowsHitTesting(false)
            }
        }
        .help(strings[.footerUpdateTip])
        .zIndex(20)
    }
}

private struct UpdateTipView: View {
    let text: String
    let palette: PopoverPalette

    var body: some View {
        Text(text)
            .font(AppFont.text(10, .semibold))
            .tracking(-0.05)
            .foregroundStyle(palette.tooltipFg)
            .padding(.horizontal, 9)
            .padding(.vertical, 5)
            .background(RoundedRectangle(cornerRadius: 8).fill(palette.tooltipBg))
            .topInnerStroke(RoundedRectangle(cornerRadius: 8), color: Color.white.opacity(0.12))
            .overlay(alignment: .bottomTrailing) {
                RoundedRectangle(cornerRadius: 1)
                    .fill(palette.tooltipBg)
                    .frame(width: 7, height: 7)
                    .rotationEffect(.degrees(45))
                    .offset(x: -15, y: 1.5)
            }
            .fixedSize()
            .shadow(color: PopoverInk.deep.opacity(0.45), radius: 8, x: 0, y: 6)
    }
}

private struct SettingsFooterButton: View {
    @ObservedObject var model: PopoverModel
    let palette: PopoverPalette
    let strings: AppStrings
    @State private var hovered = false

    private var presentation: FooterSettingsPresentation { model.footerSettingsPresentation }
    private var active: Bool { presentation.isActive }

    private var background: Color {
        if active {
            if palette.isDark {
                return hovered ? Color(hex: 0x423C36) : palette.activeFootBg
            }
            return hovered ? palette.primaryHover : palette.activeFootBg
        }
        return hovered ? palette.raisedHoverBg : palette.raisedBg
    }

    private var border: Color {
        if active {
            if palette.isDark {
                return hovered
                    ? Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.80)
                    : palette.activeFootBorder
            }
            return hovered ? palette.primaryHover : palette.activeFootBorder
        }
        return hovered ? palette.borderHover : palette.footButtonBorder
    }

    private var shadowColor: Color {
        if active {
            if palette.isDark {
                return Color(red: 245.0 / 255.0, green: 147.0 / 255.0, blue: 66.0 / 255.0, opacity: 0.42)
            }
            return Color(red: 30.0 / 255.0, green: 24.0 / 255.0, blue: 20.0 / 255.0, opacity: 0.32)
        }
        if palette.isDark {
            return Color.black.opacity(hovered ? 0.34 : 0.28)
        }
        return Color.black.opacity(hovered ? 0.06 : 0.04)
    }

    private var innerHighlight: Color {
        guard active else { return .clear }
        if palette.isDark {
            return Color(red: 1, green: 246.0 / 255.0, blue: 235.0 / 255.0, opacity: 0.10)
        }
        return Color.white.opacity(0.14)
    }

    var body: some View {
        Button {
            model.toggleSettings()
        } label: {
            HStack(spacing: 4) {
                Image(systemName: presentation.iconSystemName)
                    .font(.system(size: 11.5, weight: .semibold))
                    .opacity(active || hovered ? 1 : 0.8)
                Text(presentation.label(strings))
                    .font(AppFont.text(10.5, active ? .bold : .semibold))
                    .tracking(-0.05)
                    .lineLimit(1)
            }
            .foregroundStyle(active ? palette.activeFootFg : palette.text)
            .padding(.horizontal, 7)
            .frame(height: 29)
            .background(RoundedRectangle(cornerRadius: 9).fill(background))
            .topInnerStroke(RoundedRectangle(cornerRadius: 9), color: innerHighlight)
            .overlay(RoundedRectangle(cornerRadius: 9).stroke(border, lineWidth: 1))
            .contentShape(RoundedRectangle(cornerRadius: 9))
        }
        .buttonStyle(PressScaleButtonStyle(scale: 0.96))
        .shadow(
            color: shadowColor,
            radius: active ? 4 : (hovered ? 3 : 2),
            x: 0,
            y: active ? 2 : (hovered ? 2 : 1)
        )
        .onHover { hovered = $0 }
        .help(strings[presentation.helpKey])
        .accessibilityLabel(strings[presentation.helpKey])
    }
}

// MARK: - Overlays

private struct BannerView: View {
    let message: String
    let isError: Bool
    let palette: PopoverPalette
    let onDismiss: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: 7) {
            Image(systemName: isError ? "exclamationmark.triangle.fill" : "info.circle.fill")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(isError ? palette.danger : palette.accent)
                .padding(.top, 1)
            Text(message)
                .font(AppFont.text(10.8, .semibold))
                .foregroundStyle(palette.text)
                .lineLimit(3)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if isError {
                Button(action: onDismiss) {
                    Image(systemName: "xmark")
                        .font(.system(size: 9, weight: .bold))
                        .foregroundStyle(palette.text3)
                        .padding(2)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 11)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 12)
                .fill(palette.isDark ? Color(hex: 0x37322D) : Color(hex: 0xFFFBF6))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12)
                .stroke(isError ? palette.danger.opacity(0.35) : palette.borderStrong, lineWidth: 1)
        )
        .shadow(color: Color.black.opacity(0.18), radius: 10, x: 0, y: 5)
    }
}

private struct ToastView: View {
    let message: String
    let palette: PopoverPalette

    var body: some View {
        Text(message)
            .font(AppFont.text(10.2, .semibold))
            .foregroundStyle(palette.tooltipFg)
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .background(Capsule().fill(palette.tooltipBg))
            .topInnerStroke(
                Capsule(),
                color: Color.white.opacity(palette.isDark ? 0.5 : 0.12)
            )
            .shadow(
                color: palette.isDark ? Color.black.opacity(0.55) : PopoverInk.deep.opacity(0.45),
                radius: 10,
                x: 0,
                y: 8
            )
    }
}
