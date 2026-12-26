## 范围

- scope：changes-panel
- phase：r1
- rev：2
- 归属文件（7）：`FileNavigatorShell.tsx`、`hooks/index.ts`、`hooks/useFileTreeSelectionExpansion.ts`、`hooks/useFileTreeSelectionExpansion.test.tsx`、`persisted/registry.ts`、`stores/slices/appUpdateSlice.ts`、`stores/slices/__tests__/appUpdateSlice.test.ts`。
- 只读上下文：`useAppUpdateWatcher.ts`、`UpdateNotificationCard.tsx`、`AboutSettings.tsx`、`TitleBarNotifications.tsx`、`shared/ipc/update.ts`、后端 `commands/update.rs` diff、`tests-ack-r1-rev2.md`、进度真源。
- 实跑测试：`pnpm --dir adlo/frontend run test:one -- src/app/stores/slices/__tests__/appUpdateSlice.test.ts`（单文件，21 passed）；其余用例仅删除性推演，未跑其他套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，安装失败未恢复 downloaded）— **已关闭**：`appUpdateSlice.ts:274-299` 记录 `previousVersion`，`update.install()` 失败后调用 `update.staged(notesLanguageOf(get()))` 探测暂存；`staged.ok && staged.data && staged.data.version === previousVersion` 时恢复 `appUpdateStatus: 'downloaded'` 及暂存返回的 `version/notes/publishedAt/source` 并保留 `appUpdateError: result.error.message`，否则回落 `error`（后续走下载/检查）。后端 `app_update_install` 仅 `launch_installer` 启动失败时返回错误且不清理暂存（`commands/update.rs` diff 行 387-405），校验失效时清空暂存使探测返回 null，与实现假设一致。新增两条用例 `appUpdateSlice.test.ts:334-384` 分别覆盖暂存仍有效与已清理，断言会随恢复/回落分支删除而变红（实跑 21 passed）。
- F2（low，FileNavigatorShell 调用点注释未限定模式）— **已关闭**：`FileNavigatorShell.tsx:643-645` 注释已改为「仅文件树模式（navigatorMode === 'tree'）下…；检索/大纲模式只记录选中、不写展开态，细节见 useFileTreeSelectionExpansion」，与 `useFileTreeSelectionExpansion.ts:11-16` JSDoc 及 `:21-33` 实现一致。
- F3（low，restoreAppUpdate 用例标题与断言不符）— **已关闭**：`appUpdateSlice.test.ts:299-310` 标题改为「已有可用更新状态时 restoreAppUpdate 不覆盖当前状态、不发起 staged 请求」，实际场景为 `available`，断言 `bridge.staged` 与 `bridge.check` 均未调用、状态保持 `available`，标题与断言一致。
- F4（low，registry 注释写死字段数量）— **已关闭**：`registry.ts:401-405` 注释改为「各字段允许 `null`（从未发生过）；类型不符时回退默认值（字段清单见 `AppUpdatePersistedState`）」，不再写数量；`read` 返回 `undefined` 由 `adl:update.state` 的 `fallback: DEFAULT_APP_UPDATE_PERSISTED` 承接（`:1416-1422`），表述属实。

## 新增发现

- 无。rev2 对 scope 的改动即 F1-F4 的修复；复查异步/生命周期专项：`installAppUpdate` 的 `installing` 期间 `checkAppUpdate`/`downloadAppUpdate`/`restoreAppUpdate` 均有状态守卫，更新卡片在 `installing` 时隐藏动作行，`staged` 探测结果按版本比对后写回，未见用过期快照覆盖或并发写回回归。

## 记录不修

- 可选 UX 观察：安装失败恢复 `downloaded` 时保留的 `appUpdateError` 在 `UpdateNotificationCard`（仅 `status === 'error'` 渲染错误行）与 `AboutSettings`（仅 `status === 'error'` 渲染告警）均不展示；需求只要求恢复 `downloaded` 且可直接重试安装（已满足，卡片/关于页主按钮仍为「安装」），不修。
- 可选边界观察：`installing` 期间更新卡片关闭按钮仍可点，若此时安装失败恢复 `downloaded`，`installAppUpdate` 未像 `downloadAppUpdate` 那样调用 `ensureUpdateCard`；但 `TitleBarNotifications` 绿点本就要求存在 update 卡片，About 页仍显示安装入口，不构成行为回归，不修。
- P5 台账：docs/adr/0027-update-install-without-confirmation-dialog.md → 修订其 Consequences「下载完成是易失状态…重启回到可下载」与 2026-11-18 修订段「24h 提示节流」，同步本轮决策（暂存落盘到数据根 `updates/`、重启/安装失败恢复 `downloaded`、未跳过版本每次检查都补齐唯一卡片、移除 `lastPromptedVersion/At`）。
- P5 台账：docs/architecture/features/update.md → 更新文件地图与快速判断（`commands/update.rs` 不再用 `on_before_exit` 收尾、新增 `update_stage.rs` 与 `app_update_staged`、状态机不再有 24h 检查节流）。
- P5 台账：docs/root-cause-to-close/2026-12/progress-2026-12-26-231740.md → P4/P5 完成后回填审查结果与完成状态（本轮仅 P5 归档时同步）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
