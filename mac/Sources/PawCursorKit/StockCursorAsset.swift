import CoreGraphics
import Darwin
import Foundation

// macOS 27 ships the system arrows in a SkyLight resource separate from
// registered overrides. Layout reference:
// https://github.com/zc360/macOS27-Cursors-fix/blob/main/docs/SOURCES.md
// The wait cursor stores its animation frames contiguously after the bitmap
// header; stock restore rebuilds the same vertical sprite sheet the cape uses.
enum StockCursorAsset {
    private static let path = "/System/Library/PrivateFrameworks/SkyLight.framework/Versions/A/Resources/CursorAsset"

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
