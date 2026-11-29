# dsh-opencode-adapters — R2 rev3 清理审查报告

## 范围

- 审查对象（scope 同 manifest-rev3，仅本 scope 产出 finding）：
  - `adlo/frontend/src/app/features/dsh/dshVersionBridge.ts`
  - `adlo/frontend/src/app/features/dsh/__tests__/dshVersionBridge.test.ts`
  - `adlo/frontend/src/app/features/opencode/opencodeVersionBridge.ts`
  - `adlo/frontend/src/app/features/opencode/__tests__/opencodeVersionBridge.test.ts`
  - `adlo/frontend/src/app/features/opencode/OpencodeSettings.tsx`
  - `adlo/frontend/src/app/i18n/zh-CN/opencode.ts`
  - `adlo/frontend/src/app/i18n/en-US/opencode.ts`
- 依据：`.review-diffs/manifest-rev3.md` 与各文件 `-rev3.diff`（与 rev2 内容一致，无新增改动）。
- R2 只核对：死代码 / 未用导出、冗余守卫、根因修复后多余的防御、应删或降级的诊断日志、注释漂移、可删的临时兼容残留。
- 只读源码；未运行 git / 测试 / 门禁，未启动任何服务或端口；除本报告外未写文件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 已零问题（rev1 五项 finding 于 rev2 全部关闭），无未关闭项需要复核。

## 新增发现

无。本轮未发现需修复的清理项，逐项核对如下：

- 死代码 / 未用导出：两个适配器的导出面均有真实消费方——`createDshVersionBridge`（`useDshSettings.ts:79`）、`createOpencodeVersionBridge` / `peekOpencodeSource` / `prefetchOpencodeSnapshot` / `resetOpencodeSnapshotCache`（`OpencodeSettings.tsx`、`ToolPathsBlock.tsx`、`FirstRunProvisioningWizard.tsx`、`SettingsPanel.tsx`）；`DshVersionBridgeActions` 由测试引用，`DshVersionBridgeDeps` / `OpencodeVersionBridgeDeps` 为工厂入参类型。无孤儿导出。
- 冗余守卫：`checkUpdate` 的 `if (!st)` 与 `peekSnapshot` / `readSnapshot` 的 null 判断是 `DshVersionStatus | null` 的类型收窄所必需（删除需引入非空断言，反而更差）；`recentError` 的 `(entry.lastSeenAt ?? 0)` 同由 `lastSeenAt?: number` 的可选类型决定。均不构成可删的冗余。
- 根因修复后多余的防御：`failed()` 的「无原因回退通用文案」分支在「取消→cancelled」之外才可达，语义完整；`load` 改 silent 与 `checkUpdate` 的 `prereleaseUnknown` 前置分支均为修复本体，无重叠防御。
- 诊断日志：本 scope 七个文件内无 `console.*` / `debugger` / TODO/FIXME/HACK 残留。
- 注释漂移：`recentError` / `failed()` / `errorSince` / 两处 `checkUpdate` / 两处 `load` 的注释与当前实现逐句相符（`errorSince` 的「新入队/更新」与过滤条件 `lastSeenAt >= errorSince` 一致；`failed()` 已如实描述「有原因→静默、无原因→通用文案」）。
- 临时兼容残留：`resetOpencodeSnapshotCache` 同时服务生产（组级恢复、首启向导）与测试，不是测试专用残留；`formatVersion` 的 `0.0.0-` 前缀处理、`readPersistedMode` 的三态校验均为产品语义。无待删兼容层。

## 记录不修

- 前轮已记录、按 R2 指示不重开的清理项：`dshVersionBridge.ts:332`（`afterMutation` 中未被读取的 `errorSince` 赋值）与 `dshVersionBridge.test.ts:570/572`（重复的 `updateDsh` 负向断言）。二者均无行为影响，维持原记录。
- `dshVersionBridge.ts:275-277` 的 `checkUpdate` 注释未逐项列出「无法确认 / 暂无可安装 / 已是最新」三个无候选分支与发布时间的版本序回退；该注释只描述通道择一规则、不与实现冲突（择一回退由 `pickHarnessUpdateCandidate` 自身注释承担），判为记录不修。
- `opencodeVersionBridge.ts:85` / `:120` 等存量注释（预热与缓存重置的用途说明）非本次改动范围，不扩审。

## 结论

- 需修复项：0
