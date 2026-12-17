import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

public enum CursorKind: String, CaseIterable, Sendable {
    case arrow, link, text, wait, crosshair
    case grabOpen = "grab-open"
    case grabClosed = "grab-closed"
    case resizeEW = "resize-ew"
    case resizeNS = "resize-ns"
    case resizeNWSE = "resize-nwse"
    case resizeNESW = "resize-nesw"
    case notAllowed = "not-allowed"
    case copy
    case makeAlias = "make-alias"
    case contextMenu = "context-menu"
    case help
    case zoomIn = "zoom-in"
    case zoomOut = "zoom-out"
    case textVertical = "text-vertical"
    case screenshotSelection = "screenshot-selection"
    case screenshotWindow = "screenshot-window"
    case poof

    public static let baseKinds: [CursorKind] = [
        .arrow, .link, .text, .wait, .crosshair,
        .grabOpen, .grabClosed, .resizeEW, .resizeNS,
        .resizeNWSE, .resizeNESW, .notAllowed
    ]

    public static let supplementalKinds: [CursorKind] = [
        .copy, .makeAlias, .contextMenu, .help, .zoomIn, .zoomOut,
        .textVertical, .screenshotSelection, .screenshotWindow, .poof
    ]

    /// Supplemental states fall back to the semantic base state when a theme
    /// does not provide dedicated artwork for them.
    public var fallback: CursorKind? {
        switch self {
        case .copy, .makeAlias, .contextMenu, .help, .zoomIn, .zoomOut,
             .screenshotWindow, .poof:
            return .arrow
        case .textVertical:
            return .text
        case .screenshotSelection:
            return .crosshair
        default:
            return nil
        }
    }

    public var isSupplemental: Bool { fallback != nil }
}

public struct CursorArtwork {
    public let kind: CursorKind
    public let hotSpot: CGPoint
    public let frameCount: Int
    public let frameDuration: Double
    /// One vertically stacked frame strip per available scale, in ascending
    /// scale order (`@1x`, `@2x`, `@5x`, `@10x`).
    public let representations: [CGImage]
}

public struct CursorTheme {
    public static let pointSize = CGSize(width: 32, height: 32)
    private static let scales = [1, 2, 5, 10]
    /// macOS rejects animated cursors with more than 24 frames.
    public static let maxFrameCount = 24
    /// Tallest stacked frame strip, in px, that the WindowServer layer reads back.
    static let maxStripHeight = 1024 * 24

    public let name: String
    public let cursors: [CursorArtwork]

    public func artwork(for kind: CursorKind) -> CursorArtwork? {
        if let own = cursors.first(where: { $0.kind == kind }) {
            return own
        }
        guard let fallback = kind.fallback else { return nil }
        return cursors.first(where: { $0.kind == fallback })
    }

    private struct Manifest: Decodable {
        let name: String
        let cursors: [String: CursorSettings]
    }

    private struct CursorSettings: Decodable {
        struct HotSpot: Decodable {
            let x: Int
            let y: Int
        }

        let hotSpot: HotSpot
        let frameCount: Int
        let frameDuration: Double
    }

    /// Loads and validates a theme. Every existing scale of every cursor is
    /// decoded and size-checked (including `@10x`), which is what
    /// `paw-cursor validate` and full checks rely on.
    public init(directory: URL) throws {
        let manifestURL = directory.appendingPathComponent("paw.json")
        let manifest: Manifest
        do {
            manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: manifestURL))
        } catch {
            throw ThemeError("无法读取 paw.json：\(error)")
        }
        guard !manifest.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw ThemeError("paw.json 的 name 不能为空")
        }
        guard !manifest.cursors.isEmpty else {
            throw ThemeError("paw.json 的 cursors 至少要包含一种光标")
        }

        let files = try FileManager.default.contentsOfDirectory(atPath: directory.path)
        name = manifest.name
        cursors = try manifest.cursors.keys.sorted().compactMap { key -> CursorArtwork? in
            guard let kind = CursorKind(rawValue: key), let settings = manifest.cursors[key] else {
                throw ThemeError("未知光标状态：\(key)")
            }
            guard (0..<32).contains(settings.hotSpot.x), (0..<32).contains(settings.hotSpot.y) else {
                throw ThemeError("\(key) 的热点坐标必须在 0～31 之间")
            }
            guard (1...Self.maxFrameCount).contains(settings.frameCount) else {
                throw ThemeError("\(key) 的帧数必须在 1～\(Self.maxFrameCount) 之间")
            }
            guard settings.frameDuration.isFinite, settings.frameDuration >= 0,
                  settings.frameCount == 1 || settings.frameDuration > 0 else {
                throw ThemeError("\(key) 的帧时长必须以秒为单位，动画帧时长必须大于零")
            }

            let scalePaths: [(scale: Int, paths: [String])] = try Self.scales.compactMap { scale in
                guard let paths = try Self.framePaths(
                    for: kind, settings: settings, scale: scale, files: files
                ) else { return nil }
                return (scale, paths)
            }
            guard !scalePaths.isEmpty else {
                let example = settings.frameCount == 1 ? "\(key)@1x.png" : "\(key)-01@2x.png"
                throw ThemeError("\(key) 缺少 PNG，例如 \(example)")
            }
            let representations: [CGImage] = try scalePaths.map { scale, paths in
                try autoreleasepool {
                    try Self.loadRepresentation(
                        kind: kind, pixels: 32 * scale, paths: paths, directory: directory
                    )
                }
            }
            return CursorArtwork(
                kind: kind,
                hotSpot: CGPoint(x: settings.hotSpot.x, y: settings.hotSpot.y),
                frameCount: settings.frameCount,
                frameDuration: settings.frameDuration,
                representations: representations
            )
        }
    }

    /// Validates one scale's file layout without decoding any pixels, returning
    /// the ordered frame paths when that scale exists for the artwork.
    private static func framePaths(
        for kind: CursorKind,
        settings: CursorSettings,
        scale: Int,
        files: [String]
    ) throws -> [String]? {
        let name = kind.rawValue
        let suffix = "@\(scale)x.png"
        let still = name + suffix
        let framePrefix = name + "-"
        let numbered = files.filter { file in
            guard file.hasPrefix(framePrefix), file.hasSuffix(suffix) else { return false }
            let index = file.dropFirst(framePrefix.count).dropLast(suffix.count)
            return !index.isEmpty && index.allSatisfy(\.isNumber)
        }
        let paths: [String]
        if settings.frameCount == 1 {
            guard numbered.isEmpty else {
                throw ThemeError("\(name) 声明为单帧，请使用 \(still)")
            }
            guard files.contains(still) else { return nil }
            paths = [still]
        } else {
            guard !files.contains(still) else {
                throw ThemeError("\(name) 声明为动画，请使用编号 PNG")
            }
            guard !numbered.isEmpty else { return nil }
            paths = (1...settings.frameCount).map { framePrefix + String(format: "%02d", $0) + suffix }
            if let missing = paths.first(where: { !numbered.contains($0) }) {
                throw ThemeError("\(name) 的帧数与 paw.json 不符，缺少 \(missing)")
            }
            if let extra = numbered.sorted().first(where: { !paths.contains($0) }) {
                throw ThemeError("\(name) 的帧数与 paw.json 不符，多出 \(extra)")
            }
        }
        return paths
    }

    private static func loadRepresentation(
        kind: CursorKind,
        pixels: Int,
        paths: [String],
        directory: URL
    ) throws -> CGImage {
        let name = kind.rawValue
        let height = pixels * paths.count
        guard height <= Self.maxStripHeight else {
            throw ThemeError(
                "\(name) 的图条高度 \(height) 超过 \(Self.maxStripHeight) px"
            )
        }
        let images = try paths.map { path in
            try loadPNG(directory.appendingPathComponent(path), pixels: pixels)
        }
        if images.count == 1 {
            return images[0]
        }
        let stripHeight = pixels * images.count
        guard let strip = CGContext(
            data: nil, width: pixels, height: stripHeight, bitsPerComponent: 8,
            bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            throw ThemeError("无法合成 \(name) 的动画帧")
        }
        strip.setBlendMode(.copy)
        for (index, image) in images.enumerated() {
            strip.draw(
                image,
                in: CGRect(
                    x: 0, y: stripHeight - (index + 1) * pixels,
                    width: pixels, height: pixels
                )
            )
        }
        guard let image = strip.makeImage() else {
            throw ThemeError("无法生成 \(name) 的动画图")
        }
        return image
    }

    private static func loadPNG(_ url: URL, pixels: Int) throws -> CGImage {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
              CGImageSourceGetType(source) as String? == UTType.png.identifier,
              CGImageSourceGetCount(source) == 1,
              let image = CGImageSourceCreateImageAtIndex(
                source, 0, [kCGImageSourceShouldCache: false] as CFDictionary
              ) else {
            throw ThemeError("无法读取单帧 PNG：\(url.lastPathComponent)")
        }
        guard image.width == pixels, image.height == pixels else {
            throw ThemeError("\(url.lastPathComponent) 必须是 \(pixels)×\(pixels) px")
        }
        return image
    }
}

public struct ThemeError: LocalizedError {
    public let errorDescription: String?
    init(_ message: String) { errorDescription = message }
}
