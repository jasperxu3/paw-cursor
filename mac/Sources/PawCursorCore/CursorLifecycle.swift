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
