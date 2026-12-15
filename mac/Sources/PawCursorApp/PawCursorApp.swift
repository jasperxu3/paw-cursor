import AppKit
import Foundation
import ImageIO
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
final class PopoverModel: ObservableObject {
    struct ThemeItem: Identifiable {
        let id: String
        let name: String
        let image: NSImage?
    }

    @Published var items: [ThemeItem] = []
    @Published var activeEntryID: String?
    @Published var activeName: String?
    @Published var cursorScale: Double = CursorScale.defaultScale
    @Published var keepCursorOnQuit = true
    @Published var startupEnabled = false
    @Published var canRestore = false
    @Published var errorMessage: String?

    var onSelectTheme: ((String) -> Void)?
    var onScaleChange: ((Double) -> Void)?
    var onRestore: (() -> Void)?
    var onStartupChange: ((Bool) -> Void)?
    var onKeepChange: ((Bool) -> Void)?
    var onQuit: (() -> Void)?

    func selectTheme(_ id: String) {
        onSelectTheme?(id)
    }

    func updateScale(_ value: Double) {
        let quantized = CursorScale.quantized(value)
        cursorScale = quantized
        onScaleChange?(quantized)
    }

    func requestRestore() {
        onRestore?()
    }

    func setStartup(_ enabled: Bool) {
        onStartupChange?(enabled)
    }

    func setKeep(_ enabled: Bool) {
        keepCursorOnQuit = enabled
        onKeepChange?(enabled)
    }

    func requestQuit() {
        onQuit?()
    }

    func dismissError() {
        errorMessage = nil
    }
}

@MainActor
struct PopoverView: View {
    @ObservedObject var model: PopoverModel

    var body: some View {
        VStack(spacing: 8) {
            header
            if let message = model.errorMessage {
                errorBanner(message)
            }
            ScrollView(.vertical, showsIndicators: false) {
                LazyVGrid(
                    columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4),
                    spacing: 8
                ) {
                    ForEach(model.items) { item in
                        themeCard(item)
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 2)
            }
            .frame(height: 156)
            scaleSection
            Spacer(minLength: 0)
            Divider()
            footer
        }
        .frame(width: 292, height: 420)
        .background(Color(nsColor: .windowBackgroundColor))
    }

    private var header: some View {
        HStack(alignment: .center, spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text("猫爪鼠标")
                    .font(.system(size: 15, weight: .semibold))
                Text(statusText)
                    .font(.system(size: 11))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            Spacer(minLength: 0)
            Button("还原默认") {
                model.requestRestore()
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .font(.system(size: 11))
            .disabled(!model.canRestore)
        }
        .padding(.horizontal, 14)
        .padding(.top, 12)
        .padding(.bottom, 2)
    }

    private var statusText: String {
        guard let name = model.activeName else { return "系统默认" }
        let percent = Int((model.cursorScale * 100).rounded())
        return "\(name) · \(percent)%"
    }

    private func errorBanner(_ message: String) -> some View {
        HStack(alignment: .top, spacing: 6) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 11))
                .foregroundStyle(.orange)
            Text(message)
                .font(.system(size: 11))
                .lineLimit(3)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            Button {
                model.dismissError()
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 10, weight: .semibold))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 7)
        .background(
            RoundedRectangle(cornerRadius: 8)
                .fill(Color.orange.opacity(0.14))
        )
        .padding(.horizontal, 14)
    }

    private func themeCard(_ item: PopoverModel.ThemeItem) -> some View {
        let selected = model.activeEntryID == item.id
        return Button {
            model.selectTheme(item.id)
        } label: {
            VStack(spacing: 4) {
                ZStack(alignment: .topTrailing) {
                    Group {
                        if let image = item.image {
                            Image(nsImage: image)
                                .resizable()
                                .interpolation(.high)
                                .aspectRatio(contentMode: .fit)
                        } else {
                            Image(systemName: "pawprint.fill")
                                .resizable()
                                .aspectRatio(contentMode: .fit)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .frame(width: 38, height: 38)
                    if selected {
                        Image(systemName: "checkmark.circle.fill")
                            .symbolRenderingMode(.palette)
                            .foregroundStyle(.white, Color.accentColor)
                            .font(.system(size: 13))
                            .offset(x: 4, y: -4)
                    }
                }
                Text(item.name)
                    .font(.system(size: 10))
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
            }
            .padding(.vertical, 6)
            .padding(.horizontal, 3)
            .frame(maxWidth: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 10)
                    .fill(Color.primary.opacity(selected ? 0.09 : 0.04))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 10)
                    .stroke(selected ? Color.accentColor : Color.clear, lineWidth: 1.5)
            )
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
        .help(item.name)
    }

    private var scaleSection: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Text("鼠标大小")
                    .font(.system(size: 11, weight: .medium))
                Spacer(minLength: 0)
                Text(scaleText)
                    .font(.system(size: 11, weight: .medium, design: .monospaced))
                    .foregroundStyle(.secondary)
                Button("复位 1.0×") {
                    model.updateScale(1.0)
                }
                .buttonStyle(.plain)
                .font(.system(size: 10))
                .foregroundStyle(Color.accentColor)
                .disabled(abs(model.cursorScale - 1.0) < 0.0001)
            }
            Slider(
                value: Binding(
                    get: { model.cursorScale },
                    set: { model.updateScale($0) }
                ),
                in: CursorScale.range,
                step: 1.0 / CursorScale.basePointLength
            )
            .controlSize(.small)
            Text("系统辅助功能指针大小会叠加")
                .font(.system(size: 10))
                .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 14)
    }

    private var scaleText: String {
        let hundredths = (model.cursorScale * 100).rounded()
        if Int(hundredths) % 10 == 0 {
            return String(format: "%.1f×", hundredths / 100)
        }
        return String(format: "%.2f×", hundredths / 100)
    }

    private var footer: some View {
        HStack(alignment: .center, spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                Toggle(
                    "开机启动",
                    isOn: Binding(
                        get: { model.startupEnabled },
                        set: { model.setStartup($0) }
                    )
                )
                .toggleStyle(.switch)
                .controlSize(.mini)
                .font(.system(size: 11))
                Toggle(
                    "退出时保留猫爪",
                    isOn: Binding(
                        get: { model.keepCursorOnQuit },
                        set: { model.setKeep($0) }
                    )
                )
                .toggleStyle(.switch)
                .controlSize(.mini)
                .font(.system(size: 11))
            }
            Spacer(minLength: 0)
            Button("退出") {
                model.requestQuit()
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .font(.system(size: 11))
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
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
    private var sliderDebouncer: CursorDebouncer!
    private var eventMerger: CursorEventMerger!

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

        model.onSelectTheme = { [weak self] id in self?.selectTheme(id: id) }
        model.onScaleChange = { [weak self] scale in self?.setCursorScale(scale) }
        model.onRestore = { [weak self] in self?.restoreCursor(clearSelection: true, showErrors: true) }
        model.onStartupChange = { [weak self] enabled in self?.setStartup(enabled) }
        model.onKeepChange = { [weak self] enabled in self?.setKeepCursorOnQuit(enabled) }
        model.onQuit = { NSApp.terminate(nil) }
    }

    private static func scheduleMain(delay: TimeInterval, fire: @escaping () -> Void) -> () -> Void {
        let work = DispatchWorkItem(block: fire)
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        return { work.cancel() }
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
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        let plan = CursorQuitPolicy.plan(
            keepCursorOnQuit: keepCursorOnQuit,
            hasPendingScale: sliderDebouncer?.hasPending ?? false
        )
        switch plan {
        case .keepCursor:
            eventMerger?.cancel()
        case .flushPendingScaleThenKeepCursor:
            eventMerger?.cancel()
            sliderDebouncer?.flush()
        case .cancelPendingScaleAndRestore:
            eventMerger?.cancel()
            sliderDebouncer?.cancel()
            restoreCursor(clearSelection: false, showErrors: false)
        }
        return .terminateNow
    }

    private func setupStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = item.button {
            if let image = NSImage(systemSymbolName: "pawprint.fill", accessibilityDescription: "猫爪鼠标") {
                image.isTemplate = true
                button.image = image
            } else {
                button.title = "🐾"
            }
            button.toolTip = "猫爪鼠标"
            button.target = self
            button.action = #selector(togglePopover(_:))
            button.sendAction(on: [.leftMouseDown])
        }
        popover.delegate = self
        popover.behavior = .transient
        popover.animates = true
        popover.contentSize = NSSize(width: 292, height: 420)
        statusItem = item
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

    private func performReapplyEvent(_ event: CursorReapplyEvent) {
        guard let keeper else { return }
        if case .failed(let message) = keeper.handle(event) {
            NSLog("PawCursor: 自动重新换上失败：%@", message)
            if popover.isShown {
                model.errorMessage = "自动重新换上失败：\(message)"
            }
        }
    }

    private func reapplyActiveTheme() throws {
        sliderDebouncer?.cancel()
        guard let entry = activeEntry else {
            throw WindowServerError("没有选中的猫爪")
        }
        do {
            try autoreleasepool {
                let theme = try CursorTheme(directory: entry.directory)
                try windowServer().apply(theme, scale: cursorScale)
            }
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            model.errorMessage = nil
            refreshModel()
        } catch {
            hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
            refreshModel()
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
            let image = autoreleasepool { makeThumbnail(for: entry) }
            return PopoverModel.ThemeItem(id: entry.id, name: entry.name, image: image)
        }
    }

    private func makeThumbnail(for entry: CursorThemeCatalog.Entry) -> NSImage? {
        guard let url = entry.previewImageURL(fileManager: fileManager),
              let source = CGImageSourceCreateWithURL(
                url as CFURL,
                [kCGImageSourceShouldCache: false] as CFDictionary
              ) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceThumbnailMaxPixelSize: 64,
            kCGImageSourceCreateThumbnailWithTransform: true
        ]
        guard let thumbnail = CGImageSourceCreateThumbnailAtIndex(
            source, 0, options as CFDictionary
        ) else { return nil }
        return NSImage(cgImage: thumbnail, size: NSSize(width: 32, height: 32))
    }

    private func restoreStoredSelection() {
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        if let saved = preferences.selectedThemeID,
           let entry = entries.first(where: { $0.id == saved }) {
            autoreleasepool {
                do {
                    let theme = try CursorTheme(directory: entry.directory)
                    if try windowServer().isApplied(theme, scale: cursorScale) {
                        activeEntry = entry
                        keeper?.activate(themeID: entry.id)
                    } else {
                        apply(entry, showErrors: false)
                    }
                } catch {
                    NSLog("PawCursor: 接管已保存的猫爪失败：%@", error.localizedDescription)
                }
            }
        }
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        refreshModel()
    }

    private func refreshModel() {
        model.activeEntryID = activeEntry?.id
        model.activeName = activeEntry?.name
        model.cursorScale = cursorScale
        model.keepCursorOnQuit = keepCursorOnQuit
        model.startupEnabled = startupController?.isEnabled ?? false
        model.canRestore = activeEntry != nil || hasActiveSession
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
        reloadEntries()
        hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
        model.errorMessage = nil
        refreshModel()
        NSApp.activate(ignoringOtherApps: true)
        popover.contentViewController = NSHostingController(rootView: PopoverView(model: model))
        popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        installGlobalClickMonitor()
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
        popover.contentViewController = nil
    }

    private func selectTheme(id: String) {
        guard let entry = entries.first(where: { $0.id == id }) else { return }
        sliderDebouncer?.cancel()
        eventMerger?.cancel()
        apply(entry, showErrors: true)
    }

    private func apply(_ entry: CursorThemeCatalog.Entry, showErrors: Bool) {
        autoreleasepool {
            do {
                let theme = try CursorTheme(directory: entry.directory)
                try windowServer().apply(theme, scale: cursorScale)
                activeEntry = entry
                keeper?.activate(themeID: entry.id)
                preferences.selectedThemeID = entry.id
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                model.errorMessage = nil
                refreshModel()
            } catch {
                if showErrors {
                    reportError("换上 \(entry.name) 失败", error)
                } else {
                    NSLog("PawCursor: 换上 \(entry.name) 失败：%@", error.localizedDescription)
                }
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                refreshModel()
            }
        }
    }

    private func setCursorScale(_ value: Double) {
        let quantized = CursorScale.quantized(value)
        cursorScale = quantized
        preferences.cursorScale = quantized
        if abs(model.cursorScale - quantized) > 0.0001 {
            model.cursorScale = quantized
        }
        guard activeEntry != nil else { return }
        sliderDebouncer?.submit { [weak self] in
            self?.applyPendingScale()
        }
    }

    private func applyPendingScale() {
        guard let entry = activeEntry else { return }
        autoreleasepool {
            do {
                let theme = try CursorTheme(directory: entry.directory)
                try windowServer().apply(theme, scale: cursorScale)
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                model.errorMessage = nil
                refreshModel()
            } catch {
                reportError("调整鼠标大小失败", error)
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                refreshModel()
            }
        }
    }

    private func restoreCursor(clearSelection: Bool, showErrors: Bool) {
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
                if clearSelection {
                    preferences.selectedThemeID = nil
                }
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                model.errorMessage = nil
                refreshModel()
            } catch {
                hasActiveSession = WindowServer.hasActiveSession(at: sessionURL)
                refreshModel()
                if showErrors {
                    reportError("还原系统鼠标失败", error)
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
            reportError("设置开机启动失败", error)
        }
        model.startupEnabled = startupController.isEnabled
    }

    private func setKeepCursorOnQuit(_ enabled: Bool) {
        keepCursorOnQuit = enabled
        preferences.keepCursorOnQuit = enabled
        model.keepCursorOnQuit = enabled
    }

    private func reportError(_ title: String, _ error: Error) {
        let message = "\(title)：\(error.localizedDescription)"
        if popover.isShown {
            model.errorMessage = message
        } else {
            NSLog("PawCursor: %@", message)
        }
    }
}
