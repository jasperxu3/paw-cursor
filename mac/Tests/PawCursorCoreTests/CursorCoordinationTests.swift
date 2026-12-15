import Foundation
import XCTest
import PawCursorCore

final class CursorCoordinationTests: XCTestCase {
    private final class ManualScheduler {
        private struct Pending {
            let fire: () -> Void
            var cancelled = false
        }

        private var pending: [Pending] = []
        private(set) var delays: [TimeInterval] = []

        func schedule(delay: TimeInterval, fire: @escaping () -> Void) -> () -> Void {
            delays.append(delay)
            let index = pending.count
            pending.append(Pending(fire: fire))
            return { [weak self] in
                self?.pending[index].cancelled = true
            }
        }

        func fireAllNotCancelled() {
            for item in pending where !item.cancelled {
                item.fire()
            }
        }
    }

    func testDebouncerReplacesCancelsAndFlushesSingleTask() {
        let scheduler = ManualScheduler()
        var fired: [Int] = []
        let debouncer = CursorDebouncer(delay: 0.15, schedule: scheduler.schedule)

        debouncer.submit { fired.append(1) }
        XCTAssertTrue(debouncer.hasPending)
        debouncer.submit { fired.append(2) }
        scheduler.fireAllNotCancelled()
        XCTAssertEqual(fired, [2])
        XCTAssertFalse(debouncer.hasPending)

        debouncer.submit { fired.append(3) }
        debouncer.cancel()
        scheduler.fireAllNotCancelled()
        XCTAssertEqual(fired, [2])
        XCTAssertFalse(debouncer.hasPending)

        debouncer.submit { fired.append(4) }
        XCTAssertTrue(debouncer.flush())
        XCTAssertEqual(fired, [2, 4])
        XCTAssertFalse(debouncer.flush())
        scheduler.fireAllNotCancelled()
        XCTAssertEqual(fired, [2, 4])
        XCTAssertEqual(scheduler.delays, [0.15, 0.15, 0.15, 0.15])
    }

    func testEventMergerCoalescesBurstIntoLatestEvent() {
        let scheduler = ManualScheduler()
        var received: [CursorReapplyEvent] = []
        let merger = CursorEventMerger(delay: 0.15, schedule: scheduler.schedule) {
            received.append($0)
        }

        merger.submit(.displayChanged)
        merger.submit(.wake)
        merger.submit(.sessionBecameActive)
        XCTAssertTrue(merger.hasPending)
        scheduler.fireAllNotCancelled()
        XCTAssertEqual(received, [.sessionBecameActive])
        XCTAssertFalse(merger.hasPending)
        XCTAssertEqual(scheduler.delays, [0.15, 0.15, 0.15])

        merger.submit(.wake)
        XCTAssertTrue(merger.flush())
        XCTAssertEqual(received, [.sessionBecameActive, .wake])
        scheduler.fireAllNotCancelled()
        XCTAssertEqual(received, [.sessionBecameActive, .wake])
    }

    func testQuitPolicyKeepsFlushesOrRestoresByPreference() {
        XCTAssertEqual(
            CursorQuitPolicy.plan(keepCursorOnQuit: true, hasPendingScale: false),
            .keepCursor
        )
        XCTAssertEqual(
            CursorQuitPolicy.plan(keepCursorOnQuit: true, hasPendingScale: true),
            .flushPendingScaleThenKeepCursor
        )
        XCTAssertEqual(
            CursorQuitPolicy.plan(keepCursorOnQuit: false, hasPendingScale: false),
            .cancelPendingScaleAndRestore
        )
        XCTAssertEqual(
            CursorQuitPolicy.plan(keepCursorOnQuit: false, hasPendingScale: true),
            .cancelPendingScaleAndRestore
        )
    }
}
