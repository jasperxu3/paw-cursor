import XCTest
import PawCursorCore

final class CursorRestorationTests: XCTestCase {
    func testWriteAndReadFailuresDoNotSkipOtherCursors() throws {
        let names = ["Arrow", "ArrowS", "Link"]
        var operations: [String] = []
        let results = CursorRestoration.run(names: names, write: { name in
            operations.append("write \(name)")
            if name == "Arrow" { throw TestError.write }
        }, readBack: { name in
            operations.append("read \(name)")
            if name == "ArrowS" { throw TestError.read }
        })
        XCTAssertEqual(operations, ["write Arrow", "write ArrowS", "write Link", "read Arrow", "read ArrowS", "read Link"])
        XCTAssertEqual(results.map(\.name), names)
        XCTAssertEqual(results.map(\.verified), [true, false, true])
        XCTAssertEqual(results.map { $0.writeError != nil }, [true, false, false])
        XCTAssertEqual(results.map { $0.readBackError != nil }, [false, true, false])
    }

    private enum TestError: Error {
        case write
        case read
    }
}
