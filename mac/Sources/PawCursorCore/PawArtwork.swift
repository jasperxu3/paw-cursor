import CoreGraphics
import Foundation

/// Brand constants shared by the app, tests and the icon generator.
public enum Brand {
    public static let productName = "Paw Cursor"
    public static let author = "by Meowhile"
    public static let feedbackEmail = "jasperxu3@gmail.com"
    public static let feedbackSubject = "Paw Cursor Feedback"
    public static let version = "1.4.0"
    public static let versionDisplay = "v\(version)"
    public static let githubRepository = "jasperxu3/paw-cursor"
    public static let releasesAPIURL = URL(string: "https://api.github.com/repos/jasperxu3/paw-cursor/releases")!
    public static let releasesPageURL = URL(string: "https://github.com/jasperxu3/paw-cursor/releases")!
    public static let mailtoURL = URL(string: "mailto:jasperxu3@gmail.com?subject=Paw%20Cursor%20Feedback")!
}

/// Vector geometry for the orange paw artwork and the pure-white app logo.
/// Coordinates follow the source SVGs: 32 × 32 for the paw, 64 × 64 for the
/// squircle, with the origin at the top-left (y grows downward).
public enum PawArtwork {
    public static let pawSize = CGSize(width: 32, height: 32)
    public static let logoSize = CGSize(width: 64, height: 64)
    /// Visual centre of the paw artwork including its outline; matches the
    /// prototype's optical centring transform.
    public static let pawVisualCenter = CGPoint(x: 16.45, y: 16.1)

    public static func outlinePath() -> CGPath {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: 7.55, y: 18.85))
        p.addCurve(to: CGPoint(x: 2.25, y: 13.30), control1: CGPoint(x: 4.50, y: 18.10), control2: CGPoint(x: 2.15, y: 15.90))
        p.addCurve(to: CGPoint(x: 5.05, y: 9.30), control1: CGPoint(x: 2.35, y: 10.60), control2: CGPoint(x: 4.00, y: 9.50))
        p.addCurve(to: CGPoint(x: 9.35, y: 3.90), control1: CGPoint(x: 4.75, y: 6.80), control2: CGPoint(x: 6.50, y: 4.00))
        p.addCurve(to: CGPoint(x: 11.65, y: 4.20), control1: CGPoint(x: 10.45, y: 3.88), control2: CGPoint(x: 11.15, y: 4.00))
        p.addCurve(to: CGPoint(x: 15.95, y: 1.70), control1: CGPoint(x: 12.60, y: 2.30), control2: CGPoint(x: 14.35, y: 1.65))
        p.addCurve(to: CGPoint(x: 19.95, y: 4.70), control1: CGPoint(x: 17.95, y: 1.75), control2: CGPoint(x: 19.45, y: 3.05))
        p.addCurve(to: CGPoint(x: 25.30, y: 8.40), control1: CGPoint(x: 21.85, y: 4.55), control2: CGPoint(x: 24.55, y: 5.65))
        p.addCurve(to: CGPoint(x: 25.20, y: 12.35), control1: CGPoint(x: 25.70, y: 9.95), control2: CGPoint(x: 25.35, y: 11.40))
        p.addCurve(to: CGPoint(x: 28.70, y: 19.25), control1: CGPoint(x: 25.15, y: 14.25), control2: CGPoint(x: 27.00, y: 16.75))
        p.addCurve(to: CGPoint(x: 28.45, y: 27.35), control1: CGPoint(x: 30.55, y: 21.95), control2: CGPoint(x: 30.65, y: 24.95))
        p.addCurve(to: CGPoint(x: 16.50, y: 29.05), control1: CGPoint(x: 25.95, y: 30.05), control2: CGPoint(x: 20.55, y: 30.55))
        p.addCurve(to: CGPoint(x: 7.95, y: 19.65), control1: CGPoint(x: 13.15, y: 27.80), control2: CGPoint(x: 10.15, y: 24.10))
        p.addCurve(to: CGPoint(x: 7.55, y: 18.85), control1: CGPoint(x: 7.75, y: 19.25), control2: CGPoint(x: 7.65, y: 19.00))
        p.closeSubpath()
        return p
    }

    /// Three toe slits from section 2.1 of the UI spec (used for negative
    /// space cut-outs in the status bar icon and as outline details).
    public static func toeSlitPaths() -> [CGPath] {
        [
            curve(from: CGPoint(x: 4.6, y: 9.2), to: CGPoint(x: 9.5, y: 11.9),
                  control1: CGPoint(x: 6.6, y: 9.5), control2: CGPoint(x: 8.2, y: 10.4)),
            curve(from: CGPoint(x: 11.4, y: 3.8), to: CGPoint(x: 15.3, y: 8.9),
                  control1: CGPoint(x: 13.1, y: 4.8), control2: CGPoint(x: 14.4, y: 6.5)),
            curve(from: CGPoint(x: 19.9, y: 4.3), to: CGPoint(x: 20.4, y: 8.4),
                  control1: CGPoint(x: 20.3, y: 5.5), control2: CGPoint(x: 20.5, y: 6.9))
        ]
    }

    /// Crease strokes in the coloured artwork (from `art/orange/arrow.svg`).
    public static func creasePaths() -> [CGPath] {
        [
            curve(from: CGPoint(x: 5.05, y: 9.30), to: CGPoint(x: 8.95, y: 11.30),
                  control1: CGPoint(x: 6.60, y: 9.45), control2: CGPoint(x: 7.95, y: 10.15)),
            curve(from: CGPoint(x: 11.65, y: 4.20), to: CGPoint(x: 14.80, y: 8.15),
                  control1: CGPoint(x: 13.05, y: 4.90), control2: CGPoint(x: 14.10, y: 6.35)),
            curve(from: CGPoint(x: 19.95, y: 4.70), to: CGPoint(x: 20.30, y: 7.25),
                  control1: CGPoint(x: 20.25, y: 5.50), control2: CGPoint(x: 20.35, y: 6.40))
        ]
    }

    /// Cream highlight shape from `art/orange/arrow.svg`.
    public static func creamFillPath() -> CGPath {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: 0, y: 0))
        p.addLine(to: CGPoint(x: 32, y: 0))
        p.addLine(to: CGPoint(x: 32, y: 11.80))
        p.addCurve(to: CGPoint(x: 20.00, y: 13.80), control1: CGPoint(x: 26.50, y: 11.35), control2: CGPoint(x: 23.50, y: 12.75))
        p.addCurve(to: CGPoint(x: 10.30, y: 19.15), control1: CGPoint(x: 16.50, y: 14.85), control2: CGPoint(x: 13.80, y: 18.70))
        p.addCurve(to: CGPoint(x: 6.50, y: 18.50), control1: CGPoint(x: 8.80, y: 19.35), control2: CGPoint(x: 7.50, y: 18.90))
        p.addLine(to: CGPoint(x: 0, y: 18.50))
        p.closeSubpath()
        return p
    }

    /// Tabby stripe shapes from `art/orange/arrow.svg`.
    public static func tabbyFillPaths() -> [CGPath] {
        let first = CGMutablePath()
        first.move(to: CGPoint(x: 27.50, y: 13.60))
        first.addCurve(to: CGPoint(x: 18.10, y: 19.10), control1: CGPoint(x: 24.30, y: 15.10), control2: CGPoint(x: 20.60, y: 17.20))
        first.addCurve(to: CGPoint(x: 18.85, y: 20.90), control1: CGPoint(x: 17.10, y: 19.85), control2: CGPoint(x: 17.35, y: 21.00))
        first.addCurve(to: CGPoint(x: 30.50, y: 16.70), control1: CGPoint(x: 21.40, y: 20.70), control2: CGPoint(x: 26.20, y: 18.50))
        first.addLine(to: CGPoint(x: 30.50, y: 13.20))
        first.closeSubpath()

        let second = CGMutablePath()
        second.move(to: CGPoint(x: 31.20, y: 19.30))
        second.addCurve(to: CGPoint(x: 20.15, y: 24.70), control1: CGPoint(x: 27.50, y: 20.75), control2: CGPoint(x: 23.40, y: 22.90))
        second.addCurve(to: CGPoint(x: 20.95, y: 26.35), control1: CGPoint(x: 19.15, y: 25.25), control2: CGPoint(x: 19.40, y: 26.45))
        second.addCurve(to: CGPoint(x: 31.20, y: 22.80), control1: CGPoint(x: 23.70, y: 26.15), control2: CGPoint(x: 28.10, y: 24.40))
        second.closeSubpath()
        return [first, second]
    }

    /// Squircle outline of the pure-white logo in its 64 × 64 coordinate space.
    public static func logoBackgroundPath() -> CGPath {
        let p = CGMutablePath()
        p.move(to: CGPoint(x: 32, y: 3))
        p.addCurve(to: CGPoint(x: 9.2, y: 8.1), control1: CGPoint(x: 20.5, y: 3), control2: CGPoint(x: 13.4, y: 3.7))
        p.addCurve(to: CGPoint(x: 3, y: 32), control1: CGPoint(x: 4.7, y: 12.7), control2: CGPoint(x: 3, y: 19.8))
        p.addCurve(to: CGPoint(x: 9.2, y: 55.9), control1: CGPoint(x: 3, y: 44.2), control2: CGPoint(x: 4.7, y: 51.3))
        p.addCurve(to: CGPoint(x: 32, y: 61), control1: CGPoint(x: 13.4, y: 60.3), control2: CGPoint(x: 20.5, y: 61))
        p.addCurve(to: CGPoint(x: 54.8, y: 55.9), control1: CGPoint(x: 43.5, y: 61), control2: CGPoint(x: 50.6, y: 60.3))
        p.addCurve(to: CGPoint(x: 61, y: 32), control1: CGPoint(x: 59.3, y: 51.3), control2: CGPoint(x: 61, y: 44.2))
        p.addCurve(to: CGPoint(x: 54.8, y: 8.1), control1: CGPoint(x: 61, y: 19.8), control2: CGPoint(x: 59.3, y: 12.7))
        p.addCurve(to: CGPoint(x: 32, y: 3), control1: CGPoint(x: 50.6, y: 3.7), control2: CGPoint(x: 43.5, y: 3))
        p.closeSubpath()
        return p
    }

    /// Maps a path authored in `source` coordinates into the destination
    /// rectangle (non-uniform scaling would distort, callers pass a square).
    public static func transformed(_ path: CGPath, source: CGSize, to rect: CGRect) -> CGPath {
        let sx = rect.width / source.width
        let sy = rect.height / source.height
        var transform = CGAffineTransform(translationX: rect.minX, y: rect.minY)
            .scaledBy(x: sx, y: sy)
        return path.copy(using: &transform) ?? path
    }

    /// Paw transform that preserves the artwork's 32-unit proportions and
    /// centres its visual bounds inside the given square.
    public static func pawTransform(in rect: CGRect) -> CGAffineTransform {
        let scale = min(rect.width, rect.height) / pawSize.width
        let centerX = rect.midX - pawVisualCenter.x * scale
        let centerY = rect.midY - pawVisualCenter.y * scale
        return CGAffineTransform(translationX: centerX, y: centerY).scaledBy(x: scale, y: scale)
    }

    private static func curve(from start: CGPoint, to end: CGPoint, control1: CGPoint, control2: CGPoint) -> CGPath {
        let p = CGMutablePath()
        p.move(to: start)
        p.addCurve(to: end, control1: control1, control2: control2)
        return p
    }
}
