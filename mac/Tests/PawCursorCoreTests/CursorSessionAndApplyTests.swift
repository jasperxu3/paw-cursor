import Foundation
import XCTest
import PawCursorCore

final class CursorSessionAndApplyTests: XCTestCase {
    private struct SessionRecord: Codable, Equatable {
        struct Entry: Codable, Equatable {
            let before: String
            let wasSystemDefault: Bool
            let theme: String?
        }

        let entries: [String: Entry]
    }

    private enum TestError: LocalizedError {
        case installFailed
        case verifyFailed
        case commitFailed

        var errorDescription: String? {
            switch self {
            case .installFailed: "install failed"
            case .verifyFailed: "verify failed"
            case .commitFailed: "commit failed"
            }
        }
    }

    func testSessionStoreCreatesMissingParentDirectoriesAndRoundTrips() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let fileURL = root.appendingPathComponent("nested/mac-spike/cursor-session.plist")

        XCTAssertNil(try CursorSessionStore.load(SessionRecord.self, from: fileURL))

        let preCommit = SessionRecord(entries: [
            "Arrow": .init(before: "stock-arrow", wasSystemDefault: true, theme: nil)
        ])
        try CursorSessionStore.save(preCommit, to: fileURL)
        XCTAssertEqual(try CursorSessionStore.load(SessionRecord.self, from: fileURL), preCommit)

        let committed = SessionRecord(entries: [
            "Arrow": .init(before: "stock-arrow", wasSystemDefault: true, theme: "theme-b")
        ])
        try CursorSessionStore.save(committed, to: fileURL)
        XCTAssertEqual(try CursorSessionStore.load(SessionRecord.self, from: fileURL), committed)
    }

    func testInstallFailureRollsBackAllManagedCursorsAndPreservesExistingTheme() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let sessionURL = root.appendingPathComponent("mac-spike/cursor-session.plist")

        let names = ["Arrow", "ArrowCtx", "ArrowS", "Link"]
        var desktop: [String: String] = Dictionary(uniqueKeysWithValues: names.map { ($0, "theme-a") })
        let initialSession = SessionRecord(entries: Dictionary(uniqueKeysWithValues: names.map {
            ($0, .init(before: "stock-\($0)", wasSystemDefault: true, theme: "theme-a"))
        }))
        try CursorSessionStore.save(initialSession, to: sessionURL)

        let preRegisterSession = try XCTUnwrap(try CursorSessionStore.load(SessionRecord.self, from: sessionURL))
        var rolledBackNames: [String] = []
        var verifiedNames: [String] = []

        XCTAssertThrowsError(try CursorApply.run(
            names: names,
            install: { name in
                if name == "ArrowCtx" { throw TestError.installFailed }
                desktop[name] = "theme-b"
            },
            verify: { name in
                verifiedNames.append(name)
            },
            commit: {
                let updated = SessionRecord(entries: preRegisterSession.entries.mapValues {
                    .init(before: $0.before, wasSystemDefault: $0.wasSystemDefault, theme: "theme-b")
                })
                try CursorSessionStore.save(updated, to: sessionURL)
            },
            rollback: { allNames in
                rolledBackNames = allNames
                for name in allNames {
                    desktop[name] = preRegisterSession.entries[name]?.before
                }
                return allNames.map { CursorRestoration.Result(name: $0, writeError: nil, readBackError: nil) }
            }
        )) { error in
            XCTAssertTrue(error is CursorApply.Failure)
        }

        XCTAssertEqual(rolledBackNames, names)
        XCTAssertTrue(verifiedNames.isEmpty)
        XCTAssertEqual(desktop, Dictionary(uniqueKeysWithValues: names.map { ($0, "stock-\($0)") }))
        XCTAssertEqual(try CursorSessionStore.load(SessionRecord.self, from: sessionURL), initialSession)
    }

    func testVerifyFailureRollsBackAllManagedCursorsWithoutCommitting() throws {
        let names = ["Arrow", "ArrowCtx", "ArrowS", "Link"]
        var desktop: [String: String] = Dictionary(uniqueKeysWithValues: names.map { ($0, "theme-a") })
        var committed = false
        var rolledBackNames: [String] = []

        XCTAssertThrowsError(try CursorApply.run(
            names: names,
            install: { name in
                desktop[name] = "theme-b"
            },
            verify: { name in
                if name == "Arrow" { throw TestError.verifyFailed }
            },
            commit: {
                committed = true
            },
            rollback: { allNames in
                rolledBackNames = allNames
                for name in allNames {
                    desktop[name] = "stock-\(name)"
                }
                return allNames.map { CursorRestoration.Result(name: $0, writeError: nil, readBackError: nil) }
            }
        ))

        XCTAssertFalse(committed)
        XCTAssertEqual(rolledBackNames, names)
        XCTAssertEqual(desktop, Dictionary(uniqueKeysWithValues: names.map { ($0, "stock-\($0)") }))
    }

    func testCommitFailureTriggersFullRollback() throws {
        let names = ["Arrow", "Link"]
        var rolledBackNames: [String] = []

        XCTAssertThrowsError(try CursorApply.run(
            names: names,
            install: { _ in },
            verify: { _ in },
            commit: { throw TestError.commitFailed },
            rollback: { allNames in
                rolledBackNames = allNames
                return allNames.map { CursorRestoration.Result(name: $0, writeError: nil, readBackError: nil) }
            }
        ))

        XCTAssertEqual(rolledBackNames, names)
    }

    func testSuccessfulApplyInstallsRefreshesVerifiesThenCommits() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let sessionURL = root.appendingPathComponent("mac-spike/cursor-session.plist")

        let names = ["Arrow", "ArrowCtx", "ArrowS", "Link"]
        let preRegister = SessionRecord(entries: Dictionary(uniqueKeysWithValues: names.map {
            ($0, .init(before: "stock-\($0)", wasSystemDefault: true, theme: "theme-a"))
        }))
        try CursorSessionStore.save(preRegister, to: sessionURL)

        var events: [String] = []
        try CursorApply.run(
            names: names,
            install: { events.append("install:\($0)") },
            refresh: { events.append("refresh") },
            verify: { events.append("verify:\($0)") },
            commit: {
                events.append("commit")
                let updated = SessionRecord(entries: preRegister.entries.mapValues {
                    .init(before: $0.before, wasSystemDefault: $0.wasSystemDefault, theme: "theme-b")
                })
                try CursorSessionStore.save(updated, to: sessionURL)
            },
            rollback: { allNames in
                events.append("rollback:\(allNames.count)")
                return []
            }
        )

        XCTAssertEqual(events, [
            "install:Arrow", "install:ArrowCtx", "install:ArrowS", "install:Link",
            "refresh",
            "verify:Arrow", "verify:ArrowCtx", "verify:ArrowS", "verify:Link",
            "commit"
        ])
        let loaded = try XCTUnwrap(try CursorSessionStore.load(SessionRecord.self, from: sessionURL))
        for name in names {
            XCTAssertEqual(loaded.entries[name]?.before, "stock-\(name)")
            XCTAssertEqual(loaded.entries[name]?.theme, "theme-b")
        }
    }
}
