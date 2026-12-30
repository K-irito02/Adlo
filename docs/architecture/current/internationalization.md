# 国际化架构

本页记录偏好归属与运行时接缝。文案标准与验收归 [工程约束](../../development/constraints.md#界面语言与主题)和 [i18n 规则](../../../.agents/rules/i18n-dictionary-domain-split-organization.md)；界面规范归 [设计系统](../../design-system/README.md)。

- **偏好**：后端持久化语言（默认 `system`）；Rune 壳首次加载 `/app/info` 后回填语言偏好并经 `/app/preferences` 写回，不直接改配置文件。支持集合为 `zh-CN` / `en-US`，未知值保守回退；切换无需重启。
- **词表真源**：`adlo/rune-app/i18n/catalog.json` 按 `zh` / `en` 键成对维护；`node adlo/scripts/gen-rune-i18n.mjs` 生成 `adlo/rune-app/src/i18n_catalog.rs`，`--check` 接入 `check:fast` / `check:repo` / pre-commit 校验漂移。
- **运行时翻译**：`rune-app/src/i18n.rs` 维护线程局部当前语言，`tr_live` / `translate` 先查精确词表，再走受控前缀与替换表；`lib.rs` 的 `State.lang` 每帧同步当前语言。静态界面文案经 `text` / 原始文本入口翻译；动态用户数据（路径、文件名、标题、补丁、剪贴板、编辑器行等）走 `dynamic_text`，不参与翻译。
- **边界**：UI 文案以稳定语义键表达，错误码与用户提示分离；路径、内部 ID、用户内容、网站标题不作翻译键。新增文案须中英同改并通过 key 契约与 `check-rune-i18n`（动态 `text(...)` 须改用 `raw_text` + i18n 前缀或加 `i18n-allow:`）。
- **检查入口**：`adlo/scripts/check-rune-i18n.mjs` 与 `gen-rune-i18n.mjs --check` 由 `check:fast` / `check:repo` / pre-commit 执行；当前实现落点见 `rune-app/src/i18n.rs` 与 `rune-app/i18n/catalog.json`，不在这里复制词典。
