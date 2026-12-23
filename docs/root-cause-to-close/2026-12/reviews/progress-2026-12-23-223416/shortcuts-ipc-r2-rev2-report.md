## 范围

- scope：shortcuts-ipc
- phase：r2
- rev：2
- 审阅对象：`.review-diffs/manifest-r2-rev2.md` 中 shortcuts-ipc 归属的 15 个文件（`defaultCommands.ts`、`KeybindSettings.tsx/.test.tsx`、`useKeyCapture.ts/.test.ts`、`useKeyboardShortcuts.ts/.test.ts`、`i18n/{en-US,zh-CN}/settings.ts`、`shared/ipc/{pty.ts,pty-ws.ts}` 及其测试、`shared/keybinds.ts/.test.ts`）的 R2 rev2 完整快照 diff 与工作区当前源码；其他 scope 仅作只读上下文。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-23-223416.md` 事项 7（快捷键与系统/IME 冲突隔离）与事项 8（OSC 22 `mouseShape` 控制事件）。
- 只读约束：未运行测试套件、未启动 dev server/浏览器（无端口占用）、未执行 git diff/log/show，仅只读源码并写本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`isMacPlatform` 注释与实现矛盾且正则大小写敏感漏 `macOS`）：**已关闭**。`adlo/frontend/src/shared/keybinds.ts:10-26` 注释已改为「优先读取同步低熵的 `navigator.userAgentData.platform`（不调用异步高熵 `getHighEntropyValues`），缺省回退 `navigator.platform` 与 userAgent 启发式」，与 `:17-20` 的 `userAgentData?.platform ?? platform ?? ''` 实现逐句相符；`:21` 改为 `/mac|iphone|ipad/i`、`:25` 改为 `/Mac/i` 且保留 `!/Windows/i`，规范值 `macOS`/`iOS` 均命中。`keybinds.test.ts:24-49` 新增 `detects macOS from userAgentData.platform without a Mac user agent`（mock `platform='macOS'`、UA 为 Linux，断言 `isMacPlatform()===true`，finally 恢复/删除 descriptor）；删掉大小写不敏感修复（恢复旧正则）时 `'macOS'` 不命中且 UA 不含 `Mac`，该用例变红。该用例仅调用 `isMacPlatform`，不污染模块级 `reservedSignatureCache`。
- F2（`KeybindSettings.tsx` 两处注释漂移）：**已关闭**。① `normalizeShortcutQuery` 注释（`KeybindSettings.tsx:36-42`）改为描述实际链式字面量替换：先 `command` 再 `cmd`、`command` 不含子串 `cmd` 无需占位符、保留不用 lookbehind 的原因，并说明标题路径另有 `plain` 短路；对照 `:43-51` 与 `:70-83`（`plain` 命中 id/title 即返回，`normalizeShortcutQuery` 仅用于快捷键分支）逐句相符。② `handleRecord` 注释（`:134-135`）已写明失败走「冲突或系统/输入法保留组合的 warning toast」；对照 `:140-148`（`handleConflict` → `settingsShortcutsConflictDesc` warning）与 `:160-166`（`onReserved` → `settingsShortcutsReservedDesc` warning），覆盖完整。两处均仅注释变更，无行为变化。
- F3（无消费方导出）：**已关闭**。① `pty.ts` 已删除 `export type { IpcResult };` 再导出；第 1 行 `import type { IpcResult }` 仍被本文件 `:188/:199/:217/:227/:236/:250` 的 `PtyBridge` 签名使用；全仓从 `pty` 的导入仅取 `PtyOutputEvent` / `PtyControlEvent` / `PtyBridge` 等类型，无 `IpcResult` 消费方。② `pty-ws.ts:115` 的 `toWsUrl` 已去掉 `export`，全仓 grep 仅剩本文件定义 `:115` 与调用 `:446`，以及 `workspace-events-ws.ts:3` 注释提及；无外部导入。删除后无死导出残留。

## 新增发现

- 无。逐项核对 rev2 改动（大小写不敏感平台判定与新用例、两处注释、两处导出面清理）未引入行为回归、契约错误或新注释漂移；其余 15 个文件内的 rev1 既有改动（AltGraph/IME 守卫、保留组合警告、`mouseShape` 解码与 JSON 对象校验）与上一轮一致且源码/测试吻合。

## 记录不修

- `adlo/frontend/src/shared/ipc/workspace-events-ws.ts:3` 注释写「与 `pty-ws.toWsUrl` 同构」，在 `toWsUrl` 去掉 `export` 后该写法略似指向导出名；函数本身仍存在于 `pty-ws.ts:115`，仅是同构说明、不改变事实与行为，属非 owner 文件纯措辞，记录不修。
- 上一轮「记录不修」各项（AltGraph/IME 守卫必要性、`pty-ws` 非对象帧与 `mouseShape` 边界防护、34 项鼠标形状类型镜像与运行时白名单分工、`keybinds.test.ts` 未固定 `navigator.platform` 依赖 Windows `mod→ctrl`、可选导出面 `ActionCallbacks`/`ModifierFlags`/`isModifier`/`normalizeKey`、`CommandMeta.scope` 的 `'global'` 默认语义）经复核仍维持原结论，本轮无新增反例。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
