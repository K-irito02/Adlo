## 范围

- scope：opencode-settings
- phase：r2
- rev：2
- 审查文件（`manifest-r2-rev2.md` 归属，21 个）：`components/settings/SettingsPanel.tsx`、`components/settings/settingsSearchIndex.ts`、`features/environment/FirstRunProvisioningWizard.test.tsx`、`features/opencode/*`（`OpencodeSettings.tsx` 及其测试、`opencodeVersionBridge.ts` 及其测试、`OpencodeSourceSummaryCard.test.tsx`）、`features/storage-settings/__tests__/ToolPathsBlock.test.tsx`、`i18n/{zh-CN,en-US}/{opencode,settings}.ts`、`stores/slices/uiSliceTypes.ts`、`httpBridge.ts`、`mock/mock-opencode.ts`、`shared/ipc/opencode.ts`、`shared/settings-reset/*`、`tauri-bridge/tauri-opencode.ts`。
- 与 r2-rev1 的差异：`changed-files-r2-rev1.txt` → `r2-rev2.txt` 新增 `SettingsPanel.tsx`、`features/i18n/{zh-CN,en-US}/settings.ts`（`HarnessVersionCard.tsx` 属 harness-version-ui scope，本轮不在本报告范围）；其余本 scope 文件快照内容与上一轮一致。
- 只读上下文（非本 scope，不产出 finding）：`features/harness/HarnessVersionCard.tsx`、`components/settings/settingsGroups.ts`（`getGroupResetPatch`）、`crates/server/src/handlers/harness.rs`（`managed_terminal_env`）、`crates/kernel/src/storage/paths.rs`（`harness_managed_dir`）、`GLOSSARY.md`。
- 本会话未启动 dev server / 浏览器 / headless Chrome，未运行任何测试套件（按简报 §1 做删除性推演）；无端口占用。

### 本轮定向核对：SettingsPanel.tsx:1101-1103 注释与实现

注释现为「OpenCode CLI 组为自有流程（版本来源 + 会话库隔离走 opencode 桥，无偏好 patch，不进 ResetAll 自动序列）」。逐项核对：

1. **版本来源**：`OpencodeSettings.tsx` 组级恢复经 `executeOpencodeResetPlan` 调 `rawBridge.saveVersionSource('auto')`（`shared/settings-reset/opencodeReset.ts:14`），走 `OpencodeBridge`。
2. **会话库隔离**：同计划第二步 `deps.setIsolatedSessionDb(false)`（`opencodeReset.ts:18`），依赖注入自 `rawBridge.setIsolatedSessionDb`（`OpencodeSettings.tsx` 组级恢复调用处）。桥方法四端齐：`shared/ipc/opencode.ts:64`、`httpBridge.ts:1285`（`POST /opencode/isolated-session-db`）、`tauri-bridge/tauri-opencode.ts:17`、`mock-opencode.ts`；服务端路由 `crates/server/src/router.rs:157`。「会话库隔离」即 `isolatedSessionDb` 的语义（`crates/server/src/handlers/harness.rs:407`、`shared/ipc/opencode.ts` 字段注释），措辞与实现相符。
3. **无偏好 patch**：`settingsGroups.test.ts:80` 断言 `getGroupResetPatch('opencode') === null`；`SettingsPanel.tsx:679-685` 的 `updatePreferences` 路径对该组不可达。
4. **不进 ResetAll 自动序列**：`SettingsPanel.tsx:277-280` 在 `allGroupsAtDefault` 过滤中显式排除 `opencode`，与 `:271-273` 注释一致。
5. **后续流程**：`requestOpencodeGroupReset()`（`uiSlice.ts:284` 置 `opencodeGroupResetPending`）→ `OpencodeSettings.tsx:231-235` 消费并 `openGroupResetDialog`（`ConfirmDialog` 在 `:370`），与注释「切组 + 置 pending 信号，由 OpencodeSettings 弹出自有确认对话框并执行」相符。

同时核对本轮新增的 i18n 文案：`i18n/{zh-CN,en-US}/settings.ts` 把存储分类 `harnesses` 的关联描述由「终端可用性」改为「会话数据库」。隔离库实际落在 `<harnesses>/<key>/managed/opencode.db`（`paths.harness_managed_dir` + `harness.rs:433`），该目录归属 `StorageCategory::Harnesses`（`storage/paths.rs:90-98`），故新措辞比旧措辞更准确，属如实修正。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮主表为空（`opencode-settings-r2-rev1-report.md` 结论为零），无未关闭 finding。
- 上一轮「记录不修」中属本 scope 的两条旧术语残留已由本轮改动关闭：`SettingsPanel.tsx:1101` 的「终端可用性」→「会话库隔离」；`i18n/{zh-CN,en-US}/settings.ts` 存储分类的「终端可用性 / terminal availability」→「会话数据库 / the session database」。核对后新措辞与实现相符（见上节），未引入新漂移。
- 全 `adlo/frontend/src` 检索 `终端可用性|terminal availability|terminalInjection|TerminalInjection|终端注入开关` 零命中，无遗留旧术语。
- 其余「记录不修」项（`onSaved` 双写谓词、`setSummarySource` 冗余写、`!bridge` 重复防御、测试夹具重复、`cacheEpoch` 注释枚举、`uiSliceTypes` 注释未提第二条写路径）本轮未触碰，逐条仍成立，沿用上一轮判定，不重复展开。

## 新增发现

- 无。本轮改动只有一行注释与两处 i18n 措辞，均为旧术语清理，未改变行为，未引入回归。

## 记录不修

- `GLOSSARY.md:974`「通用版本卡片」定义仍写「运行态版本与终端可用性在卡片内按工具呈现」。属文档（P5 统一同步），不在 R1/R2 主表；本轮 HarnessVersionCard 已同步示例名，该定义留 P5 处理。
- `uiSliceTypes.ts:243-247` 注释写「OpencodeSettings 挂载时按 … 判定写入」，仍未提开关写盘成功后 `onSaved` 的第二次写入路径（r2-rev1 已记录，语义未错、属不完整），本轮未改该段，沿用「可随手补一句」。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
