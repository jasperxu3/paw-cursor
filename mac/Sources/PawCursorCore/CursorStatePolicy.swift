import Foundation

/// Read-only view of what the desktop currently shows, used when the app
/// starts up again after a quit (or after a Mac restart).
public enum DesktopCursorState: Equatable, Sendable {
    case matchesSavedTheme
    case systemDefault
    case unknown
}

/// Side effect the app should perform for a state transition.
public enum CursorAction: Equatable, Sendable {
    case none
    case applyTheme(String)
    case restoreSystem
    case keepCursorQuit
    case flushPendingScaleThenKeepCursor
    case restoreSystemAndQuit
    case adoptAppliedTheme(String)
    /// The desktop reset to the native cursor after a Mac restart: refresh the
    /// stock backup from the real system cursor and then re-apply the saved paw.
    case refreshSystemBackupThenReapply(String)
    case reapplyTheme(String)
}

public struct CursorState: Equatable, Sendable {
    public var selectedThemeID: String?
    public var activeThemeID: String?
    public var hasActiveSession: Bool

    public init(
        selectedThemeID: String? = nil,
        activeThemeID: String? = nil,
        hasActiveSession: Bool = false
    ) {
        self.selectedThemeID = selectedThemeID
        self.activeThemeID = activeThemeID
        self.hasActiveSession = hasActiveSession
    }

    public var isSystemMouse: Bool { activeThemeID == nil }
}

public struct CursorTransition: Equatable, Sendable {
    public let state: CursorState
    public let action: CursorAction
    public let clearSavedSelection: Bool
    public let clearActiveSession: Bool
}

public enum CursorEvent: Equatable, Sendable {
    case selectTheme(id: String)
    case restoreSystem
    case changeScale(scale: Double)
    case changeKeepCursorOnQuit(Bool)
    case changeLaunchAtLogin(Bool)
    case changeAppearance(AppearanceMode)
    case changeLanguage(AppLanguage)
    case changeUpdateChannel(UpdateChannel)
    case quit(keepCursorOnQuit: Bool, hasPendingScale: Bool)
    case launch(savedThemeID: String?, themeAvailable: Bool, desktop: DesktopCursorState)
}

/// Pure state rules covering every conflict cell in section 5 of
/// `docs/plans/ui-redesign-v1.md`.
public enum CursorStatePolicy {
    public static func transition(_ state: CursorState, event: CursorEvent) -> CursorTransition {
        switch event {
        case .selectTheme(let id):
            var next = state
            next.selectedThemeID = id
            next.activeThemeID = id
            next.hasActiveSession = true
            return CursorTransition(
                state: next,
                action: .applyTheme(id),
                clearSavedSelection: false,
                clearActiveSession: false
            )

        case .restoreSystem:
            // Rule 1 & rule 6: restoring always clears the saved selection and
            // ends the active session, never forcefully re-applying later.
            let next = CursorState(selectedThemeID: nil, activeThemeID: nil, hasActiveSession: false)
            return CursorTransition(
                state: next,
                action: .restoreSystem,
                clearSavedSelection: true,
                clearActiveSession: true
            )

        case .changeScale:
            // Rule 5: in system-mouse state, changing the slider only saves
            // the preference and updates the preview; never swap cursors.
            guard let active = state.activeThemeID else {
                return CursorTransition(
                    state: state, action: .none, clearSavedSelection: false, clearActiveSession: false
                )
            }
            return CursorTransition(
                state: state, action: .applyTheme(active), clearSavedSelection: false, clearActiveSession: false
            )

        case .changeKeepCursorOnQuit, .changeLaunchAtLogin, .changeAppearance,
             .changeLanguage, .changeUpdateChannel:
            // Rule 5: preference switches never re-apply the paw theme.
            return CursorTransition(
                state: state, action: .none, clearSavedSelection: false, clearActiveSession: false
            )

        case .quit(let keepCursorOnQuit, let hasPendingScale):
            if keepCursorOnQuit {
                // Rule 2: keep the active session and disk backup untouched.
                return CursorTransition(
                    state: state,
                    action: hasPendingScale ? .flushPendingScaleThenKeepCursor : .keepCursorQuit,
                    clearSavedSelection: false,
                    clearActiveSession: false
                )
            }
            // Rule 3 (scheme A): restore, clear selectedThemeID and end the
            // active session before quitting.
            let next = CursorState(selectedThemeID: nil, activeThemeID: nil, hasActiveSession: false)
            return CursorTransition(
                state: next,
                action: .restoreSystemAndQuit,
                clearSavedSelection: true,
                clearActiveSession: true
            )

        case .launch(let savedThemeID, let themeAvailable, let desktop):
            guard let saved = savedThemeID, themeAvailable else {
                // No saved paw (rule 1/3) or the custom paw folder vanished:
                // stay on the system cursor. Keep any existing restore target
                // via hasActiveSession (rule 6).
                var next = state
                next.selectedThemeID = savedThemeID
                next.activeThemeID = nil
                return CursorTransition(
                    state: next, action: .none, clearSavedSelection: false, clearActiveSession: false
                )
            }
            var next = state
            next.selectedThemeID = saved
            next.activeThemeID = saved
            next.hasActiveSession = true
            let action: CursorAction
            switch desktop {
            case .matchesSavedTheme:
                // Rule 2: adopt the already-applied paw without rewriting the
                // original backup on disk.
                action = .adoptAppliedTheme(saved)
            case .systemDefault:
                // Rule 4: Mac restarted and reset the desktop to native
                // pointers; refresh the stock backup before re-applying.
                action = .refreshSystemBackupThenReapply(saved)
            case .unknown:
                action = .reapplyTheme(saved)
            }
            return CursorTransition(
                state: next, action: action, clearSavedSelection: false, clearActiveSession: false
            )
        }
    }

    /// Rule 6: as long as an active session exists (or a paw is active), the
    /// restore button stays enabled even if its theme folder was removed.
    public static func canRestore(_ state: CursorState, themeDirectoryExists: Bool = true) -> Bool {
        _ = themeDirectoryExists
        return state.activeThemeID != nil || state.hasActiveSession
    }
}
