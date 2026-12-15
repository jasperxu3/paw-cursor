import Foundation
import XCTest
import PawCursorCore

final class CursorCommandAndPreviewTests: XCTestCase {
    func testParserSupportsAllCommandsAndScalePositions() throws {
        XCTAssertEqual(try CursorCommandParser.parse(["validate", "art/orange"]), .validate("art/orange"))
        XCTAssertEqual(
            try CursorCommandParser.parse(["apply", "art/orange"]),
            .apply("art/orange", scale: 1.0)
        )
        XCTAssertEqual(
            try CursorCommandParser.parse(["apply", "--scale", "0.75", "art/orange"]),
            .apply("art/orange", scale: 0.75)
        )
        XCTAssertEqual(
            try CursorCommandParser.parse(["apply", "art/orange", "--scale", "0.6"]),
            .apply("art/orange", scale: 0.6)
        )
        XCTAssertEqual(
            try CursorCommandParser.parse(["smoke-test", "art/orange"]),
            .smokeTest("art/orange", scale: 1.0)
        )
        XCTAssertEqual(
            try CursorCommandParser.parse(["smoke-test", "--scale", "0.5", "art/orange"]),
            .smokeTest("art/orange", scale: 0.5)
        )
        XCTAssertEqual(
            try CursorCommandParser.parse(["smoke-test", "art/orange", "--scale", "1.0"]),
            .smokeTest("art/orange", scale: 1.0)
        )
        XCTAssertEqual(try CursorCommandParser.parse(["status"]), .status(detail: false))
        XCTAssertEqual(try CursorCommandParser.parse(["status", "--detail"]), .status(detail: true))
        XCTAssertEqual(try CursorCommandParser.parse(["restore"]), .restore)
    }

    func testParserRejectsInvalidScaleAndMalformedArguments() {
        let invalidScaleArguments: [[String]] = [
            ["apply", "art/orange", "--scale", "abc"],
            ["apply", "art/orange", "--scale", "NaN"],
            ["apply", "art/orange", "--scale", "inf"],
            ["smoke-test", "art/orange", "--scale", "-inf"],
            ["apply", "art/orange", "--scale", "0.49"],
            ["smoke-test", "art/orange", "--scale", "1.01"],
            ["apply", "art/orange", "--scale"],
            ["apply", "--scale"],
            ["apply"],
            ["apply", "art/orange", "art/black"],
            ["apply", "art/orange", "--scale", "0.75", "--scale", "0.8"],
            ["apply", "art/orange", "--bogus"],
            ["validate"],
            ["validate", "art/orange", "extra"],
            ["status", "--detail", "extra"],
            ["restore", "--scale", "0.75"],
            ["unknown"]
        ]
        for arguments in invalidScaleArguments {
            XCTAssertThrowsError(try CursorCommandParser.parse(arguments), "\(arguments)")
        }
    }

    func testPreviewLookupPrefersStaticOverAnimatedAndResolutionOrder() throws {
        XCTAssertEqual(
            CursorThemeCatalog.Entry.previewFileNames,
            [
                "arrow@2x.png", "arrow-01@2x.png",
                "arrow@1x.png", "arrow-01@1x.png",
                "arrow@5x.png", "arrow-01@5x.png",
                "arrow@10x.png", "arrow-01@10x.png"
            ]
        )
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }

        let staticDir = root.appendingPathComponent("static", isDirectory: true)
        try FileManager.default.createDirectory(at: staticDir, withIntermediateDirectories: true)
        let staticEntry = CursorThemeCatalog.Entry(
            id: "builtin:static", name: "静态", directory: staticDir, isBuiltIn: true
        )
        XCTAssertNil(staticEntry.previewImageURL())
        try touch(staticDir.appendingPathComponent("arrow-01@1x.png"))
        XCTAssertEqual(staticEntry.previewImageURL()?.lastPathComponent, "arrow-01@1x.png")
        try touch(staticDir.appendingPathComponent("arrow@2x.png"))
        XCTAssertEqual(staticEntry.previewImageURL()?.lastPathComponent, "arrow@2x.png")

        let animatedDir = root.appendingPathComponent("animated", isDirectory: true)
        try FileManager.default.createDirectory(at: animatedDir, withIntermediateDirectories: true)
        let animatedEntry = CursorThemeCatalog.Entry(
            id: "user:animated", name: "动画", directory: animatedDir, isBuiltIn: false
        )
        try touch(animatedDir.appendingPathComponent("arrow-01@2x.png"))
        try touch(animatedDir.appendingPathComponent("arrow-01@10x.png"))
        XCTAssertEqual(animatedEntry.previewImageURL()?.lastPathComponent, "arrow-01@2x.png")
    }

    private func temporaryDirectory() throws -> URL {
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    private func touch(_ url: URL) throws {
        try Data().write(to: url)
    }
}
