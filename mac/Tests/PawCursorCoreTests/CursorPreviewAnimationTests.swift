import Foundation
import XCTest
@testable import PawCursorCore

final class CursorPreviewAnimationTests: XCTestCase {
    func testFrameIndexLoopsEvery52MillisecondsOn24Frames() {
        let step = 0.052
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 0, frameDuration: step, frameCount: 24), 0)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 0.051, frameDuration: step, frameCount: 24), 0)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 0.053, frameDuration: step, frameCount: 24), 1)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 0.052 * 23 + 0.001, frameDuration: step, frameCount: 24), 23)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 0.052 * 24 + 0.001, frameDuration: step, frameCount: 24), 0)
    }

    func testFrameIndexFallsBackToFirstFrameOnInvalidInput() {
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 1, frameDuration: 0, frameCount: 5), 0)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: 1, frameDuration: 0.1, frameCount: 1), 0)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: -1, frameDuration: 0.1, frameCount: 5), 0)
        XCTAssertEqual(CursorPreviewAnimation.frameIndex(elapsed: .nan, frameDuration: 0.1, frameCount: 5), 0)
    }

    func testWaitSettingsReadsAnimatedWaitOnly() {
        let animated = Data("""
        {"name": "T", "cursors": {"wait": {"hotSpot": {"x": 16, "y": 16}, "frameCount": 24, "frameDuration": 0.052}}}
        """.utf8)
        let settings = CursorPreviewAnimation.waitSettings(manifestData: animated)
        XCTAssertEqual(settings?.frameCount, 24)
        XCTAssertEqual(settings?.frameDuration ?? 0, 0.052, accuracy: 1e-9)

        let still = Data("""
        {"name": "T", "cursors": {"wait": {"hotSpot": {"x": 1, "y": 1}, "frameCount": 1, "frameDuration": 0}}}
        """.utf8)
        XCTAssertNil(CursorPreviewAnimation.waitSettings(manifestData: still))
        XCTAssertNil(CursorPreviewAnimation.waitSettings(manifestData: Data("{}".utf8)))
    }

    func testPreviewCachePolicyLoadsOnlyWhilePopoverVisibleWithActiveTheme() {
        XCTAssertEqual(
            CursorPreviewCachePolicy.action(popoverShown: true, hasActiveTheme: true),
            .load
        )
        XCTAssertEqual(
            CursorPreviewCachePolicy.action(popoverShown: false, hasActiveTheme: true),
            .clear
        )
        XCTAssertEqual(
            CursorPreviewCachePolicy.action(popoverShown: true, hasActiveTheme: false),
            .clear
        )
        XCTAssertEqual(
            CursorPreviewCachePolicy.action(popoverShown: false, hasActiveTheme: false),
            .clear
        )
    }
}
