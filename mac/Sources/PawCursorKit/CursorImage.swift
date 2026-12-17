import AppKit
import CryptoKit
import ImageIO
import PawCursorCore
import UniformTypeIdentifiers

struct CursorImage {
    let size: CGSize
    let hotSpot: CGPoint
    let frames: Int
    let duration: CGFloat
    let images: [CGImage]

    struct Signature: Codable, Equatable {
        let size: CGSize
        let hotSpot: CGPoint
        let frames: Int
        let representations: [Data]

        func matches(_ readBack: Signature) -> Bool {
            abs(size.width - readBack.size.width) <= 1e-3 &&
                abs(size.height - readBack.size.height) <= 1e-3 &&
                abs(hotSpot.x - readBack.hotSpot.x) <= 1e-3 &&
                abs(hotSpot.y - readBack.hotSpot.y) <= 1e-3 &&
                frames == readBack.frames &&
                !readBack.representations.isEmpty &&
                readBack.representations.allSatisfy(representations.contains)
        }
    }

    private static func canonicalPixels(_ image: CGImage) throws -> Data {
        let width = image.width
        let height = image.height
        guard width <= 1024, height <= 1024 * 24,
              let space = CGColorSpace(name: CGColorSpace.sRGB),
              let bitmap = CGContext(
                data: nil, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: width * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
              ), let bytes = bitmap.data else {
            throw WindowServerError("无法比较光标的像素")
        }
        bitmap.setBlendMode(.copy)
        bitmap.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return Data(bytes: bytes, count: width * height * 4)
    }

    func signature() throws -> Signature {
        try Signature(size: size, hotSpot: hotSpot, frames: frames, representations: images.map { image in
            var hash = SHA256()
            for dimension in [UInt32(image.width), UInt32(image.height)] {
                var littleEndian = dimension.littleEndian
                withUnsafeBytes(of: &littleEndian) { hash.update(bufferPointer: $0) }
            }
            hash.update(data: try Self.canonicalPixels(image))
            return Data(hash.finalize())
        })
    }

    private func diagnosticDescription() throws -> String {
        let hashes = try signature().representations
        let representations = zip(images, hashes).map { image, hash in
            let prefix = hash.prefix(6).map { String(format: "%02x", $0) }.joined()
            return "\(image.width)×\(image.height):\(prefix)"
        }.joined(separator: "、")
        return "\(size.width)×\(size.height) pt，热点 (\(hotSpot.x), \(hotSpot.y))，\(frames) 帧；\(representations)"
    }

    func diagnosticLines(comparedTo stock: CursorImage) throws -> [String] {
        var lines = [
            "  WindowServer 读回：\(try diagnosticDescription())",
            "  系统资源原图：\(try stock.diagnosticDescription())"
        ]
        for image in images {
            guard let reference = stock.images.first(where: {
                $0.width == image.width && $0.height == image.height
            }) else { continue }
            let readBack = try Self.canonicalPixels(image)
            let original = try Self.canonicalPixels(reference)
            var changed = 0
            var alphaChanged = 0
            var maxDelta = 0
            for offset in stride(from: 0, to: readBack.count, by: 4) {
                let delta = (0..<4).map { abs(Int(readBack[offset + $0]) - Int(original[offset + $0])) }.max() ?? 0
                if delta != 0 { changed += 1 }
                if readBack[offset + 3] != original[offset + 3] { alphaChanged += 1 }
                maxDelta = max(maxDelta, delta)
            }
            lines.append("  \(image.width)×\(image.height)：不同像素 \(changed)/\(image.width * image.height)，Alpha 不同 \(alphaChanged)，最大通道差 \(maxDelta)")
        }
        return lines
    }

    struct Backup: Codable {
        let size: CGSize
        let hotSpot: CGPoint
        let frames: Int
        let duration: CGFloat
        let pngs: [Data]

        init(_ appearance: CursorImage) throws {
            size = appearance.size
            hotSpot = appearance.hotSpot
            frames = appearance.frames
            duration = appearance.duration
            pngs = try appearance.images.map { image in
                let data = NSMutableData()
                guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else {
                    throw WindowServerError("无法为原光标创建 PNG 备份")
                }
                CGImageDestinationAddImage(destination, image, nil)
                guard CGImageDestinationFinalize(destination) else {
                    throw WindowServerError("无法写入原光标 PNG 备份")
                }
                return data as Data
            }
        }

        func appearance() throws -> CursorImage {
            guard !pngs.isEmpty else { throw WindowServerError("光标备份没有任何图像") }
            let images = try pngs.map { data in
                guard let source = CGImageSourceCreateWithData(data as CFData, nil),
                      let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
                    throw WindowServerError("光标备份中的 PNG 无法读取")
                }
                return image
            }
            return CursorImage(size: size, hotSpot: hotSpot, frames: frames, duration: duration, images: images)
        }
    }

    @MainActor
    init(stock cursor: NSCursor) throws {
        let image = cursor.image
        let size = image.size
        let hotSpot = cursor.hotSpot
        guard size.width > 0, size.height > 0,
              hotSpot.x >= 0, hotSpot.x < size.width,
              hotSpot.y >= 0, hotSpot.y < size.height else {
            throw WindowServerError("AppKit 未提供可用的原光标尺寸和热点")
        }
        var representations = image.representations.compactMap { ($0 as? NSBitmapImageRep)?.cgImage }
        if representations.isEmpty {
            var bounds = CGRect(origin: .zero, size: size)
            if let representation = image.cgImage(forProposedRect: &bounds, context: nil, hints: nil) {
                representations.append(representation)
            }
        }
        guard !representations.isEmpty else { throw WindowServerError("AppKit 未提供可用的原光标图像") }
        self.init(size: size, hotSpot: hotSpot, frames: 1, duration: 0, images: representations)
    }

    init(size: CGSize, hotSpot: CGPoint, frames: Int, duration: CGFloat, images: [CGImage]) {
        self.size = size
        self.hotSpot = hotSpot
        self.frames = frames
        self.duration = duration
        self.images = images
    }

    /// Evenly spaced source frame indices from `oldFrames` down to
    /// `targetFrames`, always keeping the first and last frame.
    static func evenlySelectedFrameIndices(oldFrames: Int, targetFrames: Int) -> [Int] {
        guard oldFrames > 0, targetFrames > 0 else { return [] }
        guard targetFrames > 1 else { return [0] }
        guard oldFrames > 1 else { return Array(repeating: 0, count: targetFrames) }
        return (0..<targetFrames).map { index in
            Int((Double(index) * Double(oldFrames - 1) / Double(targetFrames - 1)).rounded())
        }
    }

    /// macOS rejects animated cursors with more than 24 frames. System
    /// backups captured on newer macOS versions (for example the 30-frame
    /// `com.apple.coregraphics.Wait` on macOS 27) must be evenly resampled to
    /// a registrable strip: pick evenly spaced frames from every scale's
    /// vertical strip at original pixel resolution (no resampling blur) and
    /// stretch the per-frame duration proportionally so the full loop keeps
    /// the same total duration and speed.
    func adaptedForRegistration(maxFrames: Int) throws -> CursorImage {
        guard frames > maxFrames else { return self }
        let targetFrames = maxFrames
        guard targetFrames > 0, frames > 0, !images.isEmpty else {
            throw WindowServerError("光标备份无法抽帧到 \(targetFrames) 帧")
        }
        let indices = Self.evenlySelectedFrameIndices(oldFrames: frames, targetFrames: targetFrames)
        let adaptedImages: [CGImage] = try images.map { image in
            guard image.height % frames == 0 else {
                throw WindowServerError("光标备份图条高度 \(image.height) 不能被 \(frames) 帧整除")
            }
            let frameHeight = image.height / frames
            let stripHeight = frameHeight * targetFrames
            guard image.width <= 1024, stripHeight <= 1024 * 24,
                  let space = CGColorSpace(name: CGColorSpace.sRGB),
                  let strip = CGContext(
                      data: nil, width: image.width, height: stripHeight,
                      bitsPerComponent: 8, bytesPerRow: 0, space: space,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
                  ) else {
                throw WindowServerError("无法抽帧重拼光标备份图条")
            }
            strip.setBlendMode(.copy)
            for (outputIndex, sourceIndex) in indices.enumerated() {
                let rect = CGRect(
                    x: 0, y: sourceIndex * frameHeight,
                    width: image.width, height: frameHeight
                )
                guard let frame = image.cropping(to: rect) else {
                    throw WindowServerError("无法裁切光标备份第 \(sourceIndex + 1) 帧")
                }
                strip.draw(
                    frame,
                    in: CGRect(
                        x: 0, y: stripHeight - (outputIndex + 1) * frameHeight,
                        width: image.width, height: frameHeight
                    )
                )
            }
            guard let adapted = strip.makeImage() else {
                throw WindowServerError("无法生成抽帧后的光标备份图条")
            }
            return adapted
        }
        let adaptedDuration = duration * CGFloat(frames) / CGFloat(targetFrames)
        return CursorImage(
            size: size,
            hotSpot: hotSpot,
            frames: targetFrames,
            duration: adaptedDuration,
            images: adaptedImages
        )
    }
}
