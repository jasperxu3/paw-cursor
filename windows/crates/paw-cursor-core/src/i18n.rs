use crate::config::Language;
use crate::theme::BUILTIN_ORDER;

/// Chinese / English display names for the eight built-in paws (`ui-redesign-v1` §6).
pub const BUILTIN_NAMES: [(&str, &str, &str); 8] = [
    ("orange", "橘猫爪", "Orange Tabby"),
    ("black", "黑猫爪", "Black Cat"),
    ("calico", "三花爪", "Calico"),
    ("tuxedo", "奶牛猫爪", "Tuxedo"),
    ("blue-white", "蓝白手套爪", "Blue Bicolor"),
    ("white", "白猫粉爪", "Snow Pink"),
    ("silver-tabby", "银虎斑爪", "Silver Tabby"),
    ("siamese", "暹罗爪", "Siamese"),
];

pub fn builtin_theme_name(id: &str, lang: Language) -> Option<&'static str> {
    BUILTIN_NAMES
        .iter()
        .find(|(theme_id, _, _)| *theme_id == id)
        .map(|(_, zh, en)| match lang {
            Language::Zh => *zh,
            Language::En => *en,
        })
}

pub fn builtin_theme_names(lang: Language) -> Vec<(&'static str, &'static str)> {
    BUILTIN_ORDER
        .iter()
        .map(|id| {
            let name = builtin_theme_name(id, lang).unwrap_or(id);
            (*id, name)
        })
        .collect()
}

/// Resolve a theme's display name: built-ins follow the active language,
/// custom themes keep the `name` from their own `paw.json`.
pub fn theme_display_name<'a>(
    id: &str,
    manifest_name: &'a str,
    lang: Language,
) -> &'a str
where
    Language: Sized,
{
    if let Some(name) = builtin_theme_name(id, lang) {
        // Built-in names are 'static; coerce to the requested lifetime.
        let leaked: &'a str = string_lifetime(name);
        leaked
    } else {
        manifest_name
    }
}

fn string_lifetime<'a>(value: &'static str) -> &'a str {
    value
}

/// UI copy dictionary. Missing keys fall back to the key itself so tests and
/// layout debugging never panic.
pub fn tr<'a>(lang: Language, key: &'a str) -> &'a str {
    match lang {
        Language::Zh => zh(key),
        Language::En => en(key),
    }
}

/// One-line error banner text for apply/restore failures: put the key
/// information first (operation + Win32 error code when known), then the log
/// hint before the potentially long detail so it is never truncated away.
pub fn format_cursor_failure(
    lang: Language,
    restore: bool,
    code: Option<u32>,
    detail: &str,
) -> String {
    let head = tr(lang, if restore { "error.restore" } else { "error.apply" });
    let hint = tr(lang, "error.details.log");
    let detail = detail.trim().trim_end_matches(['。', '.', ';', '；']);
    match (lang, code) {
        (Language::Zh, Some(code)) => format!("{head}（错误 {code}，{hint}）：{detail}"),
        (Language::Zh, None) => format!("{head}（{hint}）：{detail}"),
        (Language::En, Some(code)) => format!("{head} (error {code}, {hint}): {detail}"),
        (Language::En, None) => format!("{head} ({hint}): {detail}"),
    }
}

#[rustfmt::skip]
fn zh<'a>(key: &'a str) -> &'a str {
    match key {
        "brand.name" => "Paw Cursor",
        "brand.by" => "by Meowhile",
        "version" => "v1.4.0",
        "head.active" => "全局猫爪已开启",
        "head.system" => "系统原生鼠标",
        "head.settings" => "通用设置",
        "restore.label" => "还原系统鼠标",
        "restore.active" => "已是系统鼠标",
        "restore.title" => "还原系统鼠标",
        "restore.title.active" => "当前已是系统鼠标",
        "stage.system" => "系统原生鼠标",
        "stage.system.arrow" => "系统箭头",
        "cursor.arrow" => "默认",
        "cursor.link" => "链接",
        "cursor.text" => "文字",
        "cursor.grab" => "抓取",
        "cursor.wait" => "等待",
        "cursor.disabled" => "禁用",
        "size.label" => "指针尺寸",
        "size.reset.word" => "",
        "size.reset.pt" => "1.0×",
        "size.reset.title" => "复位到 1.0×（32 pt）",
        "size.reset.title.current" => "当前已是 1.0×（32 pt）",
        "size.aria" => "指针尺寸控制",
        "group.behavior" => "行为",
        "set.launch.name" => "开机自动启动",
        "set.launch.desc" => "登录后自动运行",
        "set.keep.name" => "退出时保留猫爪",
        "set.keep.desc" => "退出后零后台，重启仍生效",
        "group.appearance" => "外观",
        "set.appearance.name" => "外观模式",
        "set.appearance.desc" => "实时切换深浅外观",
        "theme.light" => "浅色模式",
        "theme.dark" => "暗色模式",
        "group.language" => "语言 / Language",
        "set.language.name" => "界面语言",
        "set.language.desc" => "实时切换中文与 English 界面文案",
        "group.directory" => "目录",
        "set.themeDir.name" => "自定义猫爪目录",
        "themeDir.open" => "打开文件夹",
        "group.update" => "更新",
        "set.channel.name" => "更新通道",
        "channel.stable" => "稳定版",
        "channel.beta" => "测试版",
        "channel.stable.desc" => "更稳定",
        "channel.beta.desc" => "体验新功能，可能不稳定",
        "update.check.name" => "检查更新",
        "update.check.btn" => "检查更新",
        "update.current" => "当前 ",
        "update.checking.name" => "正在检查更新…",
        "update.checking.desc" => "正在比对版本",
        "update.checking.btn" => "检查中",
        "update.uptodate.name" => "已是最新版本",
        "update.uptodate.btn" => "再次检查",
        "update.found.name" => "发现新版本",
        "update.found.btn" => "下载更新",
        "update.failed.name" => "检查更新失败",
        "update.failed.desc" => "无法连接 GitHub Releases",
        "update.failed.btn" => "重试",
        "group.feedback" => "反馈",
        "set.feedback.name" => "问题反馈",
        "feedback.email.btn" => "邮件反馈",
        "feedback.email.title" => "唤起邮件反馈",
        "feedback.copy.btn" => "复制邮箱",
        "feedback.copy.title" => "复制 jasperxu3@gmail.com",
        "foot.quit" => "退出应用",
        "foot.settings.open" => "打开设置",
        "foot.settings.back" => "返回猫爪主页",
        "foot.settings.label" => "设置",
        "foot.settings.back.label" => "返回",
        "foot.update.tip" => "软件更新",
        "tray.hint.title" => "猫爪鼠标在这里运行",
        "tray.hint.body" => "点击猫爪图标打开面板，右键可退出。",
        "toast.restored" => "已还原系统鼠标",
        "toast.alreadySystem" => "当前已是系统鼠标",
        "toast.sizeReset" => "已复位到 1.0× · 32 pt",
        "toast.sizeAlready" => "当前已是 1.0× · 32 pt",
        "toast.emailOpen" => "已唤起邮件反馈",
        "toast.emailCopied" => "已复制邮箱",
        "toast.dirOpen" => "已打开猫爪目录",
        "toast.latest" => "已是最新版本",
        "toast.newVersion" => "发现新版本",
        "toast.updateFailed" => "检查更新失败，请稍后再试",
        "toast.launchFailed" => "开机自动启动设置失败",
        "toast.keepSaved" => "已更新退出偏好",
        "ctx.open" => "打开小视窗",
        "ctx.restore" => "还原系统鼠标",
        "ctx.quit" => "退出应用",
        "error.prefix" => "操作失败：",
        "error.apply" => "换肤失败",
        "error.restore" => "还原失败",
        "error.details.log" => "详情见日志",
        "banner.update" => "软件更新",
        _ => key,
    }
}

#[rustfmt::skip]
fn en<'a>(key: &'a str) -> &'a str {
    match key {
        "brand.name" => "Paw Cursor",
        "brand.by" => "by Meowhile",
        "version" => "v1.4.0",
        "head.active" => "Paw Cursor Active",
        "head.system" => "System Default",
        "head.settings" => "General Settings",
        "restore.label" => "Restore System",
        "restore.active" => "System Active",
        "restore.title" => "Restore System",
        "restore.title.active" => "Already using the system cursor",
        "stage.system" => "System Default",
        "stage.system.arrow" => "System Arrow",
        "cursor.arrow" => "Default",
        "cursor.link" => "Link",
        "cursor.text" => "Text",
        "cursor.grab" => "Grab",
        "cursor.wait" => "Wait",
        "cursor.disabled" => "Blocked",
        "size.label" => "Cursor Size",
        "size.reset.word" => "Reset",
        "size.reset.pt" => "1.0×",
        "size.reset.title" => "Reset to 1.0× (32 pt)",
        "size.reset.title.current" => "Already at 1.0× (32 pt)",
        "size.aria" => "Cursor size control",
        "group.behavior" => "Behavior",
        "set.launch.name" => "Launch at Login",
        "set.launch.desc" => "Start automatically after login",
        "set.keep.name" => "Keep Cursor on Quit",
        "set.keep.desc" => "Zero background processes; stays active after relaunch",
        "group.appearance" => "Appearance",
        "set.appearance.name" => "Appearance",
        "set.appearance.desc" => "Switch Light / Dark instantly",
        "theme.light" => "Light",
        "theme.dark" => "Dark",
        "group.language" => "Language",
        "set.language.name" => "Language",
        "set.language.desc" => "Switch interface language instantly",
        "group.directory" => "Themes",
        "set.themeDir.name" => "Custom Themes",
        "themeDir.open" => "Open Folder",
        "group.update" => "Updates",
        "set.channel.name" => "Update Channel",
        "channel.stable" => "Stable",
        "channel.beta" => "Beta",
        "channel.stable.desc" => "More stable",
        "channel.beta.desc" => "Early features, may be unstable",
        "update.check.name" => "Check for Updates",
        "update.check.btn" => "Check Now",
        "update.current" => "Current ",
        "update.checking.name" => "Checking for updates…",
        "update.checking.desc" => "Comparing versions",
        "update.checking.btn" => "Checking",
        "update.uptodate.name" => "Up to Date",
        "update.uptodate.btn" => "Check Again",
        "update.found.name" => "New version available",
        "update.found.btn" => "Download Update",
        "update.failed.name" => "Update check failed",
        "update.failed.desc" => "Could not reach GitHub Releases",
        "update.failed.btn" => "Retry",
        "group.feedback" => "Feedback",
        "set.feedback.name" => "Feedback",
        "feedback.email.btn" => "Email Us",
        "feedback.email.title" => "Open email feedback",
        "feedback.copy.btn" => "Copy Email",
        "feedback.copy.title" => "Copy jasperxu3@gmail.com",
        "foot.quit" => "Quit App",
        "foot.settings.open" => "Open Settings",
        "foot.settings.back" => "Back to Paw Cursor",
        "foot.settings.label" => "Settings",
        "foot.settings.back.label" => "Back",
        "foot.update.tip" => "Check Updates",
        "tray.hint.title" => "Paw Cursor is running here",
        "tray.hint.body" => "Click the paw icon to open the panel. Right-click to quit.",
        "toast.restored" => "System cursor restored",
        "toast.alreadySystem" => "Already using the system cursor",
        "toast.sizeReset" => "Reset to 1.0× · 32 pt",
        "toast.sizeAlready" => "Already 1.0× · 32 pt",
        "toast.emailOpen" => "Email client opened",
        "toast.emailCopied" => "Email copied",
        "toast.dirOpen" => "Opened themes folder",
        "toast.latest" => "Already up to date",
        "toast.newVersion" => "New version available",
        "toast.updateFailed" => "Update check failed, try again later",
        "toast.launchFailed" => "Could not update launch at login",
        "toast.keepSaved" => "Quit preference saved",
        "ctx.open" => "Open Panel",
        "ctx.restore" => "Restore System",
        "ctx.quit" => "Quit App",
        "error.prefix" => "Operation failed: ",
        "error.apply" => "Apply failed",
        "error.restore" => "Restore failed",
        "error.details.log" => "see log for details",
        "banner.update" => "Check Updates",
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_builtin_names_cover_both_languages() {
        let zh = builtin_theme_names(Language::Zh);
        let en = builtin_theme_names(Language::En);
        assert_eq!(zh.len(), 8);
        assert_eq!(en.len(), 8);
        let expected_zh = [
            "橘猫爪",
            "黑猫爪",
            "三花爪",
            "奶牛猫爪",
            "蓝白手套爪",
            "白猫粉爪",
            "银虎斑爪",
            "暹罗爪",
        ];
        let expected_en = [
            "Orange Tabby",
            "Black Cat",
            "Calico",
            "Tuxedo",
            "Blue Bicolor",
            "Snow Pink",
            "Silver Tabby",
            "Siamese",
        ];
        for (index, id) in BUILTIN_ORDER.iter().enumerate() {
            assert_eq!(zh[index].0, *id);
            assert_eq!(zh[index].1, expected_zh[index]);
            assert_eq!(en[index].1, expected_en[index]);
            assert_eq!(builtin_theme_name(id, Language::Zh), Some(expected_zh[index]));
            assert_eq!(builtin_theme_name(id, Language::En), Some(expected_en[index]));
        }
        assert_eq!(builtin_theme_name("custom-paw", Language::Zh), None);
    }

    #[test]
    fn ui_dictionary_is_bilingual_and_complete() {
        for key in [
            "head.active",
            "head.system",
            "restore.label",
            "restore.active",
            "foot.quit",
            "foot.settings.back.label",
            "foot.update.tip",
            "tray.hint.title",
            "tray.hint.body",
            "set.launch.name",
            "set.keep.name",
            "channel.stable",
            "channel.beta",
            "feedback.copy.btn",
        ] {
            let zh_text = tr(Language::Zh, key);
            let en_text = tr(Language::En, key);
            assert_ne!(zh_text, key, "missing zh key {key}");
            assert_ne!(en_text, key, "missing en key {key}");
            assert_ne!(zh_text, en_text, "untranslated key {key}");
        }
        assert_eq!(tr(Language::Zh, "head.settings"), "通用设置");
        assert_eq!(tr(Language::En, "head.settings"), "General Settings");
        assert_eq!(tr(Language::Zh, "restore.label"), "还原系统鼠标");
        assert_eq!(tr(Language::En, "restore.label"), "Restore System");
        assert_eq!(theme_display_name("orange", "Ignored", Language::Zh), "橘猫爪");
        assert_eq!(theme_display_name("orange", "Ignored", Language::En), "Orange Tabby");
        assert_eq!(theme_display_name("my-paw", "My Paw", Language::En), "My Paw");
    }

    #[test]
    fn cursor_failure_banner_puts_operation_and_error_code_first() {
        assert_eq!(
            format_cursor_failure(Language::Zh, false, Some(87), "光标文件加载失败"),
            "换肤失败（错误 87，详情见日志）：光标文件加载失败"
        );
        assert_eq!(
            format_cursor_failure(Language::Zh, true, Some(5), "访问被拒绝；"),
            "还原失败（错误 5，详情见日志）：访问被拒绝"
        );
        assert_eq!(
            format_cursor_failure(Language::En, false, Some(87), "cursor load failed"),
            "Apply failed (error 87, see log for details): cursor load failed"
        );
        assert_eq!(
            format_cursor_failure(Language::En, true, None, "no backup"),
            "Restore failed (see log for details): no backup"
        );
        assert_eq!(
            format_cursor_failure(Language::Zh, false, None, "未知错误"),
            "换肤失败（详情见日志）：未知错误"
        );
    }
}
