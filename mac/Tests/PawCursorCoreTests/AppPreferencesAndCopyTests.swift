import Foundation
import XCTest
import PawCursorCore

final class AppPreferencesAndCopyTests: XCTestCase {
    func testNewPreferencesDefaultsAndPersistence() throws {
        let suite = "PawCursorTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }

        let preferences = CursorPreferences(defaults: defaults, defaultLanguage: .zhHans)
        XCTAssertEqual(preferences.appearanceMode, .light)
        XCTAssertEqual(preferences.language, .zhHans)
        XCTAssertEqual(preferences.updateChannel, .stable)
        XCTAssertNil(preferences.selectedThemeID)
        XCTAssertEqual(preferences.cursorScale, 1.0)
        XCTAssertTrue(preferences.keepCursorOnQuit)

        preferences.appearanceMode = .dark
        preferences.language = .en
        preferences.updateChannel = .beta

        let reloaded = CursorPreferences(defaults: try XCTUnwrap(UserDefaults(suiteName: suite)))
        XCTAssertEqual(reloaded.appearanceMode, .dark)
        XCTAssertEqual(reloaded.language, .en)
        XCTAssertEqual(reloaded.updateChannel, .beta)

        let englishDefault = CursorPreferences(
            defaults: UserDefaults(suiteName: "PawCursorTests.\(UUID().uuidString)")!,
            defaultLanguage: .en
        )
        XCTAssertEqual(englishDefault.language, .en)
    }

    func testInvalidStoredPreferenceValuesFallBackToDefaults() throws {
        let suite = "PawCursorTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set("sepia", forKey: "appearanceMode")
        defaults.set("fr", forKey: "language")
        defaults.set("nightly", forKey: "updateChannel")

        let preferences = CursorPreferences(defaults: defaults, defaultLanguage: .zhHans)
        XCTAssertEqual(preferences.appearanceMode, .light)
        XCTAssertEqual(preferences.language, .zhHans)
        XCTAssertEqual(preferences.updateChannel, .stable)
    }

    func testSystemLanguageDefaultDetection() {
        XCTAssertEqual(AppLanguage.systemDefault(preferredLanguages: ["en-US", "zh-Hans"]), .en)
        XCTAssertEqual(AppLanguage.systemDefault(preferredLanguages: ["zh-Hans-CN"]), .zhHans)
        XCTAssertEqual(AppLanguage.systemDefault(preferredLanguages: ["ja-JP", "en-US"]), .zhHans)
        XCTAssertEqual(AppLanguage.systemDefault(preferredLanguages: []), .zhHans)
    }

    func testBilingualDictionaryCoversEveryKeyWithExactCopy() {
        for key in CopyKey.allCases {
            let zh = AppStrings.zhTable[key]
            let en = AppStrings.enTable[key]
            XCTAssertNotNil(zh, "缺少中文文案：\(key)")
            XCTAssertNotNil(en, "缺少英文文案：\(key)")
            XCTAssertFalse(zh?.isEmpty ?? true, "中文文案为空：\(key)")
            XCTAssertFalse(en?.isEmpty ?? true, "英文文案为空：\(key)")
        }
        let zh = AppStrings(language: .zhHans)
        let en = AppStrings(language: .en)
        XCTAssertEqual(zh[.headerSettings], "通用设置")
        XCTAssertEqual(en[.headerSettings], "General Settings")
        XCTAssertEqual(zh[.headerActive], "全局猫爪已开启")
        XCTAssertEqual(en[.headerActive], "Paw Cursor Active")
        XCTAssertEqual(zh[.headerSystem], "系统原生鼠标")
        XCTAssertEqual(en[.headerSystem], "System Default")
        XCTAssertEqual(zh[.restoreLabel], "还原系统鼠标")
        XCTAssertEqual(en[.restoreLabel], "Restore System")
        XCTAssertEqual(zh[.restoreActive], "已是系统鼠标")
        XCTAssertEqual(en[.restoreActive], "System Active")
        XCTAssertEqual(zh[.sizeLabel], "指针尺寸")
        XCTAssertEqual(en[.sizeLabel], "Cursor Size")
        XCTAssertEqual(zh[.launchName], "开机自动启动")
        XCTAssertEqual(en[.launchName], "Launch at Login")
        XCTAssertEqual(zh[.keepName], "退出时保留猫爪")
        XCTAssertEqual(en[.keepName], "Keep Cursor on Quit")
        XCTAssertTrue(zh[.keepDesc].contains("重启保持需开自启"))
        XCTAssertTrue(en[.keepDesc].contains("Launch at Login"))
        XCTAssertEqual(zh[.themeLight], "浅色模式")
        XCTAssertEqual(en[.themeLight], "Light")
        XCTAssertEqual(zh[.themeDark], "暗色模式")
        XCTAssertEqual(en[.themeDark], "Dark")
        XCTAssertEqual(zh[.channelStable], "稳定版")
        XCTAssertEqual(en[.channelStable], "Stable")
        XCTAssertEqual(zh[.channelBeta], "测试版")
        XCTAssertEqual(en[.channelBeta], "Beta")
        XCTAssertEqual(zh[.channelStableDesc], "更稳定")
        XCTAssertEqual(en[.channelStableDesc], "More stable")
        XCTAssertEqual(zh[.channelBetaDesc], "体验新功能，可能不稳定")
        XCTAssertEqual(en[.channelBetaDesc], "Early features, may be unstable")
        XCTAssertEqual(zh[.feedbackEmailAction], "邮件反馈")
        XCTAssertEqual(en[.feedbackEmailAction], "Email Us")
        XCTAssertEqual(zh[.feedbackCopyAction], "复制邮箱")
        XCTAssertEqual(en[.feedbackCopyAction], "Copy Email")
        XCTAssertEqual(zh[.footerQuit], "退出应用")
        XCTAssertEqual(en[.footerQuit], "Quit App")
        XCTAssertEqual(zh[.footerUpdateTip], "软件更新")
        XCTAssertEqual(en[.footerUpdateTip], "Check Updates")
        XCTAssertEqual(zh[.footerSettingsLabel], "设置")
        XCTAssertEqual(en[.footerSettingsLabel], "Settings")
        XCTAssertEqual(zh[.footerBackLabel], "返回")
        XCTAssertEqual(en[.footerBackLabel], "Back")
        XCTAssertEqual(zh[.contextOpen], "打开小视窗")
        XCTAssertEqual(en[.contextOpen], "Open Panel")
        XCTAssertEqual(zh[.contextRestore], "还原系统鼠标")
        XCTAssertEqual(en[.contextRestore], "Restore System")
        XCTAssertEqual(zh[.contextQuit], "退出应用")
        XCTAssertEqual(en[.contextQuit], "Quit App")
        XCTAssertEqual(zh[.brandVersion], "v1.4.0")
        XCTAssertEqual(zh.text(.updateUpToDate, arguments: ["version": "v1.4.0"]), "已是最新版本 v1.4.0")
        XCTAssertEqual(
            en.text(.updateFound, arguments: ["version": "v1.5.0"]),
            "New version v1.5.0 available"
        )
    }

    func testEightBuiltInPawNamesInChineseAndEnglish() {
        XCTAssertEqual(AppStrings.recommendedPawOrder.count, 8)
        XCTAssertEqual(AppStrings.recommendedPawOrder, CursorThemeCatalog.recommendedBuiltInOrder)
        let expectedZh = [
            "orange": "橘猫爪", "black": "黑猫爪", "calico": "三花爪",
            "tuxedo": "奶牛猫爪", "blue-white": "蓝白手套爪", "white": "白猫粉爪",
            "silver-tabby": "银虎斑爪", "siamese": "暹罗爪"
        ]
        let expectedEn = [
            "orange": "Orange Tabby", "black": "Black Cat", "calico": "Calico",
            "tuxedo": "Tuxedo", "blue-white": "Blue Bicolor", "white": "Snow Pink",
            "silver-tabby": "Silver Tabby", "siamese": "Siamese"
        ]
        XCTAssertEqual(AppStrings.zhPawNames, expectedZh)
        XCTAssertEqual(AppStrings.enPawNames, expectedEn)
        for key in AppStrings.recommendedPawOrder {
            XCTAssertEqual(AppStrings.pawName(forKey: key, language: .zhHans), expectedZh[key])
            XCTAssertEqual(AppStrings.pawName(forKey: key, language: .en), expectedEn[key])
        }
        XCTAssertEqual(
            AppStrings(language: .en).pawName(entryID: "builtin:orange", fallback: "橘猫爪"),
            "Orange Tabby"
        )
        XCTAssertEqual(
            AppStrings(language: .zhHans).pawName(entryID: "builtin:blue-white.cape", fallback: "x"),
            "蓝白手套爪"
        )
        XCTAssertEqual(
            AppStrings(language: .en).pawName(entryID: "user:custom", fallback: "我的猫爪"),
            "我的猫爪"
        )
        XCTAssertEqual(AppStrings.builtInKey(forEntryID: "builtin:silver-tabby"), "silver-tabby")
        XCTAssertNil(AppStrings.builtInKey(forEntryID: "user:silver-tabby"))
    }

    func testBrandConstantsMatchSpec() {
        XCTAssertEqual(Brand.productName, "Paw Cursor")
        XCTAssertEqual(Brand.author, "by Meowhile")
        XCTAssertEqual(Brand.feedbackEmail, "jasperxu3@gmail.com")
        XCTAssertEqual(Brand.version, "1.4.0")
        XCTAssertEqual(Brand.versionDisplay, "v1.4.0")
        XCTAssertEqual(Brand.githubRepository, "jasperxu3/paw-cursor")
        XCTAssertEqual(Brand.mailtoURL.absoluteString, "mailto:jasperxu3@gmail.com?subject=Paw%20Cursor%20Feedback")
    }

    func testFooterSettingsButtonSwitchesBetweenSettingsAndBack() {
        let zh = AppStrings(language: .zhHans)
        let en = AppStrings(language: .en)

        let main = FooterSettingsPresentation(isSettingsView: false)
        XCTAssertFalse(main.isActive)
        XCTAssertEqual(main.labelKey, .footerSettingsLabel)
        XCTAssertEqual(main.helpKey, .footerSettingsOpen)
        XCTAssertEqual(main.iconSystemName, "gearshape")
        XCTAssertEqual(main.label(zh), "设置")
        XCTAssertEqual(main.label(en), "Settings")

        let settings = FooterSettingsPresentation(isSettingsView: true)
        XCTAssertTrue(settings.isActive)
        XCTAssertEqual(settings.labelKey, .footerBackLabel)
        XCTAssertEqual(settings.helpKey, .footerSettingsBack)
        XCTAssertEqual(settings.iconSystemName, "chevron.left")
        XCTAssertEqual(settings.label(zh), "返回")
        XCTAssertEqual(settings.label(en), "Back")
        XCTAssertNotEqual(main.iconSystemName, settings.iconSystemName)
        XCTAssertNotEqual(main.label(zh), settings.label(zh))
    }
}
