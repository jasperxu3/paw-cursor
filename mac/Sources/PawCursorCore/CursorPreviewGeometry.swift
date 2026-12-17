import CoreGraphics
import Foundation

/// Normalized optical-centering data for a cursor preview bitmap.
///
/// `dx` / `dy` are the content bounding-box centre's offset from the canvas
/// centre, normalized by the canvas width / height (top-left origin, y down).
/// `compensationX` / `compensationY` are the opposite values to translate the
/// rendered bitmap so its visible pixels sit in the optical centre while
/// preserving the artwork's intrinsic scale (e.g. `link` stays smaller than
/// `arrow`).
public struct OpticalCenterOffset: Equatable, Sendable {
    public let dx: Double
    public let dy: Double
    public let contentWidth: Double
    public let contentHeight: Double
    public let foundContent: Bool

    public init(
        dx: Double,
        dy: Double,
        contentWidth: Double,
        contentHeight: Double,
        foundContent: Bool = true
    ) {
        self.dx = dx
        self.dy = dy
        self.contentWidth = contentWidth
        self.contentHeight = contentHeight
        self.foundContent = foundContent
    }

    public var compensationX: Double { -dx }
    public var compensationY: Double { -dy }

    public static let zero = OpticalCenterOffset(
        dx: 0, dy: 0, contentWidth: 0, contentHeight: 0, foundContent: false
    )
}

public enum OpticalCenterScanner {
    /// Scans pixels with `alpha > 8` (0...255) and computes the normalized
    /// bounding-box offset from the canvas centre.
    public static func offset(for image: CGImage) -> OpticalCenterOffset {
        let width = image.width
        let height = image.height
        guard width > 0, height > 0 else { return .zero }
        let bytesPerRow = width * 4
        let byteCount = bytesPerRow * height
        let data = UnsafeMutableRawPointer.allocate(byteCount: byteCount, alignment: 1)
        defer { data.deallocate() }
        memset(data, 0, byteCount)
        guard let context = CGContext(
            data: data,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: bytesPerRow,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else { return .zero }
        // Drawing into a CGBitmapContext writes rows top-to-bottom, matching
        // the top-left coordinate convention used by the UI.
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        let bytes = data.bindMemory(to: UInt8.self, capacity: byteCount)

        var minX = width
        var minY = height
        var maxX = 0
        var maxY = 0
        var found = false
        for y in 0..<height {
            let row = y * bytesPerRow
            for x in 0..<width {
                if bytes[row + x * 4 + 3] > 8 {
                    found = true
                    if x < minX { minX = x }
                    if x + 1 > maxX { maxX = x + 1 }
                    if y < minY { minY = y }
                    if y + 1 > maxY { maxY = y + 1 }
                }
            }
        }
        guard found else { return .zero }
        let cx = (Double(minX) + Double(maxX)) / 2.0
        let cy = (Double(minY) + Double(maxY)) / 2.0
        let dx = (cx - Double(width) / 2.0) / Double(width)
        let dy = (cy - Double(height) / 2.0) / Double(height)
        return OpticalCenterOffset(
            dx: dx,
            dy: dy,
            contentWidth: Double(maxX - minX) / Double(width),
            contentHeight: Double(maxY - minY) / Double(height),
            foundContent: true
        )
    }

    /// Union of several per-frame offsets into one stable optical-centering
    /// offset. Each offset's bounding box is normalized to its canvas, so the
    /// union spans the visible content across every animation frame. Empty
    /// frames are ignored; an all-empty list returns `.zero`.
    public static func unionOffset(_ offsets: [OpticalCenterOffset]) -> OpticalCenterOffset {
        var minX = 1.0
        var minY = 1.0
        var maxX = 0.0
        var maxY = 0.0
        var found = false
        for offset in offsets where offset.foundContent {
            let cx = 0.5 + offset.dx
            let cy = 0.5 + offset.dy
            let halfWidth = offset.contentWidth / 2.0
            let halfHeight = offset.contentHeight / 2.0
            let frameMinX = cx - halfWidth
            let frameMaxX = cx + halfWidth
            let frameMinY = cy - halfHeight
            let frameMaxY = cy + halfHeight
            if !found {
                minX = frameMinX
                maxX = frameMaxX
                minY = frameMinY
                maxY = frameMaxY
                found = true
            } else {
                minX = min(minX, frameMinX)
                maxX = max(maxX, frameMaxX)
                minY = min(minY, frameMinY)
                maxY = max(maxY, frameMaxY)
            }
        }
        guard found else { return .zero }
        let cx = (minX + maxX) / 2.0
        let cy = (minY + maxY) / 2.0
        return OpticalCenterOffset(
            dx: cx - 0.5,
            dy: cy - 0.5,
            contentWidth: maxX - minX,
            contentHeight: maxY - minY,
            foundContent: true
        )
    }

    /// Scans every frame and returns one union-bounding-box offset for the
    /// whole animation, so a first frame showing only a corner tip cannot push
    /// the loop far off-centre.
    public static func offset(for images: [CGImage]) -> OpticalCenterOffset {
        unionOffset(images.map { offset(for: $0) })
    }
}
