import CoreGraphics
import Darwin
import Foundation
import PawCursorCore

// macOS 27 ships the system arrows in a SkyLight resource separate from
// registered overrides. Layout reference:
// https://github.com/zc360/macOS27-Cursors-fix/blob/main/docs/SOURCES.md
// The wait cursor stores its animation frames contiguously after the bitmap
// header; stock restore rebuilds the same vertical sprite sheet the cape uses.
// Other system cursors come from HIServices/Resources/cursors/<name>/ (with
// the macos27 override directory when present). PDF pages are vertical frame
// strips and are rendered at the same 1x/2x/5x/10x scales as theme artwork.
enum StockCursorAsset {
    private static let path = "/System/Library/PrivateFrameworks/SkyLight.framework/Versions/A/Resources/CursorAsset"
    private static let hiservicesCursorsPath = "/System/Library/Frameworks/ApplicationServices.framework/Versions/A/Frameworks/HIServices.framework/Versions/A/Resources/cursors"

    private static let coreGraphicsIDs: [String: Int32] = [
        "com.apple.coregraphics.Arrow": 0,
        "com.apple.coregraphics.ArrowS": 100,
        "com.apple.coregraphics.IBeam": 1,
        "com.apple.coregraphics.IBeamS": 101,
        "com.apple.coregraphics.Wait": 7,
    ]

    private static let resourceDirectories: [String: String] = [
        "com.apple.coregraphics.IBeam": "ibeamhorizontal",
        "com.apple.coregraphics.IBeamS": "ibeamhorizontal",
        "com.apple.coregraphics.IBeamXOR": "ibeamhorizontal",
        "com.apple.coregraphics.Alias": "makealias",
        "com.apple.coregraphics.Copy": "copy",
        "com.apple.coregraphics.Move": "move",
        "com.apple.coregraphics.ArrowCtx": "contextualmenu",
        "com.apple.coregraphics.Wait": "busybutclickable",
        "com.apple.cursor.1": "ibeamhorizontal",
        "com.apple.cursor.2": "makealias",
        "com.apple.cursor.3": "notallowed",
        "com.apple.cursor.4": "busybutclickable",
        "com.apple.cursor.5": "copy",
        "com.apple.cursor.7": "screenshotselection",
        "com.apple.cursor.8": "screenshotselection",
        "com.apple.cursor.9": "screenshotwindow",
        "com.apple.cursor.10": "screenshotwindow",
        "com.apple.cursor.11": "closedhand",
        "com.apple.cursor.12": "openhand",
        "com.apple.cursor.13": "pointinghand",
        "com.apple.cursor.14": "countinguphand",
        "com.apple.cursor.15": "countingdownhand",
        "com.apple.cursor.16": "countingupandownhand",
        "com.apple.cursor.17": "resizeleft",
        "com.apple.cursor.18": "resizeright",
        "com.apple.cursor.19": "resizeleftright",
        "com.apple.cursor.20": "cross",
        "com.apple.cursor.21": "resizeup",
        "com.apple.cursor.22": "resizedown",
        "com.apple.cursor.23": "resizeupdown",
        "com.apple.cursor.24": "contextualmenu",
        "com.apple.cursor.25": "poof",
        "com.apple.cursor.26": "ibeamvertical",
        "com.apple.cursor.27": "resizeeast",
        "com.apple.cursor.28": "resizeeastwest",
        "com.apple.cursor.29": "resizenortheast",
        "com.apple.cursor.30": "resizenortheastsouthwest",
        "com.apple.cursor.31": "resizenorth",
        "com.apple.cursor.32": "resizenorthsouth",
        "com.apple.cursor.33": "resizenorthwest",
        "com.apple.cursor.34": "resizenorthwestsoutheast",
        "com.apple.cursor.35": "resizesoutheast",
        "com.apple.cursor.36": "resizesouth",
        "com.apple.cursor.37": "resizesouthwest",
        "com.apple.cursor.38": "resizewest",
        "com.apple.cursor.39": "move",
        "com.apple.cursor.40": "help",
        "com.apple.cursor.41": "cell",
        "com.apple.cursor.42": "zoomin",
        "com.apple.cursor.43": "zoomout",
    ]

    static func image(named name: String) throws -> CursorImage {
        guard name != CursorSystemMapping.hiddenIdentifier else {
            throw WindowServerError("隐藏光标 Empty 不参与备份和替换")
        }
        let majorVersion = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
        if majorVersion == 27 {
            if let id = coreGraphicsIDs[name] {
                return try image(id: id)
            }
            if name == "com.apple.cursor.0" || name == "com.apple.cursor.6" {
                return try arrow(id: 0)
            }
            if name == "com.apple.cursor.1" {
                return try image(id: 1)
            }
        }
        if let directory = resourceDirectories[name] {
            return try resourceImage(directory: directory)
        }
        throw WindowServerError("没有 \(name) 的系统原图")
    }

    static func resourceImage(directory name: String) throws -> CursorImage {
        let fileManager = FileManager.default
        let base = URL(fileURLWithPath: hiservicesCursorsPath, isDirectory: true)
        let override = base.appendingPathComponent("macos27", isDirectory: true)
            .appendingPathComponent(name, isDirectory: true)
        let directory: URL
        if ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27,
           fileManager.fileExists(atPath: override.appendingPathComponent("cursor.pdf").path) {
            directory = override
        } else {
            directory = base.appendingPathComponent(name, isDirectory: true)
        }
        let pdfURL = directory.appendingPathComponent("cursor.pdf")
        let infoURL = directory.appendingPathComponent("info.plist")
        guard fileManager.fileExists(atPath: pdfURL.path),
              let infoData = try? Data(contentsOf: infoURL),
              let plist = try? PropertyListSerialization.propertyList(
                from: infoData, options: [], format: nil
              ) as? [String: Any],
              let document = CGPDFDocument(pdfURL as CFURL),
              let page = document.page(at: 1) else {
            throw WindowServerError("缺少 \(name) 的 HIServices 原始光标资源")
        }
        let frames = (plist["frames"] as? NSNumber)?.intValue ?? 1
        let delay = (plist["delay"] as? NSNumber)?.doubleValue ?? 0
        guard (1...64).contains(frames),
              let hotX = (plist["hotx"] as? NSNumber)?.doubleValue,
              let hotY = (plist["hoty"] as? NSNumber)?.doubleValue else {
            throw WindowServerError("\(name) 的 HIServices 光标信息无效")
        }
        let box = page.getBoxRect(.mediaBox)
        let frameHeight = box.height / CGFloat(frames)
        guard box.width >= 1, frameHeight >= 1,
              hotX >= 0, hotX < Double(box.width),
              hotY >= 0, hotY < Double(frameHeight) else {
            throw WindowServerError("\(name) 的 HIServices 光标尺寸或热点无效")
        }
        let images: [CGImage] = try [1, 2, 5, 10].map { scale in
            let pixelWidth = max(1, Int((box.width * CGFloat(scale)).rounded()))
            let framePixels = max(1, Int((frameHeight * CGFloat(scale)).rounded()))
            let totalPixels = framePixels * frames
            guard let space = CGColorSpace(name: CGColorSpace.sRGB),
                  let context = CGContext(
                    data: nil, width: pixelWidth, height: totalPixels,
                    bitsPerComponent: 8, bytesPerRow: pixelWidth * 4, space: space,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
                  ) else {
                throw WindowServerError("无法创建 \(name) 的原始光标画布")
            }
            context.clear(CGRect(x: 0, y: 0, width: pixelWidth, height: totalPixels))
            context.interpolationQuality = .high
            context.scaleBy(
                x: CGFloat(pixelWidth) / box.width,
                y: CGFloat(totalPixels) / box.height
            )
            context.drawPDFPage(page)
            guard let image = context.makeImage() else {
                throw WindowServerError("无法渲染 \(name) 的原始光标")
            }
            return image
        }
        return CursorImage(
            size: CGSize(width: box.width, height: frameHeight),
            hotSpot: CGPoint(x: hotX, y: hotY),
            frames: frames,
            duration: frames > 1 ? CGFloat(delay) : 0,
            images: images
        )
    }

    static func arrowReadBackCandidates(id: Int32, arrowS: Int32?) throws -> [CursorImage] {
        let original = try arrow(id: id)
        // On macOS 27 the ordinary Arrow can be read back as ArrowS.
        // Restrict the equivalence to this direction and to system pixels.
        if id == 0, let arrowS, arrowS != id, let currentVariant = try? arrow(id: arrowS) {
            return [original, currentVariant]
        }
        return [original]
    }

    static func arrow(id: Int32) throws -> CursorImage {
        try image(id: id)
    }

    static func image(id: Int32) throws -> CursorImage {
        guard ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27,
              let handle = dlopen(path, RTLD_LOCAL | RTLD_LAZY) else {
            throw WindowServerError("当前系统没有已识别的 SkyLight 原始光标资源")
        }
        defer { dlclose(handle) }

        guard let table = dlsym(handle, "cursors") else {
            throw WindowServerError("SkyLight 原始光标资源没有游标表")
        }
        var tableInfo = Dl_info()
        guard dladdr(table, &tableInfo) != 0, let library = tableInfo.dli_fbase else {
            throw WindowServerError("无法识别 SkyLight 原始光标资源的地址")
        }

        // Table entries hold the system cursor ID and a relocated record pointer.
        for index in 0..<64 {
            let entry = table.advanced(by: index * 16)
            guard let record = entry.load(fromByteOffset: 8, as: UnsafeRawPointer?.self) else { break }
            guard entry.load(as: UInt64.self) == UInt64(id) else { continue }
            return try decode(record, in: library)
        }
        throw WindowServerError("SkyLight 原始光标资源缺少游标 ID \(id)")
    }

    private static func decode(_ record: UnsafeRawPointer, in library: UnsafeMutableRawPointer) throws -> CursorImage {
        guard belongsToResource(record, library: library) else {
            throw WindowServerError("SkyLight 原始光标的记录地址无效")
        }
        let size = CGSize(width: record.load(as: Double.self), height: record.load(fromByteOffset: 8, as: Double.self))
        let hotSpot = CGPoint(x: record.load(fromByteOffset: 16, as: Double.self),
                              y: record.load(fromByteOffset: 24, as: Double.self))
        let frames = record.load(fromByteOffset: 32, as: UInt64.self)
        let duration = record.load(fromByteOffset: 40, as: Float32.self)
        let count = record.load(fromByteOffset: 48, as: UInt64.self)
        guard (1...128).contains(size.width), (1...128).contains(size.height),
              hotSpot.x >= 0, hotSpot.x < size.width, hotSpot.y >= 0, hotSpot.y < size.height,
              (1...128).contains(frames), frames <= 64, (1...8).contains(count) else {
            throw WindowServerError("SkyLight 原始光标的尺寸、热点或表示数量无效")
        }

        let representations = try (0..<Int(count)).map { index in
            try bitmap(record.load(fromByteOffset: 56 + index * 8, as: UnsafeRawPointer?.self),
                       in: library, frames: Int(frames))
        }
        return CursorImage(
            size: size, hotSpot: hotSpot, frames: Int(frames),
            duration: frames > 1 ? CGFloat(duration) : 0, images: representations
        )
    }

    private static func bitmap(_ pointer: UnsafeRawPointer?, in library: UnsafeMutableRawPointer, frames: Int) throws -> CGImage {
        guard let pointer, belongsToResource(pointer, library: library) else {
            throw WindowServerError("SkyLight 原始光标的位图地址无效")
        }
        let width = pointer.load(as: UInt64.self)
        let height = pointer.load(fromByteOffset: 8, as: UInt64.self)
        guard (1...1024).contains(width), (1...1024).contains(height),
              height * UInt64(frames) <= 1024 * 24,
              let space = CGColorSpace(name: CGColorSpace.sRGB) else {
            throw WindowServerError("SkyLight 原始光标的位图尺寸无效")
        }

        let rowBytes = Int(width) * 4
        let pixels = Data(bytes: pointer.advanced(by: 32), count: rowBytes * Int(height) * frames)
        let format = CGBitmapInfo.byteOrder32Little.union(
            CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedFirst.rawValue)
        )
        guard let provider = CGDataProvider(data: pixels as CFData),
              let image = CGImage(
                width: Int(width), height: Int(height) * frames, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: rowBytes, space: space, bitmapInfo: format,
                provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent
              ) else {
            throw WindowServerError("无法读取 SkyLight 原始光标的位图")
        }
        return image
    }

    private static func belongsToResource(_ address: UnsafeRawPointer, library: UnsafeMutableRawPointer) -> Bool {
        var info = Dl_info()
        return dladdr(address, &info) != 0 && info.dli_fbase == library
    }
}
