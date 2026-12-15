import XCTest
import PawCursorCore

final class CursorStatePolicyTests: XCTestCase {
    func testRule1RestoreClearsSelectionAndSessionSoLaunchStaysSystem() {
        let active = CursorState(selectedThemeID: "builtin:orange", activeThemeID: "builtin:orange", hasActiveSession: true)
        let restored = CursorStatePolicy.transition(active, event: .restoreSystem)
        XCTAssertEqual(restored.action, .restoreSystem)
        XCTAssertTrue(restored.clearSavedSelection)
        XCTAssertTrue(restored.clearActiveSession)
        XCTAssertNil(restored.state.selectedThemeID)
        XCTAssertNil(restored.state.activeThemeID)
        XCTAssertFalse(restored.state.hasActiveSession)

        // Launch at login after restore must not re-apply the old paw.
        let launch = CursorStatePolicy.transition(
            restored.state,
            event: .launch(savedThemeID: restored.state.selectedThemeID, themeAvailable: false, desktop: .systemDefault)
        )
        XCTAssertEqual(launch.action, .none)
        XCTAssertNil(launch.state.selectedThemeID)
        XCTAssertNil(launch.state.activeThemeID)
        XCTAssertFalse(launch.state.hasActiveSession)
    }

    func testRule2KeepOnQuitReopenAdoptsAppliedThemeWithoutClearingBackup() {
        let state = CursorState(selectedThemeID: "builtin:orange", activeThemeID: "builtin:orange", hasActiveSession: true)
        let quit = CursorStatePolicy.transition(state, event: .quit(keepCursorOnQuit: true, hasPendingScale: false))
        XCTAssertEqual(quit.action, .keepCursorQuit)
        XCTAssertFalse(quit.clearSavedSelection)
        XCTAssertFalse(quit.clearActiveSession)
        XCTAssertEqual(quit.state, state)

        let pending = CursorStatePolicy.transition(state, event: .quit(keepCursorOnQuit: true, hasPendingScale: true))
        XCTAssertEqual(pending.action, .flushPendingScaleThenKeepCursor)
        XCTAssertFalse(pending.clearActiveSession)

        let reopen = CursorStatePolicy.transition(
            quit.state,
            event: .launch(savedThemeID: "builtin:orange", themeAvailable: true, desktop: .matchesSavedTheme)
        )
        XCTAssertEqual(reopen.action, .adoptAppliedTheme("builtin:orange"))
        XCTAssertEqual(reopen.state.selectedThemeID, "builtin:orange")
        XCTAssertEqual(reopen.state.activeThemeID, "builtin:orange")
        XCTAssertTrue(reopen.state.hasActiveSession)
        XCTAssertFalse(reopen.clearSavedSelection)
        XCTAssertFalse(reopen.clearActiveSession)
    }

    func testRule3SchemeAQuitWithoutKeepClearsSelectionAndSession() {
        let state = CursorState(selectedThemeID: "builtin:black", activeThemeID: "builtin:black", hasActiveSession: true)
        for pending in [false, true] {
            let quit = CursorStatePolicy.transition(
                state,
                event: .quit(keepCursorOnQuit: false, hasPendingScale: pending)
            )
            XCTAssertEqual(quit.action, .restoreSystemAndQuit)
            XCTAssertTrue(quit.clearSavedSelection)
            XCTAssertTrue(quit.clearActiveSession)
            XCTAssertNil(quit.state.selectedThemeID)
            XCTAssertNil(quit.state.activeThemeID)
            XCTAssertFalse(quit.state.hasActiveSession)

            let relaunch = CursorStatePolicy.transition(
                quit.state,
                event: .launch(savedThemeID: nil, themeAvailable: false, desktop: .systemDefault)
            )
            XCTAssertEqual(relaunch.action, .none)
            XCTAssertNil(relaunch.state.activeThemeID)
        }
    }

    func testRule4MacRestartResetRefreshesSystemBackupBeforeReapplying() {
        let state = CursorState(selectedThemeID: "builtin:calico", activeThemeID: nil, hasActiveSession: false)
        let restart = CursorStatePolicy.transition(
            state,
            event: .launch(savedThemeID: "builtin:calico", themeAvailable: true, desktop: .systemDefault)
        )
        XCTAssertEqual(restart.action, .refreshSystemBackupThenReapply("builtin:calico"))
        XCTAssertEqual(restart.state.selectedThemeID, "builtin:calico")
        XCTAssertEqual(restart.state.activeThemeID, "builtin:calico")
        XCTAssertTrue(restart.state.hasActiveSession)
        XCTAssertFalse(restart.clearSavedSelection)
        XCTAssertFalse(restart.clearActiveSession)

        let unknown = CursorStatePolicy.transition(
            state,
            event: .launch(savedThemeID: "builtin:calico", themeAvailable: true, desktop: .unknown)
        )
        XCTAssertEqual(unknown.action, .reapplyTheme("builtin:calico"))
    }

    func testRule5SystemMouseStateSliderAndPreferenceChangesNeverReapply() {
        let system = CursorState(selectedThemeID: nil, activeThemeID: nil, hasActiveSession: false)
        let events: [CursorEvent] = [
            .changeScale(scale: 0.75),
            .changeKeepCursorOnQuit(false),
            .changeLaunchAtLogin(true),
            .changeAppearance(.dark),
            .changeLanguage(.en),
            .changeUpdateChannel(.beta)
        ]
        for event in events {
            let transition = CursorStatePolicy.transition(system, event: event)
            XCTAssertEqual(transition.action, .none, "\(event)")
            XCTAssertEqual(transition.state, system, "\(event)")
            XCTAssertFalse(transition.clearSavedSelection)
            XCTAssertFalse(transition.clearActiveSession)
        }

        let active = CursorState(selectedThemeID: "builtin:orange", activeThemeID: "builtin:orange", hasActiveSession: true)
        XCTAssertEqual(
            CursorStatePolicy.transition(active, event: .changeScale(scale: 0.75)).action,
            .applyTheme("builtin:orange")
        )
        let selected = CursorStatePolicy.transition(system, event: .selectTheme(id: "builtin:white"))
        XCTAssertEqual(selected.action, .applyTheme("builtin:white"))
        XCTAssertEqual(selected.state.activeThemeID, "builtin:white")
        XCTAssertTrue(selected.state.hasActiveSession)
    }

    func testRule6RestoreStaysAvailableWhileActiveSessionExistsEvenIfThemeMissing() {
        let missingThemeButSession = CursorState(selectedThemeID: "user:deleted", activeThemeID: nil, hasActiveSession: true)
        XCTAssertTrue(CursorStatePolicy.canRestore(missingThemeButSession, themeDirectoryExists: false))

        let idle = CursorState(selectedThemeID: nil, activeThemeID: nil, hasActiveSession: false)
        XCTAssertFalse(CursorStatePolicy.canRestore(idle, themeDirectoryExists: true))

        let active = CursorState(selectedThemeID: "builtin:orange", activeThemeID: "builtin:orange", hasActiveSession: true)
        XCTAssertTrue(CursorStatePolicy.canRestore(active, themeDirectoryExists: false))

        let launch = CursorStatePolicy.transition(
            missingThemeButSession,
            event: .launch(savedThemeID: "user:deleted", themeAvailable: false, desktop: .systemDefault)
        )
        XCTAssertEqual(launch.action, .none)
        XCTAssertNil(launch.state.activeThemeID)
        XCTAssertTrue(CursorStatePolicy.canRestore(launch.state, themeDirectoryExists: false))
    }
}
