import AppKit
import ImageIO
import PawCursorCore
import SwiftUI

enum CursorPreviewState: String, CaseIterable, Identifiable {
    case arrow
    case link
    case text
    case grab
    case wait
    case disabled

    var id: String { rawValue }

    var copyKey: CopyKey {
        switch self {
        case .arrow: .cursorArrow
        case .link: .cursorLink
        case .text: .cursorText
        case .grab: .cursorGrab
        case .wait: .cursorWait
        case .disabled: .cursorDisabled
        }
    }

    var baseNames: [String] {
        switch self {
        case .arrow: ["arrow"]
        case .link: ["link"]
        case .text: ["text"]
        case .grab: ["grab-open"]
        case .wait: ["wait-01"]
        case .disabled: ["not-allowed"]
        }
    }

    var fileNames: [String] {
        baseNames.flatMap { base in
            ["\(base)@2x.png", "\(base)@1x.png", "\(base)@5x.png", "\(base)@10x.png"]
        }
    }
}

struct LoadedPreviewImage {
    let image: NSImage
    let offset: OpticalCenterOffset
}

enum PreviewImageLoader {
    static func loadImage(url: URL, maxPixel: Int) -> LoadedPreviewImage? {
        guard let source = CGImageSourceCreateWithURL(
            url as CFURL,
            [kCGImageSourceShouldCache: false] as CFDictionary
        ) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixel,
            kCGImageSourceCreateThumbnailWithTransform: true
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else {
            return nil
        }
        let offset = OpticalCenterScanner.offset(for: image)
        let nsImage = NSImage(
            cgImage: image,
            size: NSSize(width: CGFloat(image.width), height: CGFloat(image.height))
        )
        return LoadedPreviewImage(image: nsImage, offset: offset)
    }

    static func loadThumbnail(
        entry: CursorThemeCatalog.Entry,
        fileManager: FileManager = .default
    ) -> LoadedPreviewImage? {
        guard let url = entry.previewImageURL(fileManager: fileManager) else { return nil }
        return loadImage(url: url, maxPixel: 128)
    }

    static func loadPreview(
        state: CursorPreviewState,
        directory: URL,
        fileManager: FileManager = .default
    ) -> LoadedPreviewImage? {
        for name in state.fileNames {
            let url = directory.appendingPathComponent(name, isDirectory: false)
            if fileManager.fileExists(atPath: url.path),
               let loaded = loadImage(url: url, maxPixel: 160) {
                return loaded
            }
        }
        return nil
    }
}

struct BrandSquircleShape: Shape {
    func path(in rect: CGRect) -> Path {
        Path(PawArtwork.transformed(PawArtwork.logoBackgroundPath(), source: PawArtwork.logoSize, to: rect))
    }
}

/// Flat coloured orange paw mark without any gradients.
struct PawMarkCanvas: View {
    let size: CGFloat

    var body: some View {
        Canvas { context, canvasSize in
            let rect = CGRect(
                x: canvasSize.width * 0.10,
                y: canvasSize.height * 0.10,
                width: canvasSize.width * 0.80,
                height: canvasSize.height * 0.80
            )
            let transform = PawArtwork.pawTransform(in: rect)
            let scale = rect.width / PawArtwork.pawSize.width

            func mapped(_ path: CGPath) -> Path {
                var transformCopy = transform
                return Path(path.copy(using: &transformCopy) ?? path)
            }

            let outline = mapped(PawArtwork.outlinePath())
            context.drawLayer { layer in
                layer.clip(to: outline)
                let canvasPath = mapped(CGPath(rect: CGRect(x: 0, y: 0, width: 32, height: 32), transform: nil))
                layer.fill(canvasPath, with: .color(Color(hex: 0xFEA846)))
                for stripe in PawArtwork.tabbyFillPaths() {
                    layer.fill(mapped(stripe), with: .color(Color(hex: 0xEA7519)))
                }
                layer.fill(mapped(PawArtwork.creamFillPath()), with: .color(Color(hex: 0xFDE7D3)))
            }
            let brown = Color(hex: 0x612E0A)
            context.stroke(
                outline,
                with: .color(brown),
                style: StrokeStyle(lineWidth: 1.2 * scale, lineCap: .round, lineJoin: .round)
            )
            for crease in PawArtwork.creasePaths() {
                context.stroke(
                    mapped(crease),
                    with: .color(brown),
                    style: StrokeStyle(lineWidth: 1.05 * scale, lineCap: .round)
                )
            }
        }
        .frame(width: size, height: size)
        .shadow(color: Color.black.opacity(0.12), radius: size * 0.035, x: 0, y: size * 0.025)
    }
}

/// Pure-white squircle + flat coloured paw used for the app icon preview and
/// the brand signature at the bottom of the settings view.
struct PawLogoView: View {
    let size: CGFloat

    var body: some View {
        ZStack {
            BrandSquircleShape()
                .fill(Color.white)
                .overlay(
                    BrandSquircleShape()
                        .stroke(Color.black.opacity(0.07), lineWidth: max(0.7, size * 1.2 / 64.0))
                )
                .shadow(color: Color.black.opacity(0.13), radius: size * 0.07, x: 0, y: size * 0.045)
            PawMarkCanvas(size: size)
        }
        .frame(width: size, height: size)
    }
}

/// Classic macOS black arrow with a white border, optically centred.
struct SystemCursorArrowView: View {
    let size: CGFloat
    let isDark: Bool

    var body: some View {
        Canvas { context, canvasSize in
            let source = CGRect(x: 7, y: 2.5, width: 17.7, height: 26.2)
            let scale = min(canvasSize.width / source.width, canvasSize.height / source.height)
            let tx = canvasSize.width / 2 - source.midX * scale
            let ty = canvasSize.height / 2 - source.midY * scale
            let transform = CGAffineTransform(translationX: tx, y: ty).scaledBy(x: scale, y: scale)
            let raw = CGMutablePath()
            raw.move(to: CGPoint(x: 8, y: 3.5))
            raw.addLine(to: CGPoint(x: 8, y: 24.4))
            raw.addLine(to: CGPoint(x: 13.1, y: 19.6))
            raw.addLine(to: CGPoint(x: 16.6, y: 27.7))
            raw.addLine(to: CGPoint(x: 19.9, y: 26.3))
            raw.addLine(to: CGPoint(x: 16.5, y: 18.3))
            raw.addLine(to: CGPoint(x: 23.7, y: 18.3))
            raw.closeSubpath()
            var transformCopy = transform
            let mapped = Path(raw.copy(using: &transformCopy) ?? raw)
            context.stroke(
                mapped,
                with: .color(.white),
                style: StrokeStyle(lineWidth: 2 * scale, lineJoin: .round)
            )
            context.fill(mapped, with: .color(Color(hex: 0x141216)))
        }
        .frame(width: size, height: size)
        .shadow(
            color: isDark ? Color.black.opacity(0.45) : Color.black.opacity(0.22),
            radius: size * 0.09,
            x: 0,
            y: size * 0.075
        )
    }
}

/// Scheme 3 monochrome paw template for the menu bar:
/// active = solid silhouette with three true transparent toe cut-outs;
/// system = hollow outline + three stroked toe slits. `isTemplate = true`
/// lets macOS tint it for light and dark menu bars.
@MainActor
enum StatusBarIconRenderer {
    static let pointSize = NSSize(width: 18, height: 18)

    static func image(active: Bool) -> NSImage {
        let image = NSImage(size: pointSize)
        image.isTemplate = true
        image.accessibilityDescription = Brand.productName
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        for scale in [1, 2, 3] {
            let pixels = 18 * scale
            guard let context = CGContext(
                data: nil,
                width: pixels,
                height: pixels,
                bitsPerComponent: 8,
                bytesPerRow: 0,
                space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { continue }
            context.clear(CGRect(x: 0, y: 0, width: pixels, height: pixels))
            // Map the 32-unit SVG coordinate system (top-left origin) to the
            // bitmap with ~8% padding so the 18 pt glyph stays crisp.
            let padding: CGFloat = 1.0
            let glyph = CGFloat(pixels) - padding * 2
            context.translateBy(x: 0, y: CGFloat(pixels))
            context.scaleBy(x: glyph / 32.0, y: -glyph / 32.0)
            context.translateBy(x: padding / (glyph / 32.0), y: padding / (glyph / 32.0))

            let outline = PawArtwork.outlinePath()
            let toes = PawArtwork.toeSlitPaths()
            let ink = CGColor(gray: 0, alpha: 1)
            if active {
                context.setFillColor(ink)
                context.addPath(outline)
                context.fillPath()
                context.setBlendMode(.clear)
                context.setStrokeColor(ink)
                context.setLineCap(.round)
                context.setLineWidth(2.2)
                for toe in toes {
                    context.addPath(toe)
                    context.strokePath()
                }
                context.setBlendMode(.normal)
            } else {
                context.setStrokeColor(ink)
                context.setLineCap(.round)
                context.setLineJoin(.round)
                context.setLineWidth(2.4)
                context.addPath(outline)
                context.strokePath()
                context.setLineWidth(1.9)
                for toe in toes {
                    context.addPath(toe)
                    context.strokePath()
                }
            }
            guard let cgImage = context.makeImage() else { continue }
            let representation = NSBitmapImageRep(cgImage: cgImage)
            representation.size = pointSize
            image.addRepresentation(representation)
        }
        return image
    }
}
