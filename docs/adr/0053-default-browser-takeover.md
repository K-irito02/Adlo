# 默认浏览器接管仅限 http/https/.html，必须经系统确认并保留外部打开兜底

## 背景

Adlo 内置浏览器希望支持在 Windows 上作为默认浏览器接收 `http`、`https` 与本地 `.html` 链接。Windows 不允许应用静默修改默认关联（受 UserChoice / 哈希保护），且用户日常可能同时使用 Edge/Chrome 等外部浏览器。旧「打开方式」还同时提供网址外部浏览器与本地文件系统默认应用选项，概念上与默认浏览器接管混淆，且与当前产品范围不一致。

## 决定

1. **接管范围仅三类**：仅在 Windows 注册 Adlo 为候选浏览器（HKCU `Capabilities` / `RegisteredApplications` / ProgID），接管 `http`、`https` 与 `.html`；`.htm`、`.pdf` 等其它类型不接管。
2. **显式系统确认**：设置页只提供「打开系统设置」按钮引导用户到 Windows 默认应用设置确认；状态只读回显（读取 `UserChoiceLatest` 后回退 `UserChoice`），不能绕过系统确认。
3. **内部与外部打开分层**：`linkOpenMethod` 只表示 Adlo 内部网址链接打开位置（中心 / 右侧浏览器面板，默认中心）；默认浏览器接管后的系统转入链接由独立的「外部链接打开位置」控制（中心 / 右侧浏览器面板，默认中心，仅在 http/https/.html 全部指向 Adlo 时显示）。
4. **移除外部选项与文件打开设置**：`LinkOpenMethod::External` 与 `FileOpenMethod` 删除；本地文件链接固定打开右侧文件面板。
5. **外部打开兜底**：当系统默认关联由 Adlo 接管时，应用内「在外部浏览器打开」改开其它已安装浏览器（含 `.html` file URL），避免把链接送回 Adlo；单实例通过命名 mutex + 管道转发新目标到主实例。GUI 子系统在 Windows 非测试构建启用，避免 Explorer 启动二次实例时闪控制台窗口。

## 后果

- Windows 上默认关联状态可准确回显，但最终切换仍由用户在系统设置确认。
- 旧的 `link_open_method: "external"` / `file_open_method` 配置不属于当前未发布数据格式，不提供旧格式兼容解析（遇到旧 dev 配置需清理）。
- Linux / macOS 保留外部打开路径（`open` / `xdg-open`），不提供默认浏览器接管。

## 相关

- 实现：`adlo/src-tauri/src/default_browser.rs`、`single_instance.rs`、`commands/default_browser.rs`、`crates/types/src/types/config.rs`
- 前端：`BrowserDefaultSettings.tsx`、`useExternalOpenSubscription.ts`、`openByMethod.ts`
- 关联：[ADR 0043](./0043-browser-subwebview-blank-links-own-the-tab.md)
