import CoreGraphics
import Foundation

/// Shared scale rules for the paw cursor artwork: `0.5...1.0` maps to integer
/// logical point sizes `16...32` pt while keeping the original @1x/@2x/@5x/@10x
/// bitmap representations intact.
public enum CursorScale {
    public static let range: ClosedRange<Double> = 0.5...1.0
    public static let defaultScale: Double = 1.0
    public static let basePointLength: Double = 32.0

    public static func clamped(_ value: Double) -> Double {
        guard value.isFinite else { return defaultScale }
        return min(max(value, range.lowerBound), range.upperBound)
    }

    public static func isValid(_ value: Double) -> Bool {
        value.isFinite && range.contains(value)
    }

    public static func scaledPointLength(for scale: Double) -> Int {
        Int((basePointLength * clamped(scale)).rounded())
    }

    public static func scaledSize(for scale: Double) -> CGSize {
        let length = CGFloat(scaledPointLength(for: scale))
        return CGSize(width: length, height: length)
    }

    public static func scaledHotSpot(_ hotSpot: CGPoint, scale: Double) -> CGPoint {
        let factor = CGFloat(clamped(scale))
        let pointLength = scaledPointLength(for: scale)
        let maximum = CGFloat(max(0, pointLength - 1))
        let x = min(max((hotSpot.x * factor).rounded(), 0), maximum)
        let y = min(max((hotSpot.y * factor).rounded(), 0), maximum)
        return CGPoint(x: x, y: y)
    }

    /// Quantizes a slider value to the nearest integer logical point size so
    /// the UI only offers values that map to distinct `16...32` pt sizes.
    public static func quantized(_ scale: Double) -> Double {
        Double(scaledPointLength(for: scale)) / basePointLength
    }
}
