# 终端连续 resize 与滚动交互按 Ghostty 模型收敛

## 背景

终端迁移到 libghostty-vt 后仍沿用 xterm 时代的 120ms 拖拽冻结与逐事件滚动提交。dev 实例实测：

- 右侧面板拖动时主机尺寸变化 867 次，但只有 36 次提交核心 resize，期间网格停在旧列宽，松手后内容一次性跳变；
- 垂直滚动条每个 pointermove 直接发一行滚动（110 次事件 → 110 次后端全帧），拇指只跟随后端整数 offset 回包，拖动滞后且一顿一顿；
- WebGL2 文本图集只要新增一个文本 run tile 就重传整张 2048×2048 RGBA（16 MiB）。

调研 Ghostty（本地参考 `docs/参考/ghostty`，commit `546aed3`，已 gitignore）：

- `src/Surface.zig::resize` 每次尺寸变化立即投递核心与渲染线程，主屏 `PageList.resize` 做 unwrap/rewrap reflow（alt screen 不 reflow）；GTK `render_surface.zig::scheduleResize` 首次立即、同布局周期后续分配合并到 `snapshot` 每帧一次；
- `macos/Sources/Ghostty/Surface View/SurfaceScrollView.swift` 使用原生 scroller 本地连续跟随指针，live scroll 期间不让核心 offset 回写抢位置，只在行号变化时发 `scroll_to_row`（`lastSentRow` 去重）；
- 渲染线程按帧合并 dirty 更新，文本图集按字形缓存增量维护，不会因一行新文本整张重传。

## 决定

1. **尺寸变化连续合并**：删除 `TerminalResizeController` 的 120ms settle 冻结与 `pendingGrid` 旧几何帧丢弃；`ResizeObserver` 触发按 rAF 合并测量，最新网格立即提交后端（同尺寸去重），画布 backing 立即按宿主新尺寸重绘旧网格再由后端 reflow 帧收敛。隐藏/视口坍缩（`canFit=false`）仍跳过；连续 reflow 帧按到达顺序应用。
2. **滚动条本地乐观 + 帧合并**：拖拽期间显示本地浮点预览 offset，不等待后端 roundtrip；指针移动只记最新目标并在 rAF 中每帧至多更新一次预览与发送一次 `scroll row`，目标行未变化不发送；拖动期间忽略后端旧 offset 回写；松手保持预览直到后端确认目标行（500ms 超时兜底）；轨道点击立即本地定位；`pointercancel` 同样收尾。
3. **滚轮帧内聚合**：普通滚轮/触控板 delta 在 rAF 内累加后合并为一次 `scroll delta` 发送；鼠标跟踪模式 four/five 按钮语义不变。
4. **WebGL2 图集局部上传**：文本 tile 用独立小 canvas 栅格化并通过 `texSubImage2D` 按 tile 区域上传，不再整张图集重传；渲染前两阶段先确保整帧 run tile 一致，图集溢出重置后从头重排一次再建 quad；`TerminalScreen.applyFrame` 全量帧直接复用帧内行数据，不再预分配整屏空白 cell。

## 考虑过的替代方案

- **保留冻结、只缩短 settle 到 60ms/0ms**：冻结与丢帧仍会让拖动中视觉停在旧网格，且无法解决滚动条与图集上传瓶颈。
- **本地直接重排文本而不经后端**：需要在前端复制 libghostty-vt 的 scrollback/reflow 语义，违背单一终端状态真源；本次用 rAF 合并 + 本地即时画布重绘 + 本地内核 reflow 达到连续反馈。
- **滚动条本地自行积分不发送行号**：后端与 PTY 的滚动状态会脱节；沿用绝对 `scroll row` 并在松手确认。

## 后果

- 拖动尺寸时内容连续 reflow（实测宽度连续跨越 15 个列数），不再停顿后跳变；`PSReadLine` 上游锚点缺陷（`#3637`）等既有边界不变。
- 滚动条拖拽拇指按浮点位置连续跟随、行号去重与帧合并降低后端全帧；WebGL 图集上传从每帧最多 16 MiB 降为仅新增 tile 的局部上传，滚动全量遍历 400 行测试由整张 16 MiB/帧降为约 17 MiB/s 局部上传且单帧绘制最大耗时约 1–5 ms。
- 后端仍按 libghostty-vt 视口 pin/resize 语义输出全量帧；文本 run tile 图集与逐帧重建 quad 仍可后续演进为字形级缓存与按行 GPU 缓存（记录在进度文件待办）。

## 相关

- 取代：[0051 终端拖拽缩放冻结网格](./0051-terminal-resize-freeze-and-cursor-reflow.md) 的冻结策略部分（xterm 路径已由 0057 删除）
- 前序：[0057 终端引擎迁移到 Rust 原生 libghostty-vt](./0057-terminal-engine-libghostty-vt.md)
- 进度记录：[progress-2026-12-22-070754.md](../root-cause-to-close/2026-12/progress-2026-12-22-070754.md)
