# 02: 设置导航、General 与偏好持久化垂直切片

**What to build:** 交付设置面板的 12 组导航框架与真实可用的 General 页：主题三态、语言两态与重置偏好立即生效，并通过 `adlo-server` 的偏好接口持久化、重启恢复与推送变更事件；其余 10 组显示本地化占位页，不伪造功能。

**Blocked by:** 01: 壳区域框架态垂直切片

**Status:** done (2026-12-31)

- [x] 设置面板提供 12 组导航（general、workspace、storage、shortcuts、terminal、browser、openMethod、dsh、opencode、network、environment、about），可点击切换，显示名随 `zh-CN` / `en-US` 本地化
- [x] General 页主题 System / Light / Dark 切换立即生效并持久化，重启恢复
- [x] General 页语言 `zh-CN` / `en-US` 切换立即生效并持久化，设置导航、环境页与向导文本随之本地化
- [x] 重置偏好按钮恢复默认主题 System、语言与环境来源 `auto` 等默认值，并给出操作反馈
- [x] 其余 10 组显示占位页（组标题与后续切片实现占位/空态），不伪造功能
- [x] `GET /api/v1/preferences` 与 `PATCH /api/v1/preferences`（含 themeMode、language 等，返回更新后偏好）及 `preferences.changed` WebSocket 事件落地；非法值与未找到返回结构化错误
- [x] 真实 `adlo-server` 临时数据根契约测试覆盖读写、重启恢复、非法值错误与重置默认
- [x] 页面加载与错误状态可见且可重试；`--scene settings-general` 的 key 断言、交互脚本与亮暗截图通过

**Evidence (2026-12-31):**

- 12 组导航 key 由 `general_theme_language_and_reset_change_immediately`、`scene-smoke.mjs`（`settings-general` 115 elements，`settings-nav-*` 恰为 12）验证；其余 10 组使用 `settings-page-{group}` 真实占位页，不伪造设置项。
- Reducer/Effect：`ThemeSelected` / `LanguageSelected` 立即更新 theme/language 并返回 `PatchPreferences`；`ResetPreferences` 恢复 `Preferences::default()`（System、zh-CN、六项来源 auto）并返回 reset patch + toast；`PreferencesPatched{refresh_env}` / `PreferencesFailed` 处理持久化与错误。单测 `source_selection_theme_and_reset_return_pure_effects`。
- 真实服务契约：`preferences_survive_restart_and_reset_restores_defaults` 覆盖 GET 默认值、PATCH dark/en-US、重启恢复、重置回 System/zh-CN/auto、再次写入并重启；`health_errors_websocket_envelope_and_ping_work_against_real_process` 覆盖非法 theme 400 `invalid_request`、PATCH 后 `preferences.changed` 事件。服务端 PATCH 重置同时清空自定义环境路径并触发 UI FetchEnv。
- 真实 UI 脚本（`live2-settings-interaction.log`）：点击 `theme-light`、`language-zh-CN` 后服务端偏好变为 `light / zh-CN`，树中 `settings-nav-workspace=工作区`。真实服务场景树（`live2-settings-general-tree.json`）在持久化 en-US/dark 后显示 `Workspace` / `Environment` / `Dark` / `English`，无首启向导遮挡。
- 页面加载/错误：无偏好加载时显示 `settings-general-loading`；错误显示 `settings-preferences-error-card` + `settings-preferences-retry`（重试 `RetryBootstrap`）。
- 截图 golden：`settings-general-light.png`、`settings-general-dark.png`（1280×800）。
