## 范围

- scope：browser-settings-ui
- phase：r2
- rev：2
- 本轮为 R2 rev2 定向复审（manifest `.review-diffs/manifest-r2-rev2.md`）；只核验 rev1 F1–F3 修复与修复引入的回归/新清理问题。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R2 rev1 F1（旧流程文案/注释残留）：已关闭。
  - `zh-CN/settings.ts:420,457` 已改为「在右侧文件面板打开」，`en-US/settings.ts:462,499` 已改为 `open in the right file panel`，与 `openFileByMethod` 恒在右侧文件面板打开一致。
  - `shared/ipc/window.ts:81` 已改为 `@command window_open_external_url`，与 `tauri-window.ts:25-36` 调用一致。
  - `preview/openByMethod.ts:117,288` 已分别改为「调用方按无法解析处理」「调用方不打开该链接」，与实际调用方行为一致。
- R2 rev1 F2（过期测试 mock）：已关闭。
  - `tauri-bridge/__tests__/bridge.test.ts` 已删除 `mockShellOpen` 及 `@tauri-apps/plugin-shell` mock/reset。
  - `preview/__tests__/openByMethod.test.ts` 已删除 `@shared/env` mock 及 `openExternal` 残留桩。
  - `BrowserDefaultSettings.test.tsx` 已删除未使用的 `takePendingExternalOpen`/`onExternalOpenReady` 桩，保留实际调用的两个桥接 mock。
- R2 rev1 F3（`resetDisabled` 冗余 `!isTauri`）：已关闭。`BrowserDefaultSettings.tsx:132` 现为 `!showOpenTarget || atDefault || isLoadingSettings`；`supported`（`:81`）已含 `isTauri`，行为不变。
- 上述改动未改变既有 R1 rev1/rev2/rev3 修复结论，均保持关闭。

## 新增发现

- 无。本轮未发现回归或新的清理问题。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0。
