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
        XCTAssertEqual(
            CursorSystemMapping.names(for: .grabOpen),
            ["com.apple.cursor.12", "com.apple.cursor.39", "com.apple.coregraphics.Move"]
        )
        XCTAssertEqual(CursorSystemMapping.names(for: .grabClosed), ["com.apple.cursor.11"])
        XCTAssertEqual(
            CursorSystemMapping.names(for: .resizeEW),
            [
                "com.apple.cursor.28", "com.apple.cursor.19", "com.apple.cursor.17",
                "com.apple.cursor.18", "com.apple.cursor.27", "com.apple.cursor.38"
            ]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .resizeNS),
            [
                "com.apple.cursor.32", "com.apple.cursor.23", "com.apple.cursor.21",
                "com.apple.cursor.22", "com.apple.cursor.31", "com.apple.cursor.36"
            ]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .resizeNWSE),
            ["com.apple.cursor.34", "com.apple.cursor.33", "com.apple.cursor.35"]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .resizeNESW),
            ["com.apple.cursor.30", "com.apple.cursor.29", "com.apple.cursor.37"]
        )
        XCTAssertEqual(CursorSystemMapping.names(for: .notAllowed), ["com.apple.cursor.3"])
        XCTAssertEqual(CursorSystemMapping.names(for: .crosshair), ["com.apple.cursor.20", "com.apple.cursor.41"])
        XCTAssertEqual(
            CursorSystemMapping.names(for: .wait),
            [
                "com.apple.cursor.4", "com.apple.coregraphics.Wait",
                "com.apple.cursor.14", "com.apple.cursor.15", "com.apple.cursor.16"
            ]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .copy),
            ["com.apple.cursor.5", "com.apple.coregraphics.Copy"]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .contextMenu),
            ["com.apple.cursor.24", "com.apple.coregraphics.ArrowCtx"]
        )
        XCTAssertEqual(
            CursorSystemMapping.names(for: .screenshotSelection),
            ["com.apple.cursor.7", "com.apple.cursor.8"]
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

    func testAllFiftyFourSystemSlotsAreMappedWithoutEmpty() {
        let arrowAliases = [
            "com.apple.coregraphics.Arrow",
            "com.apple.coregraphics.ArrowCtx",
            "com.apple.coregraphics.ArrowS"
        ]
        let ibeamAliases = [
            "com.apple.coregraphics.IBeam",
            "com.apple.coregraphics.IBeamS",
            "com.apple.coregraphics.IBeamXOR"
        ]
        let fixed = CursorSystemMapping.allNames()
        XCTAssertEqual(fixed.count, 51)
        XCTAssertEqual(fixed.count, Set(fixed).count)

        let all = CursorSystemMapping.allNames(
            arrowAliases: arrowAliases, ibeamAliases: ibeamAliases
        )
        XCTAssertEqual(all.count, 54)
        XCTAssertEqual(all.count, Set(all).count)
        XCTAssertFalse(all.contains(CursorSystemMapping.hiddenIdentifier))
        XCTAssertFalse(
            CursorSystemMapping.names(for: .arrow, arrowAliases: arrowAliases)
                .contains("com.apple.coregraphics.ArrowCtx")
        )
        XCTAssertEqual(
            CursorSystemMapping.kind(
                for: "com.apple.coregraphics.ArrowCtx",
                arrowAliases: arrowAliases,
                ibeamAliases: ibeamAliases
            ),
            .contextMenu
        )
        for kind in CursorKind.allCases {
            let names = CursorSystemMapping.names(
                for: kind, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases
            )
            XCTAssertFalse(names.isEmpty, kind.rawValue)
            for name in names {
                XCTAssertEqual(
                    CursorSystemMapping.kind(
                        for: name, arrowAliases: arrowAliases, ibeamAliases: ibeamAliases
                    ),
                    kind
                )
            }
        }
    }
}
