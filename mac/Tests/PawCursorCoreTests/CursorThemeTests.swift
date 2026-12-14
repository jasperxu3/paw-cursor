import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers
import XCTest
@testable import PawCursorCore

final class CursorThemeTests: XCTestCase {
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
