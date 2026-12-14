import Foundation
import XCTest
import PawCursorCore

final class CursorLifecycleTests: XCTestCase {
    func testThemeCatalogListsBuiltInThenUserPawsAndRescansOnReopen() throws {
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }
        let builtIn = root.appendingPathComponent("builtin/橘猫爪.cape", isDirectory: true)
        let userPaws = root.appendingPathComponent("paws", isDirectory: true)
        try writeManifest(name: "橘猫爪", directory: builtIn)
        try FileManager.default.createDirectory(at: userPaws, withIntermediateDirectories: true)

        let initial = CursorThemeCatalog.discover(
            builtInDirectories: [builtIn], userDirectory: userPaws
        )
        XCTAssertEqual(initial.map(\.name), ["橘猫爪"])
        XCTAssertEqual(initial.map(\.isBuiltIn), [true])

        try writeManifest(name: "黑猫爪", directory: userPaws.appendingPathComponent("black", isDirectory: true))
        try writeManifest(name: "白猫爪", directory: userPaws.appendingPathComponent("white", isDirectory: true))
        let broken = userPaws.appendingPathComponent("broken", isDirectory: true)
        try FileManager.default.createDirectory(at: broken, withIntermediateDirectories: true)
        try Data("not json".utf8).write(to: broken.appendingPathComponent("paw.json"))
        try Data("ignored".utf8).write(to: userPaws.appendingPathComponent("loose.txt"))

        let reopened = CursorThemeCatalog.discover(
            builtInDirectories: [builtIn], userDirectory: userPaws
        )
        XCTAssertEqual(reopened.map(\.name), ["橘猫爪", "白猫爪", "黑猫爪"])
        XCTAssertEqual(reopened.map(\.isBuiltIn), [true, false, false])
        XCTAssertEqual(Set(reopened.map(\.id)).count, reopened.count)
    }

    func testThemeCatalogAcceptsThemePlacedDirectlyInUserDirectory() throws {
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }
        let userPaws = root.appendingPathComponent("paws", isDirectory: true)
        try writeManifest(name: "橘猫爪", directory: userPaws)

        let entries = CursorThemeCatalog.discover(builtInDirectories: [], userDirectory: userPaws)
        XCTAssertEqual(entries.map(\.name), ["橘猫爪"])
        XCTAssertEqual(entries.first?.id, "user:default")
    }

    func testThemeCatalogOrdersBuiltInPawsInRecommendedFriendlyOrder() throws {
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }
        let names = [
            "orange", "black", "calico", "tuxedo",
            "blue-white", "white", "silver-tabby", "siamese"
        ]
        let scrambled = [names[7], names[3], names[0], names[5], names[1], names[4], names[2], names[6]]
        let directories = scrambled.map { name in
            root.appendingPathComponent("builtin/\(name).cape", isDirectory: true)
        }
        for (name, directory) in zip(scrambled, directories) {
            try writeManifest(name: name, directory: directory)
        }
        let userPaws = root.appendingPathComponent("paws", isDirectory: true)
        try writeManifest(name: "用户猫爪", directory: userPaws.appendingPathComponent("custom", isDirectory: true))

        let entries = CursorThemeCatalog.discover(
            builtInDirectories: directories, userDirectory: userPaws
        )
        XCTAssertEqual(entries.map(\.name), names + ["用户猫爪"])
        XCTAssertEqual(entries.map(\.isBuiltIn), Array(repeating: true, count: 8) + [false])
    }

    func testCursorKeeperReappliesAfterSimulatedDisplayWakeAndUserSwitchEvents() {
        var reapplications = 0
        let keeper = CursorKeeper { reapplications += 1 }

        XCTAssertEqual(keeper.handle(.displayChanged), .skippedInactive)
        XCTAssertEqual(keeper.handle(.wake), .skippedInactive)
        XCTAssertEqual(keeper.handle(.sessionBecameActive), .skippedInactive)
        XCTAssertEqual(reapplications, 0)

        keeper.activate(themeID: "builtin:橘猫爪")
        XCTAssertEqual(keeper.handle(.displayChanged), .reapplied)
        XCTAssertEqual(keeper.handle(.wake), .reapplied)
        XCTAssertEqual(keeper.handle(.sessionBecameActive), .reapplied)
        XCTAssertEqual(reapplications, 3)

        keeper.deactivate()
        XCTAssertEqual(keeper.handle(.wake), .skippedInactive)
        XCTAssertEqual(reapplications, 3)
    }

    func testCursorKeeperKeepsThemeActiveAfterFailureAndRetries() {
        struct SimulatedFailure: LocalizedError {
            var errorDescription: String? { "模拟注册失败" }
        }
        var attempts = 0
        var failures: [String] = []
        let keeper = CursorKeeper(activeThemeID: "user:black") {
            attempts += 1
            if attempts == 1 { throw SimulatedFailure() }
        }
        keeper.onFailure = { failures.append($0) }

        XCTAssertEqual(keeper.handle(.displayChanged), .failed("模拟注册失败"))
        XCTAssertEqual(keeper.activeThemeID, "user:black")
        XCTAssertEqual(failures, ["模拟注册失败"])
        XCTAssertEqual(keeper.handle(.wake), .reapplied)
        XCTAssertEqual(attempts, 2)
    }

    func testStartupControllerOnlyChangesStateAfterSystemCallSucceeds() {
        struct SimulatedFailure: LocalizedError {
            var errorDescription: String? { "模拟开机启动失败" }
        }
        var calls: [Bool] = []
        var shouldFail = false
        let controller = StartupController(isEnabled: false) { enabled in
            calls.append(enabled)
            if shouldFail { throw SimulatedFailure() }
        }

        XCTAssertTrue(try controller.toggle())
        XCTAssertTrue(controller.isEnabled)
        XCTAssertEqual(calls, [true])

        shouldFail = true
        XCTAssertThrowsError(try controller.toggle())
        XCTAssertTrue(controller.isEnabled)
        XCTAssertEqual(calls, [true, false])

        shouldFail = false
        XCTAssertFalse(try controller.toggle())
        XCTAssertFalse(controller.isEnabled)
        XCTAssertEqual(calls, [true, false, false])
    }

    private func temporaryDirectory() throws -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    private func writeManifest(name: String, directory: URL) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let manifest = """
        {"name": "\(name)", "cursors": {"arrow": {"hotSpot": {"x": 0, "y": 0}, "frameCount": 1, "frameDuration": 0}}}
        """
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("paw.json"))
    }
}
