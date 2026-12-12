## 范围

- scope：terminal-resize
- phase：r1
- rev：2
- 文件（8 个 owner）：XtermTerminal.tsx + resizeGuard 测试、terminalResizeController.ts + 测试、terminalXtermPool.ts + 测试、xtermCursorReflow.ts + 测试
- 复核基准：rev2 快照 + 工作区源码 + xterm 6.0.0 产物（`adlo/frontend/node_modules/@xterm/xterm/lib/xterm.js`：`WriteBuffer._innerWrite`、`CoreTerminal.reset`、`BufferService.reset`、`BufferSet.reset`、`BufferApiView.init`）
- 本轮 diff 变化仅 4 个文件：terminalXtermPool.ts、xtermCursorReflow.ts、terminalXtermPool.test.ts、xtermCursorReflow.test.ts（另 XtermTerminal.tsx 仅注释）；terminalResizeController.ts 与 resizeGuard 测试与 rev1 逐字节同尺寸，未改动

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，rekey 的 RIS 重建 Buffer 导致补丁丢失）— **已关闭**。`rekey` 现在 `entry.terminal.write('\x1bc', () => installCursorLineReflowPatch(entry.terminal))`（terminalXtermPool.ts:412-414），并写明「解析完成后再装」。时序已核对：xterm `WriteBuffer._innerWrite` 先 `_action(parse)` 再调该 chunk 的回调，RIS 的 `fullReset()` → `onRequestReset` → `CoreTerminal.reset()` → `BufferService.reset()` → `BufferSet.reset()` 全在解析内同步完成，因此回调拿到的 `buffer.active` 已是重建后的 `_normal`（`BufferApiView.init` 重新指向）；`terminalPtyRuntime.ts:438` 之后的 `setBirthDims`→`applyGrid` 空写入排在 RIS 之后，resize 必然发生在重装之后。新增真实 xterm 用例 `xtermCursorReflow.test.ts:182-205` 锁定「RIS 后 `_buffer` 被替换」，池用例 `terminalXtermPool.test.ts:96-100` 锁定回调重装（删回调或改回无回调写法即红）。
- F2（medium，`reflowCursorLine: true` 与安装入口无回归保护）— **已关闭**。新增 `terminalXtermPool.test.ts:339-351`：`xtermMock.options.at(-1)` 断言 `reflowCursorLine: true`，并用 `reflowMock`（`vi.mock('../xtermCursorReflow')`）断言 `acquire` 调用了 `installCursorLineReflowPatch(entry.terminal)`；删除池构造里的选项或 acquire 里的安装行分别变红（删除性推演成立，且新增的 `xtermMock.options` 不再是死代码）。
- F3（low，冻结策略落地后过时注释）— **已关闭**。terminalXtermPool.ts:442-443 改为「shell 与 TUI 都在拖拽期间冻结、停止变化后一次提交」，:459 改为「shell 使用 DOM 渲染器；拖拽期由控制器冻结」；XtermTerminal.tsx:76-78 改为「resize 不产生 WebGL 黑帧；拖拽期仍由控制器冻结」，不再出现 16Hz/实时重排，注释块内部矛盾消除。
- F4（low，xtermCursorReflow 头注释与实现不符）— **已关闭**。头注释现在写「在 `Buffer.resize` 外层」，依赖字段清单改为 `x/y/ybase/lines/_cols/resize/_optionsService`（与 `RawBufferLike` 一致），并把「始终打开」改为「终端池为实时实例打开（离屏测量实例不打开）」——与 terminalXtermPool.ts:131-137 的测量终端反例一致；`installCursorLineReflowPatch` 的文档补充了「RIS/rekey 重建 Buffer 后需重新调用」。

## 新增发现

- 无。

本轮定向复核（未发现回归）：

- rekey 回调时序：回调经 `WriteBuffer._innerWrite` 在 chunk 解析后触发；与后续 `applyGrid` 的空写入同队列、先后有序，未出现「先 resize 后重装」的窗口。
- 补丁幂等：`__adlCursorReflowPatched` 标记随旧 Buffer 丢弃，新 Buffer 未标记，RIS 回调只装一次；acquire 与 rekey 两条路径不会叠加包装（既有「重复安装不叠加」用例仍成立）。
- 生命周期：若 RIS 回调在 `release`（dispose）之后才触发，`installCursorLineReflowPatch` 只读取 `buffer.active._buffer` 并给 `resize` 挂包装；xterm 的 dispose 不清空 BufferSet，回调也不会被重新排入解析，未产生异常路径。
- 测试删除敏感性：rekey 用例区分「write 带回调」（无回调即红）与「回调里重装」（不调用即红）；acquire 用例覆盖选项与安装两个入口；真实 xterm RIS 用例若删掉 RIS 后的重装，resize 后光标列不再是提示符末尾（红）。

## 记录不修

- 补丁只装 `buffer.active`（普通缓冲区）；TUI 期间 `_alt` 未打补丁，TUI 自行整屏重绘，不依赖光标列补偿。（rev1 结论仍成立）
- settle 发现缓冲区类型变化时只置 `pending = true` 不主动排帧，依赖 buffer change 回调（XtermTerminal.tsx）与 ResizeObserver/visibilitychange 再触发；属可接受设计。
- xtermCursorReflow 的 1 列步进用例只断言 `cursorX`（`cursorY` 仅在放大与 RIS 用例断言）；删补丁时 x 断言会红，回归保护成立。
- docs/** 由 P5 同步（manifest 已列 docs 分组）：若知识库文档仍写 shell 60ms 限频 / 100ms settle，或未记录「RIS 会重建 Buffer、补丁需重装」，请一并修订。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
