## 范围

- scope：terminal-resize
- phase：r2
- rev：5
- 快照：`.review-diffs/` rev5（6 个文件：`XtermTerminal.tsx`、`XtermTerminal.resizeGuard.test.tsx`、`terminalPtyRuntimeSingleton.test.ts`、`terminalResizeController.test.ts`、`terminalResizeController.ts`、`terminalXtermPool.ts`）
- 只读审查：未运行 `git diff/log/show`，未改源码，未跑测试套件；未启动任何 dev server / 浏览器进程（无端口占用）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。R1 对本 scope 的历史结论为零问题；本轮按要求独立重审快照，不复用旧 rev 结论。

## 新增发现

- 无。

## 核查记录（R2 重点项逐条）

### 控制器状态与守卫

- `lastApplyAt`（`terminalResizeController.ts:78`）：只在 `commit` 写入，只在 shell 分支算 `elapsed` 读取，是限频的唯一时钟依据 → 必要。
- `lastGrid`（`:79-80`）：只在 `commit` 写入；`pump` 的两处同尺寸短路读取 → 必要（F1 修复后唯一「已套用网格」来源）。
- `lastReported`（`:81-82`、`:239-243`）：经推演与 `lastGrid` 恒等——两者只在 `commit` 写入同一个 `dims`；跳过上报的分支里 `lastGrid` 仍被写成 `dims`，而 `lastReported` 不变（此时二者已相等）。因此该守卫等价于「`dims` 等于最近一次已提交网格」。其**作用真实**：TUI 冻结期间尺寸先放大再回到上次已提交值时，`settle` 仍会 `commit`，守卫可避免重复向 PTY 上报同尺寸（避免多余 SIGWINCH 触发的 TUI 清屏重绘）。状态本身是可选简化（单状态可替代），非行为缺陷，见「记录不修」。
- `pending`（`:77`）：`requestFit` 置真；`pump` 各分支消费；`scheduleThrottle` 回调以它跳过「已提交后的空转」→ 必要。唯一例外是 `:202`（settle 到点但 `canFit=false`）的 `pending = true`：此后没有定时器或帧会消费它，恢复依赖 visibilitychange / focus / ResizeObserver 触发 `requestFit`（其自身会置真）。属「请求仍未完成」的显式标记，无行为差异，见「记录不修」。
- `deferred`（`:83-84`）：F1 修复的核心（不可提交时保留目标），读写均必要。
- `sameViewport` 重复判断（`:150` 与 `:155`）：两分支副作用不同——前者重置 settle（目标未变、继续冻结），后者直接返回（已提交且无待提交目标）。合并会隐藏这一差异，不建议合并。
- `:164-165`（回到 shell 时清 settle + 清 deferred）：F2 修复，必要。
- 组件侧 `apply` 的 `entry.terminal.cols/rows` 同尺寸守卫（`XtermTerminal.tsx:125-127`）：不是控制器状态的重复。池 `acquire` 重挂路径会直接 `fitAddon.fit()` 改网格（`terminalXtermPool.ts:378-393`），控制器不知情；该守卫让控制器与真实网格对齐（`apply` no-op，上报仍由控制器判断）→ 必要。

### 渲染器同步 / 补 fit

- `refitAfterRendererChange`（`XtermTerminal.tsx:174-181`）：rAF 一帧后按新渲染器测量；另加 80ms 二次测量。二者均走同一 `requestFit`，由控制器同尺寸短路吸收，不会产生重复 `apply`/`report`；80ms 的依据未在注释或专项用例中说明，见「记录不修」。
- `hadWebgl` 比较（`:192-198`）：比较的是「同步前后渲染器是否真的变化」；不变时不补 fit，避免每次挂载都多一次测量。变化判断本身依赖 `enableWebgl/disableWebgl` 的真实效果，构成有意义的前后对照 → 必要，不是多余守卫。
- `apply` 中 `requestAnimationFrame(() => element.style.visibility = '')`（`:138-140`）：不像可取消的 rAF 那样在卸载时清理——这是正确的：元素属于池内长期存活的 hostEl，取消恢复反而会让其保持隐藏。
- 三个缓冲/渲染器边界 `try/catch`（`isTui`、`measure`、`apply`/`refresh`）：针对「池实例可能已被 release 释放」「`proposeDimensions` 在未布局时可抛」的系统边界，属正当错误处理，不按冗余防御处理。

### 诊断日志

- `resize.measure`（`XtermTerminal.tsx:159-169`）：仅在 `commit`（网格实际变化）时输出，shell 拖动上限约 16Hz；是进度文件登记的排障键（P5 同步文档），保留，不删不降级。
- `renderer.webgl-enabled` / `renderer.webgl-disabled`（`terminalXtermPool.ts:316`、`:331`）：每次缓冲切换各一条，用于确认渲染器与 TUI 状态对应，保留。
- 旧诊断日志 `resize.skip-fit` 已删除（原用于隐藏/零尺寸跳 fit 的排障），符合「根因修后清理」；`renderer.webgl-enabled` 从 `tryLoadWebglAddon` 移到 `enableWebgl`，避免加载点与实际开关不一致。

### 测试与 mock

- `terminalResizeController.test.ts`：`commitCalls`、`applyCalls`、`reports`、`frames`、`timers` 均有断言消费；无仅脚手架、无断言的残留。`cancelFrame` 为 no-op stub，但 dispose 用例标题承诺的是「不再 apply/report」，由 `disposed` 守卫满足，标题未超出断言。
- `XtermTerminal.resizeGuard.test.tsx`：新增 mock 字段（`resize`/`refresh`/`buffer.onBufferChange`/`webglAddon` 存取器/`terminal.element`）均被实现路径实际读取；删除无断言的 `fit` spy 与顶层 `@xterm/addon-webgl` mock 正确。各用例断言可删除性成立（删 60ms 限频 → 第二次提交断言变红；删 TUI 冻结 → 拖动期间 apply 断言变红；删 WebGL 隐藏一帧 → visibility 断言变红）。
- `terminalPtyRuntimeSingleton.test.ts`：仅删除已废弃的 `renderer` 夹具字段，全仓已无该字段消费者（grep 剩余 `renderer` 均为无关词或测试标题）。

## 记录不修

- `lastReported` 与 `lastGrid` 恒等，可合并为单状态；本轮不改（行为等价的可选简化，改它需要同步验证「TUI 回到已提交尺寸不重复上报」这一未被用例覆盖的路径）。
- `terminalResizeController.ts:202` 的 `pending = true` 无直接消费者；保留为显式待处理标记，无行为差异。
- `XtermTerminal.tsx:175-181` 的 80ms 二次测量缺依据说明；建议后续补一句注释或实测确认可删（当前由控制器同尺寸短路吸收，删除存在 TUI 字符度量收敛回归风险，本轮不修）。
- `docs/knowledge-base/interaction/terminal/terminal-xterm-tui-hardening-2026-12-01.md` 仍写 `resize.fit` / `resize.skip-fit` 日志键：文档范围，P5 处理（进度文件已登记）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
