import AppKit
import Foundation
import PawCursorCore
import PawCursorKit
import ServiceManagement
import SwiftUI

@main
@MainActor
struct PawCursorAppMain {
    static func main() {
        let application = NSApplication.shared
        let delegate = AppDelegate()
        application.delegate = delegate
        application.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) {
            application.run()
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSPopoverDelegate {
    private let fileManager = FileManager.default
    private let preferences: CursorPreferences
    private let userPawsDirectory: URL
    private let sessionURL: URL
    private let model = PopoverModel()
    private let popover = NSPopover()
    private var statusItem: NSStatusItem?
    private var globalClickMonitor: Any?

    private var entries: [CursorThemeCatalog.Entry] = []
    private var activeEntry: CursorThemeCatalog.Entry?
    private var cursorScale: Double
    private var keepCursorOnQuit: Bool
    private var hasActiveSession = false

    private var server: WindowServer?
    private var keeper: CursorKeeper?
    private var startupController: StartupController?
    private var isTerminating = false
    private var sliderDebouncer: CursorDebouncer!
    private var eventMerger: CursorEventMerger!
    private var updateCheckGeneration = 0

    override init() {
        let prefs = CursorPreferences()
        preferences = prefs
        cursorScale = prefs.cursorScale
        keepCursorOnQuit = prefs.keepCursorOnQuit

        let base: URL
        if let override = ProcessInfo.processInfo.environment["PAW_CURSOR_SUPPORT_DIR"], !override.isEmpty {
            base = URL(fileURLWithPath: override, isDirectory: true)
        } else {
            let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
                ?? URL(fileURLWithPath: NSHomeDirectory()).appendingPathComponent("Library/Application Support")
            base = support.appendingPathComponent("PawCursor", isDirectory: true)
        }
        userPawsDirectory = base.appendingPathComponent("paws", isDirectory: true)
        sessionURL = base.appendingPathComponent("cursor-session.plist")
        super.init()

        sliderDebouncer = CursorDebouncer(delay: 0.15) { delay, fire in
            AppDelegate.scheduleMain(delay: delay, fire: fire)
        }
        eventMerger = CursorEventMerger(delay: 0.15, schedule: { delay, fire in
            AppDelegate.scheduleMain(delay: delay, fire: fire)
        }) { [weak self] event in
            self?.performReapplyEvent(event)
        }
        model.appearanceMode = prefs.appearanceMode
        model.language = prefs.language
        model.updateChannel = prefs.updateChannel
        model.cursorScale = cursorScale
        model.keepCursorOnQuit = keepCursorOnQuit
        model.userPawsPath = displayUserPawsPath

        model.onSelectTheme = { [weak self] id in self?.selectTheme(id: id) }
        model.onScaleChange = { [weak self] scale in self?.setCursorScale(scale) }
        model.onRestore = { [weak self] in self?.restoreCursor(showErrors: true) }
        model.onStartupChange = { [weak self] enabled in self?.setStartup(enabled) }
        model.onKeepChange = { [weak self] enabled in self?.setKeepCursorOnQuit(enabled) }
        model.onAppearanceChange = { [weak self] mode in self?.setAppearance(mode) }
        model.onLanguageChange = { [weak self] language in self?.setLanguage(language) }
        model.onUpdateChannelChange = { [weak self] channel in self?.setUpdateChannel(channel) }
        model.onOpenDirectory = { [weak self] in self?.openUserPawsDirectory() }
        model.onEmailFeedback = { [weak self] in self?.openEmailFeedback() }
        model.onCopyEmail = { [weak self] in self?.copyEmail() }
        model.onCheckUpdates = { [weak self] in self?.checkForUpdates() }
        model.onQuit = { NSApp.terminate(nil) }
    }

    private var displayUserPawsPath: String {
        let path = userPawsDirectory.path
        let home = NSHomeDirectory()
        if path.hasPrefix(home) {
            return "~" + path.dropFirst(home.count)
        }
        return path
    }

    private static func scheduleMain(delay: TimeInterval, fire: @escaping () -> Void) -> () -> Void {
        let work = DispatchWorkItem(block: fire)
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        return { work.cancel() }
    }

    private func loadTheme(for entry: CursorThemeCatalog.Entry) throws -> CursorTheme {
        try CursorTheme(directory: entry.directory)
    }

    private func refreshPreviewCache() {
        switch CursorPreviewCachePolicy.action(
            popoverShown: popover.isShown,
            hasActiveTheme: activeEntry != nil
        ) {
        case .load:
            loadActivePreviews()
        case .clear:
            model.clearPreviewCache()
        }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        keeper = CursorKeeper { [weak self] in
            guard let self else { return }
            try self.reapplyActiveTheme()
        }
        let service = SMAppService.mainApp
        startupController = StartupController(isEnabled: service.status == .enabled) { enabled in
            if enabled {
                try service.register()
            } else {
                try service.unregister()
            }
        }
        setupStatusItem()
        installObservers()
        reloadEntries()
        restoreStoredSelection()
        model.startupEnabled = startupController?.isEnabled ?? false
        model.userPawsPath = displayUserPawsPath
        checkForUpdates(silent: true)
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        isTerminating = true
        let state = currentState()
        let transition = CursorStatePolicy.transition(
            state,
            event: .quit(
                keepCursorOnQuit: keepCursorOnQuit,
                hasPendingScale: sliderDebouncer?.hasPending ?? false
            )
        )
        switch transition.action {
        case .keepCursorQuit:
            eventMerger?.cancel()
        case .flushPendingScaleThenKeepCursor:
            eventMerger?.cancel()
            sliderDebouncer?.flush()
        case .restoreSystemAndQuit:
            eventMerger?.cancel()
            sliderDebouncer?.cancel()
            restoreCursor(showErrors: false)
        default:
            break
        }
        return .terminateNow
    }

    private func setupStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = item.button {
            button.image = StatusBarIconRenderer.image(active: false)
            button.imagePosition = .imageOnly
            button.toolTip = Brand.productName
            button.target = self
            button.action = #selector(statusItemClicked(_:))
            button.sendAction(on: [.leftMouseDown, .rightMouseDown])
        }
        popover.delegate = self
        popover.behavior = .transient
        popover.animates = false
        popover.appearance = NSAppearance(named: model.appearanceMode == .dark ? .darkAqua : .aqua)
        popover.contentSize = NSSize(width: PopoverMetrics.width, height: PopoverMetrics.totalHeight)
        statusItem = item
        updateStatusIcon()
    }

    private func updateStatusIcon() {
        let active = activeEntry != nil
        statusItem?.button?.image = StatusBarIconRenderer.image(active: active)
        statusItem?.button?.toolTip = Brand.productName
    }

    private func installObservers() {
        NotificationCenter.default.addObserver(
            self, selector: #selector(screenParametersChanged(_:)),
            name: NSApplication.didChangeScreenParametersNotification, object: nil
        )
        let workspaceCenter = NSWorkspace.shared.notificationCenter
        workspaceCenter.addObserver(
            self, selector: #selector(systemWoke(_:)),
            name: NSWorkspace.didWakeNotification, object: nil
        )
        workspaceCenter.addObserver(
            self, selector: #selector(systemWoke(_:)),
            name: NSWorkspace.screensDidWakeNotification, object: nil
        )
        workspaceCenter.addObserver(
            self, selector: #selector(systemWillSleep(_:)),
            name: NSWorkspace.willSleepNotification, object: nil
        )
        workspaceCenter.addObserver(
            self, selector: #selector(screensDidSleep(_:)),
            name: NSWorkspace.screensDidSleepNotification, object: nil
        )
        workspaceCenter.addObserver(
            self, selector: #selector(sessionDidResignActive(_:)),
            name: NSWorkspace.sessionDidResignActiveNotification, object: nil
        )
        workspaceCenter.addObserver(
            self, selector: #selector(sessionBecameActive(_:)),
            name: NSWorkspace.sessionDidBecomeActiveNotification, object: nil
        )
    }

    @objc private func screenParametersChanged(_ notification: Notification) {
        eventMerger.submit(.displayChanged)
    }

    @objc private func systemWoke(_ notification: Notification) {
        eventMerger.submit(.wake)
    }

    @objc private func sessionBecameActive(_ notification: Notification) {
        eventMerger.submit(.sessionBecameActive)
    }

    @objc private func systemWillSleep(_ notification: Notification) {
        eventMerger?.cancel()
    }

    @objc private func screensDidSleep(_ notification: Notification) {
        eventMerger?.cancel()
    }

    @objc private func sessionDidResignActive(_ notification: Notification) {
        eventMerger?.cancel()
    }

    private func performReapplyEvent(_ event: CursorReapplyEvent) {
        guard let keeper else { return }
        if case .failed(let message) = keeper.handle(event) {
            NSLog("PawCursor: 自动重新换上失败：%@", message)
            if popover.isShown {
                model.showBanner(errorTitle(zh: "自动重新换上失败", en: "Failed to re-apply cursor") + "：\(message)", isError: true)
            }
        }
    }

    private func reapplyActiveTheme() throws {
        sliderDebouncer?.cancel()
        guard let entry = activeEntry else {
            throw WindowServerError("没有选中的猫爪")
        }
        do {
            let theme = try loadTheme(for: entry)
            try autoreleasepool {
                try windowServer().apply(theme, scale: cursorScale)
            }
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            model.dismissBanner()
            refreshModel()
            updateStatusIcon()
            refreshPreviewCache()
        } catch {
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            refreshModel()
            updateStatusIcon()
            throw error
        }
    }

    private func windowServer() throws -> WindowServer {
        if let server { return server }
        let created = try WindowServer(sessionURL: sessionURL)
        server = created
        return created
    }

    private func builtInDirectories() -> [URL] {
        guard let resourceURL = Bundle.main.resourceURL else { return [] }
        let themes = resourceURL.appendingPathComponent("Themes", isDirectory: true)
        let children = (try? fileManager.contentsOfDirectory(
            at: themes, includingPropertiesForKeys: [.isDirectoryKey], options: [.skipsHiddenFiles]
        )) ?? []
        return children.filter {
            fileManager.fileExists(atPath: $0.appendingPathComponent("paw.json").path)
        }.sorted {
            $0.lastPathComponent.localizedStandardCompare($1.lastPathComponent) == .orderedAscending
        }
    }

    private func reloadEntries() {
        entries = CursorThemeCatalog.discover(
            builtInDirectories: builtInDirectories(),
            userDirectory: userPawsDirectory,
            fileManager: fileManager
        )
        model.items = entries.map { entry in
            let loaded = autoreleasepool { PreviewImageLoader.loadThumbnail(entry: entry, fileManager: fileManager) }
            return PopoverModel.ThemeItem(
                id: entry.id,
                fallbackName: entry.name,
                image: loaded?.image,
                offset: loaded?.offset ?? .zero
            )
        }
        if let activeID = activeEntry?.id, let refreshed = entries.first(where: { $0.id == activeID }) {
            activeEntry = refreshed
        }
    }

    private func restoreStoredSelection() {
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        let saved = preferences.selectedThemeID
        if let saved, let entry = entries.first(where: { $0.id == saved }) {
            var desktop: DesktopCursorState = .unknown
            var loadedTheme: CursorTheme?
            do {
                let theme = try loadTheme(for: entry)
                loadedTheme = theme
                if try windowServer().isApplied(theme, scale: cursorScale) {
                    desktop = .matchesSavedTheme
                } else if try windowServer().desktopShowsSystemCursor() {
                    desktop = .systemDefault
                } else {
                    desktop = .unknown
                }
            } catch {
                NSLog("PawCursor: 检测已保存的猫爪失败：%@", error.localizedDescription)
            }
            let state = CursorState(
                selectedThemeID: saved,
                activeThemeID: nil,
                hasActiveSession: hasActiveSession
            )
            let transition = CursorStatePolicy.transition(
                state,
                event: .launch(savedThemeID: saved, themeAvailable: true, desktop: desktop)
            )
            switch transition.action {
            case .adoptAppliedTheme:
                guard loadedTheme != nil else { break }
                activeEntry = entry
                keeper?.activate(themeID: entry.id)
                refreshPreviewCache()
            case .refreshSystemBackupThenReapply, .reapplyTheme:
                apply(entry, showErrors: false, preloadedTheme: loadedTheme)
            default:
                break
            }
        } else if let saved {
            // The custom paw folder was removed: keep any live session so the
            // restore button never turns into a dead end (rule 6).
            NSLog("PawCursor: 找不到已保存的猫爪 %@", saved)
        }
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        refreshPreviewCache()
        refreshModel()
        updateStatusIcon()
    }

    private func currentState() -> CursorState {
        CursorState(
            selectedThemeID: preferences.selectedThemeID,
            activeThemeID: activeEntry?.id,
            hasActiveSession: hasActiveSession
        )
    }

    private func refreshModel() {
        model.activeEntryID = activeEntry?.id
        model.activeFallbackName = activeEntry?.name
        model.cursorScale = cursorScale
        model.keepCursorOnQuit = keepCursorOnQuit
        model.startupEnabled = startupController?.isEnabled ?? false
        model.appearanceMode = preferences.appearanceMode
        model.language = preferences.language
        model.updateChannel = preferences.updateChannel
        let themeExists = activeEntry.map { fileManager.fileExists(atPath: $0.directory.path) } ?? false
        model.canRestore = CursorStatePolicy.canRestore(currentState(), themeDirectoryExists: themeExists)
        model.userPawsPath = displayUserPawsPath
    }

    private func loadActivePreviews() {
        guard let entry = activeEntry else {
            model.previewImages = [:]
            model.waitAnimation = nil
            model.previewState = .arrow
            return
        }
        autoreleasepool {
            var loaded: [CursorPreviewState: LoadedPreviewImage] = [:]
            let arrow = PreviewImageLoader.loadPreview(
                state: .arrow, directory: entry.directory, fileManager: fileManager
            )
            if let arrow { loaded[.arrow] = arrow }
            for state in CursorPreviewState.allCases where state != .arrow {
                if let image = PreviewImageLoader.loadPreview(
                    state: state, directory: entry.directory, fileManager: fileManager
                ) ?? arrow {
                    loaded[state] = image
                }
            }
            model.previewImages = loaded
            model.waitAnimation = PreviewImageLoader.loadWaitAnimation(
                directory: entry.directory, fileManager: fileManager
            )
        }
    }

    @objc private func statusItemClicked(_ sender: Any?) {
        if let event = NSApp.currentEvent, event.type == .rightMouseDown || event.type == .rightMouseUp {
            showContextMenu()
        } else {
            togglePopover(sender)
        }
    }

    private func showContextMenu() {
        let strings = model.strings
        let menu = NSMenu()
        menu.autoenablesItems = false

        let open = NSMenuItem(
            title: strings[.contextOpen],
            action: #selector(contextMenuOpenPanel(_:)),
            keyEquivalent: ""
        )
        open.target = self
        menu.addItem(open)

        let restore = NSMenuItem(
            title: strings[.contextRestore],
            action: #selector(contextMenuRestore(_:)),
            keyEquivalent: ""
        )
        restore.target = self
        restore.isEnabled = model.canRestore
        menu.addItem(restore)

        menu.addItem(.separator())

        let quit = NSMenuItem(
            title: strings[.contextQuit],
            action: #selector(contextMenuQuit(_:)),
            keyEquivalent: ""
        )
        quit.target = self
        menu.addItem(quit)

        if let button = statusItem?.button {
            menu.popUp(positioning: nil, at: NSPoint(x: 0, y: button.bounds.minY), in: button)
        }
    }

    @objc private func contextMenuOpenPanel(_ sender: Any?) {
        if !popover.isShown { presentPopover() }
    }

    @objc private func contextMenuRestore(_ sender: Any?) {
        restoreCursor(showErrors: true)
    }

    @objc private func contextMenuQuit(_ sender: Any?) {
        NSApp.terminate(nil)
    }

    @objc private func togglePopover(_ sender: Any?) {
        if popover.isShown {
            closePopover()
        } else {
            presentPopover()
        }
    }

    private func presentPopover() {
        guard let button = statusItem?.button else { return }
        model.view = .main
        model.dismissBanner()
        NSApp.activate(ignoringOtherApps: true)
        let controller = NSHostingController(rootView: PopoverView(model: model))
        controller.view.appearance = NSAppearance(named: model.appearanceMode == .dark ? .darkAqua : .aqua)
        popover.appearance = NSAppearance(named: model.appearanceMode == .dark ? .darkAqua : .aqua)
        popover.contentViewController = controller
        popover.contentSize = NSSize(width: PopoverMetrics.width, height: PopoverMetrics.totalHeight)
        popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        installGlobalClickMonitor()
        // First frame uses the cached model so the panel appears immediately;
        // disk/thumbnail refreshes run after the popover is on screen.
        DispatchQueue.main.async { [weak self] in
            guard let self, self.popover.isShown else { return }
            self.reloadEntries()
            self.hasActiveSession = WindowServer.hasActiveSession(at: self.sessionURL)
            self.refreshPreviewCache()
            self.refreshModel()
        }
    }

    private func closePopover() {
        if popover.isShown {
            popover.performClose(nil)
        }
    }

    private func installGlobalClickMonitor() {
        removeGlobalClickMonitor()
        globalClickMonitor = NSEvent.addGlobalMonitorForEvents(
            matching: [.leftMouseDown, .rightMouseDown]
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.closePopover()
            }
        }
    }

    private func removeGlobalClickMonitor() {
        if let monitor = globalClickMonitor {
            NSEvent.removeMonitor(monitor)
            globalClickMonitor = nil
        }
    }

    func popoverDidClose(_ notification: Notification) {
        removeGlobalClickMonitor()
        model.clearTransientState()
        popover.contentViewController = nil
    }

    private func selectTheme(id: String) {
        guard let entry = entries.first(where: { $0.id == id }) else { return }
        sliderDebouncer?.cancel()
        eventMerger?.cancel()
        let transition = CursorStatePolicy.transition(currentState(), event: .selectTheme(id: id))
        guard case .applyTheme = transition.action else { return }
        apply(entry, showErrors: true)
    }

    private func apply(
        _ entry: CursorThemeCatalog.Entry,
        showErrors: Bool,
        preloadedTheme: CursorTheme? = nil
    ) {
        do {
            let theme: CursorTheme
            if let preloadedTheme {
                theme = preloadedTheme
            } else {
                theme = try loadTheme(for: entry)
            }
            try autoreleasepool {
                try windowServer().apply(theme, scale: cursorScale)
            }
            activeEntry = entry
            keeper?.activate(themeID: entry.id)
            preferences.selectedThemeID = entry.id
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            model.dismissBanner()
            refreshPreviewCache()
            refreshModel()
            updateStatusIcon()
            updatePopoverAppearance()
        } catch {
            if showErrors {
                let name = model.itemName(
                    PopoverModel.ThemeItem(id: entry.id, fallbackName: entry.name, image: nil, offset: .zero),
                    strings: model.strings
                )
                reportError(errorTitle(zh: "换上 \(name) 失败", en: "Failed to apply \(name)"), error)
            } else {
                NSLog("PawCursor: 换上 %@ 失败：%@", entry.name, error.localizedDescription)
            }
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            refreshModel()
            updateStatusIcon()
        }
    }

    private func setCursorScale(_ value: Double) {
        let quantized = CursorScale.quantized(value)
        cursorScale = quantized
        preferences.cursorScale = quantized
        if abs(model.cursorScale - quantized) > 0.0001 {
            model.cursorScale = quantized
        }
        let transition = CursorStatePolicy.transition(currentState(), event: .changeScale(scale: quantized))
        guard case .applyTheme = transition.action else { return }
        sliderDebouncer?.submit { [weak self] in
            self?.applyPendingScale()
        }
    }

    private func applyPendingScale() {
        guard let entry = activeEntry else { return }
        do {
            let theme = try loadTheme(for: entry)
            try autoreleasepool {
                try windowServer().apply(theme, scale: cursorScale)
            }
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            model.dismissBanner()
            refreshModel()
            updateStatusIcon()
        } catch {
            reportError(errorTitle(zh: "调整鼠标大小失败", en: "Failed to resize cursor"), error)
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            refreshModel()
            updateStatusIcon()
        }
    }

    private func restoreCursor(showErrors: Bool) {
        sliderDebouncer?.cancel()
        eventMerger?.cancel()
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        guard activeEntry != nil || hasActiveSession else {
            refreshModel()
            return
        }
        autoreleasepool {
            do {
                try windowServer().restore()
                activeEntry = nil
                keeper?.deactivate()
                preferences.selectedThemeID = nil
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                model.dismissBanner()
                model.clearPreviewCache()
                refreshModel()
                updateStatusIcon()
                updatePopoverAppearance()
                if showErrors {
                    model.showToast(model.strings[.toastRestored])
                }
            } catch {
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                refreshModel()
                updateStatusIcon()
                if showErrors {
                    reportError(errorTitle(zh: "还原系统鼠标失败", en: "Failed to restore system cursor"), error)
                } else {
                    NSLog("PawCursor: 还原系统鼠标失败：%@", error.localizedDescription)
                }
            }
        }
    }

    private func setStartup(_ enabled: Bool) {
        guard let startupController else { return }
        do {
            try startupController.setEnabled(enabled)
        } catch {
            reportError(errorTitle(zh: "设置开机启动失败", en: "Failed to update Launch at Login"), error)
        }
        model.startupEnabled = startupController.isEnabled
        // Rule 5: preference switches never re-apply the paw theme.
    }

    private func setKeepCursorOnQuit(_ enabled: Bool) {
        keepCursorOnQuit = enabled
        preferences.keepCursorOnQuit = enabled
        model.keepCursorOnQuit = enabled
    }

    private func setAppearance(_ mode: AppearanceMode) {
        preferences.appearanceMode = mode
        model.appearanceMode = mode
        updatePopoverAppearance()
    }

    private func setLanguage(_ language: AppLanguage) {
        preferences.language = language
        model.language = language
    }

    private func setUpdateChannel(_ channel: UpdateChannel) {
        preferences.updateChannel = channel
        model.updateChannel = channel
        updateCheckGeneration += 1
        model.resetUpdateForChannelChange()
        checkForUpdates(silent: true)
    }

    private func updatePopoverAppearance() {
        let appearance = NSAppearance(named: model.appearanceMode == .dark ? .darkAqua : .aqua)
        popover.appearance = appearance
        popover.contentViewController?.view.appearance = appearance
    }

    private func openUserPawsDirectory() {
        do {
            try fileManager.createDirectory(at: userPawsDirectory, withIntermediateDirectories: true)
        } catch {
            reportError(errorTitle(zh: "创建自定义猫爪目录失败", en: "Failed to create themes folder"), error)
            return
        }
        NSWorkspace.shared.open(userPawsDirectory)
        model.showToast(model.strings[.toastDirOpen])
    }

    private func openEmailFeedback() {
        NSWorkspace.shared.open(Brand.mailtoURL)
    }

    private func copyEmail() {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(Brand.feedbackEmail, forType: .string)
        model.showToast(model.strings[.toastEmailCopied])
    }

    private func checkForUpdates(silent: Bool = false) {
        guard !model.isCheckingUpdates else { return }
        updateCheckGeneration += 1
        let generation = updateCheckGeneration
        model.beginUpdateCheck()
        let channel = model.updateChannel
        Task { @MainActor [weak self] in
            do {
                var request = URLRequest(url: Brand.releasesAPIURL)
                request.timeoutInterval = 10
                request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
                request.setValue("\(Brand.productName)/\(Brand.version)", forHTTPHeaderField: "User-Agent")
                let (data, response) = try await URLSession.shared.data(for: request)
                guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
                    throw URLError(.badServerResponse)
                }
                let result = try UpdateChecker.evaluate(
                    currentVersion: Brand.version,
                    channel: channel,
                    releasesJSON: data
                )
                guard let self, self.updateCheckGeneration == generation else { return }
                self.finishUpdateCheck(result, silent: silent)
            } catch {
                guard let self, self.updateCheckGeneration == generation else { return }
                self.finishUpdateCheckFailure(silent: silent)
            }
        }
    }

    private func finishUpdateCheck(_ result: UpdateCheckResult, silent: Bool) {
        model.applyUpdateCheckResult(result)
        guard !silent else { return }
        let strings = model.strings
        switch result {
        case .upToDate:
            model.showBanner(strings.text(.updateUpToDate, arguments: ["version": Brand.versionDisplay]))
        case .updateAvailable(let version, _, let downloadURL, _, _):
            model.showBanner(strings.text(.updateFound, arguments: ["version": version.tagName]))
            NSWorkspace.shared.open(downloadURL)
        }
    }

    private func finishUpdateCheckFailure(silent: Bool) {
        model.failUpdateCheck()
        guard !silent else { return }
        model.showBanner(model.strings[.updateFailed], isError: true)
    }

    private func errorTitle(zh: String, en: String) -> String {
        model.language == .en ? en : zh
    }

    private func reportError(_ title: String, _ error: Error) {
        let message = "\(title)：\(error.localizedDescription)"
        if popover.isShown {
            model.showBanner(message, isError: true)
        } else {
            NSLog("PawCursor: %@", message)
        }
    }
}
