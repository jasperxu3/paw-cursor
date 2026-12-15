import Foundation

public enum CursorReapplyEvent: Equatable, Sendable {
    case displayChanged
    case wake
    case sessionBecameActive
}

/// Keeps a selected paw applied after display, wake and user-session events.
/// The actual registration is injected so tests can simulate events without
/// touching the real WindowServer.
public final class CursorKeeper {
    public enum Outcome: Equatable, Sendable {
        case skippedInactive
        case reapplied
        case failed(String)
    }

    public private(set) var activeThemeID: String?
    public var onFailure: ((String) -> Void)?
    private let reapply: () throws -> Void

    public init(activeThemeID: String? = nil, reapply: @escaping () throws -> Void) {
        self.activeThemeID = activeThemeID
        self.reapply = reapply
    }

    public func activate(themeID: String) {
        activeThemeID = themeID
    }

    public func deactivate() {
        activeThemeID = nil
    }

    @discardableResult
    public func handle(_ event: CursorReapplyEvent) -> Outcome {
        guard activeThemeID != nil else { return .skippedInactive }
        do {
            try reapply()
            return .reapplied
        } catch {
            let message = error.localizedDescription
            onFailure?(message)
            return .failed(message)
        }
    }
}

/// A single cancellable delayed task with a generation guard so a stale timer
/// callback can never deliver after cancel/reschedule/flush.
public final class CursorDebouncer {
    public typealias Scheduler = (_ delay: TimeInterval, _ fire: @escaping () -> Void) -> () -> Void

    private let delay: TimeInterval
    private let schedule: Scheduler
    private var cancelScheduled: (() -> Void)?
    private var pendingAction: (() -> Void)?
    private var generation = 0

    public init(delay: TimeInterval, schedule: @escaping Scheduler) {
        self.delay = delay
        self.schedule = schedule
    }

    public var hasPending: Bool { pendingAction != nil }

    public func submit(_ action: @escaping () -> Void) {
        cancelScheduled?()
        pendingAction = action
        generation += 1
        let expected = generation
        cancelScheduled = schedule(delay) { [weak self] in
            guard let self, self.generation == expected, self.pendingAction != nil else { return }
            self.deliver()
        }
    }

    private func deliver() {
        let action = pendingAction
        pendingAction = nil
        cancelScheduled = nil
        action?()
    }

    public func cancel() {
        generation += 1
        cancelScheduled?()
        cancelScheduled = nil
        pendingAction = nil
    }

    @discardableResult
    public func flush() -> Bool {
        guard let action = pendingAction else { return false }
        pendingAction = nil
        generation += 1
        cancelScheduled?()
        cancelScheduled = nil
        action()
        return true
    }
}

/// Coalesces a burst of display/wake/session events into one callback carrying
/// the most recent event after a short delay window.
public final class CursorEventMerger {
    private let debouncer: CursorDebouncer
    private let handler: (CursorReapplyEvent) -> Void
    private var latest: CursorReapplyEvent?

    public init(
        delay: TimeInterval = 0.15,
        schedule: @escaping CursorDebouncer.Scheduler,
        handler: @escaping (CursorReapplyEvent) -> Void
    ) {
        debouncer = CursorDebouncer(delay: delay, schedule: schedule)
        self.handler = handler
    }

    public var hasPending: Bool { debouncer.hasPending }

    public func submit(_ event: CursorReapplyEvent) {
        latest = event
        debouncer.submit { [weak self] in
            guard let self, let event = self.latest else { return }
            self.latest = nil
            self.handler(event)
        }
    }

    public func cancel() {
        latest = nil
        debouncer.cancel()
    }

    @discardableResult
    public func flush() -> Bool {
        debouncer.flush()
    }
}

public enum CursorQuitPlan: Equatable, Sendable {
    case keepCursor
    case flushPendingScaleThenKeepCursor
    case cancelPendingScaleAndRestore
}

public enum CursorQuitPolicy {
    public static func plan(
        keepCursorOnQuit: Bool,
        hasPendingScale: Bool
    ) -> CursorQuitPlan {
        if keepCursorOnQuit {
            return hasPendingScale ? .flushPendingScaleThenKeepCursor : .keepCursor
        }
        return .cancelPendingScaleAndRestore
    }
}

/// Owns the "start at login" toggle state and only flips it after the system
/// registration call succeeds.
public final class StartupController {
    public private(set) var isEnabled: Bool
    private let apply: (Bool) throws -> Void

    public init(isEnabled: Bool, apply: @escaping (Bool) throws -> Void) {
        self.isEnabled = isEnabled
        self.apply = apply
    }

    public func setEnabled(_ enabled: Bool) throws {
        try apply(enabled)
        isEnabled = enabled
    }

    @discardableResult
    public func toggle() throws -> Bool {
        try setEnabled(!isEnabled)
        return isEnabled
    }
}
