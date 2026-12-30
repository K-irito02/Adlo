//! Locale selection and zh-CN/en-US dictionary for the Rune shell.
#![allow(dead_code)] // dead-code-allow: dictionary helpers shared by desktop/wasm and tests

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    ZhCn,
    EnUs,
}

thread_local! {
    static CURRENT_LANG: Cell<Option<Lang>> = const { Cell::new(None) };
}

pub fn set_current_lang(lang: Lang) {
    CURRENT_LANG.with(|slot| slot.set(Some(lang)));
}

pub fn current_lang() -> Lang {
    CURRENT_LANG.with(|slot| slot.get()).unwrap_or_else(detect_lang)
}

pub fn detect_lang() -> Lang {
    for key in ["ADLO_UI_LANG", "LC_ALL", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_ascii_lowercase();
            if value.starts_with("en") {
                return Lang::EnUs;
            }
            if value.starts_with("zh") {
                return Lang::ZhCn;
            }
        }
    }
    Lang::ZhCn
}

impl Lang {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub fn from_code(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        if value.starts_with("zh") {
            Some(Self::ZhCn)
        } else if value.starts_with("en") {
            Some(Self::EnUs)
        } else {
            None
        }
    }
}

fn catalog_zh_to_en() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for (_, zh, en) in keys() {
            if !zh.is_empty() && !en.is_empty() {
                map.entry(*zh).or_insert(*en);
            }
        }
        map
    })
}

pub fn translate(lang: Lang, text: &str) -> String {
    if lang == Lang::ZhCn || text.is_empty() {
        return text.to_string();
    }
    if let Some(en) = translate_exact(text, false) {
        return en;
    }
    let mut out = text.to_string();
    for (zh, en) in EN_PREFIX {
        if let Some(rest) = out.strip_prefix(zh) {
            out = format!("{en}{rest}");
            break;
        }
    }
    let mut pairs: Vec<&(&str, &str)> =
        EN_REPLACE.iter().filter(|(zh, _)| !zh.contains("{}")).collect();
    pairs.sort_by_key(|(zh, _)| std::cmp::Reverse(zh.chars().count()));
    for (zh, en) in pairs {
        out = out.replace(zh, en);
    }
    out
}

const EN_PREFIX: &[(&str, &str)] = &[
    ("路径：", "Path: "),
    ("数据根：", "Data root: "),
    ("操作失败（", "Operation failed ("),
    ("CDP 账本：", "CDP ledger: "),
    ("帧 ", "frame "),
    ("共享纹理 ", "shared textures "),
    ("工作区 · ", "Workspace · "),
    ("分支：", "Branch: "),
    ("当前标签：", "Current tab: "),
    ("已连接 · session ", "Connected · session "),
    ("已连接 · port ", "Connected · port "),
    ("已连接 · ", "Connected · "),
    ("已断开：", "Disconnected: "),
    ("连接失败：", "Connection failed: "),
    ("连接错误：", "Connection error: "),
    ("启动 CEF 引擎失败：", "Failed to start CEF engine: "),
    ("CPU 帧解码失败：", "CPU frame decode failed: "),
    ("共享纹理帧 · ", "Shared texture frame · "),
    ("共享纹理帧（D3D11）：", "Shared texture frame (D3D11): "),
    ("CPU 帧 · ", "CPU frame · "),
    ("错误：", "Error: "),
    ("当前标签：", "Current tab: "),
    ("共享纹理：", "Shared texture: "),
    ("下载（", "Downloads ("),
    ("书签（", "Bookmarks ("),
    ("历史（", "History ("),
    ("站点规则（", "Site rules ("),
    ("文件（", "Files ("),
    ("变更（", "Changes ("),
    ("分支：", "Branch: "),
    ("工作区 · ", "Workspace · "),
    ("进行中：", "Running: "),
    ("运行中 ", "Running "),
    ("偏好 ", "Preference "),
    ("实际 ", "Effective "),
    ("宿主 ", "Hosted "),
    ("代理 ", "Proxy "),
    ("剪贴板历史（", "Clipboard history ("),
    ("系统监控（", "System monitor ("),
    ("DSH 版本管理", "DSH version management"),
    ("OpenCode 版本管理", "OpenCode version management"),
    ("来源偏好 ", "Source preference "),
    ("扩展 action：", "Extension action: "),
    ("扩展 popup：", "Extension popup: "),
    ("已就绪（", "Ready ("),
    ("安装 ", "Install "),
    ("刷新 ", "Refresh "),
    ("钉定来源 ", "Pin sources "),
    ("钉定 ", "Pin "),
    ("请求 ", "Request "),
    ("读取 ", "Read "),
    ("工作区加载失败：", "Workspace load failed: "),
    ("文件树加载失败：", "File tree load failed: "),
    ("Git 状态加载失败：", "Git status load failed: "),
    ("安装 ", "Install "),
    ("宿主 ", "Hosted "),
    ("{}完成", "{} done"),
    ("未找到 CEF 引擎可执行文件：", "CEF engine executable not found: "),
    ("读取 CEF selected.txt 失败：", "Failed to read CEF selected.txt: "),
    ("CEF 已安装版本无效：", "Invalid installed CEF version: "),
    ("CEF 引擎缺少信任记录：", "CEF engine trust record missing: "),
    ("创建 CEF profile 目录失败：", "Failed to create CEF profile dir: "),
];

const EN_REPLACE: &[(&str, &str)] = &[
    (" · 安装 ", " · install "),
    (" / 基线 ", " / baseline "),
    (" · 达标 ", " · meets baseline "),
    ("{}×{} · 帧 ", "{}×{} · frame "),
    ("帧 {} · 共享纹理 {} · {}×{}", "Frames {} · shared textures {} · {}×{}"),
    ("{} {} {}", "{} {} {}"),
    (" · 允许", " · allow"),
    (" · 拒绝", " · deny"),
    (" · 空闲", " · idle"),
    (" · 已结束", " · finished"),
    ("任务：", "task: "),
    ("帧 ", "frame "),
    ("共享纹理 ", "shared textures "),
    (
        "失败项可稍后在「环境设置」补装",
        "Failed items can be installed later in Environment Settings",
    ),
    ("六项准备完成", "All six preparations complete"),
    ("钉定宿主来源并进入设置", "Pin host sources and open settings"),
    ("前往环境设置", "Open environment settings"),
    (
        "首启运行准备 · node → git → bash → cef → dsh → opencode",
        "First-run setup · node → git → bash → cef → dsh → opencode",
    ),
    ("CEF 浏览器引擎（只读）", "CEF browser engine (read-only)"),
    ("CEF 浏览器引擎", "CEF browser engine"),
    ("完成", " done"),
    ("只读 · 宿主托管", "Read-only · host-managed"),
    ("设置 · 环境 → 基础依赖", "Settings · Environment → Base dependencies"),
    ("重新检测全部", "Re-check all"),
    ("非 Git 仓库", "Not a Git repository"),
    ("无未提交变更", "No uncommitted changes"),
    ("调整尺寸 100×30", "Resize 100×30"),
    ("终端 · /pty WebSocket", "Terminal · /pty WebSocket"),
    ("等待终端输出…", "Waiting for terminal output…"),
    ("终端输入", "Terminal input"),
    ("地址栏", "Address bar"),
    ("输入命令后回车（支持 IME 组合输入）", "Type a command and press Enter (IME supported)"),
    ("浏览器 · CEF OSR sidecar", "Browser · CEF OSR sidecar"),
    ("输入网址后回车", "Type a URL and press Enter"),
    ("等待 CEF 首帧…", "Waiting for first CEF frame…"),
    ("Rune 壳 · 首启准备与环境设置", "Rune shell · Setup and environment settings"),
    ("首启准备", "Setup"),
    ("环境设置", "Environment"),
    ("文件与变更", "Files & changes"),
    ("终端", "Terminal"),
    ("浏览器", "Browser"),
    ("刷新", "Refresh"),
    ("后退", "Back"),
    ("前进", "Forward"),
    ("收藏", "Bookmark"),
    ("清空历史", "Clear history"),
    ("打开", "Open"),
    ("安装", "Install"),
    ("验证", "Verify"),
    ("已完成", "Done"),
    ("失败", "Failed"),
    ("操作失败", "Operation failed"),
    ("进行中…", "In progress…"),
    ("待处理", "Pending"),
    ("空闲", "Idle"),
    ("已结束", "Finished"),
    ("工作区", "Workspace"),
    ("已暂存", "staged"),
    ("未暂存", "unstaged"),
    ("未跟踪", "untracked"),
    ("冲突", "conflicts"),
    ("重连", "Reconnect"),
    ("允许", "Allow"),
    ("拒绝", "Deny"),
    ("系统", "System"),
    ("宿主", "Hosted"),
    ("安装中…", "Installing…"),
    ("尚未连接", "Not connected"),
    ("尚未连接浏览器引擎", "Browser engine not connected"),
    ("未配置服务器", "Server not configured"),
    (
        "尚未连接 adl-server，无法定位已安装的 CEF 引擎",
        "Not connected to adl-server; cannot locate installed CEF engine",
    ),
    (
        "adl-server 未返回数据根，无法定位 CEF 引擎",
        "adl-server did not return a data root; cannot locate CEF engine",
    ),
    ("CEF 引擎信任记录格式无效", "Invalid CEF engine trust record"),
    (
        "CEF 引擎未就绪或未通过服务端信任与基线校验",
        "CEF engine is not ready or failed server trust/baseline verification",
    ),
    ("CEF 引擎安装不完整，缺少 ", "CEF engine install incomplete; missing "),
    (
        "adl-server：未配置（设置 ADL_SERVER_URL 或 ADL_SERVER_PORT）",
        "adl-server: not configured (set ADL_SERVER_URL or ADL_SERVER_PORT)",
    ),
    ("adl-server：连接中…", "adl-server: connecting…"),
    ("adl-server：连接失败 · ", "adl-server: connection failed · "),
    ("adl-server：已连接 · port ", "adl-server: connected · port "),
    (
        "浏览器模式暂不支持环境安装/来源写入，请在桌面端执行",
        "Environment install/source writes are unsupported in browser mode; use desktop",
    ),
    (
        "失败项可稍后在「环境设置」补装",
        "Failed items can be installed later in Environment Settings",
    ),
    ("无未提交变更", "No uncommitted changes"),
    ("引擎已就绪", "Engine ready"),
    ("页面加载中…", "Loading page…"),
    ("标签已就绪", "Tab ready"),
    ("CPU 帧解码失败", "CPU frame decode failed"),
    ("共享纹理帧 · ", "Shared texture frame · "),
    ("连接引擎…", "Connecting to engine…"),
    ("已连接，发送 Hello/OpenTab", "Connected, sending Hello/OpenTab"),
    ("连接引擎失败，1s 后重试…", "Engine connection failed; retrying in 1s…"),
    ("连接断开，1s 后重连…", "Connection closed; reconnecting in 1s…"),
    ("导航中…", "Navigating…"),
    ("引擎未连接", "Engine not connected"),
    ("引擎未连接，无法导航", "Engine not connected; cannot navigate"),
    ("引擎未连接，无法", "Engine not connected; cannot "),
    ("Web 端浏览器 pane 待接入", "Web browser pane not wired yet"),
    ("Web 端浏览器 pane 暂不可用", "Web browser pane unavailable"),
    ("Web 端终端待接入", "Web terminal not wired yet"),
    ("连接中…", "Connecting…"),
    ("已连接", "Connected"),
    ("会话已结束", "Session ended"),
    ("连接已关闭", "Connection closed"),
    ("手动重连", "Manual reconnect"),
    ("重连中…", "Reconnecting…"),
    ("未打开工作区", "No workspace open"),
    ("宿主托管", "Host-managed"),
    ("随宿主 Git 提供", "Provided by hosted Git"),
    ("需要安装宿主托管 Node", "Hosted Node install required"),
    ("需要安装宿主托管 Git", "Hosted Git install required"),
    ("等待宿主 Git 就绪后验证", "Verify after hosted Git is ready"),
    ("需要安装宿主托管 CEF 引擎", "Hosted CEF engine install required"),
    ("未检测到 dsh（完整安装流程待后续切片）", "dsh not detected (full install flow pending)"),
    (
        "未检测到 OpenCode（完整安装流程待后续切片）",
        "OpenCode not detected (full install flow pending)",
    ),
    ("探测环境", "Probe environment"),
    ("刷新环境", "Refresh environment"),
    ("工作区加载失败：", "Workspace load failed: "),
    ("文件树加载失败：", "File tree load failed: "),
    ("Git 状态加载失败：", "Git status load failed: "),
    ("请求 ", "Request "),
    ("读取 ", "Read "),
    ("安装 ", "Install "),
    ("宿主 ", "Hosted "),
];

/// The full generated translation catalog: `(key, zh-CN, en-US)` sorted by key.
pub fn keys() -> &'static [(&'static str, &'static str, &'static str)] {
    crate::i18n_catalog::CATALOG
}

/// Look up one catalog entry by key.
pub fn lookup(key: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    keys().binary_search_by(|entry| entry.0.cmp(key)).ok().map(|index| &keys()[index])
}

/// Translate a catalog key for `lang`; unknown keys fall back to the key itself.
pub fn t_lang(lang: Lang, key: &str) -> String {
    let Some((_, zh, en)) = lookup(key) else {
        return key.to_string();
    };
    match lang {
        Lang::ZhCn => zh.to_string(),
        Lang::EnUs if !en.is_empty() => en.to_string(),
        Lang::EnUs => zh.to_string(),
    }
}

/// Translate a catalog key using the active locale.
pub fn t(key: &str) -> String {
    t_lang(current_lang(), key)
}

/// Translate one user-visible message using the active locale.
pub fn tr(text: &str) -> String {
    translate(current_lang(), text)
}

const UI_LABELS: &[(&str, &str)] = &[
    ("更新", "Update"),
    ("重装", "Reinstall"),
    ("切换", "Switch"),
    ("卸载", "Uninstall"),
    ("登录", "Login"),
    ("刷新", "Refresh"),
    ("安装", "Install"),
    ("补丁审查", "Patch review"),
    ("返回变更", "Back to changes"),
    ("重置偏好", "Reset preferences"),
    ("下载更新", "Download update"),
    ("安装更新", "Install update"),
    ("源码", "Source"),
    ("高亮", "Highlight"),
    ("注入", "Inject"),
    ("写回", "Write back"),
    ("启动 DSH", "Start DSH"),
    ("重启 DSH", "Restart DSH"),
    ("未就绪", "Not ready"),
    ("版本管理", "Version management"),
    ("Git 可视化", "Git visualization"),
    ("清理站点", "Clear site"),
    ("清理全部站点数据", "Clear all site data"),
    ("独立会话库", "Isolated session DB"),
    ("镜像地址", "Mirror URL"),
    ("测试 URL", "Test URL"),
    ("版本号", "Version"),
    ("补丁集 ID", "Patch set ID"),
    ("自定义路径", "Custom path"),
    ("Agent 链接拦截", "Agent link interception"),
    ("搜索设置", "Search settings"),
    ("剪贴板历史", "Clipboard history"),
    ("系统监控", "System monitor"),
    ("接受", "Accept"),
    ("拒绝", "Reject"),
    ("待定", "Pending"),
    ("等待", "Pending"),
    ("提交", "Commit"),
    ("贡献者", "Contributors"),
    ("文件热点", "File hotspots"),
    ("代码演进", "Code evolution"),
    ("分支图谱", "Branch graph"),
    ("最近提交", "Recent commits"),
    ("未运行", "Not running"),
    ("启动中…", "Starting…"),
    ("外部进程", "External process"),
    ("宿主托管", "Host-managed"),
    ("剪贴板", "Clipboard"),
    ("CDP 账本", "CDP ledger"),
    ("有更新", "Update available"),
    ("已最新", "Up to date"),
    ("可尝鲜", "Try it"),
    ("当前", "Current"),
    ("未选中", "Not selected"),
    ("暂无版本状态", "No version status"),
    ("下载源与运行态", "Download sources & runtime"),
    ("版本来源", "Version source"),
    ("保存镜像", "Save mirror"),
    ("测试", "Test"),
    ("输入版本号安装", "Enter version to install"),
    ("输入要测试的下载源 URL", "Enter download source URL to test"),
    ("dsh mirror（留空清空）", "dsh mirror (leave empty to clear)"),
    ("请先打开一个工作区", "Open a workspace first"),
    ("正在加载 Git 可视化数据…", "Loading Git visualization…"),
    ("暂无数据", "No data"),
    ("贡献者模块", "Contributor modules"),
    ("加载", "Load"),
    ("加载中…", "Loading…"),
    ("收起", "Collapse"),
    ("应用", "Apply"),
    ("回滚", "Rollback"),
    ("输入补丁集 ID", "Enter patch set ID"),
    ("暂无剪贴板记录", "No clipboard history"),
    ("当前没有活动浏览器标签页", "No active browser tab"),
    ("暂无插件", "No plugins"),
    ("内容脚本判定", "Content script check"),
    ("判定当前页", "Check current page"),
    ("停止", "Stop"),
    ("禁用", "Disable"),
    ("启用", "Enable"),
    (" · 内置", " · built-in"),
    ("关闭", "Close"),
    ("清空", "Clear"),
    ("移除", "Remove"),
    ("暂停", "Pause"),
    ("播放", "Play"),
    ("系统媒体卡片", "System media card"),
    ("回调", "Callback"),
    ("暂无监控数据", "No monitor data"),
    ("来源状态尚未加载", "Source status not loaded yet"),
    ("无来源信息", "No source info"),
    ("开", "On"),
    ("关", "Off"),
    ("取消", "Cancel"),
    ("已注入", "Injected"),
    ("检测", "Detect"),
    ("扫描", "Scan"),
    ("新标签页", "New tab"),
    ("截", "Capture"),
    ("共享", "Shared"),
    ("独立", "Isolated"),
    ("静默", "Silent"),
    ("清理全部", "Clear all"),
    ("重下", "Redownload"),
    ("打开", "Open"),
    ("后退", "Back"),
    ("前进", "Forward"),
    ("收藏", "Bookmark"),
    ("截图", "Screenshot"),
    ("清空历史", "Clear history"),
    ("执行", "Run"),
    ("导出", "Export"),
    ("导入", "Import"),
    ("清除", "Clear"),
    ("无匹配设置", "No matching settings"),
    ("位置允许", "Allow location"),
    ("位置拒绝", "Deny location"),
    ("通知允许", "Allow notifications"),
    ("通知拒绝", "Deny notifications"),
    ("DevTools 开", "DevTools on"),
    ("CDP 方法", "CDP method"),
    ("参数 JSON", "Params JSON"),
    ("站点图标：无", "Site icon: none"),
    ("页面截图", "Page screenshot"),
    (
        "确认后将结束占用进程并重新启动 DSH。",
        "Confirming will stop the occupying process and restart DSH.",
    ),
    ("结束占用进程并重启", "Stop occupying process and restart"),
    ("粘贴书签 HTML", "Paste bookmark HTML"),
    ("媒体尚未加载", "Media not loaded"),
    ("媒体加载中…", "Loading media…"),
    ("PDF 渲染中…", "Rendering PDF…"),
    ("上一页", "Previous page"),
    ("下一页", "Next page"),
    ("判定插件内容脚本", "Check plugin content scripts"),
    (
        "浏览器引擎未连接，无法注入内容脚本",
        "Browser engine not connected; cannot inject content scripts",
    ),
    (
        "网络探测与模型凭据不计入环境就绪",
        "Network probes and model credentials are not counted toward environment readiness",
    ),
    ("输入自定义可执行文件路径", "Enter custom executable path"),
    ("保存到 node", "Save to node"),
    ("保存到 git", "Save to git"),
    ("保存到 bash", "Save to bash"),
    ("默认浏览器：尚未检测", "Default browser: not checked yet"),
    ("注册并打开默认应用设置", "Register and open default app settings"),
    ("本地端口扫描（3080 / 5173 / 9333）", "Local port scan (3080 / 5173 / 9333)"),
    ("自定义背景素材（JPG/PNG/GIF/MP4/WebM）", "Custom background asset (JPG/PNG/GIF/MP4/WebM)"),
    ("选择文件", "Choose file"),
    ("数据根不可用", "Data root unavailable"),
    ("WSL 不可用", "WSL unavailable"),
    ("WSL 无发行版", "No WSL distributions"),
    ("WSL 未检测", "WSL not checked"),
    ("可用", "Available"),
    ("不可用", "Unavailable"),
    ("检测 WSL 发行版", "Detect WSL distributions"),
    ("重置 WSL 发行版", "Reset WSL distributions"),
    (
        "WSL：不可用（仅 Windows 且安装 wsl.exe 时支持）",
        "WSL: unavailable (requires Windows with wsl.exe)",
    ),
    ("无效", "Invalid"),
    ("已删除", "Deleted"),
    (" · 默认", " · default"),
    ("已暂存", "staged"),
    ("未暂存", "unstaged"),
    ("未跟踪", "untracked"),
    ("冲突", "conflicts"),
    (
        "更新包已通过签名校验，可启动安装器",
        "Update package passed signature verification; installer can be launched",
    ),
    ("更新包已下载", "Update package downloaded"),
    (
        "点击「下载更新」获取并校验签名安装包",
        "Click \"Download update\" to fetch and verify the signed installer package",
    ),
];

/// Static formatted UI messages with `{}` placeholders; the matching captures
/// are re-inserted verbatim so dynamic values stay unchanged.
const UI_TEMPLATES: &[(&str, &str)] = &[
    ("{} 版本管理", "{} version management"),
    ("{} 来源：{}", "{} source: {}"),
    ("当前：{}", "Current: {}"),
    ("日志目录：{}", "Log directory: {}"),
    ("数据根：{}", "Data root: {}"),
    ("… {} 行", "… {} lines"),
    ("{} · {} · {}×{} · {} 字节", "{} · {} · {}×{} · {} bytes"),
    ("{} · {} · {} 字节", "{} · {} · {} bytes"),
    ("第 {} / {} 页", "Page {} / {}"),
    ("已发送 {} 段内容脚本", "Sent {} content scripts"),
    ("环境任务 {} · {} · 失败：{}", "Environment task {} · {} · failed: {}"),
    ("环境任务 {} · {} · {}", "Environment task {} · {} · {}"),
    ("环境就绪 {}/{}", "Environment ready {}/{}"),
    ("首启准备仍有 {} 项未就绪", "First-run setup still has {} item(s) not ready"),
    ("已导入背景素材：{}", "Background asset imported: {}"),
    ("背景素材加载失败：{}", "Background asset load failed: {}"),
    ("WSL {} 个发行版", "{} WSL distributions"),
    ("WSL 发行版（{}）", "WSL distributions ({})"),
    (" · 同名 ×{}", " · duplicate ×{}"),
    (
        "终端可用性：PowerShell {} · cmd {} · Bash {} · {}",
        "Terminal availability: PowerShell {} · cmd {} · Bash {} · {}",
    ),
    ("站点图标：已加载（data URL，{} 字节）", "Site icon: loaded (data URL, {} bytes)"),
    ("页面截图（标签 #{}）", "Page screenshot (tab #{})"),
    ("DSH 端口 {} 被占用", "DSH port {} is in use"),
    ("已导出到 {}", "Exported to {}"),
    ("导出失败：{}", "Export failed: {}"),
    ("当前 {} · 已装 {} · 最新 {} · {}", "Current {} · Installed {} · Latest {} · {}"),
    ("预发布 {} · {}", "Prerelease {} · {}"),
    ("{} · 当前", "{} · current"),
    ("来源偏好 {} · 实际 {} · 宿主 {}", "Source preference {} · Effective {} · Hosted {}"),
    ("系统安装：{} {}", "System install: {} {}"),
    ("偏好 {} · 实际 {} · 宿主 {}", "Preference {} · Effective {} · Hosted {}"),
    ("运行中：{} · 宿主托管{}", "Running: {} · Host-managed{}"),
    ("运行中：{} · 外部进程{}", "Running: {} · external process{}"),
    ("运行中：{}", "Running: {}"),
    ("代理 {} · {} · 已自动改为直连", "Proxy {} · {} · switched to direct automatically"),
    ("代理 {} · {}", "Proxy {} · {}"),
    ("代理 {}", "Proxy {}"),
    ("运行中 {} (宿主托管)", "Running {} (Host-managed)"),
    ("运行中 {} (外部进程)", "Running {} (external process)"),
    ("运行中 {} ({})", "Running {} ({})"),
    ("独立会话库：{}", "Isolated session DB: {}"),
    ("任务 {} {} · {} · {}", "Task {} {} · {} · {}"),
    ("官方目录 · 正式 {} · 预发布 {}", "Official catalog · Stable {} · Prerelease {}"),
    ("可达 · {} ms", "Reachable · {} ms"),
    ("不可达{}", "Unreachable{}"),
    ("系统 {}", "System {}"),
    ("宿主 {}", "Hosted {}"),
    ("未就绪 · 宿主 {}", "Not ready · Hosted {}"),
    ("未就绪 · 系统 {}", "Not ready · System {}"),
    ("未就绪 · {}", "Not ready · {}"),
    ("目标页面：{}", "Target page: {}"),
    ("可注入 {} 段脚本", "injectable, {} scripts"),
    ("跳过（{}）", "skipped ({})"),
    (
        "CPU {}% · 内存 {} / {} · Swap {} / {} · 运行 {}s",
        "CPU {}% · Memory {} / {} · Swap {} / {} · Uptime {}s",
    ),
    ("磁盘 {} · 可用 {} / {}", "Disk {} · Free {} / {}"),
    ("网络 {} · ↓ {}/s · ↑ {}/s", "Network {} · ↓ {}/s · ↑ {}/s"),
    ("{} ({}) · CPU {}% · {}", "{} ({}) · CPU {}% · {}"),
    ("Agent 链接拦截：开", "Agent link interception: On"),
    ("Agent 链接拦截：关", "Agent link interception: Off"),
    ("当前背景素材：{}", "Current background asset: {}"),
    (
        "提交 {} · 贡献者 {} · 分支 {} · 边 {} · 首次提交 {} · +{} / -{}",
        "Commits {} · Contributors {} · Branches {} · Edges {} · First commit {} · +{} / -{}",
    ),
    ("分支图谱（{} 节点）", "Branch graph ({} nodes)"),
    ("最近提交（{}）", "Recent commits ({})"),
    ("代码演进（{} 天）", "Code evolution ({} days)"),
    ("文件热点（{}）", "File hotspots ({})"),
    ("{} · {} 次 · +{} / -{}", "{} · {} changes · +{} / -{}"),
];

fn translate_exact(text: &str, include_templates: bool) -> Option<String> {
    if let Some(en) = catalog_zh_to_en().get(text) {
        return Some((*en).to_string());
    }
    if let Some((_, en)) = UI_LABELS.iter().find(|(zh, _)| *zh == text) {
        return Some((*en).to_string());
    }
    if include_templates {
        for (zh, en) in UI_TEMPLATES {
            if let Some(captures) = match_template(zh, text) {
                return Some(render_template(en, &captures));
            }
        }
    }
    None
}

fn match_template(template: &str, text: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = template.split("{}").collect();
    if parts.len() < 2 {
        return None;
    }
    let mut rest = text;
    let mut captures = Vec::new();
    if !parts[0].is_empty() {
        rest = rest.strip_prefix(parts[0])?;
    }
    for (index, part) in parts.iter().enumerate().skip(1) {
        let last = index + 1 == parts.len();
        if last {
            if part.is_empty() {
                captures.push(rest.to_string());
            } else {
                captures.push(rest.strip_suffix(part)?.to_string());
            }
        } else {
            let pos = rest.find(part)?;
            captures.push(rest[..pos].to_string());
            rest = &rest[pos + part.len()..];
        }
    }
    Some(captures)
}

fn render_template(template: &str, captures: &[String]) -> String {
    let mut out = String::new();
    let mut parts = template.split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (index, part) in parts.enumerate() {
        if let Some(capture) = captures.get(index) {
            out.push_str(capture);
        }
        out.push_str(part);
    }
    out
}

/// Translate text using the language set by the current UI frame without
/// substring-replacing short words inside dynamic paths/titles.
pub fn tr_live(text: &str) -> String {
    let lang = current_lang();
    if lang == Lang::ZhCn || text.is_empty() {
        return text.to_string();
    }
    if let Some(en) = translate_exact(text, true) {
        return en;
    }
    let mut out = text.to_string();
    for (zh, en) in EN_PREFIX {
        if let Some(rest) = out.strip_prefix(zh) {
            out = format!("{en}{rest}");
            break;
        }
    }
    let mut pairs: Vec<&(&str, &str)> = EN_REPLACE
        .iter()
        .filter(|(zh, _)| {
            zh.chars().count() >= 3
                && (zh.contains(' ') || zh.contains('：') || zh.contains('（') || zh.contains('…'))
        })
        .collect();
    pairs.sort_by_key(|(zh, _)| std::cmp::Reverse(zh.chars().count()));
    for (zh, en) in pairs {
        out = out.replace(zh, en);
    }
    if out != text {
        out = out.replace('（', "(").replace('）', ")");
    }
    out
}

/// Translate known workspace note labels while preserving the dynamic suffix.
pub fn tr_note(text: &str) -> String {
    let lang = current_lang();
    for prefix in ["工作区加载失败：", "文件树加载失败：", "Git 状态加载失败："]
    {
        if let Some(rest) = text.strip_prefix(prefix) {
            return format!("{}{}", translate(lang, prefix), rest);
        }
    }
    if text == "未打开工作区" {
        return translate(lang, text);
    }
    text.to_string()
}

/// Translate browser/connection status labels while preserving dynamic error tails.
pub fn translate_status(lang: Lang, text: &str) -> String {
    for prefix in [
        "adl-server：连接失败 · ",
        "启动 CEF 引擎失败：",
        "CPU 帧解码失败：",
        "共享纹理帧（D3D11）：",
        "共享纹理：",
        "错误：",
        "已断开：",
        "连接错误：",
        "连接失败：",
        "引擎未连接，无法导航",
        "引擎未连接，无法",
    ] {
        if let Some(rest) = text.strip_prefix(prefix) {
            return format!("{}{}", translate(lang, prefix), rest);
        }
    }
    translate(lang, text)
}

pub fn tr_status(text: &str) -> String {
    translate_status(current_lang(), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_is_zh_cn_and_english_dictionary_translates_labels() {
        assert_eq!(translate(Lang::ZhCn, "首启准备"), "首启准备");
        assert_eq!(translate(Lang::EnUs, "首启准备"), "Setup");
        assert_eq!(translate(Lang::EnUs, "路径：C:/cef"), "Path: C:/cef");
        assert_eq!(
            translate(Lang::EnUs, "数据根：/data · 任务：空闲"),
            "Data root: /data · task: Idle"
        );
        assert_eq!(
            translate(Lang::EnUs, "当前标签：A — https://a.test/"),
            "Current tab: A — https://a.test/"
        );
        assert_eq!(
            translate(Lang::EnUs, "https://a.test · location · 允许"),
            "https://a.test · location · allow"
        );
        assert_eq!(translate(Lang::EnUs, "unknown text"), "unknown text");
        assert_eq!(translate(Lang::EnUs, "安装中…"), "Installing…");
        assert_eq!(translate(Lang::EnUs, "宿主托管"), "Host-managed");
        assert_eq!(
            translate(Lang::EnUs, "CDP 账本：pending 1 · events 2"),
            "CDP ledger: pending 1 · events 2"
        );
        assert_eq!(translate(Lang::EnUs, "CEF 浏览器引擎"), "CEF browser engine");
        assert_eq!(
            translate(Lang::EnUs, "帧 1 · 共享纹理 2 · 800×600"),
            "frame 1 · shared textures 2 · 800×600"
        );
        assert_eq!(translate(Lang::EnUs, "首启准备"), "Setup");
        assert_eq!(
            translate(Lang::EnUs, "adl-server：连接失败 · "),
            "adl-server: connection failed · "
        );
        assert_eq!(translate(Lang::EnUs, "未打开工作区"), "No workspace open");
        assert_eq!(translate(Lang::EnUs, "工作区加载失败："), "Workspace load failed: ");
        assert_eq!(translate(Lang::EnUs, "CPU 帧解码失败："), "CPU frame decode failed: ");
        assert_eq!(
            translate(Lang::EnUs, "引擎未连接，无法导航"),
            "Engine not connected; cannot navigate"
        );
        assert_eq!(translate(Lang::EnUs, "引擎未连接，无法"), "Engine not connected; cannot ");
    }

    #[test]
    fn live_translation_keeps_dynamic_names_and_translates_static_labels() {
        set_current_lang(Lang::EnUs);
        assert_eq!(tr_live("更新"), "Update");
        assert_eq!(tr_live("补丁审查"), "Patch review");
        assert_eq!(tr_live("剪贴板历史（3）"), "Clipboard history (3)");
        assert_eq!(tr_live("C:/系统/app"), "C:/系统/app");
        assert_eq!(tr_live("系统配置"), "系统配置");
        assert_eq!(tr_live("完成.txt"), "完成.txt");
        assert_eq!(tr_live("请先打开一个工作区"), "Open a workspace first");
        assert_eq!(tr_live("暂无剪贴板记录"), "No clipboard history");
        assert_eq!(tr_live("来源状态尚未加载"), "Source status not loaded yet");
        assert_eq!(tr_live("无来源信息"), "No source info");
        assert_eq!(tr_live("加载"), "Load");
        assert_eq!(tr_live("回滚"), "Rollback");
        set_current_lang(Lang::ZhCn);
    }

    #[test]
    fn static_formatted_messages_translate_without_rewriting_dynamic_values() {
        set_current_lang(Lang::EnUs);
        assert_eq!(tr_live("DSH 版本管理"), "DSH version management");
        assert_eq!(
            tr_live("当前 1.2.3 · 已装 2 · 最新 1.3.0 · Update available"),
            "Current 1.2.3 · Installed 2 · Latest 1.3.0 · Update available"
        );
        assert_eq!(
            tr_live("来源偏好 auto · 实际 1.2.3 · 宿主 1.2.0"),
            "Source preference auto · Effective 1.2.3 · Hosted 1.2.0"
        );
        assert_eq!(tr_live("系统安装：C:/dsh 1.2.3"), "System install: C:/dsh 1.2.3");
        assert_eq!(
            tr_live("运行中：http://127.0.0.1:3080 · 宿主托管 · 1.2.3"),
            "Running: http://127.0.0.1:3080 · Host-managed · 1.2.3"
        );
        assert_eq!(
            tr_live("官方目录 · 正式 3 · 预发布 1"),
            "Official catalog · Stable 3 · Prerelease 1"
        );
        assert_eq!(tr_live("分支图谱（4 节点）"), "Branch graph (4 nodes)");
        assert_eq!(tr_live("最近提交（5）"), "Recent commits (5)");
        assert_eq!(tr_live("代码演进（7 天）"), "Code evolution (7 days)");
        assert_eq!(tr_live("文件热点（2）"), "File hotspots (2)");
        assert_eq!(tr_live("未就绪 · Hosted 0.2.1"), "Not ready · Hosted 0.2.1");
        assert_eq!(tr_live("未就绪 · 系统 1.2.3"), "Not ready · System 1.2.3");
        assert_eq!(
            tr_live("运行中 http://127.0.0.1:3080 (Host-managed)"),
            "Running http://127.0.0.1:3080 (Host-managed)"
        );
        assert_eq!(translate(Lang::EnUs, "清理站点"), "Clear site");
        assert_eq!(translate(Lang::EnUs, "CDP 账本"), "CDP ledger");
        assert_eq!(translate(Lang::EnUs, "清理全部站点数据"), "Clear all site data");
        assert_eq!(translate(Lang::EnUs, "引擎未连接，无法"), "Engine not connected; cannot ");
        set_current_lang(Lang::ZhCn);
    }

    #[test]
    fn en_us_screen_labels_have_no_cjk() {
        let has_cjk = |text: &str| text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        set_current_lang(Lang::EnUs);
        for zh in [
            "DSH 版本管理",
            "当前 1.2 · 已装 2 · 最新 1.3 · Update available",
            "预发布 1.4 · Up to date",
            "来源偏好 auto · 实际 1.2 · 宿主 1.0",
            "系统安装：C:/dsh 1.2",
            "运行中：http://127.0.0.1:3080 · 外部进程 · 1.2",
            "任务 install 1.2 · download · 50%",
            "官方目录 · 正式 3 · 预发布 1",
            "提交 5 · 贡献者 2 · 分支 3 · 边 4 · 首次提交 2020 · +10 / -5",
            "分支图谱（4 节点）",
            "最近提交（5）",
            "代码演进（7 天）",
            "文件热点（2）",
            "可注入 2 段脚本",
            "跳过（no permission）",
            "未就绪 · Hosted 0.2.1",
            "未就绪 · System 1.2.3",
            "日志目录：C:/logs",
            "{} 来源：DSH source: Source preference auto · Effective 1.2 · Hosted 1.0",
            "补丁审查",
            "加载",
            "回滚",
            "请先打开一个工作区",
            "正在加载 Git 可视化数据…",
            "暂无剪贴板记录",
            "来源状态尚未加载",
            "无来源信息",
            "清理站点",
            "CDP 账本",
            "清理全部站点数据",
            "未选中",
            "源码",
            "高亮",
            "… 3 行",
            "媒体尚未加载",
            "媒体加载中…",
            "PDF 渲染中…",
            "2 · text/plain · 10 字节",
            "2 · text/plain · 10×10 · 10 字节",
            "第 1 / 2 页",
            "上一页",
            "下一页",
            "判定插件内容脚本",
            "浏览器引擎未连接，无法注入内容脚本",
            "已发送 2 段内容脚本",
            "环境任务 install · download · 失败：boom",
            "环境任务 install · download · 50%",
            "网络探测与模型凭据不计入环境就绪",
            "首启准备仍有 2 项未就绪",
            "输入自定义可执行文件路径",
            "保存到 node",
            "保存到 git",
            "保存到 bash",
            "默认浏览器：尚未检测",
            "注册并打开默认应用设置",
            "本地端口扫描（3080 / 5173 / 9333）",
            "自定义背景素材（JPG/PNG/GIF/MP4/WebM）",
            "选择文件",
            "数据根不可用",
            "已导入背景素材：x.png",
            "背景素材加载失败：boom",
            "WSL 不可用",
            "WSL 无发行版",
            "WSL 2 个发行版",
            "WSL 未检测",
            "可用",
            "不可用",
            "检测 WSL 发行版",
            "重置 WSL 发行版",
            "WSL：不可用（仅 Windows 且安装 wsl.exe 时支持）",
            "WSL 发行版（2）",
            " · 同名 ×2",
            " · 默认",
            "无效",
            "已删除",
            "终端可用性：PowerShell Available · cmd Available · Bash Available · WSL unavailable",
            "更新包已通过签名校验，可启动安装器",
            "更新包已下载",
            "点击「下载更新」获取并校验签名安装包",
            "新标签页",
            "截",
            "共享",
            "独立",
            "静默",
            "站点图标：无",
            "站点图标：已加载（data URL，5 字节）",
            "清理全部",
            "重下",
            "打开",
            "浏览器 · CEF OSR sidecar",
            "后退",
            "前进",
            "收藏",
            "截图",
            "清空历史",
            "执行",
            "导出",
            "导入",
            "清除",
            "无匹配设置",
            "页面截图",
            "页面截图（标签 #2）",
            "DSH 端口 3080 被占用",
            "确认后将结束占用进程并重新启动 DSH。",
            "结束占用进程并重启",
            "粘贴书签 HTML",
            "已导出到 C:/out/bookmarks.html",
            "导出失败：boom",
            "数据根：C:/data",
            "已暂存",
            "未暂存",
            "未跟踪",
            "冲突",
            "位置允许",
            "位置拒绝",
            "通知允许",
            "通知拒绝",
            "DevTools 开",
        ] {
            let translated = tr_live(zh);
            assert!(!has_cjk(&translated), "untranslated CJK: {zh} -> {translated}");
        }
        assert_eq!(
            tr_live("环境任务 install · download · 失败：boom"),
            "Environment task install · download · failed: boom"
        );
        assert!(has_cjk("更新"));
        set_current_lang(Lang::ZhCn);
    }

    #[test]
    fn catalog_is_sorted_and_key_lookup_translates_shell_labels() {
        let catalog = keys();
        assert!(catalog.len() >= 2000, "catalog has {} keys", catalog.len());
        assert!(catalog.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(t_lang(Lang::ZhCn, "menuFile"), "文件");
        assert_eq!(t_lang(Lang::EnUs, "menuFile"), "File");
        assert_eq!(t_lang(Lang::ZhCn, "settingsLanguage"), "语言");
        assert_eq!(t_lang(Lang::EnUs, "settingsLanguage"), "Language");
        assert_eq!(t_lang(Lang::ZhCn, "toolFiles"), "文件");
        assert_eq!(t_lang(Lang::EnUs, "toolFiles"), "Files");
        assert_eq!(t_lang(Lang::EnUs, "panelToggleLeft"), "Toggle sidebar");
        assert_eq!(t_lang(Lang::EnUs, "not-a-real-key"), "not-a-real-key");
    }

    #[test]
    fn catalog_has_shell_settings_and_menu_keys() {
        for key in [
            "menuFile",
            "menuView",
            "menuHelp",
            "themeLight",
            "themeDark",
            "themeSystem",
            "panelToggleLeft",
            "panelToggleRight",
            "panelToggleBoth",
            "toolFiles",
            "toolChanges",
            "toolBrowser",
            "toolTerminal",
            "toolPlugins",
            "toolSettings",
            "settingsGeneral",
            "settingsWorkspace",
            "storageTitle",
            "settingsShortcuts",
            "settingsTerminal",
            "settingsBrowser",
            "settingsOpenMethod",
            "settingsDsh",
            "settingsOpencode",
            "settingsNetwork",
            "settingsEnvironment",
            "settingsAbout",
            "centerLauncherOpenBrowser",
            "centerLauncherOpenTerminal",
            "centerLauncherOpenDsh",
        ] {
            let (_, zh, en) = lookup(key).unwrap_or_else(|| panic!("missing key {key}"));
            assert!(!zh.is_empty(), "empty zh for {key}");
            assert!(!en.is_empty(), "empty en for {key}");
        }
    }

    #[test]
    fn note_and_status_keep_raw_error_suffix() {
        set_current_lang(Lang::EnUs);
        let note = tr_note("工作区加载失败：/tmp/终端/系统");
        assert!(note.ends_with("/tmp/终端/系统"), "{note}");
        assert!(note.starts_with("Workspace load failed: "), "{note}");
        let status = tr_status("adl-server：连接失败 · boom");
        assert!(status.ends_with(" · boom"), "{status}");
        assert!(status.starts_with("adl-server: connection failed · "), "{status}");
        set_current_lang(Lang::ZhCn);
        assert_eq!(translate(Lang::ZhCn, "adl-server：连接失败 · "), "adl-server：连接失败 · ");
        assert_eq!(
            translate_status(Lang::EnUs, "引擎未连接，无法导航"),
            "Engine not connected; cannot navigate"
        );
        assert_eq!(
            translate_status(Lang::EnUs, "引擎未连接，无法"),
            "Engine not connected; cannot "
        );
    }
}
