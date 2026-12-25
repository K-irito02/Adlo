## 范围

- scope：terminal-settings-ux
- phase：r2
- rev：3
- 文件：`terminal-settings-ux` 归属的 20 个文件；本轮相对 rev2 仅 `adlo/frontend/src/app/features/terminal-settings/TerminalSettings.tsx` 变更（其余 19 个文件哈希与 rev2 相同），为 rev2 两条 low 的定向修复复审（F1 失效注释、F2 冗余 `DetectionStatus` 枚举值）。
- 依据：`.agents/skills/root-cause-to-close/references/review-brief.md`、`.review-diffs/manifest-r2-rev3.md`、`*-r2-rev3.diff`、`docs/root-cause-to-close/2026-12/progress-2026-12-25-221006.md`、上一轮报告 `.review-diffs/terminal-settings-ux-r2-rev2-report.md`。
- 只读核对源码与快照；未运行测试套件、未启动 dev server、未修改源码/配置；无端口占用。依据复审收敛约定，主表只核上轮 finding 关闭与本轮修复引入的回归。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，失效注释：`TerminalSettings.tsx:57-58` effect 上方注释只描述组级重置路径）——已关闭：当前注释改为「块级与组级重置入口经 resetTerminalGroup 写 resetToken 并清空持久化检测快照；本 effect 在 token 变化时复位本地检测状态并递增 detectSeqRef 使在途请求失效」。与代码一致：块级 `handleResetBlock`（127-129）与组级 `SettingsPanel.tsx:683-691` 均调用 `resetTerminalGroup`；`terminalSlice.ts:580-586` 持久化清空 `injectedWslProfiles` 与 `wslDetectionResult` 并递增 `terminalWslResetToken`；`TerminalSettings.tsx:59-65` effect 在 token 变化时复位 `detectionStatus('idle')` 并递增 `detectSeqRef`（同时 `handleDetect` 的 `isCurrentRequest()` 比较 token，使在途检测失效）。两个入口与 effect 行为逐句相符。
- F2（low，死代码：`DetectionStatus` 冗余 `'ready'`）——已关闭：`TerminalSettings.tsx:10` 现为 `type DetectionStatus = 'idle' | 'detecting' | 'error'`；成功路径第 108 行改置 `'idle'`；全目录 grep 无 `'ready'` / `ready` 状态残留。`'idle'` 与 `'ready'` 在渲染与 `resetDisabled`（180-181 行只区分 `'detecting'` / `'error'`）中均非错误、非加载态，删除无行为回归；`TerminalSettings.test.tsx` 未依赖 `'ready'`，既有成功检测与重置用例继续覆盖该渲染路径。

## 新增发现

- 无。本轮仅上述两处注释/类型清理，未引入行为、文案或测试回归；其余 19 个文件与 rev2 逐字节一致。

## 记录不修

- 沿用 rev2 已记录且本轮未变更的不修项：`CenterTerminalView.test.tsx:177` 旧类名 `toBeNull()` 守卫保留；`terminal-settings.css:86` `letter-spacing: 0` 默认复位保留；`rightpanel/file-operations.css:309-310` 与既有菜单项同值省略样式保留；`CenterTerminalView.tsx:43` JSDoc 中「profile 列表」措辞留待 P5/后续整理。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
