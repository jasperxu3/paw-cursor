import AppKit
import Foundation
import PawCursorCore
import PawCursorKit
import ServiceManagement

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
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private static let selectedThemeKey = "selectedThemeID"

    private let fileManager = FileManager.default
    private let userPawsDirectory: URL
    private let sessionURL: URL
    private let menu = NSMenu()
    private var statusItem: NSStatusItem?
    private var entries: [CursorThemeCatalog.Entry] = []
    private var activeEntry: CursorThemeCatalog.Entry?
    private var activeTheme: CursorTheme?
    private var server: WindowServer?
    private var keeper: CursorKeeper?
    private var startupController: StartupController?

    override init() {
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
        restoreCursor(clearSelection: false, showErrors: false)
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
        }
        menu.delegate = self
        menu.autoenablesItems = false
        item.menu = menu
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
        handleReapplyEvent(.displayChanged)
    }

    @objc private func systemWoke(_ notification: Notification) {
        handleReapplyEvent(.wake)
    }

    @objc private func sessionBecameActive(_ notification: Notification) {
        handleReapplyEvent(.sessionBecameActive)
    }

    private func handleReapplyEvent(_ event: CursorReapplyEvent) {
        guard let keeper else { return }
        if case .failed(let message) = keeper.handle(event) {
            NSLog("PawCursor: 自动重新换上失败：\(message)")
        }
    }

    private func reapplyActiveTheme() throws {
        guard let theme = activeTheme else {
            throw WindowServerError("没有选中的猫爪")
        }
        try windowServer().apply(theme)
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
    }

    private func restoreStoredSelection() {
        guard let saved = UserDefaults.standard.string(forKey: Self.selectedThemeKey),
              let entry = entries.first(where: { $0.id == saved }) else { return }
        apply(entry, showErrors: false)
    }

    func menuWillOpen(_ menu: NSMenu) {
        reloadEntries()
        menu.removeAllItems()
        for entry in entries {
            let item = NSMenuItem(
                title: entry.name, action: #selector(selectTheme(_:)), keyEquivalent: ""
            )
            item.target = self
            item.representedObject = entry.id
            item.state = activeEntry?.id == entry.id ? .on : .off
            item.isEnabled = true
            menu.addItem(item)
        }
        if entries.isEmpty {
            let empty = NSMenuItem(title: "没有可用的猫爪", action: nil, keyEquivalent: "")
            empty.isEnabled = false
            menu.addItem(empty)
        }
        menu.addItem(.separator())

        let restoreItem = NSMenuItem(
            title: "还原系统鼠标", action: #selector(restoreAction(_:)), keyEquivalent: ""
        )
        restoreItem.target = self
        restoreItem.isEnabled = true
        menu.addItem(restoreItem)

        let startupItem = NSMenuItem(
            title: "开机时启动", action: #selector(toggleStartup(_:)), keyEquivalent: ""
        )
        startupItem.target = self
        startupItem.state = (startupController?.isEnabled ?? false) ? .on : .off
        startupItem.isEnabled = true
        menu.addItem(startupItem)
        menu.addItem(.separator())

        let quitItem = NSMenuItem(
            title: "退出", action: #selector(quitAction(_:)), keyEquivalent: ""
        )
        quitItem.target = self
        quitItem.isEnabled = true
        menu.addItem(quitItem)
    }

    @objc private func selectTheme(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? String,
              let entry = entries.first(where: { $0.id == id }) else { return }
        apply(entry, showErrors: true)
    }

    private func apply(_ entry: CursorThemeCatalog.Entry, showErrors: Bool) {
        do {
            let theme = try CursorTheme(directory: entry.directory)
            try windowServer().apply(theme)
            activeEntry = entry
            activeTheme = theme
            keeper?.activate(themeID: entry.id)
            UserDefaults.standard.set(entry.id, forKey: Self.selectedThemeKey)
            updateSelectionStates()
        } catch {
            if showErrors {
                showAlert("换上猫爪失败", error)
            } else {
                NSLog("PawCursor: 换上 \(entry.name) 失败：\(error.localizedDescription)")
            }
        }
    }

    @objc private func restoreAction(_ sender: NSMenuItem) {
        restoreCursor(clearSelection: true, showErrors: true)
    }

    private func restoreCursor(clearSelection: Bool, showErrors: Bool) {
        guard activeEntry != nil || clearSelection else { return }
        do {
            try windowServer().restore()
            activeEntry = nil
            activeTheme = nil
            keeper?.deactivate()
            if clearSelection {
                UserDefaults.standard.removeObject(forKey: Self.selectedThemeKey)
            }
            updateSelectionStates()
        } catch {
            if showErrors {
                showAlert("还原系统鼠标失败", error)
            } else {
                NSLog("PawCursor: 还原系统鼠标失败：\(error.localizedDescription)")
            }
        }
    }

    private func updateSelectionStates() {
        for item in menu.items {
            guard let id = item.representedObject as? String else { continue }
            item.state = activeEntry?.id == id ? .on : .off
        }
    }

    @objc private func toggleStartup(_ sender: NSMenuItem) {
        guard let startupController else { return }
        do {
            try startupController.toggle()
            sender.state = startupController.isEnabled ? .on : .off
        } catch {
            sender.state = startupController.isEnabled ? .on : .off
            showAlert("设置开机启动失败", error)
        }
    }

    @objc private func quitAction(_ sender: NSMenuItem) {
        NSApp.terminate(nil)
    }

    private func showAlert(_ title: String, _ error: Error) {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = error.localizedDescription
        alert.alertStyle = .warning
        alert.addButton(withTitle: "好")
        NSApp.activate(ignoringOtherApps: true)
        alert.runModal()
    }
}
