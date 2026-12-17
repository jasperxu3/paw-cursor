import CoreGraphics
import Foundation
import ImageIO
import PawCursorCore
import UniformTypeIdentifiers

private func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

private func renderIcon(pixels: Int, pawOnly: Bool = false) throws -> CGImage {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    guard let context = CGContext(
        data: nil,
        width: pixels,
        height: pixels,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ) else {
        throw NSError(domain: "PawCursorIconGen", code: 1, userInfo: [NSLocalizedDescriptionKey: "无法创建绘图上下文"])
    }
    let scale = CGFloat(pixels) / PawArtwork.logoSize.width
    // Flip into a top-left origin coordinate space matching the SVG paths.
    context.translateBy(x: 0, y: CGFloat(pixels))
    context.scaleBy(x: scale, y: -scale)
    context.clear(CGRect(x: 0, y: 0, width: 64, height: 64))

    // Flat pure white squircle (no outer drop shadow or hairline border).
    // pawOnly: transparent canvas for the .icon layer; the system supplies the white fill and mask.
    if !pawOnly {
        let squircle = PawArtwork.logoBackgroundPath()
        context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
        context.addPath(squircle)
        context.fillPath()
    }

    // Flat coloured orange paw, reduced by 20% relative to the full canvas.
    let pawRect = CGRect(x: 64 * 0.10, y: 64 * 0.10, width: 64 * 0.80, height: 64 * 0.80)
    let pawTransform = PawArtwork.pawTransform(in: pawRect)

    // Soft shadow silhouette under the paw.
    context.saveGState()
    context.translateBy(x: 0, y: 1.1)
    context.concatenate(pawTransform)
    context.setShadow(
        offset: .zero,
        blur: 1.4,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.20)
    )
    context.setFillColor(CGColor(red: 0, green: 0, blue: 0, alpha: 0.16))
    context.addPath(PawArtwork.outlinePath())
    context.fillPath()
    context.restoreGState()

    context.saveGState()
    context.concatenate(pawTransform)
    let outline = PawArtwork.outlinePath()
    context.saveGState()
    context.addPath(outline)
    context.clip()
    context.setFillColor(CGColor(red: 254.0 / 255.0, green: 168.0 / 255.0, blue: 70.0 / 255.0, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: 32, height: 32))
    context.setFillColor(CGColor(red: 234.0 / 255.0, green: 117.0 / 255.0, blue: 25.0 / 255.0, alpha: 1))
    for stripe in PawArtwork.tabbyFillPaths() {
        context.addPath(stripe)
        context.fillPath()
    }
    context.setFillColor(CGColor(red: 253.0 / 255.0, green: 231.0 / 255.0, blue: 211.0 / 255.0, alpha: 1))
    context.addPath(PawArtwork.creamFillPath())
    context.fillPath()
    context.restoreGState()

    let brown = CGColor(red: 97.0 / 255.0, green: 46.0 / 255.0, blue: 10.0 / 255.0, alpha: 1)
    context.setStrokeColor(brown)
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.setLineWidth(1.2)
    context.addPath(outline)
    context.strokePath()
    context.setLineWidth(1.05)
    for crease in PawArtwork.creasePaths() {
        context.addPath(crease)
        context.strokePath()
    }
    context.restoreGState()

    guard let image = context.makeImage() else {
        throw NSError(domain: "PawCursorIconGen", code: 2, userInfo: [NSLocalizedDescriptionKey: "无法生成图标位图"])
    }
    return image
}

let arguments = CommandLine.arguments
guard arguments.count == 2 || arguments.count == 3 else {
    fail("用法：paw-cursor-icon <AppIcon.iconset 目录> [paw-layer.png]")
}
let iconsetURL = URL(fileURLWithPath: arguments[1], isDirectory: true)
do {
    if arguments.count == 3 {
        let layerURL = URL(fileURLWithPath: arguments[2])
        try FileManager.default.createDirectory(
            at: layerURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        let layer = try renderIcon(pixels: 1024, pawOnly: true)
        guard let dest = CGImageDestinationCreateWithURL(layerURL as CFURL, UTType.png.identifier as CFString, 1, nil) else {
            fail("无法写入猫爪图层")
        }
        CGImageDestinationAddImage(dest, layer, nil)
        guard CGImageDestinationFinalize(dest) else { fail("无法写入猫爪图层") }
    }
    try FileManager.default.createDirectory(at: iconsetURL, withIntermediateDirectories: true)
    let specs: [(String, Int)] = [
        ("icon_16x16.png", 16),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024)
    ]
    for (name, pixels) in specs {
        let image = try renderIcon(pixels: pixels)
        let url = iconsetURL.appendingPathComponent(name)
        guard let destination = CGImageDestinationCreateWithURL(
            url as CFURL, UTType.png.identifier as CFString, 1, nil
        ) else {
            fail("无法写入 \(name)")
        }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else {
            fail("无法写入 \(name)")
        }
    }
} catch {
    fail("生成图标失败：\(error.localizedDescription)")
}
