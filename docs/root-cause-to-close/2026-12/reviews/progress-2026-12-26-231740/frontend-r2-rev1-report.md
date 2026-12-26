## 范围

- scope：frontend
- phase：r2
- rev：1
- 归属文件：`adlo/frontend/src/app/hooks/useAppUpdateWatcher.ts`、`adlo/frontend/src/app/hooks/useAppUpdateWatcher.test.tsx`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/mock/mock-update.ts`、`adlo/frontend/src/shared/ipc/unsupported.ts`、`adlo/frontend/src/shared/ipc/__tests__/unsupported.test.ts`、`adlo/frontend/src/shared/ipc/update.ts`、`adlo/frontend/src/tauri-bridge/tauri-update.ts`
- 只读上下文：`appUpdateSlice.ts`、`appUpdateSlice.test.ts`、`mock-bridge.ts`、`preview-bridge/index.ts`、`commands/update.rs`（`UpdateCheck` / `StagedUpdateInfo` / `app_update_staged`）
- 仅运行单个定向用例：`pnpm --dir adlo/frontend run test:one -- src/app/hooks/useAppUpdateWatcher.test.tsx` → `Test Files  1 passed (1)` / `Tests  1 passed (1)`；未跑完整测试套件，未启动 dev server / 浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（R1 frontend rev2）结论 0 项，无未关闭 finding。

## 新增发现

- 无。

## 记录不修

- `AppUpdateStagedResult.downloadedAt`（`shared/ipc/update.ts:36`）无前端读取点：该类型直镜像 Rust `StagedUpdateInfo`（`commands/update.rs:66-75`），注释已标明 Rust 侧来源，按「镜像契约」例外保留，不作死代码处理。
- `createMockUpdateBridge`（`mock/mock-update.ts:8-10`）仅转发 `createUnsupportedUpdateBridge()`：仍被 `mock-bridge.ts:145` 引用（preview 桥经 `mockDigitalLifeBridge.update` 复用），与其它 mock 域工厂命名一致，非无消费者封装。
- `unsupported.ts:36`「三端共用」与 `httpBridge.ts:1482-1483`「preview/mock bridges use the same shared unsupported implementation」经核对与实现一致：HTTP（`httpBridge.ts:1484`）、mock（`mock-bridge.ts:145`）、preview（`preview-bridge/index.ts:306`）均落到同一份不支持实现。
- P5 台账：`docs/adr/0027-update-install-without-confirmation-dialog.md`、`docs/architecture/features/update.md`、`docs/root-cause-to-close/2026-12/progress-2026-12-26-231740.md`、`GLOSSARY.md` → 延续 R1 frontend 已登记的 P5 同步项，本轮无新增文档漂移。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
