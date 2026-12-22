## 范围

- scope：frontend-terminal-renderer
- phase：r2
- rev：4
- 审查文件（manifest Scope ownership 15 个）：`adlo/frontend/src/app/features/terminal/model/{terminalCursor,terminalImageCache,terminalScreen,terminalSelection}.ts` 及其测试；`adlo/frontend/src/app/features/terminal/renderer/{terminalCanvas2dRenderer,terminalFont,terminalImageGeometry,terminalRenderer,terminalRendererTypes,terminalWebglRenderer,terminalRenderer.test}.ts`。
- 本轮变化核对（manifest `Scope changes` + r2 rev4 快照）：仅 `terminalSelection.ts` 的 `LinkHit` 字段收窄改动（F1 修复）；其余 scope 文件与 rev3 保持同状态。
- 证据来源：只读 `.review-diffs/*-r2-rev4.diff` 快照、当前工作区源码与消费方 `adlo/frontend/src/app/components/terminal/TerminalView.tsx`；未启动 dev server / 浏览器 / 后台进程，未运行测试套件，未运行 git diff/log/show，未改动源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码，`LinkHit` 仅写不读字段）：**已关闭**。当前 `terminalSelection.ts:125-127` 的 `LinkHit` 仅保留 `{ url: string }`；`linkAtCell` 命中分支 `:151` 返回 `{ url: match[0] }`；`colStart` 仍为本地变量参与 `col >= colStart && col <= effectiveEnd` 命中判断（`:147,149-150`），命中语义与行为不变。全前端检索 `colStart` / `colEnd` 仅命中 `terminalSelection.ts` 内本地变量，无对 `LinkHit` 旧字段的残留引用；测试 `terminalSelection.test.ts:103-111` 仍只读 `.url`，删除性推演下若恢复无人读取的字段属死代码而非行为回归，现有断言保持通过。
- F2（rev1 残留死代码）：**已关闭且无回归**，rev3 已清除的恒真/不可达分支在 rev4 源文件中保持删除状态。
- F3（low，`createRenderer` / `rendererOptions` 测试接缝）：**未关闭不修**（沿用 rev3 理由转「记录不修」）：生产侧无传入方，仅 `TerminalView.test.tsx` 注入假渲染器隔离真实 WebGL/Canvas 像素；注释明确标注测试接缝，真实工厂双路径由 `terminalRenderer.test.ts:804-813` 覆盖。保留理由成立。
- 主代理 4d 说明核验：`terminalRenderer.ts:12-32` 仅保留 `onContextLost` 与 `createRenderer` 两个选项，`createTerminalRenderer` 先走测试接缝，再尝试 WebGL2 并捕获降级 Canvas2D；`forceCanvas2d` 全前端零命中，无残留引用。

## 新增发现

- 无。

## 记录不修

- F3 `createRenderer` 测试接缝：理由与验证过程见「上轮问题关闭情况」F3，按 review-brief §7 保留；由主代理转写进度文件。
- `terminalWebglRenderer.ts` 文本 run tile 图集演进（字形级缓存/多页图集、按行 GPU 缓存、图集溢出最多 4 轮重试）沿用进度文件 P5 台账，不在本轮重复列项。
- 协议镜像字段 `TerminalCursor.wideTail/passwordInput`、`TerminalRow.dirty`、`TerminalRenderFrame.dirty/imagePlacementsGeneration` 与后端 serde 形状一一对应，保留作契约镜像，不按死字段处理。
- 文档/ADR/GLOSSARY 与进度文件事实同步留 P5。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
