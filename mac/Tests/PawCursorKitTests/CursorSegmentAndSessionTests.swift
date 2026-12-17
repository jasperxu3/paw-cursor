import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import XCTest
import PawCursorCore
@testable import PawCursorKit

final class CursorSegmentAndSessionTests: XCTestCase {
    func testThemePlanAndMatcherMatch24FrameCursorWithAllScales() throws {
        let directory = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let manifest = """
        {"name": "Wait24", "cursors": {
          "wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 24, "frameDuration": 0.052}
        }}
        """
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))
        for scale in [1, 2, 5, 10] {
            for frame in 1...24 {
                try writeImage(
                    "wait-\(String(format: "%02d", frame))@\(scale)x.png",
                    in: directory, size: 32 * scale
                )
            }
        }
        let theme = try CursorTheme(directory: directory)
        let plan = CursorThemePlan(theme: theme, scale: 1.0) { kind in
            kind == .wait ? ["com.apple.cursor.4", "com.apple.coregraphics.Wait"] : []
        }
        XCTAssertEqual(plan.orderedNames, ["com.apple.cursor.4", "com.apple.coregraphics.Wait"])
        let slot = try XCTUnwrap(plan.slot(for: "com.apple.cursor.4"))
        XCTAssertEqual(slot.kind, .wait)
        XCTAssertEqual(slot.image.frames, 24)
        XCTAssertEqual(slot.image.images.map(\.width), [32, 64, 160, 320])
        XCTAssertEqual(slot.image.images.map(\.height), [32 * 24, 64 * 24, 160 * 24, 320 * 24])

        var cache = CursorSlotSignatureCache()
        let observed = slot.image
        XCTAssertTrue(CursorSlotMatcher.quickMetaMatches(observed: observed, slot: slot))
        XCTAssertTrue(try CursorSlotMatcher.matches(observed: observed, slot: slot, cache: &cache))

        let wrongFrames = CursorImage(
            size: observed.size,
            hotSpot: observed.hotSpot,
            frames: 23,
            duration: observed.duration,
            images: observed.images
        )
        XCTAssertFalse(CursorSlotMatcher.quickMetaMatches(observed: wrongFrames, slot: slot))
        XCTAssertFalse(try CursorSlotMatcher.matches(observed: wrongFrames, slot: slot, cache: &cache))

        let wrongSize = CursorImage(
            size: CGSize(width: 16, height: 16),
            hotSpot: observed.hotSpot,
            frames: observed.frames,
            duration: observed.duration,
            images: observed.images
        )
        XCTAssertFalse(CursorSlotMatcher.quickMetaMatches(observed: wrongSize, slot: slot))

        let wrongHotSpot = CursorImage(
            size: observed.size,
            hotSpot: CGPoint(x: 0, y: 0),
            frames: observed.frames,
            duration: observed.duration,
            images: observed.images
        )
        XCTAssertFalse(CursorSlotMatcher.quickMetaMatches(observed: wrongHotSpot, slot: slot))

        let wrongPixels = CursorImage(
            size: observed.size,
            hotSpot: observed.hotSpot,
            frames: observed.frames,
            duration: observed.duration,
            images: [try makeCGImage(seed: 200)]
        )
        XCTAssertTrue(CursorSlotMatcher.quickMetaMatches(observed: wrongPixels, slot: slot))
        XCTAssertFalse(try CursorSlotMatcher.matches(observed: wrongPixels, slot: slot, cache: &cache))
    }

    func test30FrameBackupIsEvenlySampledTo24FramesAcrossScales() throws {
        let oldFrames = 30
        let targetFrames = CursorTheme.maxFrameCount
        let indices = CursorImage.evenlySelectedFrameIndices(
            oldFrames: oldFrames, targetFrames: targetFrames
        )
        XCTAssertEqual(indices.count, targetFrames)
        XCTAssertEqual(indices.first, 0)
        XCTAssertEqual(indices.last, oldFrames - 1)
        XCTAssertEqual(indices, indices.sorted())
        XCTAssertEqual(Set(indices).count, targetFrames)

        let strips = try [32, 64].map { edge in
            try makeFrameStrip(frameCount: oldFrames, frameEdge: edge)
        }
        let backup = CursorImage(
            size: CGSize(width: 32, height: 32),
            hotSpot: CGPoint(x: 12, y: 11),
            frames: oldFrames,
            duration: 0.6,
            images: strips
        )
        let adapted = try backup.adaptedForRegistration(maxFrames: targetFrames)
        XCTAssertEqual(adapted.frames, targetFrames)
        XCTAssertEqual(adapted.duration, 0.6 * Double(oldFrames) / Double(targetFrames), accuracy: 1e-6)
        XCTAssertEqual(adapted.size, backup.size)
        XCTAssertEqual(adapted.hotSpot, backup.hotSpot)
        XCTAssertEqual(adapted.images.count, strips.count)
        XCTAssertEqual(adapted.images.map(\.width), [32, 64])
        XCTAssertEqual(adapted.images.map(\.height), [32 * targetFrames, 64 * targetFrames])

        for (sourceStrip, adaptedStrip) in zip(strips, adapted.images) {
            let sourceEdge = sourceStrip.width
            let adaptedEdge = adaptedStrip.width
            XCTAssertEqual(sourceEdge, adaptedEdge)
            for outputIndex in 0..<targetFrames {
                let adaptedPixel = try pixel(
                    of: try cropFrame(adaptedStrip, index: outputIndex, frameHeight: adaptedEdge)
                )
                let sourcePixel = try pixel(
                    of: try cropFrame(
                        sourceStrip, index: indices[outputIndex], frameHeight: sourceEdge
                    )
                )
                XCTAssertEqual(adaptedPixel, sourcePixel, "frame \(outputIndex) at edge \(sourceEdge)")
            }
            let firstPixel = try pixel(
                of: try cropFrame(adaptedStrip, index: 0, frameHeight: adaptedEdge)
            )
            let lastPixel = try pixel(
                of: try cropFrame(
                    adaptedStrip, index: targetFrames - 1, frameHeight: adaptedEdge
                )
            )
            XCTAssertLessThan(firstPixel[0], 10, "first frame should be source frame 1")
            XCTAssertGreaterThan(lastPixel[0], 245, "last frame should be source frame 30")
        }
    }

    func testRestoreReportFiltersToOnlyFailedSlots() {
        let success = CursorRestoration.Result(name: "Alias", writeError: nil, readBackError: nil)
        let writeFailed = CursorRestoration.Result(
            name: "Wait", writeError: "注册失败（1000）", readBackError: "读回与预期的图像、热点或帧数不一致"
        )
        let readBackFailed = CursorRestoration.Result(
            name: "Link", writeError: nil, readBackError: "读回与预期的图像、热点或帧数不一致"
        )
        let results = [success, writeFailed, readBackFailed]

        XCTAssertEqual(
            CursorRestoration.failures(from: results).map(\.name),
            ["Wait", "Link"]
        )
        let report = WindowServer.failureReport(results)
        XCTAssertNotNil(report)
        XCTAssertFalse(report?.contains("Alias") ?? true)
        XCTAssertFalse(report?.contains("已恢复（读回复核通过）") ?? true)
        XCTAssertTrue(report?.contains("Wait") ?? false)
        XCTAssertTrue(report?.contains("Link") ?? false)
        XCTAssertNil(WindowServer.failureReport([success]))
    }

    func testSessionEntryEncodesSegmentsAndDecodesLegacyPlists() throws {
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }
        let cursor = try makeCursor(seed: 1, frames: 21)
        let backup = try CursorImage.Backup(cursor)
        let segment0 = try makeCursor(seed: 10, frames: 21).signature()
        let segment1 = try makeCursor(seed: 11, frames: 21).signature()
        let entry = CursorSession.Entry(
            before: backup,
            wasSystemDefault: true,
            theme: segment0,
            themeSegments: [segment0, segment1]
        )
        XCTAssertTrue(entry.hasTheme)
        XCTAssertTrue(entry.matchesTheme(segment0))
        XCTAssertTrue(entry.matchesTheme(segment1))

        // Current-format plist with legacy themeSegments still decodes and
        // recognizes both the theme and segment signatures.
        let sessionURL = root.appendingPathComponent("cursor-session.plist")
        try CursorSession(entries: ["Wait": entry]).save(to: sessionURL)
        let loaded = try XCTUnwrap(try CursorSession.load(from: sessionURL))
        XCTAssertEqual(loaded.entries["Wait"]?.theme, segment0)
        XCTAssertEqual(loaded.entries["Wait"]?.themeSegments, [segment0, segment1])
        XCTAssertTrue(loaded.entries["Wait"]?.matchesTheme(segment1) == true)
        XCTAssertTrue(WindowServer.hasActiveSession(at: sessionURL))

        // Older plist without themeSegments still decodes.
        struct LegacySession: Codable {
            struct Entry: Codable {
                let before: CursorImage.Backup
                let wasSystemDefault: Bool
                let theme: CursorImage.Signature?
            }

            let entries: [String: Entry]
        }
        let legacyURL = root.appendingPathComponent("legacy/cursor-session.plist")
        let legacy = LegacySession(entries: [
            "Wait": .init(before: backup, wasSystemDefault: true, theme: segment0)
        ])
        try CursorSessionStore.save(legacy, to: legacyURL)
        let raw = try Data(contentsOf: legacyURL)
        let plist = try XCTUnwrap(
            PropertyListSerialization.propertyList(from: raw, format: nil) as? [String: Any]
        )
        let rawEntries = try XCTUnwrap(plist["entries"] as? [String: Any])
        let rawWait = try XCTUnwrap(rawEntries["Wait"] as? [String: Any])
        XCTAssertNil(rawWait["themeSegments"])

        let decoded = try XCTUnwrap(try CursorSession.load(from: legacyURL))
        XCTAssertEqual(decoded.entries["Wait"]?.theme, segment0)
        XCTAssertNil(decoded.entries["Wait"]?.themeSegments)
        XCTAssertTrue(decoded.entries["Wait"]?.hasTheme == true)
        XCTAssertTrue(WindowServer.hasActiveSession(at: legacyURL))
    }

    func testBackupPolicyPreservesNonSystemBackupAcrossLegacyThemeSegments() throws {
        let stock = try makeCursor(seed: 2, frames: 21)
        let stockSignature = try stock.signature()
        let original = try makeCursor(seed: 3)
        let originalSignature = try original.signature()
        let segments = try (0..<6).map { index in
            try makeCursor(seed: UInt8(20 + index), frames: 21)
        }
        let signatures = try segments.map { try $0.signature() }
        let previous = CursorSession.Entry(
            before: try CursorImage.Backup(original),
            wasSystemDefault: false,
            theme: signatures[0],
            themeSegments: signatures
        )

        for index in 1..<6 {
            let decided = try CursorBackupPolicy.decide(
                name: "Wait",
                previous: previous,
                observation: .image(segments[index]),
                missingCode: nil,
                placeholder: nil,
                matchesStock: { $0.matches(stockSignature) },
                stock: { stock }
            )
            XCTAssertFalse(decided.wasSystemDefault, "segment \(index)")
            XCTAssertEqual(decided.theme, signatures[0], "segment \(index)")
            XCTAssertEqual(decided.themeSegments, signatures, "segment \(index)")
            XCTAssertTrue(
                try decided.before.appearance().signature().matches(originalSignature),
                "segment \(index)"
            )
        }

        let systemPrevious = CursorSession.Entry(
            before: try CursorImage.Backup(stock),
            wasSystemDefault: true,
            theme: signatures[0],
            themeSegments: signatures
        )
        let protected = try CursorBackupPolicy.decide(
            name: "Wait",
            previous: systemPrevious,
            observation: .image(segments[4]),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertTrue(protected.wasSystemDefault)
        XCTAssertEqual(protected.themeSegments, signatures)
        XCTAssertTrue(try protected.before.appearance().signature().matches(stockSignature))
    }

    private func temporaryDirectory() throws -> URL {
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    private func writeImage(_ file: String, in directory: URL, size: Int = 32) throws {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        let url = directory.appendingPathComponent(file)
        let destination = try XCTUnwrap(CGImageDestinationCreateWithURL(
            url as CFURL, UTType.png.identifier as CFString, 1, nil
        ))
        CGImageDestinationAddImage(destination, try XCTUnwrap(context.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
    }

    private func makeCursor(
        seed: UInt8,
        size: CGSize = CGSize(width: 32, height: 32),
        hotSpot: CGPoint = CGPoint(x: 1, y: 1),
        frames: Int = 1
    ) throws -> CursorImage {
        CursorImage(
            size: size,
            hotSpot: hotSpot,
            frames: frames,
            duration: frames > 1 ? 0.03125 : 0,
            images: [try makeCGImage(seed: seed)]
        )
    }

    private func makeCGImage(seed: UInt8) throws -> CGImage {
        let width = 8
        let height = 8
        let context = try XCTUnwrap(CGContext(
            data: nil, width: width, height: height,
            bitsPerComponent: 8, bytesPerRow: width * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.setFillColor(CGColor(
            red: CGFloat(seed) / 255,
            green: CGFloat(seed % 7) / 7,
            blue: CGFloat(seed % 11) / 11,
            alpha: 1
        ))
        context.fill(CGRect(x: 0, y: 0, width: width, height: height))
        return try XCTUnwrap(context.makeImage())
    }

    /// Vertical strip of uniform-colour frames; frame 0 is at the top, red
    /// channel grows with the frame index so frame order stays observable.
    private func makeFrameStrip(frameCount: Int, frameEdge: Int) throws -> CGImage {
        let height = frameEdge * frameCount
        let context = try XCTUnwrap(CGContext(
            data: nil, width: frameEdge, height: height,
            bitsPerComponent: 8, bytesPerRow: frameEdge * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        for index in 0..<frameCount {
            let red = CGFloat(index) / CGFloat(max(frameCount - 1, 1))
            context.setFillColor(CGColor(red: red, green: 0.25, blue: 0.5, alpha: 1))
            context.fill(CGRect(
                x: 0, y: CGFloat(frameCount - 1 - index) * CGFloat(frameEdge),
                width: CGFloat(frameEdge), height: CGFloat(frameEdge)
            ))
        }
        return try XCTUnwrap(context.makeImage())
    }

    private func cropFrame(_ image: CGImage, index: Int, frameHeight: Int) throws -> CGImage {
        let rect = CGRect(x: 0, y: index * frameHeight, width: image.width, height: frameHeight)
        return try XCTUnwrap(image.cropping(to: rect))
    }

    private func pixel(of image: CGImage) throws -> [UInt8] {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: image.width, height: image.height,
            bitsPerComponent: 8, bytesPerRow: image.width * 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.setBlendMode(.copy)
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        let bytes = try XCTUnwrap(context.data).assumingMemoryBound(to: UInt8.self)
        return [bytes[0], bytes[1], bytes[2], bytes[3]]
    }
}
