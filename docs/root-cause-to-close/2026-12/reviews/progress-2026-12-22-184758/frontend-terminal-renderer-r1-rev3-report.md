## 范围

- scope：frontend-terminal-renderer
- phase：r1
- rev：3
- 审查文件（manifest Scope ownership 15 个）：`adlo/frontend/src/app/features/terminal/model/{terminalCursor,terminalImageCache,terminalScreen,terminalSelection}.ts` 及其测试；`adlo/frontend/src/app/features/terminal/renderer/{terminalCanvas2dRenderer,terminalFont,terminalImageGeometry,terminalRenderer,terminalRendererTypes,terminalWebglRenderer,terminalRenderer.test}.ts`。
- 证据来源：只读 `.review-diffs/*-r1-rev3.diff` 快照与工作区源码；交叉核对 `.review-diffs/frontend-terminal-renderer-r1-rev2-report.md`、`.review-diffs/tests-ack-r1-rev3.md`、`.review-diffs/claims-r1-rev3.md`、进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-22-184758.md`（P4 rev3 摘要与 P5 台账）、后端契约 `adlo/crates/server/src/pty_ws.rs:528-552`、`terminal_engine.rs:446-458`、libghostty-vt `render.h:359-415`、`types.h:398-406` 与 `themes.css:256,610`。
- 未启动 dev server / 浏览器 / 后台进程，未运行测试套件或 git diff/log/show，未改动源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev2 F1（Kitty image geometry 仍按硬编码 8×16 缩放，medium/Spec）**已关闭**：`terminalImageGeometry.ts:22-28` 改为 `backendCellWidth = Math.max(1, Math.round(metrics.cellWidth || 8))`、`backendCellHeight = Math.max(1, Math.round(metrics.cellHeight || 16))`，`scaleX/scaleY = metrics.cellWidth / backendCellWidth`（该值仅由 8×16 回退度量取 1，不再假定后端固定 8×16）；与 `pty_ws.rs:539-550` 的 `round().clamp(1.0, u32::MAX as f64)`、`unwrap_or(8/16)` 对齐。注释 `terminalImageGeometry.ts:4-7` 已改为「后端 resize 接收前端上报的单元格度量并四舍五入（缺省 8×16）」，与最终行为一致。`terminalRenderer.test.ts:553-585` 新增「scales Kitty placements against the rounded backend cell metrics」：非默认字号 14×30 断言 rect `{x:21,y:45,width:14,height:30}`；浮点度量 7.6×15.4 断言 `x≈3.8/y≈5.1333/width≈7.6/height≈15.4`。删除性推演：恢复 8×16 硬编码后 `scaleX=14/8` 使第一组 `x/width` 与第二组（`x` 按 `7.6/8`）均偏离；删掉 `Math.round` 后浮点组 `x` 变成 4、`y` 变成 5 使 `toBeCloseTo` 变红。同文件既有 Canvas2D 图片用例 `terminalRenderer.test.ts:428-431` 的期望已同步为同一取整基准。
- rev2 F2（反显用例未断言前景交换，low/Standards）**已关闭**：`terminalRenderer.test.ts:623-637` 在 Canvas2D 渲染时记录 `fillRect` 时的 `fillStyle` 与 `fillText` 时的 `fillStyle`，除背景 `fill.x===0 && style==='rgb(255, 255, 255)'` 外，新增 `expect(textStyles).toContain('rgb(0, 0, 0)')` 与 `toContain('rgb(255, 255, 255)')`。反显格 A（原 fg 白 / bg 黑）解析后 fg=黑、bg=白，正常格 B 为 fg 白；删除 `terminalFont.ts:140` 的 `fg: inverse ? cell.bg : cell.fg` 后 A 也绘制为白色，`toContain('rgb(0, 0, 0)')` 变红；删除 `bg` 交换则 `fills` 背景断言变红。用例标题「swapped background and foreground」与断言逐项对应。
- rev2 F3（选区 alpha 未进入 Canvas2D/WebGL2 真实消费断言，low/Standards）**已关闭**：`terminalRenderer.test.ts:726-780`「preserves selection alpha in both Canvas2D and WebGL2 render paths」以 `selection: 'rgba(37, 99, 235, 0.18)'` 实际调用两路径 `render(...)`：Canvas2D 在 `fillRect` mock 中记录 `fillStyle` 并断言包含该 rgba（`terminalCanvas2dRenderer.ts:104,143` 的消费点）；WebGL2 读取 `bufferData` 的实际 `Float32Array` 顶点，断言存在 `r≈37/255,g≈99/255,b≈235/255,a≈0.18` 的顶点颜色（`terminalWebglRenderer.ts:475-477,509,554` 的消费点）。删除性推演：Canvas2D 不再使用 `theme.selection` 或改成不透明 rgb 时 `fillStyles` 断言变红；WebGL2 把 `parseCssColorWithAlpha` 替换为 `parseCssColor`、去掉 `selectionAlpha` 传参或改走 fallback 色时顶点 alpha/色值断言变红。上一轮 token 读取与解析用例（`terminalRenderer.test.ts:709-724`）保留。

## 新增发现

- 无。rev3 修复未引入回归、契约错误、死代码或新的注释/标题漂移；`claims-r1-rev3.md` 中本 scope 无代码绝对断言条目（仅 vendored 头文件），`tests-ack-r1-rev3.md` 中本 scope 相关 6 条删除性推演已逐条复核并与代码实际行为吻合。

## 记录不修

- 进度文件 `progress-2026-12-22-184758.md:181-182` 已登记：`terminalWebglRenderer.ts` 文本 run tile 图集溢出（2048² 单图集、`prepareFrameTiles` 最多重试 4 轮）与逐帧全屏重建 quad 属已确认的后续可选优化，本轮不重复列为需修复项。
- 文档/ADR/术语表同步属 P5 范围，不在本 R1 报告主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
