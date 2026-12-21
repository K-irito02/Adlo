# 浏览器 WebView 的 UDF 拓扑（默认共享，可回退隔离）

**Status**: accepted（2026-12-21 修订：共享默认 UDF 主题改每 WebView CDP 分流；2026-11-24 修订：默认共享，原「按宿主分三个 UDF 隔离」保留为关闭开关时的回退路径）

## 2026-12-21 修订（主题 API 分流，UDF 拓扑不变）

默认共享/可回退隔离的拓扑不变；变化的是浏览器 WebView 的主题同步 API：
- **共享默认 UDF**（面板、共享模式中心、`app_data_dir` 不可用 fail-open）的浏览器 WebView 走**每 WebView** 的 CDP `Emulation.setEmulatedMedia`（统一入口 `adl_browser::webview2_apply_color_scheme(..., shares_default_udf=true)`），不写环境级 `CoreWebView2Profile.PreferredColorScheme`。
- **独占独立 UDF**（关闭共享后的中心、正常路径静默）继续用原生同步 `PreferredColorScheme`，保持导航前首帧生效。
- **原因**：同一 UDF 内 `PreferredColorScheme` 实际是环境级全局（#4920）。此前共享默认 UDF 的浏览器 WebView 与主界面 WebView 同组，选过「浅色」会把默认 UDF 的 `prefers-color-scheme` 固定成 light，主界面 `ThemeController` 读到的系统偏好被污染，再切「跟随系统」仍解析成浅色（系统实为暗色）。分流后主界面 WebView 的 `prefers-color-scheme` 继续跟随 OS。
- **Consequences 更新**：2026-11-24 段中「共享模式下不再保证中心与面板主题互不干扰」「fail-open 回默认 UDF 时跨宿主闪主题可能复发」不再描述当前实现；共享默认 UDF 不再写环境级 `PreferredColorScheme`，主题隔离由每 WebView 策略承担。共享拓扑的会话收益与独立 UDF 的 cookie 不共享代价不变。

## 2026-11-24 修订（默认共享拓扑）

默认让**中心与右侧面板共用一个 WebView2 用户数据目录（UDF）**，由设置「浏览器 → 共享浏览配置文件」控制（默认开）。关闭该开关后回到原来的隔离拓扑：中心使用独立 UDF，面板沿用 Tauri 默认 UDF，后台静默取标题/favicon 使用另一个独立 UDF。

**动机（A/B 证据）**：冷启动的独立中心 profile 在内嵌 WebView 中打开 Google/Bing 时更容易触发风险控制/人机校验；共享 profile 后中心标签 5/5 → 0/5 触发，面板 0/5。共享还带来登录态、Cookie、缓存一次登录两边可用。历史代价（2026-12-21 已由主题 API 分流解除，见上方最新修订）：此前共享默认 UDF 的 `PreferredColorScheme` 与主界面同组，存在跨宿主主题联动（上游 WebView2Feedback #4920）。

**回退路径**：设置关闭后，**仅对之后新建的标签**生效（标签在创建时快照该选择；挂起重建/重启恢复沿用快照）。需要隔离时用户可关闭开关并重开标签。

**保留的不变项**：后台静默 WebView 仍使用独立 UDF（不与可见标签共享会话）；`app_data_dir()` 不可用时 fail-open 回默认 UDF 并留 warn 日志。

## 原始决策（2026-07，已被上方修订取代）

> ~~WebView2 的 `CoreWebView2Profile.PreferredColorScheme` 在同一用户数据目录（UDF）会话内实际是全局的（上游 WebView2Feedback #4920：即使 `ProfileName` 不同，新建控制器也会把其它窗口的主题一起改掉）。因此按宿主把 WebView 分成三组 UDF：面板与主界面沿用 Tauri 默认 UDF，中心使用独立 UDF，后台静默取标题/favicon 使用另一个独立 UDF。~~

### Considered Options（原始）

- **只换 `ProfileName`**：被上游缺陷否决——同一 UDF 内不生效，新建控制器仍会改写对端主题。
- **共用默认 UDF，创建后立即重设主题**：可行但不可靠，新建控制器的一帧会闪到对端主题，且需与创建时序赛跑。
- **按宿主分组独立 UDF**（原选定，现为关闭开关时的回退）：以会话隔离换取主题互不干扰。

### Consequences（原始，仍适用于「关闭开关」的回退模式）

- 独立 UDF = 独立空 profile：中心与面板不共享 Cookie / localStorage / 缓存 / 登录态，升级后中心标签需重新登录一次。
- 磁盘常驻多份 WebView2 用户数据（默认 + center + silent），存储设置中 WebView2 归为不可迁移项。
- `app_data_dir()` 不可用时 fail-open 回默认 UDF 并留 warn 日志（主题隔离由 2026-12-21 修订的每 WebView CDP 策略承担）。
- 主界面 WebView 留在默认 UDF，不引入第四个环境。
