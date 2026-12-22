## 范围

- scope：terminal
- phase：r1
- rev：2
- 范围：manifest `### terminal` 归属的 14 个文件；重点复核 rev2 修改的 `TerminalView.tsx` / `TerminalView.test.tsx` / `terminalRenderer.test.ts`，并确认其余终端归属文件未因本轮修复产生回归。未运行测试套件（按删除性推演核对测试有效性）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`TerminalView.tsx:458-466` 的语言切换 effect 先 `clearTimeout(semanticTimerRef.current)` 并置空，再重置 `semanticLastCursorRef` 与 `semanticLastUpdateRef`，然后调用 `scheduleSemanticUpdate()`；待触发 timer 被取消，新闭包立即按新 locale 写入 `aria-description`。新增用例 `cancels pending semantic throttle timer when the locale changes`（`TerminalView.test.tsx:1737-1779`）在节流窗口内创建 pending timer 后立即 rerender 为 zh-CN，删除 `clearTimeout` 会让旧英文闭包触发并写入英文描述，断言变红。
- F2 已关闭：`terminalRenderer.test.ts:263-394` 补齐 Canvas2D resize（backing 411×855、CSS 328.8×684px，删掉 Canvas2D 显式 CSS 尺寸/整数 backing 计算即变红）、Canvas2D 起点/基线设备像素吸附（`x*dpr`、`y*dpr` 为整数，删掉 `startX`/baseline 取整即变红）、WebGL 文本 quad 顶点对齐与原生 tile 尺寸（捕获 `bufferData` 纹理批次，断言 quad 起点加 padding 与宽高均落整数设备像素；删掉 `deviceX/deviceY` 取整或 `tile.sw/sh / dpr` 尺寸即变红）。另保留 WebGL rasterizeRun 基线取整用例。`tests-ack-r1-rev2.md` 对应条目与实现一致。
- F3 已关闭：`TerminalView.test.tsx:652-766` 新增两条用例：小数 `getBoundingClientRect()`（329×683.671875 对比 clientWidth 300×600）断言 `renderer.resize` 与 `onResize` 均使用小数 rect 尺寸；运行中把 `window.devicePixelRatio` 由 1 改为 1.25 并触发新帧，断言 `resize`/`render` 使用新 dpr 与重测 metrics。删掉 `drawNow`/`measureGrid` 的 rect 分支或 `drawNow` 的 DPR 重测分支会使对应用例变红；用例在 finally 恢复 `window.devicePixelRatio` 属性。
- 回归检查：语言切换 effect 的依赖、语义层清理/卸载清理与隐藏门控保持闭合；渲染器/渲染测试改动未引入行为回归，未发现新增问题。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
