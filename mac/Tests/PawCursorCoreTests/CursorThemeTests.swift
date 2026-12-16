import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import XCTest
@testable import PawCursorCore

final class CursorThemeTests: XCTestCase {
    private let bundledSkins = [
        "orange", "black", "calico", "tuxedo", "blue-white", "white", "silver-tabby", "siamese"
    ]

    func testLoadsStaticTheme() throws {
        try withTheme { directory in
            try writeImage("arrow@1x.png", in: directory)
            let theme = try CursorTheme(directory: directory)
            let cursor = try XCTUnwrap(theme.cursors.first)
            XCTAssertEqual(theme.name, "Test")
            XCTAssertEqual(cursor.kind, .arrow)
            XCTAssertEqual(cursor.hotSpot, CGPoint(x: 31, y: 0))
            XCTAssertEqual(cursor.representations.map(\.width), [32])
        }
    }

    func testRejectsMissingImage() throws {
        try withTheme { directory in
            assertInvalid(directory, message: "arrow@1x.png")
        }
    }

    func testRejectsOutOfBoundsHotspot() throws {
        try withTheme(x: 32) { directory in
            assertInvalid(directory, message: "热点坐标")
        }
    }

    func testRejectsInvalidFrameCount() throws {
        for count in [0, 25] {
            try withTheme(frames: count) { directory in
                assertInvalid(directory, message: "1～24")
            }
        }
    }

    func testRejects25FrameAnimation() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        let manifest = """
        {"name": "Wait25", "cursors": {"wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 25, "frameDuration": 0.03125}}}
        """
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))
        for frame in 1...25 {
            try writeImage("wait-\(String(format: "%02d", frame))@1x.png", in: directory)
        }
        assertInvalid(directory, message: "1～24")
    }

    func testRejectsMismatchedAnimationFiles() throws {
        try withTheme(frames: 2) { directory in
            try writeImage("arrow-01@2x.png", in: directory, size: 64)
            assertInvalid(directory, message: "arrow-02@2x.png")
            try writeImage("arrow-02@2x.png", in: directory, size: 64)
            try writeImage("arrow-03@2x.png", in: directory, size: 64)
            assertInvalid(directory, message: "多出 arrow-03@2x.png")
        }
    }

    func testPacksCompleteAnimation() throws {
        try withTheme(frames: 2) { directory in
            try writeImage("arrow-01@2x.png", in: directory, size: 64)
            try writeImage("arrow-02@2x.png", in: directory, size: 64)
            let cursor = try XCTUnwrap(CursorTheme(directory: directory).cursors.first)
            XCTAssertEqual(cursor.frameCount, 2)
            XCTAssertEqual(cursor.representations.map(\.height), [128])
        }
    }

    func testLoadsAllTwelveStatesIncludingEightFrameWait() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }

        let states = CursorKind.baseKinds
        var cursorEntries: [String] = []
        for kind in states {
            let frames = kind == .wait ? 8 : 1
            let duration = kind == .wait ? 0.14 : 0
            cursorEntries.append(
                "\"\(kind.rawValue)\": {\"hotSpot\": {\"x\": 16, \"y\": 16}, \"frameCount\": \(frames), \"frameDuration\": \(duration)}"
            )
            if frames == 1 {
                try writeImage("\(kind.rawValue)@1x.png", in: directory)
            } else {
                for frame in 1...frames {
                    try writeImage("\(kind.rawValue)-\(String(format: "%02d", frame))@1x.png", in: directory)
                }
            }
        }
        let manifest = "{\"name\": \"All\", \"cursors\": {\(cursorEntries.joined(separator: ","))}}"
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))

        let theme = try CursorTheme(directory: directory)
        XCTAssertEqual(theme.cursors.count, 12)
        let wait = try XCTUnwrap(theme.cursors.first { $0.kind == .wait })
        XCTAssertEqual(wait.frameCount, 8)
        XCTAssertEqual(wait.frameDuration, 0.14)
        XCTAssertEqual(wait.representations.map(\.height), [32 * 8])
    }

    func testLoads24FrameWaitInAllFourScales() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }

        let manifest = """
        {"name": "Wait24", "cursors": {"wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 24, "frameDuration": 0.052}}}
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

        let wait = try XCTUnwrap(CursorTheme(directory: directory).cursors.first)
        XCTAssertEqual(wait.frameCount, 24)
        XCTAssertEqual(wait.frameDuration, 0.052, accuracy: 1e-9)
        XCTAssertEqual(wait.representations.map(\.width), [32, 64, 160, 320])
        XCTAssertEqual(wait.representations.map(\.height), [32 * 24, 64 * 24, 160 * 24, 320 * 24])
    }

    func testRejectsWrongSized10xAnimationFrame() throws {
        try withTheme(frames: 2) { directory in
            try writeImage("arrow-01@1x.png", in: directory)
            try writeImage("arrow-02@1x.png", in: directory)
            try writeImage("arrow-01@10x.png", in: directory, size: 64)
            try writeImage("arrow-02@10x.png", in: directory, size: 64)
            assertInvalid(directory, message: "arrow-01@10x.png 必须是 320×320 px")
        }
    }

    func testBundledThemesAreValidWith24FrameWaitInAllFourScales() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let expectedHeights = [32 * 24, 64 * 24, 160 * 24, 320 * 24]
        for skin in bundledSkins {
            let theme = try CursorTheme(directory: root.appendingPathComponent("art/\(skin)", isDirectory: true))
            XCTAssertFalse(theme.cursors.isEmpty, skin)
            let wait = try XCTUnwrap(theme.cursors.first { $0.kind == .wait }, skin)
            XCTAssertEqual(wait.frameCount, 24, skin)
            XCTAssertEqual(wait.frameDuration, 0.052, accuracy: 1e-9, skin)
            XCTAssertEqual(wait.hotSpot, CGPoint(x: 16, y: 16), skin)
            XCTAssertEqual(wait.representations.map(\.width), [32, 64, 160, 320], skin)
            XCTAssertEqual(wait.representations.map(\.height), expectedHeights, skin)
        }
    }

    func testLoadsAllTwentyTwoStatesIncludingSupplementalStates() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }

        var cursorEntries: [String] = []
        for kind in CursorKind.allCases {
            cursorEntries.append(
                "\"\(kind.rawValue)\": {\"hotSpot\": {\"x\": 12, \"y\": 12}, \"frameCount\": 1, \"frameDuration\": 0}"
            )
            try writeImage("\(kind.rawValue)@1x.png", in: directory)
        }
        let manifest = "{\"name\": \"All 22\", \"cursors\": {\(cursorEntries.joined(separator: ","))}}"
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))

        let theme = try CursorTheme(directory: directory)
        XCTAssertEqual(theme.cursors.count, 22)
        XCTAssertEqual(Set(theme.cursors.map(\.kind)), Set(CursorKind.allCases))
        XCTAssertEqual(CursorKind.baseKinds.count, 12)
        XCTAssertEqual(CursorKind.supplementalKinds.count, 10)
        for kind in CursorKind.allCases {
            XCTAssertEqual(theme.artwork(for: kind)?.kind, kind, kind.rawValue)
        }
    }

    func testMissingSupplementalStatesFallBackToSemanticBaseArtwork() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }

        let baseKinds: [CursorKind] = [.arrow, .text, .crosshair]
        let cursorEntries = baseKinds.map {
            "\"\($0.rawValue)\": {\"hotSpot\": {\"x\": 12, \"y\": 12}, \"frameCount\": 1, \"frameDuration\": 0}"
        }
        let manifest = "{\"name\": \"Base Only\", \"cursors\": {\(cursorEntries.joined(separator: ","))}}"
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))
        for kind in baseKinds {
            try writeImage("\(kind.rawValue)@1x.png", in: directory)
        }

        let theme = try CursorTheme(directory: directory)
        XCTAssertEqual(theme.cursors.count, 3)
        for kind in [CursorKind.copy, .makeAlias, .contextMenu, .help, .zoomIn, .zoomOut,
                     .screenshotWindow, .poof] {
            XCTAssertEqual(theme.artwork(for: kind)?.kind, .arrow, kind.rawValue)
        }
        XCTAssertEqual(theme.artwork(for: .textVertical)?.kind, .text)
        XCTAssertEqual(theme.artwork(for: .screenshotSelection)?.kind, .crosshair)
        XCTAssertNil(theme.artwork(for: .link))
    }

    private func assertInvalid(_ directory: URL, message: String, file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertThrowsError(try CursorTheme(directory: directory), file: file, line: line) { error in
            XCTAssertTrue(error.localizedDescription.contains(message), error.localizedDescription, file: file, line: line)
        }
    }

    private func withTheme(x: Int = 31, frames: Int = 1, _ body: (URL) throws -> Void) throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        let manifest = """
        {
          "name": "Test",
          "cursors": {
            "arrow": { "hotSpot": { "x": \(x), "y": 0 }, "frameCount": \(frames), "frameDuration": 0.1 }
          }
        }
        """
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))
        try body(directory)
    }

    private func writeImage(_ file: String, in directory: URL, size: Int = 32) throws {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        let url = directory.appendingPathComponent(file)
        let destination = try XCTUnwrap(CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, try XCTUnwrap(context.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
    }
}
