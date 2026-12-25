## 范围

- scope：terminal-store-menus
- phase：r2
- rev：2
- 审查对象：manifest-r2-rev2 中归属 terminal-store-menus 的 28 个前端文件（ErrorToast.tsx / ErrorToast.test.tsx / menuSurface.tsx / menuSurface.test.tsx / features/terminal/* / features/workspace-terminal/* / stores/slices/terminalSlice*.ts / stores/slices/errorToastSlice.ts / stores/persisted/registry.ts / stores/types.ts 等，含对应测试）。
- 本轮重点：复核上一轮 R2 rev1 的三条 low（F1 冗余守卫与重复解析、F2 移出 WSL 条目逻辑重复、F3 resetToken 注释漂移）的关闭情况，并检查 rev2 清理（未使用导出收敛、Map 回退、注释/类型收口、新增测试）是否引入回归或契约错误。
- 证据方式：只读当前工作区源码 + r2-rev2 快照 diff + 需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-25-221006.md`；未运行测试套件或完整门禁、未启动 dev server / 浏览器，未占用端口，未修改源码/配置。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（冗余守卫 / 名称重复解析）：已关闭。`wslProfileGuard.ts:73-76` 现在只调用一次 `wslDistroNameFromProfile(profile)`，`name === null` 即返回 true，不再保留后续不可达的 `if (!name)` 分支；`reportMissingWslProfile`（`wslProfileGuard.ts:18-21`）直接接收已解析的 `name: string`，删除了内部对同一 profile 的重复解析与守卫，状态推导与提示文案逻辑不变；`wslProfileGuard.test.ts` 覆盖内置类型、有效 WSL、失效/未注入、探测失败与并发 un-inject/reset 路径。
- F2（`setWslProfileInjected(..., false)` 与 `removeInjectedWslProfile` 重复）：已关闭。`terminalSlice.ts:111-117` 抽出内部 helper `removeWslProfile`（过滤条目 + `persistField('adl:terminal.injectedWslProfiles', next)` + `clearWslProfileReferences` 复位 default/workspace/shell 引用），`setWslProfileInjected`（`terminalSlice.ts:551`）与 `removeInjectedWslProfile`（`terminalSlice.ts:578`）均委托该 helper，两条公开动作签名与现有测试保持不变；`terminalSlice.test.ts` 分别断言两条路径的引用复位与落盘结果。
- F3（`terminalWslResetToken` JSDoc 漂移）：已关闭。`terminalSlice.ts:202` 的注释已改为「单调递增的组级重置信号（不持久化）：TerminalSettings 监听后复位本地检测状态并取消在途请求；持久化快照由 resetTerminalGroup 直接清空」，与 `resetTerminalGroup`（`terminalSlice.ts:580-586` 清空 `wslDetectionResult` 并递增 token）及 `TerminalSettings.tsx:57-65` 的 token effect（递增 `detectSeqRef` 并回到 idle）逐句一致。

## 新增发现

- 无。

## 记录不修

- 预存（沿用 R2 rev1 记录，非本轮引入/非本轮清理范围）：`terminalSliceTypes.ts:206/243` 的 `TERMINAL_PANE_STATUS_SET` 与 `ErrorToast.tsx:13/91` 的 `ERROR_TITLE_BY_CODE` 仍以普通对象下标读取原型链键；本轮未改其行为，保留记录。rev2 已在 `TerminalProfileIcon.tsx:5-18` 改用 `Map` + `IconTerminal` 回退并补齐 prototype-like keys 用例。
- 普通指针外部点击可能先后触发 `pointerdown` 与 `mousedown` 导致 `onClose` 调用两次：`menuSurface.tsx:117-118` 已如实说明并依赖当前调用方幂等，属可选优化。
- 文档类：`docs/operations/ui-manual/shared/states.md:60` 仍以符号名提及已改为内部常量的 `ERROR_TOAST_VISIBLE_LIMIT`，按审查范围约定留给 P5 同步。
- 可选测试覆盖：`TerminalProfileIcon.test.tsx` 的 dedicated-icon 用例仍仅以 `bash` 代表内置类型（`powershell`/`cmd` 映射删除不会使该用例变红）；`terminalSliceTypes.test.ts` 标签用例只断言 `powershell` 与 WSL 标签，可按需补齐其余内置类型断言，不影响行为正确性。
- rev2 清理核对（基线零引用）：`ERROR_TOAST_VISIBLE_LIMIT`、`ErrorToastOptions`、`TerminalPaneStatus`、`WorkspaceTerminalEntryProps`、`UseTerminalMenuParams`、`TerminalPtyRuntime` 类导出，以及 `stores/types.ts` 移除/收口的 `ChatMode`、`ContextChip`、`BrowserHistoryEntry`、`ScrollState`、`EditorPosition` 在 `adlo/frontend/src` 内均无外部引用；`terminalPtyRuntime.ts:473-489` 的 `finalProfile = profile ?? tab.profile` 与 `terminalAddPane` 内部默认口径一致，打开前 guard 不改变内置类型的行为；`menuSurface.tsx` 的捕获阶段 `pointerdown` 监听与新增用例对应，`errorToastSlice.ts:53-59/166-168/185-197` 的 title 覆盖在去重与新入队路径均生效且可被 `ErrorToast.test.tsx` 锁定。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0。
