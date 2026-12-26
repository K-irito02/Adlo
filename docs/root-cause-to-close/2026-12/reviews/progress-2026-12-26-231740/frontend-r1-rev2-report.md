## 范围

- scope：frontend
- phase：r1
- rev：2
- 归属文件：`adlo/frontend/src/app/hooks/useAppUpdateWatcher.test.tsx`、`adlo/frontend/src/app/hooks/useAppUpdateWatcher.ts`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/mock/mock-update.ts`、`adlo/frontend/src/shared/ipc/__tests__/unsupported.test.ts`、`adlo/frontend/src/shared/ipc/unsupported.ts`、`adlo/frontend/src/shared/ipc/update.ts`、`adlo/frontend/src/tauri-bridge/tauri-update.ts`
- 只读上下文：`appUpdateSlice.ts`、`appUpdateSlice.test.ts`、`generalActions.ts`、`workspaceSlice.ts`、`resolveLanguage.ts`、`kernel/types.ts`、`App.tsx`、`test-fixtures/appInfo.ts`、`commands/update.rs`（`UpdateCheck` / `StagedUpdateInfo` / `app_update_staged` 签名）
- 仅运行单个定向用例：`pnpm --dir adlo/frontend run test:one -- src/app/hooks/useAppUpdateWatcher.test.tsx` → `Test Files  1 passed (1)` / `Tests  1 passed (1)`；未跑完整测试套件，未启动 dev server / 浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [medium 正确性/Spec] appInfo/语言配置加载前发出 `staged` → **已关闭**。
  - `useAppUpdateWatcher.ts:20,24-29` 新增 `appInfoReady = useAppStore((s) => s.appInfo !== undefined)`，`!bridge?.supported || !appInfoReady` 时整段 effect 直接返回；`appInfo` 仅在 `bootstrap()`（`generalActions.ts:272-309`，`Promise.all` 完成后整体 `set({ appInfo: appInfoResult.data })`）或 `sendPreferencePatch`（`generalActions.ts:221`）整体写入，`AppInfo.config` 为必填字段（`kernel/types.ts:391`），因此 `appInfoReady` 为真即保证 `config.language` 已就绪，`notesLanguageOf(get())` 不再回落到 `navigator.language`。
  - 删改推演：去掉 `!appInfoReady` 守卫（恢复挂载即 `restoreAppUpdate()`）后，`useAppUpdateWatcher.test.tsx:49` 的 `expect(restoreAppUpdate).not.toHaveBeenCalled()` 变红；去掉 `appInfoReady` 依赖数组项则 appInfo 到位后 `restoreAppUpdate` 不再补触发，`:57` 的 `toHaveBeenCalledTimes(1)` 变红；`appUpdateSlice.test.ts:312-332` 已覆盖「配置语言 en-US 优先于 navigator zh-CN → `bridge.staged('en')`」。门控与语言解析两条链路均有可失败断言。
  - 注释同步：`useAppUpdateWatcher.ts:10-13,28` 已将「挂载即恢复」改为「界面配置语言就绪后恢复」。
- F2 [low 正确性/Standards] unsupported 测试标题「三个动作」且未断言 `staged` → **已关闭**。
  - `unsupported.test.ts:46` 标题改为「四个动作」，`:49-54` 循环包含 `await bridge.staged('zh')` 并沿用 `ok === false` + `error.code === 'NOT_SUPPORTED'` 断言；`unsupported.ts:51` 实现 `staged: () => notSupported()`。删掉实现中的 `staged` 会因 `bridge.staged is not a function` 抛错变红，改为成功返回会因 `result.ok` 断言变红。
  - 关联注释：`httpBridge.ts:1479-1481` 与 `mock-update.ts:5-6` 枚举的 `check/staged/download/install` 与实现一致；`tauri-update.ts:16`「四个命令 + 两个事件通道」与四个命令方法及两条 `subscribeChannel` 一致，`staged` 传参名 `{ language }` 与 Rust `app_update_staged(app, language: String)` 一致；`update.ts:29-37` 的 `AppUpdateStagedResult` 字段与 `StagedUpdateInfo`（camelCase：version/notes/publishedAt/source/downloadedAt）逐项一致。

## 新增发现

- 无。

## 记录不修

- `AppUpdateStagedResult.downloadedAt`（`shared/ipc/update.ts:36`）无前端读取点：该类型直镜像 Rust `StagedUpdateInfo`（`commands/update.rs:67-75`），按 IPC 字段镜像契约例外保留，不作死代码处理。
- `useAppUpdateWatcher` 在 `appInfo` 始终未就绪（`getInfo` 失败）时不会恢复/定时检查：属语言就绪门控的有意取舍，失败路径由启动错误态承载，不另开恢复分支。
- P5 台账：docs/adr/0027-update-install-without-confirmation-dialog.md（Consequences「下载完成是易失状态…重启后回到可下载、绿点消失」及修订「自动检查仍守 24h 节流/仅手动补卡」）→ 用 domain-modeling 按 2026-12-26 决策修订 ADR-0027（校验通过的暂存包跨重启恢复、取消 24h 提示节流、未跳过版本自动补卡）
- P5 台账：docs/architecture/features/update.md（文件地图缺 `update_stage.rs` 与 `app_update_staged`；`commands/update.rs` 的 `on_before_exit` 收尾已改为 `launch_installer` + 启动成功才隐藏/退出；状态机仍写检查节流）→ P5 同步更新子系统文档
- P5 台账：docs/root-cause-to-close/2026-12/progress-2026-12-26-231740.md 事项 2 测试接缝称 watcher 覆盖「浏览器模式不调用」，但新增 `useAppUpdateWatcher.test.tsx` 仅有 `supported: true` 用例 → P5 同步测试接缝描述或补 `supported: false` 用例
- P5 台账：GLOSSARY.md 应用更新术语（暂存安装包 / 更新就绪跨重启恢复语义）→ P5 用 domain-modeling 核对是否登记或修订

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
