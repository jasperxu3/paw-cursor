import Foundation

public enum AppearanceMode: String, CaseIterable, Sendable {
    case light
    case dark
}

public enum AppLanguage: String, CaseIterable, Sendable {
    case zhHans
    case en

    /// Follows the system when it is clearly Chinese or English, otherwise
    /// falls back to Simplified Chinese as the product's primary language.
    public static func systemDefault(preferredLanguages: [String] = Locale.preferredLanguages) -> AppLanguage {
        guard let first = preferredLanguages.first?.lowercased() else { return .zhHans }
        if first.hasPrefix("en") { return .en }
        return .zhHans
    }
}

public enum UpdateChannel: String, CaseIterable, Sendable {
    case stable
    case beta
}

public enum CopyKey: String, CaseIterable, Sendable {
    // Header & status
    case headerSettings
    case headerActive
    case headerSystem
    case restoreLabel
    case restoreActive
    // Preview stage
    case stageSystem
    case stageSystemArrow
    case cursorArrow
    case cursorLink
    case cursorText
    case cursorGrab
    case cursorWait
    case cursorDisabled
    // Size card
    case sizeLabel
    case sizeResetWord
    // Settings · behavior
    case groupBehavior
    case launchName
    case launchDesc
    case keepName
    case keepDesc
    // Settings · appearance
    case groupAppearance
    case appearanceName
    case appearanceDesc
    case themeLight
    case themeDark
    // Settings · language
    case groupLanguage
    case languageName
    case languageDesc
    case langZh
    case langEn
    // Settings · directory
    case groupDirectory
    case themeDirName
    case themeDirOpen
    case toastDirOpen
    // Settings · updates
    case groupUpdates
    case channelName
    case channelStable
    case channelBeta
    case channelStableDesc
    case channelBetaDesc
    // Settings · feedback
    case groupFeedback
    case feedbackName
    case feedbackEmailAction
    case feedbackCopyAction
    case toastEmailCopied
    // Settings · brand
    case brandVersion
    // Footer
    case footerQuit
    case footerUpdateTip
    case footerSettingsLabel
    case footerBackLabel
    case footerSettingsOpen
    case footerSettingsBack
    // Context menu
    case contextOpen
    case contextRestore
    case contextQuit
    // Notices / toasts
    case toastRestored
    case updateChecking
    case updateUpToDate
    case updateFound
    case updateOpened
    case updateFailed
}

/// Presentation of the footer Settings button: gear + Settings on the main
/// page, left chevron + Back on the settings page, sharing the same active
/// style.
public struct FooterSettingsPresentation: Equatable, Sendable {
    public let isActive: Bool
    public let labelKey: CopyKey
    public let helpKey: CopyKey
    public let iconSystemName: String

    public init(isSettingsView: Bool) {
        if isSettingsView {
            isActive = true
            labelKey = .footerBackLabel
            helpKey = .footerSettingsBack
            iconSystemName = "chevron.left"
        } else {
            isActive = false
            labelKey = .footerSettingsLabel
            helpKey = .footerSettingsOpen
            iconSystemName = "gearshape"
        }
    }

    public func label(_ strings: AppStrings) -> String {
        strings[labelKey]
    }
}

/// Bilingual copy for the whole menu bar panel. Kept as a pure value type so
/// the same strings feed both the SwiftUI view and the unit tests.
public struct AppStrings: Sendable {
    public let language: AppLanguage

    public init(language: AppLanguage) {
        self.language = language
    }

    public subscript(_ key: CopyKey) -> String {
        Self.table(for: language)[key] ?? Self.zhTable[key] ?? key.rawValue
    }

    public func text(_ key: CopyKey, arguments: [String: String] = [:]) -> String {
        var value = self[key]
        for (name, replacement) in arguments {
            value = value.replacingOccurrences(of: "{\(name)}", with: replacement)
        }
        return value
    }

    public func pawName(entryID: String, fallback: String) -> String {
        guard let key = Self.builtInKey(forEntryID: entryID) else { return fallback }
        return Self.pawName(forKey: key, language: language) ?? fallback
    }

    public static func builtInKey(forEntryID id: String) -> String? {
        guard id.hasPrefix("builtin:") else { return nil }
        var key = String(id.dropFirst("builtin:".count))
        if key.hasSuffix(".cape") { key.removeLast(5) }
        return key
    }

    public static func pawName(forKey key: String, language: AppLanguage) -> String? {
        switch language {
        case .zhHans: zhPawNames[key]
        case .en: enPawNames[key]
        }
    }

    public static let recommendedPawOrder = [
        "orange", "black", "calico", "tuxedo", "blue-white",
        "white", "silver-tabby", "siamese"
    ]

    public static let zhPawNames: [String: String] = [
        "orange": "橘猫爪",
        "black": "黑猫爪",
        "calico": "三花爪",
        "tuxedo": "奶牛猫爪",
        "blue-white": "蓝白手套爪",
        "white": "白猫粉爪",
        "silver-tabby": "银虎斑爪",
        "siamese": "暹罗爪"
    ]

    public static let enPawNames: [String: String] = [
        "orange": "Orange Tabby",
        "black": "Black Cat",
        "calico": "Calico",
        "tuxedo": "Tuxedo",
        "blue-white": "Blue Bicolor",
        "white": "Snow Pink",
        "silver-tabby": "Silver Tabby",
        "siamese": "Siamese"
    ]

    public static let zhTable: [CopyKey: String] = [
        .headerSettings: "通用设置",
        .headerActive: "全局猫爪已开启",
        .headerSystem: "系统原生鼠标",
        .restoreLabel: "还原系统鼠标",
        .restoreActive: "已是系统鼠标",
        .stageSystem: "系统原生鼠标",
        .stageSystemArrow: "系统箭头",
        .cursorArrow: "默认",
        .cursorLink: "链接",
        .cursorText: "文字",
        .cursorGrab: "抓取",
        .cursorWait: "等待",
        .cursorDisabled: "禁用",
        .sizeLabel: "指针尺寸",
        .sizeResetWord: "复位",
        .groupBehavior: "行为",
        .launchName: "开机自动启动",
        .launchDesc: "登录后自动运行",
        .keepName: "退出时保留猫爪",
        .keepDesc: "退出后零后台，重启保持需开自启",
        .groupAppearance: "外观",
        .appearanceName: "外观模式",
        .appearanceDesc: "实时切换深浅外观",
        .themeLight: "浅色模式",
        .themeDark: "暗色模式",
        .groupLanguage: "语言 / Language",
        .languageName: "界面语言",
        .languageDesc: "实时切换中文与 English 界面文案",
        .langZh: "中文",
        .langEn: "English",
        .groupDirectory: "目录",
        .themeDirName: "自定义猫爪目录",
        .themeDirOpen: "打开文件夹",
        .toastDirOpen: "已打开猫爪目录",
        .groupUpdates: "更新",
        .channelName: "更新通道",
        .channelStable: "稳定版",
        .channelBeta: "测试版",
        .channelStableDesc: "更稳定",
        .channelBetaDesc: "体验新功能，可能不稳定",
        .groupFeedback: "反馈",
        .feedbackName: "问题反馈",
        .feedbackEmailAction: "邮件反馈",
        .feedbackCopyAction: "复制邮箱",
        .toastEmailCopied: "已复制邮箱",
        .brandVersion: "v1.4.0",
        .footerQuit: "退出应用",
        .footerUpdateTip: "软件更新",
        .footerSettingsLabel: "设置",
        .footerBackLabel: "返回",
        .footerSettingsOpen: "打开设置",
        .footerSettingsBack: "返回猫爪主页",
        .contextOpen: "打开小视窗",
        .contextRestore: "还原系统鼠标",
        .contextQuit: "退出应用",
        .toastRestored: "已还原系统鼠标",
        .updateChecking: "正在检查更新…",
        .updateUpToDate: "已是最新版本 {version}",
        .updateFound: "发现新版本 {version}",
        .updateOpened: "已打开更新下载页",
        .updateFailed: "检查更新失败，请检查网络"
    ]

    public static let enTable: [CopyKey: String] = [
        .headerSettings: "General Settings",
        .headerActive: "Paw Cursor Active",
        .headerSystem: "System Default",
        .restoreLabel: "Restore System",
        .restoreActive: "System Active",
        .stageSystem: "System Default",
        .stageSystemArrow: "System Arrow",
        .cursorArrow: "Default",
        .cursorLink: "Link",
        .cursorText: "Text",
        .cursorGrab: "Grab",
        .cursorWait: "Wait",
        .cursorDisabled: "Blocked",
        .sizeLabel: "Cursor Size",
        .sizeResetWord: "Reset",
        .groupBehavior: "Behavior",
        .launchName: "Launch at Login",
        .launchDesc: "Start automatically after login",
        .keepName: "Keep Cursor on Quit",
        .keepDesc: "Zero background; enable Launch at Login to stay after restart",
        .groupAppearance: "Appearance",
        .appearanceName: "Appearance",
        .appearanceDesc: "Switch Light / Dark instantly",
        .themeLight: "Light",
        .themeDark: "Dark",
        .groupLanguage: "Language",
        .languageName: "Language",
        .languageDesc: "Switch interface language instantly",
        .langZh: "中文",
        .langEn: "English",
        .groupDirectory: "Themes",
        .themeDirName: "Custom Themes",
        .themeDirOpen: "Open Folder",
        .toastDirOpen: "Opened themes folder",
        .groupUpdates: "Updates",
        .channelName: "Update Channel",
        .channelStable: "Stable",
        .channelBeta: "Beta",
        .channelStableDesc: "More stable",
        .channelBetaDesc: "Early features, may be unstable",
        .groupFeedback: "Feedback",
        .feedbackName: "Feedback",
        .feedbackEmailAction: "Email Us",
        .feedbackCopyAction: "Copy Email",
        .toastEmailCopied: "Email copied",
        .brandVersion: "v1.4.0",
        .footerQuit: "Quit App",
        .footerUpdateTip: "Check Updates",
        .footerSettingsLabel: "Settings",
        .footerBackLabel: "Back",
        .footerSettingsOpen: "Open Settings",
        .footerSettingsBack: "Back to Paw Cursor",
        .contextOpen: "Open Panel",
        .contextRestore: "Restore System",
        .contextQuit: "Quit App",
        .toastRestored: "System cursor restored",
        .updateChecking: "Checking for updates…",
        .updateUpToDate: "Already up to date · {version}",
        .updateFound: "New version {version} available",
        .updateOpened: "Opened download page",
        .updateFailed: "Update check failed. Check your connection."
    ]

    public static func table(for language: AppLanguage) -> [CopyKey: String] {
        switch language {
        case .zhHans: zhTable
        case .en: enTable
        }
    }
}
