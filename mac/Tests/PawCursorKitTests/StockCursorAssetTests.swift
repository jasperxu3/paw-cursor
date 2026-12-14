import XCTest
import PawCursorCore
@testable import PawCursorKit

final class StockCursorAssetTests: XCTestCase {
    func testEveryMappedSystemCursorHasReadableOriginalOnMacOS27() throws {
        guard ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27 else {
            throw XCTSkip("macOS 27 系统光标资源结构测试")
        }
        let names = CursorSystemMapping.allNames(
            arrowAliases: [
                "com.apple.coregraphics.Arrow",
                "com.apple.coregraphics.ArrowS"
            ],
            ibeamAliases: [
                "com.apple.coregraphics.IBeam",
                "com.apple.coregraphics.IBeamS",
                "com.apple.coregraphics.IBeamXOR"
            ]
        )
        XCTAssertEqual(names.count, 54)
        for name in names {
            let image = try StockCursorAsset.image(named: name)
            XCTAssertFalse(image.images.isEmpty, name)
            XCTAssertGreaterThan(image.frames, 0, name)
            XCTAssertGreaterThan(image.size.width, 0, name)
            XCTAssertGreaterThan(image.size.height, 0, name)
            XCTAssertFalse(image.hotSpot.x < 0 || image.hotSpot.x >= image.size.width, name)
            XCTAssertFalse(image.hotSpot.y < 0 || image.hotSpot.y >= image.size.height, name)
        }
    }

    func testMultiFrameAndSpecialOriginalCursors() throws {
        guard ProcessInfo.processInfo.operatingSystemVersion.majorVersion == 27 else {
            throw XCTSkip("macOS 27 系统光标资源结构测试")
        }
        XCTAssertEqual(try StockCursorAsset.image(named: "com.apple.cursor.4").frames, 15)
        XCTAssertEqual(try StockCursorAsset.image(named: "com.apple.coregraphics.Wait").frames, 30)
        XCTAssertEqual(try StockCursorAsset.image(named: "com.apple.cursor.14").frames, 6)
        XCTAssertEqual(try StockCursorAsset.image(named: "com.apple.cursor.15").frames, 6)
        XCTAssertEqual(try StockCursorAsset.image(named: "com.apple.cursor.16").frames, 10)

        let arrow = try StockCursorAsset.image(named: "com.apple.coregraphics.Arrow")
        let fallbackArrow = try StockCursorAsset.image(named: "com.apple.cursor.6")
        XCTAssertEqual(fallbackArrow.size, arrow.size)
        XCTAssertEqual(fallbackArrow.hotSpot, arrow.hotSpot)
        XCTAssertEqual(fallbackArrow.frames, arrow.frames)
        XCTAssertEqual(
            try fallbackArrow.signature().representations,
            try arrow.signature().representations
        )
    }

    func testHiddenEmptyCursorIsNeverRead() {
        XCTAssertThrowsError(
            try StockCursorAsset.image(named: CursorSystemMapping.hiddenIdentifier)
        )
    }
}
