import XCTest
import PawCursorCore

final class CursorSystemMappingTests: XCTestCase {
    func testEveryKindMapsToSystemCursorNames() {
        let arrowAliases = ["com.apple.coregraphics.Arrow", "com.apple.coregraphics.ArrowCtx", "com.apple.coregraphics.ArrowS"]
        let ibeamAliases = ["com.apple.coregraphics.IBeam", "com.apple.coregraphics.IBeamS"]
        let all = CursorSystemMapping.allNames(arrowAliases: arrowAliases, ibeamAliases: ibeamAliases)
        for kind in CursorKind.allCases {
            let names = CursorSystemMapping.names(for: kind, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases)
            XCTAssertFalse(names.isEmpty, "\(kind.rawValue) 缺少系统光标映射")
            for name in names {
                XCTAssertTrue(all.contains(name))
                XCTAssertEqual(
                    CursorSystemMapping.kind(for: name, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases),
                    kind
                )
            }
        }
        XCTAssertEqual(all.count, Set(all).count)
    }

    func testFixedSystemNamesMatchCapeMapping() {
        XCTAssertEqual(CursorSystemMapping.names(for: .link), ["com.apple.cursor.13"])
        XCTAssertEqual(CursorSystemMapping.names(for: .grabOpen), ["com.apple.cursor.12"])
        XCTAssertEqual(CursorSystemMapping.names(for: .grabClosed), ["com.apple.cursor.11"])
        XCTAssertEqual(CursorSystemMapping.names(for: .resizeEW), ["com.apple.cursor.28"])
        XCTAssertEqual(CursorSystemMapping.names(for: .resizeNS), ["com.apple.cursor.32"])
        XCTAssertEqual(CursorSystemMapping.names(for: .resizeNWSE), ["com.apple.cursor.34"])
        XCTAssertEqual(CursorSystemMapping.names(for: .resizeNESW), ["com.apple.cursor.30"])
        XCTAssertEqual(CursorSystemMapping.names(for: .notAllowed), ["com.apple.cursor.3"])
        XCTAssertEqual(CursorSystemMapping.names(for: .crosshair), ["com.apple.cursor.20"])
        XCTAssertEqual(
            CursorSystemMapping.names(for: .wait),
            ["com.apple.cursor.4", "com.apple.coregraphics.Wait"]
        )
    }

    func testArrowAndTextIncludeRuntimeAliasesAndBrowserSlots() {
        let arrows = CursorSystemMapping.names(
            for: .arrow,
            arrowAliases: ["com.apple.coregraphics.Arrow", "com.apple.coregraphics.ArrowS"]
        )
        XCTAssertTrue(arrows.contains("com.apple.coregraphics.Arrow"))
        XCTAssertTrue(arrows.contains("com.apple.coregraphics.ArrowS"))
        XCTAssertTrue(arrows.contains("com.apple.cursor.0"))

        let text = CursorSystemMapping.names(
            for: .text,
            ibeamAliases: ["com.apple.coregraphics.IBeam", "com.apple.coregraphics.IBeamS"]
        )
        XCTAssertTrue(text.contains("com.apple.coregraphics.IBeam"))
        XCTAssertTrue(text.contains("com.apple.coregraphics.IBeamS"))
        XCTAssertTrue(text.contains("com.apple.cursor.1"))
    }
}
