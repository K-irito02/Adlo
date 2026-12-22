## 范围

- scope：frontend-ipc-bridge
- phase：r1
- rev：4
- 审查文件（18）：`adlo/frontend/dev/previewTerminalService.ts`（删除）、`adlo/frontend/dev/tsconfig.json`、`adlo/frontend/src/httpBridge.ts`、`adlo/frontend/src/httpBridge/__tests__/stream-sse.test.ts`、`adlo/frontend/src/mock/mock-shared-pty.ts`、`adlo/frontend/src/mock/mock-shared.ts`、`adlo/frontend/src/mock/mock-terminal.ts`、`adlo/frontend/src/preview-bridge/preview-pty-bridge.test.ts`、`adlo/frontend/src/preview-bridge/preview-pty-bridge.ts`、`adlo/frontend/src/preview-bridge/preview-reachability.ts`、`adlo/frontend/src/shared/ipc/__tests__/pty-ws-frames.test.ts`、`adlo/frontend/src/shared/ipc/__tests__/pty-ws.test.ts`、`adlo/frontend/src/shared/ipc/__tests__/terminal-protocol.test.ts`、`adlo/frontend/src/shared/ipc/pty-ws.ts`、`adlo/frontend/src/shared/ipc/pty.ts`、`adlo/frontend/src/shared/ipc/terminal-protocol.ts`、`adlo/frontend/src/tauri-bridge/index.ts`、`adlo/frontend/src/test-setup.ts`
- 本轮增量：与 rev3 快照逐文件哈希比对，仅 3 个文件变化——`terminal-protocol.test.ts`（用例标题）、`pty-ws.ts`（无 ID error 注释）、`pty.ts`（能力摘要与 `create` 参数说明）；其余 15 个文件与 rev3 快照逐字节相同。
- 需求对照：进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-22-184758.md`（事项 1 迁移决策、事项 4 遥测、事项 5/6 体验修复）、迁移设计规格 `docs/superpowers/specs/2026-12-22-terminal-libghostty-vt-migration-design.md`；只读上下文：`adlo/crates/server/src/pty_ws.rs`、`adlo/crates/pty/src/shell_resolver.rs`、`adlo/frontend/src/tauri-bridge/index.ts`、`adlo/frontend/src/preview-bridge/{index.ts,preview-pty-bridge.ts}`、`adlo/frontend/src/main.tsx`。
- 只读约束：只读 `.review-diffs/*-r1-rev4.diff` 快照与当前工作区源码；未运行 git diff/log/show，未运行测试套件，未启动 dev server/浏览器，未占用端口，未修改任何源码/配置/测试（仅写本报告）。测试有效性按删除性推演判断。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev3 F1（low，`terminal-protocol.test.ts` 用例标题承诺“copies ArrayBuffer input”但无对应断言/实现）**已关闭**：`terminal-protocol.test.ts:168` 标题已改为「decodes partial frame without palette from an ArrayBuffer input」，与 `171-175` 行断言（`decodeRenderFrame(buffer)` 的 `full/palette/dirty/selected`）一致；实现 `terminal-protocol.ts:193-204` 的 `toUint8Array` 对 `ArrayBuffer` 走 `new Uint8Array(data)` 视图（不再声称拷贝），用例只锁 ArrayBuffer 入参解码路径。`tests-ack-r1-rev4.md:115` 已同步为「删掉 `decodeRenderFrame` 的 ArrayBuffer 入参转换或脏行无 palette 解析后 `full/palette/dirty/selected` 断言变红」；删除 `toUint8Array` 的 ArrayBuffer 分支会使 `decodeRenderFrame(buffer)` 无法按字节读取而断言/抛错变红，删除无 palette 分支会使 `palette` 断言变红。
- rev3 F2（low，`pty-ws.ts` 无 ID error 注释写窄为“只在 create 失败时发送 / dispatch_frame 的 Err 分支”）**已关闭**：`pty-ws.ts:363-365` 已改为事实口径——无 ID error 除 create 失败外，也可能来自 `dispatch_frame` 对畸形/缺字段/未知 kind 帧返回的 `DispatchOutcome::error(None, …)`，两者均按队首 create 归因、后续应改走请求 ID 归因（引用 `pendingCreates` 注释，见 `pty-ws.ts:139-151`）。已对照 `pty_ws.rs:166,169,231,237,247,256,265,272,281,289,316,328,339,355,384,391,397,403,409,416` 的 `error(None, …)` 分支与 `pty_ws.rs:608-614`（仅 `Some(sid)` 写 `sessionId`）；客户端 `pty-ws.ts:366-376` 对带 sid 仅告警、对无 sid/空串在有排队 create 时结算队首，与注释一致；旧的 `dispatch_frame 的 Err 分支` 说法已移除。
- rev3 F3（low，`pty.ts` 把 `shell` 参数误写为“路径”，能力摘要过时）**已关闭**：`pty.ts:140` 已改为「终端配置对象：`shell`（`powershell`/`cmd`/`bash` profile 名称，缺省 `powershell`）、`cwd` 工作目录、`cols` 列数、`rows` 行数」，与 `shell_resolver.rs:14-16`（仅接受三种 profile，`:172` 未知值报 `Unknown shell`）及 `pty_ws.rs:179-183`（缺省 `"powershell"`）一致；`pty.ts:133` 能力摘要已补齐输入/按键/鼠标/粘贴/搜索/主题/可见性控制与订阅帧/事件，`134-135` 行“桌面与浏览器均经共享 `/pty` WebSocket 连接 `adl-server`；浏览器不可达时返回明确不可用错误、不提供本地假终端”经 `tauri-bridge/index.ts`（`createTauriBridge` 经 `ptyWs`）、`preview-bridge/index.ts:114` 与 `preview-pty-bridge.ts:104-115`（不可达返回 `createUnavailablePtyClient`）核对属实；`main.tsx:44-53` 浏览器模式走 preview bridge，未回退 mock 假终端。全 scope 无旧 `@command pty_*` 残留。
- rev1/rev2 已关闭项无回归：15 个未变文件与 rev3 逐字节一致；3 个变化文件仅涉及标题与注释文案，未改动任何运行时行为、签名或测试断言逻辑。

## 新增发现

- 无。

## 记录不修

- `terminal-protocol.ts:171-177` 每个 `text()` 新建 `TextDecoder`（rev1/rev2/rev3 已记录的可选优化）：不影响正确性，留作后续可选优化。
- `mock-terminal.ts:10,12` 预存未使用导入 `MAX_PTY_LISTENERS`、`ptyOutputListeners`（ESLint `no-unused-vars` 为 warn）：纯风格清理，导出仍被 `mock-bridge.ts:15,101` 消费，不改变行为，不列入主表。
- `pty.ts:133` 能力摘要按“用于”示例列举，未逐项写出 `sendFocus` / `scroll`；摘要内容均真实且无“仅/全部”等排他断言，属可选措辞完整度，不作为需修复项。
- 文档（ADR/进度/架构/术语表/UI 手册等 `docs/**`）与本轮代码事实同步留给 P5，不列入 R1 需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
