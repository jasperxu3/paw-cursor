import AppKit
import Combine
import Foundation
import PawCursorCore

@MainActor
final class PopoverModel: ObservableObject {
    enum ViewKind {
        case main
        case settings
    }

    struct ThemeItem: Identifiable {
        let id: String
        let fallbackName: String
        let image: NSImage?
        let offset: OpticalCenterOffset
    }

    @Published var items: [ThemeItem] = []
    @Published var activeEntryID: String?
    @Published var activeFallbackName: String?
    @Published var cursorScale: Double = CursorScale.defaultScale
    @Published var keepCursorOnQuit = true
    @Published var startupEnabled = false
    @Published var appearanceMode: AppearanceMode = .light
    @Published var language: AppLanguage = .zhHans
    @Published var updateChannel: UpdateChannel = .stable
    @Published var canRestore = false
    @Published var view: ViewKind = .main
    @Published var previewState: CursorPreviewState = .arrow
    @Published var previewImages: [CursorPreviewState: LoadedPreviewImage] = [:]
    @Published var waitAnimation: LoadedPreviewAnimation?
    @Published var bannerMessage: String?
    @Published var bannerIsError = false
    @Published var toastMessage: String?
    @Published var updateIndicator = UpdateIndicatorState()
    @Published var userPawsPath = ""

    var onSelectTheme: ((String) -> Void)?
    var onScaleChange: ((Double) -> Void)?
    var onRestore: (() -> Void)?
    var onStartupChange: ((Bool) -> Void)?
    var onKeepChange: ((Bool) -> Void)?
    var onAppearanceChange: ((AppearanceMode) -> Void)?
    var onLanguageChange: ((AppLanguage) -> Void)?
    var onUpdateChannelChange: ((UpdateChannel) -> Void)?
    var onOpenDirectory: (() -> Void)?
    var onEmailFeedback: (() -> Void)?
    var onCopyEmail: (() -> Void)?
    var onCheckUpdates: (() -> Void)?
    var onQuit: (() -> Void)?

    private var bannerTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?

    var strings: AppStrings { AppStrings(language: language) }
    var isSystemState: Bool { activeEntryID == nil }
    var isCheckingUpdates: Bool { updateIndicator.isChecking }
    var updateAvailableVersion: String? { updateIndicator.availableUpdateVersion }
    var showsUpdateIcon: Bool { updateIndicator.showsUpdateIcon }
    var footerSettingsPresentation: FooterSettingsPresentation {
        FooterSettingsPresentation(isSettingsView: view == .settings)
    }

    func activeName(_ strings: AppStrings) -> String {
        guard let id = activeEntryID else { return strings[.stageSystem] }
        return strings.pawName(entryID: id, fallback: activeFallbackName ?? id)
    }

    func itemName(_ item: ThemeItem, strings: AppStrings) -> String {
        strings.pawName(entryID: item.id, fallback: item.fallbackName)
    }

    func selectTheme(_ id: String) {
        onSelectTheme?(id)
    }

    func updateScale(_ value: Double) {
        let quantized = CursorScale.quantized(value)
        guard abs(cursorScale - quantized) > 0.0001 else { return }
        cursorScale = quantized
        onScaleChange?(quantized)
    }

    func resetScale() {
        updateScale(CursorScale.defaultScale)
    }

    func selectPreviewState(_ state: CursorPreviewState) {
        guard !isSystemState else { return }
        previewState = state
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

    func setAppearance(_ mode: AppearanceMode) {
        guard appearanceMode != mode else { return }
        appearanceMode = mode
        onAppearanceChange?(mode)
    }

    func setLanguage(_ language: AppLanguage) {
        guard self.language != language else { return }
        self.language = language
        onLanguageChange?(language)
    }

    func setUpdateChannel(_ channel: UpdateChannel) {
        guard updateChannel != channel else { return }
        updateChannel = channel
        onUpdateChannelChange?(channel)
    }

    func toggleSettings() {
        view = view == .settings ? .main : .settings
    }

    func openDirectory() {
        onOpenDirectory?()
    }

    func emailFeedback() {
        onEmailFeedback?()
    }

    func copyEmail() {
        onCopyEmail?()
    }

    func checkUpdates() {
        onCheckUpdates?()
    }

    func beginUpdateCheck() {
        updateIndicator.beginCheck()
    }

    func applyUpdateCheckResult(_ result: UpdateCheckResult) {
        updateIndicator.apply(result)
    }

    func failUpdateCheck() {
        updateIndicator.fail()
    }

    func resetUpdateForChannelChange() {
        updateIndicator.resetForChannelChange()
    }

    func requestQuit() {
        onQuit?()
    }

    func showBanner(_ message: String, isError: Bool = false, autoDismiss: Bool = true) {
        bannerTask?.cancel()
        bannerMessage = message
        bannerIsError = isError
        guard autoDismiss else { return }
        bannerTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 3_800_000_000)
            guard !Task.isCancelled else { return }
            self?.bannerMessage = nil
            self?.bannerIsError = false
        }
    }

    func dismissBanner() {
        bannerTask?.cancel()
        bannerMessage = nil
        bannerIsError = false
    }

    func showToast(_ message: String) {
        toastTask?.cancel()
        toastMessage = message
        toastTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 2_100_000_000)
            guard !Task.isCancelled else { return }
            self?.toastMessage = nil
        }
    }

    func clearTransientState() {
        bannerTask?.cancel()
        bannerTask = nil
        toastTask?.cancel()
        toastTask = nil
        bannerMessage = nil
        bannerIsError = false
        toastMessage = nil
        clearPreviewCache()
        updateIndicator.cancelChecking()
    }

    /// Releases decoded preview-stage frames (including the selected skin's
    /// 24-frame `wait` animation) without touching persistent UI state.
    func clearPreviewCache() {
        previewImages = [:]
        waitAnimation = nil
        previewState = .arrow
    }
}
