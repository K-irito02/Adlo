export const aboutZh = {
  // 分组标签
  settingsAbout: '关于',

  // Colophon
  aboutVersion: '版本 {version}',
  aboutAppNameZh: '阿洛',
  aboutTagline: '让想法不再是想法，让想法变成现实',
  aboutLicenseLine: '基于 MIT 许可证发布',
  aboutRepository: 'GitHub',
  aboutGiteeRepository: 'Gitee',
  aboutIssues: '问题反馈',
  aboutIssuesChecking: '正在选择…',
  aboutLicense: '许可',
  aboutCredits: '致谢',
  aboutThirdPartyNotices: '第三方声明',
  aboutCopyright: '© 2026 K-irito02',

  // 运行时（应用自身，不含 Node/Git 等工具链）
  aboutRuntimeTauri: 'Tauri {version}',
  aboutRuntimeBrowser: '浏览器预览',
  aboutEngine: '渲染引擎',
  aboutSystem: '系统',
  aboutUnknown: '未知',

  // 支持入口
  aboutOpenLogsDir: '打开日志目录',

  // 许可弹窗
  aboutLicenseTitle: '许可',
  aboutLicenseSubtitle: 'Adlo 基于 MIT 许可证发布。',

  // 致谢弹窗
  aboutCreditsTitle: '致谢',
  aboutCreditsEyebrow: 'A LETTER / 2026',
  aboutCreditsSalutation: '致开源社区',
  aboutCreditsLetterBody:
    'Adlo · 阿洛 建立在开源社区的工作之上。没有这些基础设施，就没有这个应用。',
  aboutCreditsLetterThanks: '感谢每一位作者、维护者与用户。',
  aboutCreditsSignature: '— Adlo · 阿洛',
  aboutCreditsThirdPartyNames: '第三方名称',
  aboutCreditsTrademarkNote: '文中提及的第三方名称与标识归各自所有者。',

  // 第三方声明弹窗
  aboutThirdPartyNoticesTitle: '第三方声明',
  aboutThirdPartyNoticesSubtitle: '随包素材、移植代码与全部 npm / Cargo 依赖的许可声明',
  aboutNoticeLicenseText: '许可全文',
  aboutNoticeNoCopyright: '上游许可文件未提供版权行',
  aboutNoticeBklit: 'Git 可视化图表组件；部分代码移植并适配。',
  aboutNoticeReactSymbols: '文件类型图标。',
  aboutNoticeUntitledUi: '文件类型图标素材。',
  aboutNoticeDevicons: '开发者与技术图标；启动器中的 DeepSeek 标识来源于此，并改为中性色。',
  aboutNoticeLucide: '部分动画图标的图标来源；lucide-animated 的图标路径源自 Lucide。',
  aboutNoticeFxTranslate:
    '端侧翻译引擎（Firefox Translations 推理引擎的 Rust 实现）。本项目以 vendored 方式引入，并修复了其在 Windows 上的两个构建缺陷。',
  aboutNoticeFirefoxModels:
    '端侧翻译模型（英语 → 简体中文）。模型文件与本项目一同分发，未作修改；下载后可离线使用，翻译过程不联网。',
  aboutNoticeRustPty:
    'PTY（伪终端）异步库。本项目以 vendored 方式引入，并新增外挂 conpty.dll 的加载入口（Windows 下终端输出原样透传）。',
  aboutNoticeLibghosttyVt:
    '终端仿真引擎。随包分发的 ghostty-vt.dll 由 Rust 后端加载，负责 VT 解析、终端状态、输入编码与 Kitty 图形。',
  aboutNoticeConpty:
    'Windows 控制台宿主（ConPTY / OpenConsole）。随包分发的 conpty.dll 与 OpenConsole.exe 让终端子进程的 VT 输出不再经 conhost 重绘。',
  aboutNoticesTotals: '共 {total} 项，{unknown} 项未声明许可证，{missing} 项缺许可全文',
  aboutNoticesSearchPlaceholder: '搜索名称、版本、许可证或说明',
  aboutNoticesNoResults: '没有匹配的条目。',
  aboutNoticesLoading: '正在加载依赖清单…',
  aboutNoticesLoadFailed: '依赖清单加载失败，请关闭后重试。',
  aboutNoticesShowingFirst: '仅显示前 {shown} 项（共 {total} 项），请用搜索缩小范围。',
  aboutNoticesUnknownLicense: '未声明许可证',
  aboutNoticesMissingText: '上游未随包提供许可全文。',
  aboutNoticesCanonicalText: '上游未随包提供许可正文，以下为标准许可正文。',
  aboutNoticesCanonicalTextMixed: '上游未随包提供该许可证的正文，以下为标准许可正文。',
  aboutThirdPartyNoticesScope:
    '清单来自 Cargo.lock 与 pnpm-lock.yaml（含间接依赖）；许可证按上游声明展示，随包提供正文时照录原文，未提供时改用标准许可正文并在正文上方注明。未随包分发的字体与外部工具不在本清单内。',
};
