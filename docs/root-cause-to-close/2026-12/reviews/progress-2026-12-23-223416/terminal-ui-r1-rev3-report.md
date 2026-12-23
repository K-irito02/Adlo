## 范围

- scope：terminal-ui
- phase：r1
- rev：3
- 审查对象：本轮 r1 rev3 完整 diff（manifest `Scope ownership` 归属 terminal-ui 的 16 个文件；`terminalRenderer.test.ts` 与 `terminalWebglRenderer.ts` 为本 rev 变化文件，其余文件与本轮快照同代核对）；其他 scope（rust / shortcuts-ipc）仅作只读上下文。
- 约束遵守：只读源码与 `.review-diffs/*-r1-rev3.diff`；未运行 `git diff/log/show`，未修改源码/配置/测试；未启动 dev server/浏览器（端口：无）。因删除性推演需运行时确认上传顺序，仅实跑单测 `pnpm --dir adlo/frontend run test:one -- src/app/features/terminal/renderer/terminalRenderer.test.ts -t "prepares cursor glyph tiles"`（1 passed），并核对了临时诊断脚本输出（已清理）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（atlas 边界回归用例填充帧每行同文本导致缓存键相同、未真实触发图集重置；prepare 头注释绝对化与实现不符）：已关闭。
  - 用例填充帧改为每行唯一 128 字符 `${String(y).padStart(3, '0')}${'A'.repeat(125)}`（terminalRenderer.test.ts:1391-1404），缓存键 `${fontSpec}\u0000${text}` 每行不同；`fake2d.measureText` 为 `text.length * 8`，每行生成 1026×17 tile，120 个 tile 按 y=0,17,…,2023 逐行排布，具备中间断言 `texSubImage2D` 调用 120 次、末次上传 y=2023、canvas 宽 1026（:1408-1411）。
  - 目标帧 127 个 `'A'` 的文本 run 宽 1018 先放入最后一行 x=1026（1026+1018=2044≤2048），游标 `'A'` 宽 10 放不下（2044+10>2048，且回绕行 y=2040 加高 17 也超 2048）触发 `resetAtlas`；`rasterizeRun` 重置后把游标 tile 放在 (0,0)，prepare 检测代次变化后从首行重排，文本 tile 落在游标右侧 (10,0)。断言上传宽度 `[10, 1018]` 与坐标 `[[0,0],[10,0]]`（:1448-1452）与实跑输出一致。
  - 删除性推演成立：删掉 `prepareFrameTiles` 的光标字形预栅格化块（terminalWebglRenderer.ts:187-201）后，prepare 仅留下文本 tile(1026,2023)；主循环建好文本 quad 后的 `pushInvertedCursorGlyph` 栅格化游标时触发 `resetAtlas` 清空 `pendingUploads`，最终只上传 10px 游标 tile，用例在 `[10] !== [10,1018]` 及坐标断言处变红（与 tests-ack-r1-rev3.md 第 22 行一致）。
  - prepare 头注释（terminalWebglRenderer.ts:153-157）已限定「当所需 tile 能在单张图集内排下时」主循环只引用预打包 tile，并说明单帧超出单张图集容量时 4 次重启后回退主循环栅格化；`pushInvertedCursorGlyph` 注释（:761-764）同步限定「单图集容量内命中缓存」，与实现的重试上限/回退路径一致。用例标题「prepares cursor glyph tiles before rendering so atlas overflow cannot corrupt a frame」有对应的失败断言兜底，标题/注释/断言一致。

## 新增发现

- 无。

## 记录不修

- rev2 既有记录项继续保留（宽表实用性近似、`buildRects` 不可达守卫与退化 1px 网格下几何判定/矩形不一致、超单张图集容量时的固有回退边界等），rev3 未改动相关实现，不重复记为 finding。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
