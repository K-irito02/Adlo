//! Small keyed message catalog for `zh-CN` and `en-US`.

use adlo_protocol::Language;

/// Translate a static key. Unknown keys return the key, which makes missing
/// catalog entries visible in tree/screenshot assertions.
pub fn t(lang: Language, key: &'static str) -> &'static str {
    for (entry_key, zh, en) in ENTRIES {
        if *entry_key == key {
            return match lang {
                Language::ZhCn => zh,
                Language::EnUs => en,
            };
        }
    }
    key
}

/// Detect the UI language from `ADLO_LANG`, `LC_ALL` / `LANG`, then default
/// to Simplified Chinese. Both supported locales are explicit.
pub fn detect_system_language() -> Language {
    for key in ["ADLO_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let lower = value.trim().to_ascii_lowercase();
            if lower.starts_with("zh") {
                return Language::ZhCn;
            }
            if lower.starts_with("en") {
                return Language::EnUs;
            }
        }
    }
    Language::ZhCn
}

const ENTRIES: &[(&str, &str, &str)] = &[
    ("app.title", "Adlo", "Adlo"),
    ("conn.connected", "已连接", "Connected"),
    ("conn.connecting", "正在连接…", "Connecting..."),
    ("conn.disconnected", "未连接", "Disconnected"),
    ("conn.error", "连接失败", "Connection failed"),
    ("conn.events", "事件流", "Events"),
    ("conn.events.ok", "已连接", "Connected"),
    ("conn.events.off", "未连接", "Disconnected"),
    ("base.title", "Adlo 基础", "Adlo Foundation"),
    (
        "base.protocol",
        "协议 v1 · 本机回环",
        "Protocol v1 · loopback",
    ),
    ("base.dataDir", "数据目录", "Data directory"),
    ("base.health", "服务健康", "Server health"),
    (
        "base.hint",
        "通过 Effect 连接真实 adlo-server，视图不直接执行 I/O。",
        "Effects connect to the real adlo-server; views never perform I/O.",
    ),
    ("theme.system", "跟随系统", "System"),
    ("theme.light", "亮色", "Light"),
    ("theme.dark", "暗色", "Dark"),
    ("language.zh-CN", "简体中文", "简体中文"),
    ("language.en-US", "English", "English"),
    ("tool.collapseLeft", "折叠左栏", "Collapse leftbar"),
    ("tool.expandLeft", "展开左栏", "Expand leftbar"),
    ("tool.collapseRight", "折叠右栏", "Collapse rightbar"),
    ("tool.expandRight", "展开右栏", "Expand rightbar"),
    ("shell.left.clipboard", "剪贴板历史", "Clipboard History"),
    (
        "shell.left.clipboardEmpty",
        "暂无剪贴板历史",
        "No clipboard history",
    ),
    ("shell.left.sysmon", "系统监控", "System Monitor"),
    ("shell.left.cpu", "CPU", "CPU"),
    ("shell.left.memory", "内存", "Memory"),
    ("shell.center.entry", "入口页", "Entry"),
    (
        "shell.center.hint",
        "打开工作区，或使用右侧面板开始。",
        "Open a workspace, or use the right panel to begin.",
    ),
    ("shell.placeholder", "占位", "Placeholder"),
    ("shell.toolbar", "当前工具", "Current tool"),
    ("tool.files", "文件", "Files"),
    ("tool.changes", "变更", "Changes"),
    ("tool.browser", "浏览器", "Browser"),
    ("tool.terminal", "终端", "Terminal"),
    ("tool.plugins", "插件", "Plugins"),
    ("tool.settings", "设置", "Settings"),
    ("settings.title", "设置", "Settings"),
    ("settings.group.general", "通用", "General"),
    ("settings.group.workspace", "工作区", "Workspace"),
    ("settings.group.storage", "存储", "Storage"),
    ("settings.group.shortcuts", "快捷键", "Shortcuts"),
    ("settings.group.terminal", "终端", "Terminal"),
    ("settings.group.browser", "浏览器", "Browser"),
    ("settings.group.openMethod", "打开方式", "Open method"),
    ("settings.group.dsh", "DSH", "DSH"),
    ("settings.group.opencode", "OpenCode", "OpenCode"),
    ("settings.group.network", "网络", "Network"),
    ("settings.group.environment", "环境", "Environment"),
    ("settings.group.about", "关于", "About"),
    (
        "settings.placeholder",
        "该设置组将在后续切片实现。",
        "This settings group will be implemented in a later slice.",
    ),
    ("settings.general.appearance", "外观", "Appearance"),
    ("settings.general.theme", "主题", "Theme"),
    ("settings.general.language", "语言", "Language"),
    ("settings.general.reset", "重置偏好", "Reset preferences"),
    (
        "settings.general.resetDone",
        "偏好已重置为默认值",
        "Preferences reset to defaults",
    ),
    (
        "settings.general.resetFailed",
        "重置偏好失败",
        "Failed to reset preferences",
    ),
    ("common.retry", "重试", "Retry"),
    ("common.refresh", "刷新", "Refresh"),
    ("common.close", "关闭", "Close"),
    ("common.continue", "继续", "Continue"),
    ("common.cancel", "取消", "Cancel"),
    ("common.loading", "加载中…", "Loading..."),
    ("common.error", "错误", "Error"),
    ("common.unavailable", "服务不可用", "Server unavailable"),
    ("env.title", "环境依赖", "Environment dependencies"),
    (
        "env.loading",
        "正在读取环境状态…",
        "Loading environment status...",
    ),
    ("env.empty", "暂无环境数据", "No environment data yet"),
    ("env.recheckAll", "检测全部", "Recheck all"),
    ("env.source", "来源", "Source"),
    ("env.install", "安装 / 更新", "Install / Update"),
    ("env.uninstall", "卸载", "Uninstall"),
    ("env.savePath", "保存路径", "Save path"),
    ("env.resetDefault", "重置为自动", "Reset to auto"),
    ("env.openWizard", "重新打开首启向导", "Open setup wizard"),
    ("env.customPath", "自定义路径", "Custom path"),
    (
        "env.pathHint",
        "可执行文件或 CEF 分发目录",
        "Executable or CEF distribution directory",
    ),
    ("env.baseline", "基线", "Baseline"),
    ("env.version", "版本", "Version"),
    ("env.versionless", "无版本基线", "Versionless"),
    ("env.status.ready", "就绪", "Ready"),
    ("env.status.outdated", "需更新", "Update required"),
    ("env.status.missing", "未安装", "Not installed"),
    ("env.status.invalid", "无效", "Invalid"),
    ("env.mode.auto", "自动", "Auto"),
    ("env.mode.system", "系统", "System"),
    ("env.mode.host", "宿主托管", "Hosted"),
    ("env.mode.custom", "自定义", "Custom"),
    (
        "env.mode.autoHint",
        "宿主优先 → 系统 → 自定义",
        "Host first → System → Custom",
    ),
    ("env.key.node", "Node.js", "Node.js"),
    ("env.key.git", "Git", "Git"),
    ("env.key.bash", "Bash", "Bash"),
    ("env.key.cef", "CEF", "CEF"),
    ("env.key.dsh", "DSH", "DSH"),
    ("env.key.opencode", "OpenCode", "OpenCode"),
    ("env.task.idle", "空闲", "Idle"),
    ("env.task.running", "运行中", "Running"),
    ("env.task.succeeded", "成功", "Succeeded"),
    ("env.task.failed", "失败", "Failed"),
    ("env.task.cancelled", "已取消", "Cancelled"),
    ("env.task.install", "安装", "Install"),
    ("env.task.uninstall", "卸载", "Uninstall"),
    ("env.task.progress", "进度", "Progress"),
    (
        "env.pathRequired",
        "请先填写自定义路径",
        "Enter a custom path first",
    ),
    (
        "env.sourceFailed",
        "切换来源失败",
        "Failed to change source",
    ),
    (
        "env.installStarted",
        "安装任务已开始",
        "Install task started",
    ),
    (
        "env.uninstallStarted",
        "卸载任务已开始",
        "Uninstall task started",
    ),
    (
        "env.cancelRequested",
        "已请求取消任务",
        "Cancellation requested",
    ),
    ("env.customSaved", "自定义路径已保存", "Custom path saved"),
    (
        "env.recheckDone",
        "环境状态已刷新",
        "Environment status refreshed",
    ),
    (
        "env.offline",
        "服务不可用，无法执行该操作",
        "Server unavailable; action not sent",
    ),
    ("wizard.title", "准备运行环境", "Set up your environment"),
    (
        "wizard.intro",
        "Adlo 需要六项依赖。可以关闭向导稍后继续，主壳不会被阻塞。",
        "Adlo needs six dependencies. You can close this wizard and continue later; the shell stays usable.",
    ),
    (
        "wizard.start",
        "准备缺少的依赖",
        "Prepare missing dependencies",
    ),
    ("wizard.close", "暂时跳过", "Skip for now"),
    ("wizard.complete", "完成", "Finish"),
    ("wizard.summary", "失败项", "Failed dependencies"),
    (
        "wizard.allGood",
        "所有依赖已就绪。",
        "All dependencies are ready.",
    ),
    ("wizard.retryFailed", "重试失败项", "Retry failed"),
    ("wizard.tryAgain", "再次尝试", "Try again"),
    ("wizard.provisioning", "正在准备…", "Preparing..."),
    (
        "wizard.notReady",
        "部分依赖失败，可在对应行重试或再次尝试。",
        "Some dependencies failed. Retry those rows or try again.",
    ),
    (
        "wizard.noData",
        "环境状态尚未加载",
        "Environment status is not loaded yet",
    ),
    ("toast.success", "成功", "Success"),
    ("toast.error", "失败", "Failed"),
    ("toast.info", "提示", "Info"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_have_distinct_translations_for_key_navigation() {
        assert_eq!(t(Language::ZhCn, "settings.group.environment"), "环境");
        assert_eq!(
            t(Language::EnUs, "settings.group.environment"),
            "Environment"
        );
        assert_eq!(t(Language::EnUs, "wizard.title"), "Set up your environment");
        assert_eq!(t(Language::ZhCn, "wizard.title"), "准备运行环境");
        assert_eq!(t(Language::EnUs, "env.status.missing"), "Not installed");
        assert_eq!(t(Language::EnUs, "missing.key"), "missing.key");
    }
}
