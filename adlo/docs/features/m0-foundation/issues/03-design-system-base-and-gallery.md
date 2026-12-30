# 03: 设计系统基座与组件画廊垂直切片

**What to build:** 在 Rune 应用中落地 Adlo 设计系统的亮暗主题、token 与基础组件 facade，并交付可无头验证的组件画廊场景：全部基础组件在亮暗主题与交互状态下展示、可截图回归，并通过 accessibility tree 断言角色、标签与状态。

**Blocked by:** 01: 归档旧实现并建立空 workspace

**Status:** done (2026-12-31)

- [x] 设计层提供 Adlo `Kit` 主题（亮/暗）与 `KitExt` 扩展 token（品牌色、中性灰、间距、圆角、字体、动效与布局尺寸），上游 `rune-kit` / `rune-kit-core` 钉版 Rune rev `2327e704` 且只启用所需 features
- [x] 布局常量基线落实：标题栏 36、左栏默认 180（min 180 / max 260）、右栏默认 380（min 280）、按钮 30/36、4px 间距网格与圆角梯度，具体值由测试锁定
- [x] 组件 facade 封装 Button、IconButton、Input、Select、Checkbox、Radio、Switch、Badge、Card、Divider、Dialog、Menu、Tooltip、Toast、Tree、Table，并隔离上游 API
- [x] `--scene gallery` 展示全部基础组件 × 亮/暗主题，带稳定 key 与 default/hover/press/focus/disabled 等状态示例
- [x] 画廊无头输出包含组件 key、role、label、checked 与 focusable，并能断言核心 key
- [x] 画廊亮/暗截图生成并建立 golden 回归；变更需显式更新并说明
- [x] 主题 token 与布局常量有纯函数单测锁定；组件外观只消费设计 token

**Evidence (2026-12-31):**

- `rune-app/src/design/theme.rs`：`tokens(false/true)`、`KitExt for AdloTokens/LayoutTokens`、`kit(dark)`；常量 `TITLEBAR_HEIGHT=36`、`(LEFT_WIDTH,LEFT_MIN,LEFT_MAX)=(180,180,260)`、`(RIGHT_WIDTH,RIGHT_MIN)=(380,280)`、`(NAV_HEIGHT,NAV_BUTTON)=(30,30)`、`(TOOLBAR_HEIGHT,TOOLBAR_MIN)=(40,30)`、`(BUTTON_HEIGHT_SM,lg)=(30,36)`、`SPACING=4`、`RADIUS_STEPS=[2,4,6,8,12,16]`。单测 `layout_constants_match_the_locked_baseline`、`light_and_dark_tokens_follow_the_design_baseline`、`kit_carries_adlo_tokens_and_extension_tokens`。
- `rune-app/Cargo.toml` 钉 `rune-kit` / `rune` 同一 URL + rev `2327e704`；`rune-kit` `default-features=false` 仅启用 `menu`,`table`。`rune-app/src/kit/mod.rs` 导出 16 个上游类型别名（Input=TextInput、Radio=RadioGroup），`kit/widgets.rs` 提供只读设计 token 的 Adlo 外观组件，应用代码不直接调上游 builder。
- 画廊实现 `app/gallery.rs`；场景 tree 断言覆盖全部 key 与 5 个状态 key；accessibility 节点断言 checkbox/radio/switch `checked`、label、focusable；node `scene-smoke.mjs` 额外断言 disabled 不可聚焦及 role 存在。
- 截图 golden：`rune-app/tests/golden/gallery-light.png`、`gallery-dark.png`（1280×1400，scale 1）；`node scripts/golden.mjs` 逐字节哈希回归通过。`rune-app/src/lib.rs` 的 21 项 UI 测试全部通过。
