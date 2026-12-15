import CoreGraphics
import Foundation
import XCTest
import PawCursorCore

final class CursorScaleAndPreferencesTests: XCTestCase {
    func testScaleClampsRangeAndNonFiniteValues() {
        XCTAssertEqual(CursorScale.clamped(Double.nan), 1.0)
        XCTAssertEqual(CursorScale.clamped(Double.infinity), 1.0)
        XCTAssertEqual(CursorScale.clamped(-Double.infinity), 1.0)
        XCTAssertEqual(CursorScale.clamped(0.1), 0.5)
        XCTAssertEqual(CursorScale.clamped(0.5), 0.5)
        XCTAssertEqual(CursorScale.clamped(0.75), 0.75)
        XCTAssertEqual(CursorScale.clamped(1.0), 1.0)
        XCTAssertEqual(CursorScale.clamped(2.0), 1.0)
        XCTAssertTrue(CursorScale.isValid(0.5))
        XCTAssertTrue(CursorScale.isValid(0.75))
        XCTAssertTrue(CursorScale.isValid(1.0))
        XCTAssertFalse(CursorScale.isValid(.nan))
        XCTAssertFalse(CursorScale.isValid(.infinity))
        XCTAssertFalse(CursorScale.isValid(0.49))
        XCTAssertFalse(CursorScale.isValid(1.01))
    }

    func testPointLengthQuantizesIntegerPointsFrom16To32() {
        let lengths = stride(from: 0.5, through: 1.0, by: 1.0 / 32.0)
            .map { CursorScale.scaledPointLength(for: $0) }
        XCTAssertEqual(lengths, Array(16...32))
        XCTAssertEqual(CursorScale.scaledPointLength(for: 0.51), 16)
        XCTAssertEqual(CursorScale.scaledPointLength(for: 0.52), 17)
        XCTAssertEqual(CursorScale.scaledPointLength(for: 0.75), 24)
        XCTAssertEqual(CursorScale.scaledPointLength(for: Double.nan), 32)
        XCTAssertEqual(CursorScale.scaledSize(for: 0.75), CGSize(width: 24, height: 24))
        XCTAssertEqual(CursorScale.quantized(0.52), 17.0 / 32.0)
    }

    func testHotSpotScalingRoundsAndClampsInsidePointSize() {
        let half = CursorScale.scaledHotSpot(CGPoint(x: 31, y: 31), scale: 0.5)
        XCTAssertEqual(half, CGPoint(x: 15, y: 15))
        let halfSize = CursorScale.scaledSize(for: 0.5)
        XCTAssertLessThan(half.x, halfSize.width)
        XCTAssertLessThan(half.y, halfSize.height)
        XCTAssertGreaterThanOrEqual(half.x, 0)
        XCTAssertGreaterThanOrEqual(half.y, 0)

        XCTAssertEqual(
            CursorScale.scaledHotSpot(CGPoint(x: 31, y: 0), scale: 1.0),
            CGPoint(x: 31, y: 0)
        )
        XCTAssertEqual(
            CursorScale.scaledHotSpot(CGPoint(x: -5, y: 99), scale: 0.5),
            CGPoint(x: 0, y: 15)
        )
        let size = CursorScale.scaledSize(for: 1.0)
        XCTAssertEqual(size, CGSize(width: 32, height: 32))
    }

    func testPreferencesDefaultsOnEmptySuiteAndPersistValues() throws {
        let suite = "PawCursorTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let preferences = CursorPreferences(defaults: defaults)

        XCTAssertNil(preferences.selectedThemeID)
        XCTAssertEqual(preferences.cursorScale, 1.0)
        XCTAssertTrue(preferences.keepCursorOnQuit)

        preferences.selectedThemeID = "builtin:orange"
        preferences.cursorScale = 0.75
        preferences.keepCursorOnQuit = false

        let reloaded = CursorPreferences(defaults: try XCTUnwrap(UserDefaults(suiteName: suite)))
        XCTAssertEqual(reloaded.selectedThemeID, "builtin:orange")
        XCTAssertEqual(reloaded.cursorScale, 0.75)
        XCTAssertFalse(reloaded.keepCursorOnQuit)

        reloaded.selectedThemeID = nil
        reloaded.keepCursorOnQuit = true
        XCTAssertNil(reloaded.selectedThemeID)
        XCTAssertTrue(reloaded.keepCursorOnQuit)
    }

    func testPreferencesClampStoredAndWrittenScale() throws {
        let suite = "PawCursorTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let preferences = CursorPreferences(defaults: defaults)

        defaults.set(-2.0, forKey: "cursorScale")
        XCTAssertEqual(preferences.cursorScale, 0.5)
        defaults.set(9.0, forKey: "cursorScale")
        XCTAssertEqual(preferences.cursorScale, 1.0)

        preferences.cursorScale = .nan
        XCTAssertEqual(preferences.cursorScale, 1.0)
        preferences.cursorScale = 0.1
        XCTAssertEqual(preferences.cursorScale, 0.5)
        preferences.cursorScale = 3.0
        XCTAssertEqual(preferences.cursorScale, 1.0)
    }
}
