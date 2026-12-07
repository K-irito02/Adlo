# 2026-12 根因排查 / 收尾记录

| 日期       | 进度文件                                                         | 摘要 |
| ---------- | ---------------------------------------------------------------- | ---- |
| 2026-12-01 | [progress-2026-12-01-134154.md](./progress-2026-12-01-134154.md) | 三项收尾：差异视图关闭「行号」后仍残留装订线（CSS 选择器与 merge gutter 一并关闭）；官方 OpenCode TUI `/update` 走托管 live home + 对账导入/删除旧版并通过 Tauri 事件刷新设置；应用更新卡按 UI 语言仅展示一种完整说明（bilingual notes、`pre-wrap`、展开全文）；ADR-0005/0010/0011/0026/0027 与更新/技能文档同步，`check:changed` 通过。 |
| 2026-12-01 | [progress-2026-12-01-180442.md](./progress-2026-12-01-180442.md) | 变更面板预览 Markdown 含跨域 PDF embed 时，React DevTools 遍历 iframe 触发 SecurityError 导致 UI 点击失效；将 MarkdownPreview PDF 与 ClipboardItemViewer 富文本 iframe 改为 closed shadow DOM 宿主并补回归测试，R1/R2 与 `check:changed`/Rust 检查通过。 |
| 2026-12-01 | [progress-2026-12-01-221201.md](./progress-2026-12-01-221201.md) | 中间区/右侧面板新建终端整屏空白：`@xterm/addon-webgl` 新增的叠加渲染层画布被「所有 canvas 统一上底色」刷成不透明色板盖住文字（缓冲区有内容、WebGL 上下文健康）；底色限定到主画布 `canvas:not([class*='-layer'])`，补 jsdom 真实选择器匹配 + 自检的守卫用例，R1 六轮/R2 零问题，`check:changed` 与 Rust 检查通过。 |
| 2026-12-02 | [progress-2026-12-02-010919.md](./progress-2026-12-02-010919.md) | 终端尺寸实时跟随（shell DOM 60ms 限频重排、TUI WebGL 冻结 + 隐藏瞬态）与宿主托管 OpenCode 版本托管加固（live 指纹、对账不反转、待删重试、硬链接导入、updater 代理、localOnly 快速状态）；R1 五轮 / R2 两轮零问题，`check:changed` 通过。 |
| 2026-12-04 | [progress-2026-12-04-173032.md](./progress-2026-12-04-173032.md) | 右侧插件面板八项收尾：扩展包图标、第一行分隔线、「更多操作」改名与删除零增量项、插件规范本地副本（编译期内嵌 → 写数据根 → 右侧文件面板打开，顺手修掉 `install_dir` 零生产方导致的静默失败）、导航列拖拽调宽、空登记表下的搜索区、搜索区对齐浏览器面板、三面板筛选按钮收敛单一真源；R1 六轮 / R2 三轮零问题，`check:static` 与 Rust clippy 通过。 |
| 2026-12-07 | [progress-2026-12-07-130800.md](./progress-2026-12-07-130800.md) | 插件面板十轮调整后收尾：树/列表统一到文件树与书签列表原语、主内容区改档案式、删除「插件域」概念（ADR 0048）、同级「子目录 ↔ 插件」混合排序与插入/放入落点判定。R1 两轮 / R2 一轮零问题（8 个 scope），期间修掉 `into` 路径漏环校验、缝隙兜底静默改结构、列表组序与目录模式不一致、共享 `TreeNodeRow` 的 a11y 违规等实质缺陷；`check:changed` 2600+202 条测试与 Rust 门禁全过，UI 手册与 GLOSSARY 已同步。 |
