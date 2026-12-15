import CoreGraphics
import Foundation
import XCTest
import PawCursorCore
@testable import PawCursorKit

final class BackupPolicyAndSignatureTests: XCTestCase {
    func testSignatureMatchesWithToleranceButStrictFramesAndHashes() throws {
        let base = try makeCursor(seed: 1).signature()
        let tolerant = try makeCursor(
            seed: 1,
            size: CGSize(width: 32.0008, height: 31.9992),
            hotSpot: CGPoint(x: 1.0009, y: 0.9991)
        ).signature()
        XCTAssertTrue(base.matches(tolerant))

        let farSize = try makeCursor(seed: 1, size: CGSize(width: 32.002, height: 32)).signature()
        XCTAssertFalse(base.matches(farSize))
        let farHotSpot = try makeCursor(seed: 1, hotSpot: CGPoint(x: 1.002, y: 1)).signature()
        XCTAssertFalse(base.matches(farHotSpot))
        let wrongFrames = try makeCursor(seed: 1, frames: 2).signature()
        XCTAssertFalse(base.matches(wrongFrames))
        let wrongHash = try makeCursor(seed: 2).signature()
        XCTAssertFalse(base.matches(wrongHash))
        let emptyRepresentations = CursorImage.Signature(
            size: base.size, hotSpot: base.hotSpot, frames: base.frames, representations: []
        )
        XCTAssertFalse(base.matches(emptyRepresentations))
    }

    func testBackupPolicyPreservesStockBeforeAcrossThemeScaleAndQuitKeepReopen() throws {
        let stock = try makeCursor(seed: 10)
        let stockSignature = try stock.signature()
        let theme1 = try makeCursor(seed: 20)
        let theme1Signature = try theme1.signature()
        let theme2 = try makeCursor(seed: 30, size: CGSize(width: 24, height: 24))
        let theme2Signature = try theme2.signature()
        let unknown = try makeCursor(seed: 40, size: CGSize(width: 24, height: 24))

        let initial = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: nil,
            observation: .image(stock),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertTrue(initial.wasSystemDefault)
        XCTAssertNil(initial.theme)
        XCTAssertTrue(try initial.before.appearance().signature().matches(stockSignature))

        // First theme swap commits theme1 while keeping the stock backup.
        let afterFirstTheme = initial.committing(theme: theme1Signature)
        // Applying a new scale or switching theme reads theme1 back.
        let duringScaleChange = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: afterFirstTheme,
            observation: .image(theme1),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertEqual(duringScaleChange.theme, theme1Signature)
        XCTAssertTrue(try duringScaleChange.before.appearance().signature().matches(stockSignature))

        // Quit while keeping the cursor, reopen with theme at 0.75x.
        let afterScale = duringScaleChange.committing(theme: theme2Signature)
        let reopened = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: afterScale,
            observation: .image(theme2),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertTrue(try reopened.before.appearance().signature().matches(stockSignature))
        XCTAssertEqual(reopened.theme, theme2Signature)

        // Hardened rule: an unrecognized non-stock read-back (interrupted
        // apply/drift) must never overwrite the saved system original.
        let hardened = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: afterScale,
            observation: .image(unknown),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertTrue(try hardened.before.appearance().signature().matches(stockSignature))
        XCTAssertTrue(hardened.wasSystemDefault)
        XCTAssertEqual(hardened.theme, theme2Signature)

        // If the system really reset to stock, recapturing stock is harmless.
        let resetToStock = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: afterScale,
            observation: .image(stock),
            missingCode: nil,
            placeholder: nil,
            matchesStock: { $0.matches(stockSignature) },
            stock: { stock }
        )
        XCTAssertTrue(resetToStock.wasSystemDefault)
        XCTAssertNil(resetToStock.theme)
        XCTAssertTrue(try resetToStock.before.appearance().signature().matches(stockSignature))
    }

    func testBackupPolicyHandlesPlaceholderAndUnavailableSlots() throws {
        let stock = try makeCursor(seed: 10)
        let stockSignature = try stock.signature()
        let placeholder = try makeCursor(seed: 99)

        let recovered = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: nil,
            observation: .image(placeholder),
            missingCode: nil,
            placeholder: placeholder,
            matchesStock: { _ in false },
            stock: { stock }
        )
        XCTAssertTrue(recovered.wasSystemDefault)
        XCTAssertTrue(try recovered.before.appearance().signature().matches(stockSignature))

        XCTAssertThrowsError(try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: nil,
            observation: .image(placeholder),
            missingCode: nil,
            placeholder: placeholder,
            matchesStock: { _ in false },
            stock: { placeholder }
        ))

        let missing = try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: nil,
            observation: .unavailable(code: -999),
            missingCode: -999,
            placeholder: nil,
            matchesStock: { _ in false },
            stock: { stock }
        )
        XCTAssertTrue(missing.wasSystemDefault)
        XCTAssertTrue(try missing.before.appearance().signature().matches(stockSignature))

        XCTAssertThrowsError(try CursorBackupPolicy.decide(
            name: "Arrow",
            previous: nil,
            observation: .unavailable(code: -5),
            missingCode: -999,
            placeholder: nil,
            matchesStock: { _ in false },
            stock: { stock }
        ))
    }

    func testSessionActiveFlagAndClearAfterRestore() throws {
        let root = try temporaryDirectory()
        defer { try? FileManager.default.removeItem(at: root) }
        let sessionURL = root.appendingPathComponent("cursor-session.plist")

        XCTAssertFalse(WindowServer.hasActiveSession(at: sessionURL))
        let cursor = try makeCursor(seed: 7)
        let signature = try cursor.signature()
        let backup = try CursorImage.Backup(cursor)

        let inactive = CursorSession(entries: [
            "Arrow": CursorSession.Entry(before: backup, wasSystemDefault: true, theme: nil)
        ])
        try inactive.save(to: sessionURL)
        XCTAssertFalse(WindowServer.hasActiveSession(at: sessionURL))

        let active = CursorSession(entries: [
            "Arrow": CursorSession.Entry(before: backup, wasSystemDefault: true, theme: signature)
        ])
        try active.save(to: sessionURL)
        XCTAssertTrue(WindowServer.hasActiveSession(at: sessionURL))

        try CursorSession.clearActiveSession(at: sessionURL)
        XCTAssertFalse(WindowServer.hasActiveSession(at: sessionURL))
        XCTAssertFalse(FileManager.default.fileExists(atPath: sessionURL.path))
        XCTAssertNoThrow(try CursorSession.clearActiveSession(at: sessionURL))
    }

    private func temporaryDirectory() throws -> URL {
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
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
            duration: 0,
            images: [try makeCGImage(seed: seed)]
        )
    }

    private func makeCGImage(seed: UInt8) throws -> CGImage {
        let width = 8
        let height = 8
        let context = try XCTUnwrap(CGContext(
            data: nil,
            width: width,
            height: height,
            bitsPerComponent: 8,
            bytesPerRow: width * 4,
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
}
